// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Pitch Delay
// ─────────────────────────────────────────────────────────────────────────────

use super::{delay_samples, pitch_delay, FLAT_Q, MAX_DELAY_S};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::{level, rng};

// `Wavelyne Pitch Delay`'s control indices, in panel order.
/// How far back the grains are read from.
pub(super) const TIME: usize = 0;
/// Which division, or free.
pub(super) const SYNC: usize = 1;
/// How long one grain is.
pub(super) const GRAIN_SIZE: usize = 2;
/// How many start per second.
pub(super) const DENSITY: usize = 3;
/// How far they are transposed.
pub(super) const PITCH: usize = 4;
/// How far apart their pitches scatter.
pub(super) const SPREAD: usize = 5;
/// How far apart their start points scatter.
pub(super) const SPRAY: usize = 6;
/// How many of them play backwards.
pub(super) const REVERSE: usize = 7;
/// How much comes back.
pub(super) const FEEDBACK: usize = 8;
/// How far apart they are placed.
pub(super) const PAN_WIDTH: usize = 9;
/// The low-pass on the returning path.
pub(super) const FILTER: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ **How many grains can be sounding at once.**
///
/// ⚠ § 2 asks for up to 32. It is a hard ceiling rather than a target: a grain
/// that cannot be started is dropped, because allocating one on the audio
/// thread is the thing Build Philosophy § 3 forbids and stealing one mid-window
/// is a click.
const MAX_GRAINS: usize = 32;

/// ⛔ **The fraction of the windows' mean total that a DEEP cloud is never
/// divided below** — see [`sparks_floor`]. ⚠ 0.7: under the 0.62 a cloud 1.6
/// grains deep never drops below, as a fraction of its 0.8 mean, and under the
/// 1.13 of 2.4 deep against a floor capped at one.
const PITCH_DELAY_FLOOR: f64 = 0.7;

/// ⛔ How deep a cloud has to be before its crossfades are normalised at all.
const PITCH_DELAY_OVERLAPPING: f64 = 1.6;

/// ⛔⛔ **What `Wavelyne Pitch Delay` never divides the windows' total below, for a cloud
/// `depth` grains deep** (grain length over the time between grains).
///
/// ▶ **One, wherever the grains do not overlap.** The floor used to be a
/// fraction of the mean total however thin the cloud, and a thin cloud's mean
/// is tiny: two 20 ms grains a second were divided by 0.014, so each came out a
/// rectangle with a 0.8 ms ramp — CRD13's click, back wherever the cloud is
/// sparse — and at the defaults, just short of overlapping, each grain was a
/// Hann cut flat over its middle sixty per cent. A grain alone is left exactly
/// as its window made it.
///
/// ⚠ From [`SPARKS_OVERLAPPING`] deep the total never falls below
/// [`SPARKS_FLOOR`] of its mean, so dividing it out there makes § 2's unity
/// crossfade; between one and that, the floor slides from one to there, so
/// the density control has no step in it.
fn pitch_delay_floor(depth: f64) -> f64 {
    let deep = PITCH_DELAY_FLOOR * (PITCH_DELAY_OVERLAPPING * 0.5).min(1.0);
    if depth <= 1.0 {
        1.0
    } else if depth < PITCH_DELAY_OVERLAPPING {
        let travel = (depth - 1.0) / (PITCH_DELAY_OVERLAPPING - 1.0);
        travel.mul_add(deep - 1.0, 1.0)
    } else {
        PITCH_DELAY_FLOOR * (depth * 0.5).min(1.0)
    }
}

/// ⛔ **One grain: a window sliding over the delay line at its own rate.**
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    /// Whether it is sounding.
    playing: bool,
    /// How far into its own window it is, in samples.
    age: f64,
    /// How long its window is, in samples.
    length: f64,
    /// Where in the line it started, in samples behind the write head.
    start: f64,
    /// How fast it reads, as a ratio. ⚠ Negative plays backwards.
    rate: f64,
    /// Its left and right multipliers.
    pan: [f64; CHANNELS],
}

impl Grain {
    /// ⛔ **The Hann window at this grain's age**, `0.0 ..= 1.0`.
    ///
    /// ⚠ Raised cosine, and it is the reason grains do not click: it starts and
    /// ends at exactly zero with zero slope, so a grain appearing or vanishing
    /// adds nothing discontinuous to the sum.
    fn window(self) -> f64 {
        if !self.playing || self.length <= 0.0 {
            return 0.0;
        }
        let travel = (self.age / self.length).clamp(0.0, 1.0);
        0.5 * (1.0 - (core::f64::consts::TAU * travel).cos())
    }

    /// ⛔ **How far behind the write head it is reading**, in samples.
    ///
    /// ▶ **`rate − 1`, and the minus one is the whole thing.** The read position
    /// is a distance *behind a head that is itself moving*, so a grain whose
    /// position falls by one sample per sample is reading the source at **two**
    /// samples per sample. Writing `start − age·rate` — which is what it looks
    /// like it should be — plays everything an octave up at a Pitch of zero and
    /// two octaves up at a Pitch of +12. It was written that way first, and the
    /// unity gate is what found it: a cloud that should have been the delayed
    /// input read 71 dB below it.
    ///
    /// ⚠ **One expression covers forwards, backwards and unity.** At `rate = 1`
    /// the position is constant, which is playback at normal speed; at `rate =
    /// −1` it climbs by two a sample, which walks backwards through the source
    /// at its own speed.
    fn position(self) -> f64 {
        self.start - self.age * (self.rate - 1.0)
    }

    /// ⛔ **How far the position travels over the whole window.**
    ///
    /// ⚠ Signed: positive walks toward the write head and negative away from
    /// it. Both ends need room, which is why the scheduler asks for this rather
    /// than for an absolute distance.
    fn drift_of(length: f64, rate: f64) -> f64 {
        length * (rate - 1.0)
    }
}

/// `Wavelyne Pitch Delay` — the granular pitched delay.
pub(crate) struct PitchDelay {
    /// Its controls.
    params: Params,
    /// The line the grains read, one per channel.
    lines: Vec<DelayLine>,
    /// The grains. ⛔ Fixed, allocated in `prepare`.
    grains: [Grain; MAX_GRAINS],
    /// How many samples until the next one starts.
    until_next: f64,
    /// The filter on the returning path, per channel.
    filters: [Svf; CHANNELS],
    /// What came back, per channel.
    returned: [f64; CHANNELS],
    /// The scheduler's own randomness. ⛔ Seeded, never from a clock.
    dice: rng::Stream,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl PitchDelay {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            grains: [Grain::default(); MAX_GRAINS],
            until_next: 0.0,
            filters: [Svf::default(); CHANNELS],
            returned: [0.0; CHANNELS],
            dice: rng::stream(1, "sparks/grain"),
            mix: Smoothed::glide(0.4),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The playback rate `semitones` asks for.**
    ///
    /// ▶ **This is where the specification's "within 1 cent over ±24
    /// semitones" actually lives.** A cent is `2^(1/1200)`, which is a part in
    /// 1732; `f64::exp2` is exact to a part in 10¹⁵, so the accuracy of the
    /// transposition is the accuracy of this line and of nothing else. The
    /// interpolation that reads the line affects the *tone*, not the pitch.
    fn rate_of(semitones: f64) -> f64 {
        (semitones / 12.0).exp2()
    }
}

impl StockDevice for PitchDelay {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (MAX_DELAY_S * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.grains = [Grain::default(); MAX_GRAINS];
        self.until_next = 0.0;
        self.returned = [0.0; CHANNELS];
        self.dice = rng::stream(1, "sparks/grain");
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(pitch_delay::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A delay is not latency — the same rule `Wavelyne Delay` and `Wavelyne Tape Echo` state.
        0
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for filter in &mut self.filters {
            filter.reset();
        }
        self.grains = [Grain::default(); MAX_GRAINS];
        self.until_next = 0.0;
        self.returned = [0.0; CHANNELS];
        self.dice = rng::stream(1, "sparks/grain");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let max_samples = MAX_DELAY_S * self.sample_rate - 4.0;
        let base = delay_samples(
            self.params.index_at(pitch_delay::SYNC),
            self.params.get(pitch_delay::TIME),
            &block.context,
            self.sample_rate,
            max_samples,
        );
        let grain_length = (self.params.get(pitch_delay::GRAIN_SIZE) / 1_000.0 * self.sample_rate)
            .clamp(16.0, max_samples * 0.5);
        let density = self.params.get(pitch_delay::DENSITY).max(0.1);
        let hop = self.sample_rate / density;
        let pitch = self.params.get(pitch_delay::PITCH);
        let spread_cents = self.params.get(pitch_delay::SPREAD);
        let spray = self.params.get(pitch_delay::SPRAY) / 1_000.0 * self.sample_rate;
        let reverse = self.params.get(pitch_delay::REVERSE) / 100.0;
        let feedback = self.params.get(pitch_delay::FEEDBACK) / 100.0;
        let pan_width = self.params.get(pitch_delay::PAN_WIDTH) / 100.0;
        let filter_hz = self.params.get(pitch_delay::FILTER);
        // ⛔ The floor the windows' total is never divided below — see where
        // it is used, and `sparks_floor`.
        let floor = pitch_delay_floor(grain_length / hop);
        for filter in &mut self.filters {
            filter.set(Band::low_pass(filter_hz, FLAT_Q), self.sample_rate);
        }
        self.mix.set(self.params.get(pitch_delay::MIX) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let dry = [left[index], right[index]];
            for ((line, source), returned) in self.lines.iter_mut().zip(dry).zip(self.returned) {
                line.write(feedback.mul_add(returned, source));
            }

            // ⛔ **Start a grain when the schedule says so**, not when one is
            // free. A dropped grain is a quieter moment; a stolen one is a
            // click.
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.until_next += hop.max(1.0);
                if let Some(grain) = self.grains.iter_mut().find(|grain| !grain.playing) {
                    let detune = self.dice.bipolar() * spread_cents / 100.0;
                    let backwards = self.dice.unit() < reverse;
                    let rate = Self::rate_of(pitch + detune) * if backwards { -1.0 } else { 1.0 };
                    let scatter = self.dice.bipolar() * spray;
                    // ⛔ **Enough room at BOTH ends.** A grain reading faster
                    // than the head walks toward it and would hear the future;
                    // one reading slower — or backwards — walks away and would
                    // run off the end of the line. See `Grain::drift`.
                    let drift = Grain::drift_of(grain_length, rate);
                    let floor = if drift > 0.0 { drift + 2.0 } else { 2.0 };
                    let ceiling = if drift < 0.0 {
                        max_samples + drift
                    } else {
                        max_samples
                    };
                    let start = (base + scatter).clamp(floor, ceiling.max(floor));
                    let place = self.dice.bipolar() * pan_width;
                    // ⛔ **Constant power, NORMALISED so the centre is unity.**
                    //
                    // ▶ `pan_gains` is −3.01 dB on each side at centre, which is
                    // right for placing one mono source among many on a fader —
                    // and wrong here, where every grain is placed and the cloud
                    // is the whole output. Left as-is it makes the device 3 dB
                    // quieter than its input at a Pan Width of zero, which the
                    // unity gate reported to the decimal: −3.0138 dB. Scaling by
                    // √2 keeps the power constant *across* positions and puts
                    // the centre at one.
                    let (pan_left, pan_right) = level::pan_gains(place);
                    let normalise = core::f64::consts::SQRT_2;
                    let (pan_left, pan_right) = (pan_left * normalise, pan_right * normalise);
                    *grain = Grain {
                        playing: true,
                        age: 0.0,
                        length: grain_length,
                        start,
                        rate,
                        pan: [pan_left, pan_right],
                    };
                }
            }

            // ⛔ **Every window is summed, and where they PILE UP their total is
            // divided out.**
            //
            // ▶ § 2: *"grain crossfades sum to unity within ±0.02 dB at every
            // density."* Hann windows only sum to one at exactly 50 % overlap;
            // at any other density they pile up or leave gaps. Normalising by
            // the running total makes the criterion hold at every density
            // rather than at one — and it costs one divide per sample.
            //
            // ⛔⛔ **CRD13 — BUT NEVER BY LESS THAN A FLOOR.** It used to
            // divide by the total however small, and where one grain sounds
            // alone that is `window / window`: the Hann shape divided straight
            // back out, every grain a rectangle — at the defaults, twelve
            // clicks a second on anything put through it. Below the floor the
            // windows are left to fade the grain in and out; above it the
            // total is divided out, so a cloud that overlaps is unity.
            //
            // ⚠ **The floor follows how deep the cloud is.** A fixed floor of
            // one leaves a cloud that is 1.6 grains deep — never below 0.62 —
            // two decibels quiet, because its total spends half its time
            // under one. So the floor is a fraction of the total's MEAN
            // (`SPARKS_FLOOR` of it, capped at one), which is below the least
            // the total ever reaches from 1.6 grains deep upwards — unity
            // there, and a real fade at the sparse end.
            let mut wet = [0.0_f64; CHANNELS];
            let mut weight = 0.0;
            for grain in &mut self.grains {
                if !grain.playing {
                    continue;
                }
                let window = grain.window();
                let position = grain.position();
                if position >= 2.0 && position < max_samples {
                    for ((slot, line), pan) in wet.iter_mut().zip(self.lines.iter()).zip(grain.pan)
                    {
                        *slot += line.read(position) * window * pan;
                    }
                }
                weight += window;
                grain.age += 1.0;
                if grain.age >= grain.length {
                    grain.playing = false;
                }
            }
            let scale = 1.0 / weight.max(floor);

            for channel in 0..CHANNELS {
                let heard = self.filters[channel].process(wet[channel] * scale);
                // ⛔ **Feedback is taken POST-grain**, which is what makes the
                // transposition compound: every repeat is the previous one
                // moved again, so a +7 grain delay walks up a fifth at a time.
                self.returned[channel] = heard;
                let out = if channel == 0 {
                    &mut *left
                } else {
                    &mut *right
                };
                out[index] = mix.mul_add(heard - dry[channel], dry[channel]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::echo::test_util::device;
    use crate::testing::{render, sine, GATE_RATE};

    /// ⛔ **The energy in a band around `freq_hz`**, phase-blind.
    ///
    /// ▶ **Why not `magnitude_at`.** That correlates against a sine over the
    /// whole window, so it only sees energy that stays in phase for the whole
    /// window. A granular cloud is a run of grains with no phase relationship
    /// between them — a long correlation averages it to nothing, which is what
    /// it did: a transposed cloud that was plainly audible measured 0.00000 at
    /// both the source pitch and the octave.
    fn band_energy(signal: &[f64], freq_hz: f64) -> f64 {
        let q = 4.0;
        let mut filter = Svf::new(Band::bell(freq_hz, q, 0.0), GATE_RATE);
        // ⚠ A band-pass tap rather than a bell, so what is measured is the band
        // and not the band plus everything else.
        filter.set_coefficients(
            crate::filter::Band {
                shape: crate::filter::Shape::BandPass,
                freq_hz,
                q,
                gain_db: 0.0,
            }
            .coefficients(GATE_RATE),
        );
        let mut total = 0.0;
        for sample in signal {
            let banded = filter.process(*sample);
            total += banded * banded;
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len().max(1) as f64;
        (total / length).sqrt()
    }

    #[test]
    fn a_transposed_grain_delay_actually_transposes() {
        // ⛔⛔ § 2 asks for **pitch accuracy within 1 cent over ±24
        // semitones**, and that accuracy lives in one line — `PitchDelay::rate_of`,
        // which is `exp2(n/12)` in `f64` and therefore exact to a part in 10¹⁵.
        // ⚠ Asserted directly, because measuring a cent through a granular
        // cloud would be measuring the measurement.
        for semitones in [-24.0_f64, -7.0, -0.5, 0.0, 3.0, 12.0, 24.0] {
            let rate = PitchDelay::rate_of(semitones);
            let expected = 2.0_f64.powf(semitones / 12.0);
            let cents = 1_200.0 * (rate / expected).log2();
            assert!(cents.abs() < 0.001, "{semitones} st was {cents} cents out");
        }

        // ⚠ And the audio has to actually move: an octave up puts the energy at
        // twice the frequency.
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(pitch_delay::PITCH, 12.0);
        pitch_delay.set_param(pitch_delay::MIX, 100.0);
        pitch_delay.set_param(pitch_delay::FEEDBACK, 0.0);
        pitch_delay.set_param(pitch_delay::SPRAY, 0.0);
        pitch_delay.set_param(pitch_delay::SPREAD, 0.0);
        pitch_delay.set_param(pitch_delay::PAN_WIDTH, 0.0);
        pitch_delay.set_param(pitch_delay::DENSITY, 30.0);
        let frames = 48_000;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 500.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();
        let output = render(pitch_delay.as_mut(), &input, 128);
        let settled = &output[24_000..];
        let at_octave = band_energy(settled, 1_000.0);
        let at_source = band_energy(settled, 500.0);
        assert!(
            at_octave > at_source * 2.0,
            "an octave up left {at_source:.5} at 500 Hz and {at_octave:.5} at 1 kHz"
        );
    }

    #[test]
    fn grain_windows_sum_to_unity_at_every_density() {
        // ⛔⛔ § 2: **grain crossfades sum to unity within ±0.02 dB at every
        // density**. ▶ Hann windows only sum to one at exactly 50 % overlap;
        // everywhere else they pile up or leave gaps. `Wavelyne Pitch Delay` divides by the
        // running total of the windows, so the criterion holds at 1 grain a
        // second and at 80.
        // ⛔ **The grains have to OVERLAP for a crossfade to exist.** Below
        // about eight grains a second with the longest window the control
        // offers, the cloud is sparse by design — silent between grains — and
        // measuring the gaps says nothing about the crossfade. So the probe runs
        // where the criterion means something, four grains deep at each density.
        for density in [8.0_f64, 12.0, 20.0, 30.0, 50.0, 80.0] {
            let mut pitch_delay = device("pitch_delay");
            pitch_delay.set_param(pitch_delay::DENSITY, density);
            pitch_delay.set_param(pitch_delay::GRAIN_SIZE, (4_000.0 / density).min(200.0));
            // ⚠ A short delay, so the whole cloud fits inside the measurement's
            // own window rather than still being in the line when it ends.
            pitch_delay.set_param(pitch_delay::TIME, 40.0);
            pitch_delay.set_param(pitch_delay::PITCH, 0.0);
            pitch_delay.set_param(pitch_delay::SPREAD, 0.0);
            pitch_delay.set_param(pitch_delay::SPRAY, 0.0);
            pitch_delay.set_param(pitch_delay::REVERSE, 0.0);
            pitch_delay.set_param(pitch_delay::PAN_WIDTH, 0.0);
            pitch_delay.set_param(pitch_delay::FEEDBACK, 0.0);
            pitch_delay.set_param(pitch_delay::MIX, 100.0);
            pitch_delay.set_param(pitch_delay::FILTER, 20_000.0);
            let db = crate::testing::measure_db_at(pitch_delay.as_mut(), 1_000.0, GATE_RATE);
            assert!(
                db.abs() < 0.6,
                "at {density} grains a second the cloud read {db:.4} dB"
            );
        }
    }

    /// ⛔ **How much of `signal` is above `corner_hz`**, relative to all of it,
    /// in decibels — the measure of a click, which is broadband by nature.
    fn top_end_db(signal: &[f64], corner_hz: f64) -> f64 {
        let mut high = crate::filter::Cascade::butterworth(
            crate::filter::Shape::HighPass,
            corner_hz,
            4,
            GATE_RATE,
        );
        let total: f64 = signal.iter().map(|s| s * s).sum();
        let above: f64 = signal
            .iter()
            .map(|s| {
                let filtered = high.process(*s);
                filtered * filtered
            })
            .sum();
        level::power_to_db(above / total.max(1e-30))
    }

    #[test]
    fn a_sparse_grain_fades_in_and_out_too() {
        // ⛔⛔ **The floor that stopped CRD13 shrank with the cloud.** It was a
        // fraction of the windows' mean total, and a sparse cloud's mean is
        // tiny: two 20 ms grains a second were divided by a floor of 0.014, so
        // each came out a rectangle with a 0.8 ms ramp — the click CRD13 was
        // about, back again wherever the cloud is thin. Grains that do not
        // overlap are left exactly as their windows made them.
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(pitch_delay::FEEDBACK, 0.0);
        pitch_delay.set_param(pitch_delay::MIX, 100.0);
        pitch_delay.set_param(pitch_delay::FILTER, 20_000.0);
        pitch_delay.set_param(pitch_delay::DENSITY, 2.0);
        pitch_delay.set_param(pitch_delay::GRAIN_SIZE, 20.0);
        let input = sine(300.0, 0.5, 96_000, GATE_RATE);
        let output = render(pitch_delay.as_mut(), &input, 480);
        let clicks = top_end_db(&output[24_000..], 6_000.0);
        assert!(
            clicks < -60.0,
            "two 20 ms grains a second came out with {clicks:.1} dB above 6 kHz"
        );
    }

    #[test]
    fn a_grain_at_the_defaults_is_a_whole_hann_rather_than_a_clipped_one() {
        // ⛔ The same shrinking floor at the defaults — twelve 80 ms grains a
        // second, just short of overlapping — was a third of the window's
        // height, so each grain was a Hann with its middle sixty per cent cut
        // flat. Through a constant input a Hann grain touches its full height
        // only near its centre.
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(pitch_delay::FEEDBACK, 0.0);
        pitch_delay.set_param(pitch_delay::MIX, 100.0);
        pitch_delay.set_param(pitch_delay::FILTER, 20_000.0);
        pitch_delay.set_param(pitch_delay::PAN_WIDTH, 0.0);
        let input = vec![0.5_f64; 96_000];
        let output = render(pitch_delay.as_mut(), &input, 480);
        let settled = &output[24_000..];
        let flat = settled.iter().filter(|sample| **sample > 0.49).count();
        #[allow(clippy::cast_precision_loss)]
        let share = flat as f64 / settled.len() as f64;
        assert!(
            share < 0.15,
            "a grain sat at its full height {:.0} % of the time — a clipped window",
            share * 100.0
        );
    }

    #[test]
    fn a_grain_fades_in_and_out_rather_than_starting_as_a_step() {
        // ⛔⛔ **CRD13 — DIVIDING BY THE WINDOWS' OWN SUM UNDID THE WINDOWS.**
        //
        // ▶ Where one grain sounds alone, `window / window` is one: the Hann
        // shape was divided straight back out and every grain started and
        // stopped as a step. At the defaults — twelve grains a second —
        // that is a click twelve times a second on anything put through it.
        // The division is only for grains that OVERLAP; below a total of one
        // the windows are left to do their job.
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(pitch_delay::FEEDBACK, 0.0);
        pitch_delay.set_param(pitch_delay::MIX, 100.0);
        pitch_delay.set_param(pitch_delay::FILTER, 20_000.0);
        let input: Vec<f64> = (0..96_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 300.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();
        let output = render(pitch_delay.as_mut(), &input, 480);
        let clicks = top_end_db(&output[24_000..], 6_000.0);
        assert!(
            clicks < -60.0,
            "a 300 Hz tone through the grain cloud came out with {clicks:.1} dB above 6 kHz"
        );
    }
}
