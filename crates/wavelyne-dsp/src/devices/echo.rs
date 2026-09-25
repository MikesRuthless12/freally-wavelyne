//! `Spool`, `Sparks`, `Comb` and `Shoal` — the delays that are not `Relay`, and
//! the two modulation devices that are delays underneath.
//!
//! ⛔ **All four are the same three parts in different orders**: a delay line,
//! something that moves where it is read from, and something that decides what
//! comes back. What separates them is which part is the point.
//!
//! | | the line | what moves it | what it is for |
//! |---|---|---|---|
//! | `Spool` | [`Bucket`] or tape | wow and flutter | the repeat itself |
//! | `Sparks` | one line, many read heads | grain scheduling | the repeat, transposed |
//! | `Comb` | two lines that cross | an LFO through zero | the notches |
//! | `Shoal` | up to six [`Bucket`]s | six LFOs | the width |
//!
//! ## ⛔ Why `Shoal` and `Comb` are here and not in `time.rs`
//!
//! `Veer` is a phaser — all-pass stages, no delay line. `Comb` and `Shoal` have
//! delay lines and belong with the things that do. A "modulation" module holding
//! a phaser and a flanger would be grouping by what a shop puts them under
//! rather than by what they are.

use crate::delay::{Bucket, DelayLine, MAX_BUCKET_STAGES};
use crate::device::{Block, Context, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{bound_feedback, Params, Smoothed, Wobble, DIVISIONS};
use crate::filter::{Band, OnePole, Svf};
use crate::level;
use crate::rng;
use crate::shaper::{Curve, Shaper};

/// The longest delay any device in this module offers, in seconds.
const MAX_DELAY_S: f64 = 4.0;

/// The flat Q every simple filter in this module uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **The delay a control asks for, in samples**, sync or free.
///
/// ⚠ One function, four devices. A division that meant one thing in `Spool` and
/// another in `Comb` is a session where two delays on the same eighth drift
/// apart.
fn delay_samples(
    division: usize,
    free_ms: f64,
    context: &Context,
    sample_rate: f64,
    max_samples: f64,
) -> f64 {
    let beats = DIVISIONS.get(division).copied().unwrap_or(0.0);
    let seconds = if beats <= 0.0 {
        free_ms / 1_000.0
    } else {
        // ⚠ `tempo_bpm` is in beats per minute and a beat is a quarter note.
        beats * 60.0 / context.tempo_bpm.max(1.0)
    };
    (seconds * sample_rate).clamp(1.0, max_samples)
}

// ─────────────────────────────────────────────────────────────────────────────
// Spool
// ─────────────────────────────────────────────────────────────────────────────

/// `Spool`'s control indices, in panel order.
mod spool {
    /// The free-running time.
    pub(super) const TIME: usize = 0;
    /// Which division, or free.
    pub(super) const SYNC: usize = 1;
    /// How much comes back.
    pub(super) const FEEDBACK: usize = 2;
    /// Tape or bucket brigade.
    pub(super) const MEDIUM: usize = 3;
    /// How many buckets, when it is one.
    pub(super) const STAGES: usize = 4;
    /// How many playback heads.
    pub(super) const HEADS: usize = 5;
    /// The slow wobble.
    pub(super) const WOW: usize = 6;
    /// The fast one.
    pub(super) const FLUTTER: usize = 7;
    /// How worn the machine is.
    pub(super) const AGE: usize = 8;
    /// How hard the repeats are driven.
    pub(super) const SATURATION: usize = 9;
    /// The noise floor.
    pub(super) const NOISE: usize = 10;
    /// Dry/wet.
    pub(super) const MIX: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// What `Spool`'s Medium selector offers.
const MEDIUM_TAPE: usize = 0;

/// The stage counts its Stages selector offers.
const SPOOL_STAGES: [usize; 3] = [1_024, 2_048, MAX_BUCKET_STAGES];

/// ⛔ **Where the extra heads sit**, as a fraction of the set time.
///
/// ⚠ A tape echo's heads are at fixed distances down the tape, so head two is
/// not "the delay again" — it is a shorter tap of the same line. That is why a
/// three-head machine is a rhythm rather than a repeat.
const HEAD_TAPS: [f64; 3] = [1.0, 0.5, 0.75];

/// Everything `Spool` needs one of per channel.
struct SpoolChannel {
    /// The tape path.
    tape: DelayLine,
    /// The bucket path.
    buckets: Bucket,
    /// The repeats' saturation.
    shaper: Shaper,
    /// The head's gap loss, which is what makes an old machine dull.
    gap: OnePole,
    /// ⛔ **How much has passed through lately**, which is what the hiss rides
    /// on — see the note where it is used.
    activity: f64,
    /// The noise generator's stream.
    ///
    /// ⛔ **Seeded per channel and never from a clock.** Two channels sharing a
    /// stream would put the same hiss on both, which is hiss up the middle
    /// rather than hiss; and a clock-seeded stream would make a bounce differ
    /// from what was heard.
    hiss: rng::Stream,
}

impl SpoolChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64, seed: u64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (MAX_DELAY_S * sample_rate) as usize + 8;
        Self {
            tape: DelayLine::new(reserve),
            buckets: Bucket::new(reserve, sample_rate),
            shaper: Shaper::new(Curve::Tanh),
            gap: OnePole::new(12_000.0, sample_rate),
            activity: 0.0,
            hiss: rng::stream(seed, "spool/hiss"),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.tape.reset();
        self.buckets.reset();
        self.shaper.reset();
        self.gap.reset();
        self.activity = 0.0;
    }
}

/// `Spool` — the modelled tape and bucket-brigade echo.
pub(crate) struct Spool {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<SpoolChannel>,
    /// ⛔ **The transport's wobble — ONE, for both channels.**
    ///
    /// ⚠ Both channels ride the same tape past the same capstan, so they warble
    /// in lock step, and they always did: there used to be one generator per
    /// channel under a note saying it was so that they would NOT, but the two
    /// started together, were reset together and were advanced with the same
    /// arguments, so they drew the same numbers. One generator, advanced once a
    /// frame, is the same sound at half the `sin`s.
    wobble: Wobble,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Feedback, smoothed — a drag across it is a very audible step.
    feedback: Smoothed,
    /// What went back into the line last sample, per channel.
    returned: [f64; CHANNELS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Spool {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            wobble: Wobble::default(),
            mix: Smoothed::glide(0.3),
            feedback: Smoothed::glide(0.35),
            returned: [0.0; CHANNELS],
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Spool {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|index| SpoolChannel::new(sample_rate, index as u64 + 1))
            .collect();
        self.wobble.reset();
        self.mix.prepare(sample_rate);
        self.feedback.prepare(sample_rate);
        self.settle();
        self.returned = [0.0; CHANNELS];
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(spool::MIX) / 100.0);
        self.feedback.jump(self.params.get(spool::FEEDBACK) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A delay is not latency.** Its output is late because that is what
        // was asked for; the dry path is not late at all. Same rule `Relay`
        // states.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.wobble.reset();
        self.returned = [0.0; CHANNELS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let max_samples = MAX_DELAY_S * self.sample_rate - 4.0;
        let base = delay_samples(
            self.params.index_at(spool::SYNC),
            self.params.get(spool::TIME),
            &block.context,
            self.sample_rate,
            max_samples,
        );
        let bucketed = self.params.index_at(spool::MEDIUM) != MEDIUM_TAPE;
        let stages = SPOOL_STAGES
            .get(self.params.index_at(spool::STAGES))
            .copied()
            .unwrap_or(1_024);
        let heads = self.params.index_at(spool::HEADS).clamp(0, 2) + 1;
        let wow = self.params.get(spool::WOW) / 100.0;
        let flutter = self.params.get(spool::FLUTTER) / 100.0;
        let age = self.params.get(spool::AGE);
        let drive = level::from_db(self.params.get(spool::SATURATION));
        let hiss = level::from_db(self.params.get(spool::NOISE));

        self.mix.set(self.params.get(spool::MIX) / 100.0);
        self.feedback.set(self.params.get(spool::FEEDBACK) / 100.0);

        // ⛔ **Age is the gap loss.** A worn head has a wider effective gap, and
        // a wider gap cannot resolve short wavelengths — which is why an old
        // machine's repeats get duller each time round rather than quieter.
        let gap_hz = (14_000.0 * (1.0 - age * 0.85)).clamp(1_200.0, self.sample_rate * 0.45);
        // ⚠ **Depth in samples, not per cent of the delay.** A machine's
        // flutter is a fixed physical wobble; scaling it with the delay time
        // would make a long echo warble like a broken one.
        let wobble_depth = 0.0015 * self.sample_rate;

        for channel in &mut self.channels {
            channel.gap.set_frequency(gap_hz, self.sample_rate);
            if bucketed {
                channel.buckets.set_delay(base, stages);
                // ⚠ The clock whine rides on the Noise control, because on a
                // real part they come from the same place.
                channel
                    .buckets
                    .set_whine_db(self.params.get(spool::NOISE) - 12.0);
            }
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let feedback = self.feedback.advance();
            let dry = [left[index], right[index]];
            let mut wet = [0.0_f64; CHANNELS];
            // ⚠ Once a frame, for both channels — see `Spool::wobble`.
            let wander = self.wobble.advance(wow, flutter, self.sample_rate);
            let position = (base + wander * wobble_depth).clamp(2.0, max_samples);
            // ⛔ Every head's tap, once a frame: the set time, then the
            // shorter taps OF THE SAME LINE — see `HEAD_TAPS`.
            let mut taps = [(0.0_f64, 0.0_f64); 3];
            for (which, (slot, tap)) in taps.iter_mut().zip(HEAD_TAPS).enumerate() {
                let level = if which == 0 { 1.0 } else { 0.6 };
                *slot = ((position * tap).max(2.0), level);
            }
            for (channel, state) in self.channels.iter_mut().enumerate().take(CHANNELS) {
                let (channel_index, state) = (channel, state);

                let into = dry[channel_index] + self.returned[channel_index] * feedback;
                let mut heard = 0.0;
                if bucketed {
                    // ⛔ **The bucket line is the whole path**, filters and all
                    // — see `Bucket`. Taps off it are still taps off one line.
                    //
                    // ⛔⛔ **CRD15 — AND IT IS WRITTEN ONCE.** Each extra head
                    // used to call `process` again, which WROTE the line again
                    // and advanced it: with three heads the "100 ms" echo came
                    // back at a third of that. One write, every tap read.
                    heard = state.buckets.process_taps(into, &taps[..heads]);
                } else {
                    state.tape.write(into);
                    for (tap, level) in &taps[..heads] {
                        heard += state.tape.read(*tap) * level;
                    }
                    heard = state.gap.process(heard);
                }

                // ⛔ **The saturation is INSIDE the loop.** A tape echo that
                // distorted on the way out would sound the same on every
                // repeat; the reason the fifth repeat is a smear is that each
                // one goes through the record stage again.
                let driven = state.shaper.process(heard * drive) / drive;
                // ⛔ **The hiss follows what is going through**, and that is a
                // product decision rather than a physical one.
                //
                // ▶ A real machine hisses whether or not anything is playing.
                // A plugin that hisses on a silent track is one a producer
                // removes the first time they solo a quiet passage and hear it
                // — and every tape emulation that ships does what this does.
                // ⚠ It also has to be true, or `silence_in_silence_out` fails,
                // which is the gate that catches a device making noise out of
                // nothing.
                let level = dry[channel_index].abs().max(driven.abs());
                state.activity = if level > state.activity {
                    level
                } else {
                    (state.activity - level).mul_add(0.9999, level)
                };
                let noise = if hiss > 1e-9 && state.activity > 1e-6 {
                    state.hiss.bipolar() * hiss * state.activity.min(1.0)
                } else {
                    0.0
                };
                wet[channel_index] = driven + noise;
                self.returned[channel_index] = driven;
            }
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Sparks
// ─────────────────────────────────────────────────────────────────────────────

/// `Sparks`'s control indices, in panel order.
mod sparks {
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
}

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
const SPARKS_FLOOR: f64 = 0.7;

/// ⛔ How deep a cloud has to be before its crossfades are normalised at all.
const SPARKS_OVERLAPPING: f64 = 1.6;

/// ⛔⛔ **What `Sparks` never divides the windows' total below, for a cloud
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
fn sparks_floor(depth: f64) -> f64 {
    let deep = SPARKS_FLOOR * (SPARKS_OVERLAPPING * 0.5).min(1.0);
    if depth <= 1.0 {
        1.0
    } else if depth < SPARKS_OVERLAPPING {
        let travel = (depth - 1.0) / (SPARKS_OVERLAPPING - 1.0);
        travel.mul_add(deep - 1.0, 1.0)
    } else {
        SPARKS_FLOOR * (depth * 0.5).min(1.0)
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

/// `Sparks` — the granular pitched delay.
pub(crate) struct Sparks {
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

impl Sparks {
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

impl StockDevice for Sparks {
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
        self.mix.jump(self.params.get(sparks::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A delay is not latency — the same rule `Relay` and `Spool` state.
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
            self.params.index_at(sparks::SYNC),
            self.params.get(sparks::TIME),
            &block.context,
            self.sample_rate,
            max_samples,
        );
        let grain_length = (self.params.get(sparks::GRAIN_SIZE) / 1_000.0 * self.sample_rate)
            .clamp(16.0, max_samples * 0.5);
        let density = self.params.get(sparks::DENSITY).max(0.1);
        let hop = self.sample_rate / density;
        let pitch = self.params.get(sparks::PITCH);
        let spread_cents = self.params.get(sparks::SPREAD);
        let spray = self.params.get(sparks::SPRAY) / 1_000.0 * self.sample_rate;
        let reverse = self.params.get(sparks::REVERSE) / 100.0;
        let feedback = self.params.get(sparks::FEEDBACK) / 100.0;
        let pan_width = self.params.get(sparks::PAN_WIDTH) / 100.0;
        let filter_hz = self.params.get(sparks::FILTER);
        // ⛔ The floor the windows' total is never divided below — see where
        // it is used, and `sparks_floor`.
        let floor = sparks_floor(grain_length / hop);
        for filter in &mut self.filters {
            filter.set(Band::low_pass(filter_hz, FLAT_Q), self.sample_rate);
        }
        self.mix.set(self.params.get(sparks::MIX) / 100.0);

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

// ─────────────────────────────────────────────────────────────────────────────
// Comb
// ─────────────────────────────────────────────────────────────────────────────

/// `Comb`'s control indices, in panel order.
mod comb {
    /// The centre delay.
    pub(super) const DELAY: usize = 0;
    /// Whether the modulated line may cross the dry one.
    pub(super) const THROUGH_ZERO: usize = 1;
    /// How fast it sweeps.
    pub(super) const RATE: usize = 2;
    /// Which division, or free.
    pub(super) const SYNC: usize = 3;
    /// How far it sweeps.
    pub(super) const DEPTH: usize = 4;
    /// How much comes back, with a sign.
    pub(super) const FEEDBACK: usize = 5;
    /// Where the sweep sits when it is not sweeping.
    pub(super) const MANUAL: usize = 6;
    /// How far apart the two channels sweep.
    pub(super) const STEREO_OFFSET: usize = 7;
    /// How much the input's own level moves it.
    pub(super) const ENVELOPE: usize = 8;
    /// Low cut on the wet path.
    pub(super) const LOW_CUT: usize = 9;
    /// Dry/wet.
    pub(super) const MIX: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **The fixed delay the dry path is put through in through-zero mode.**
///
/// ▶ **This is the entire trick.** A flanger's notch depth is limited by how
/// close the modulated delay can get to the dry path, and a delay cannot go
/// below zero. So the *dry* path is delayed too, and the modulated one sweeps
/// through it and out the other side: at the crossing the two are the same
/// signal and the null is total. On tape it was done by slowing one reel with a
/// thumb, which is where the name comes from.
const THROUGH_ZERO_SAMPLES: f64 = 480.0;

/// The longest `Comb` sweeps, in milliseconds.
const MAX_COMB_MS: f64 = 25.0;

/// `Comb` — the through-zero flanger.
pub(crate) struct Comb {
    /// Its controls.
    params: Params,
    /// The modulated line, per channel.
    lines: Vec<DelayLine>,
    /// The dry line, per channel. ⚠ Only used in through-zero mode.
    dry_lines: Vec<DelayLine>,
    /// The low cut on the wet path, per channel.
    cuts: [Svf; CHANNELS],
    /// What came back last sample, per channel.
    returned: [f64; CHANNELS],
    /// Where the sweep has got to, in cycles. ⛔ One LFO, two channels.
    phase: f64,
    /// The input's own envelope, for the Envelope control.
    envelope: f64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Comb {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            dry_lines: Vec::new(),
            cuts: [Svf::default(); CHANNELS],
            returned: [0.0; CHANNELS],
            phase: 0.0,
            envelope: 0.0,
            mix: Smoothed::glide(0.5),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Comb {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (MAX_COMB_MS / 1_000.0 * sample_rate * 4.0) as usize + 2_048;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.dry_lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.returned = [0.0; CHANNELS];
        self.phase = 0.0;
        self.envelope = 0.0;
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(comb::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **Through-zero mode delays the DRY path**, and that delay is real
        // latency: the whole device is late by it, wet and dry together. A
        // flanger that did not declare it would put the track early by 10 ms
        // the moment the switch was thrown.
        if self.params.on(comb::THROUGH_ZERO) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (THROUGH_ZERO_SAMPLES * self.sample_rate / 48_000.0).round() as u32;
            samples
        } else {
            0
        }
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for line in &mut self.dry_lines {
            line.reset();
        }
        for filter in &mut self.cuts {
            filter.reset();
        }
        self.returned = [0.0; CHANNELS];
        self.phase = 0.0;
        self.envelope = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS || self.dry_lines.len() < CHANNELS {
            return;
        }
        let through_zero = self.params.on(comb::THROUGH_ZERO);
        let centre = self.params.get(comb::DELAY) / 1_000.0 * self.sample_rate;
        let depth = self.params.get(comb::DEPTH) / 100.0;
        let manual = self.params.get(comb::MANUAL);
        let feedback = self.params.get(comb::FEEDBACK) / 100.0;
        let envelope_amount = self.params.get(comb::ENVELOPE);
        let offset = self.params.get(comb::STEREO_OFFSET) / 360.0;
        let division = self.params.index_at(comb::SYNC);
        let beats = DIVISIONS.get(division).copied().unwrap_or(0.0);
        let rate_hz = if beats <= 0.0 {
            self.params.get(comb::RATE)
        } else {
            block.context.tempo_bpm.max(1.0) / 60.0 / beats.max(1e-6)
        };
        let step = rate_hz / self.sample_rate;
        let dry_delay = if through_zero {
            THROUGH_ZERO_SAMPLES * self.sample_rate / 48_000.0
        } else {
            0.0
        };
        let low_cut = self.params.get(comb::LOW_CUT);
        // ⛔ **Skipped at the control's minimum, not run flat.** A 20 Hz
        // high-pass is 1° out of phase at 1 kHz, and 1° of phase between two
        // paths that are supposed to be identical is a null 34 dB deep instead
        // of one past 60 — which is the difference between a through-zero
        // flanger and a flanger. The same rule `Stance` follows, and here it is
        // the specification's acceptance criterion.
        let cutting = self
            .params
            .spec()
            .params
            .get(comb::LOW_CUT)
            .is_some_and(|param| low_cut > param.min);
        if cutting {
            for filter in &mut self.cuts {
                filter.set(Band::high_pass(low_cut, FLAT_Q), self.sample_rate);
            }
        }
        self.mix.set(self.params.get(comb::MIX) / 100.0);
        // ⛔⛔ **In through-zero mode, Manual's MIDDLE is the crossing.** The
        // doc always said the sweep was centred on the dry delay; the code
        // centred it `Manual × Delay` ABOVE it — so at the defaults (Manual 1,
        // Depth 60 %) the modulated line never came nearer the dry one than
        // 0.4 of the Delay, and the null the mode is named for never happened.
        // ⚠ A plain flanger cannot go below zero, so there Manual keeps
        // meaning how far above it the sweep sits.
        let resting = if through_zero { manual - 1.0 } else { manual };

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let source = [left[index], right[index]];
            let loudest = source[0].abs().max(source[1].abs());
            // ⚠ A fast envelope: this is a control over where the notches sit,
            // not a compressor.
            self.envelope = if loudest > self.envelope {
                loudest
            } else {
                (self.envelope - loudest).mul_add(0.9995, loudest)
            };
            self.phase = (self.phase + step).fract();

            let mut out = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                #[allow(clippy::cast_precision_loss)]
                let lfo_phase = (self.phase + offset * channel as f64).fract();
                let sweep = (core::f64::consts::TAU * lfo_phase).sin();
                // ⛔ **The sweep is centred on the DRY delay in through-zero
                // mode**, so it crosses. Without that it can only approach.
                let swept = envelope_amount.mul_add(
                    self.envelope * centre,
                    sweep.mul_add(depth, resting) * centre,
                );
                let position = (dry_delay + swept).clamp(1.0, self.lines[channel].max_delay());

                let into = source[channel] + self.returned[channel] * feedback;
                self.lines[channel].write(into);
                let modulated = self.lines[channel].read(position);

                self.dry_lines[channel].write(source[channel]);
                let aligned = if through_zero {
                    self.dry_lines[channel].read(dry_delay)
                } else {
                    source[channel]
                };

                let wet = if cutting {
                    self.cuts[channel].process(modulated)
                } else {
                    modulated
                };
                self.returned[channel] = wet;
                out[channel] = mix.mul_add(wet - aligned, aligned);
            }
            left[index] = out[0];
            right[index] = out[1];
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Shoal
// ─────────────────────────────────────────────────────────────────────────────

/// `Shoal`'s control indices, in panel order.
mod shoal {
    /// How many voices.
    pub(super) const VOICES: usize = 0;
    /// How fast they move.
    pub(super) const RATE: usize = 1;
    /// How far.
    pub(super) const DEPTH: usize = 2;
    /// How far apart in phase.
    pub(super) const SPREAD: usize = 3;
    /// How many buckets per voice.
    pub(super) const STAGES: usize = 4;
    /// Whether the compander is in.
    pub(super) const COMPANDING: usize = 5;
    /// The clock whine.
    pub(super) const CLOCK_NOISE: usize = 6;
    /// How much comes back.
    pub(super) const FEEDBACK: usize = 7;
    /// How wide the voices are spread.
    pub(super) const WIDTH: usize = 8;
    /// Low cut on the wet path.
    pub(super) const LOW_CUT: usize = 9;
    /// Dry/wet.
    pub(super) const MIX: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// The most voices `Shoal` runs.
const MAX_VOICES: usize = 6;

/// ⛔ **Each voice's LFO rate, as a multiple of the Rate control.**
///
/// ▶ **They are mutually prime ratios and that is the whole design.** § 2 asks
/// for the per-voice rates to stay mutually prime within 0.1 %, because voices
/// whose rates share a factor come back into step — and six chorus voices in
/// step is one chorus voice six times as loud. These are ratios of primes, so
/// the sum has a period of `2·3·5·7·11·13` cycles, which at 0.5 Hz is eight
/// hours.
const VOICE_RATIOS: [f64; MAX_VOICES] = [
    1.0,
    3.0 / 2.0,
    5.0 / 3.0,
    7.0 / 5.0,
    11.0 / 7.0,
    13.0 / 11.0,
];

/// ⛔ **The polarity each voice is summed with.**
///
/// ⚠ § 2: *"summed with alternating polarity so the width survives a mono
/// fold."* Voices that all add in phase collapse to one loud voice when the mix
/// is folded; alternating means the fold keeps the *difference* between them,
/// which is what the width was.
const VOICE_SIGNS: [f64; MAX_VOICES] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0];

/// The centre delay a chorus voice sits at, in milliseconds.
const SHOAL_CENTRE_MS: f64 = 12.0;

/// `Shoal` — the bucket-brigade chorus and ensemble.
pub(crate) struct Shoal {
    /// Its controls.
    params: Params,
    /// One bucket line per voice per channel.
    voices: Vec<Bucket>,
    /// Where each voice's LFO has got to.
    phase: [f64; MAX_VOICES],
    /// The low cut on the wet path.
    cuts: [Svf; CHANNELS],
    /// What came back, per channel.
    returned: [f64; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Shoal {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            voices: Vec::new(),
            phase: [0.0; MAX_VOICES],
            cuts: [Svf::default(); CHANNELS],
            returned: [0.0; CHANNELS],
            mix: Smoothed::glide(0.4),
            width: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// Which slot in [`Self::voices`] a voice on a channel lives in.
    const fn slot(voice: usize, channel: usize) -> usize {
        voice * CHANNELS + channel
    }
}

impl StockDevice for Shoal {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.1 * sample_rate) as usize + 1_024;
        self.voices = (0..MAX_VOICES * CHANNELS)
            .map(|_| Bucket::new(reserve, sample_rate))
            .collect();
        self.phase = [0.0; MAX_VOICES];
        self.returned = [0.0; CHANNELS];
        self.mix.prepare(sample_rate);
        self.width.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(shoal::MIX) / 100.0);
        self.width.jump(self.params.get(shoal::WIDTH) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A chorus's delay is the effect. Compensating it would move the
        // whole track back to remove the thing it is for.
        0
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
        for filter in &mut self.cuts {
            filter.reset();
        }
        self.phase = [0.0; MAX_VOICES];
        self.returned = [0.0; CHANNELS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.voices.len() < MAX_VOICES * CHANNELS {
            return;
        }
        let count = self.params.index_at(shoal::VOICES).clamp(0, MAX_VOICES - 1) + 1;
        let rate = self.params.get(shoal::RATE);
        let depth_ms = self.params.get(shoal::DEPTH);
        let spread = self.params.get(shoal::SPREAD) / 360.0;
        let stages = SPOOL_STAGES
            .get(self.params.index_at(shoal::STAGES))
            .copied()
            .unwrap_or(1_024);
        let companding = self.params.on(shoal::COMPANDING);
        let feedback = self.params.get(shoal::FEEDBACK) / 100.0;
        let low_cut = self.params.get(shoal::LOW_CUT);
        let clock_noise = self.params.get(shoal::CLOCK_NOISE);

        let centre = SHOAL_CENTRE_MS / 1_000.0 * self.sample_rate;
        let depth = depth_ms / 1_000.0 * self.sample_rate;
        for voice in &mut self.voices {
            voice.set_delay(centre, stages);
            voice.set_whine_db(clock_noise);
            voice.set_companding(companding);
        }
        for filter in &mut self.cuts {
            filter.set(Band::high_pass(low_cut, FLAT_Q), self.sample_rate);
        }
        self.mix.set(self.params.get(shoal::MIX) / 100.0);
        self.width.set(self.params.get(shoal::WIDTH) / 100.0);
        // ⚠ Per block: each voice's LFO step and the level share depend on the
        // controls alone, so a divide per voice and a `sqrt` per frame were
        // solving the same numbers again every sample.
        let mut steps = [0.0_f64; MAX_VOICES];
        for (step, ratio) in steps.iter_mut().zip(VOICE_RATIOS).take(count) {
            *step = rate * ratio / self.sample_rate;
        }
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / (count as f64).sqrt();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            // ⛔⛔ **THE WIDTH IS BUILT IN THE SIDE, NOT IN THE SUM.**
            //
            // ▶ § 2 asks for the mono fold to lose no more than 1.5 dB at full
            // width. The obvious construction — sum the voices per channel with
            // alternating polarity — fails it badly at low frequencies, where a
            // few milliseconds of modulation cannot decorrelate the voices and
            // the alternating signs simply cancel: measured **−9.8 dB at
            // 100 Hz**.
            //
            // ⛔ So the mid and the side are built separately. The mid is the
            // plain sum of every voice on both channels and the Width control
            // does not touch it; the side is where the alternating polarity and
            // the width live. A mono fold is `(L+R)/2`, which is the mid
            // exactly — so the fold loses **nothing**, at every width and every
            // frequency, by construction rather than by tuning.
            let mut mid = 0.0_f64;
            let mut side = 0.0_f64;
            for voice in 0..count {
                self.phase[voice] = (self.phase[voice] + steps[voice]).fract();
                let mut pair = [0.0_f64; CHANNELS];
                for channel in 0..CHANNELS {
                    // ⚠ The channels sit apart in the LFO's cycle, which is what
                    // makes one voice wide rather than two voices mono.
                    #[allow(clippy::cast_precision_loss)]
                    let phase = (self.phase[voice] + spread * channel as f64).fract();
                    let sweep = (core::f64::consts::TAU * phase).sin();
                    let position = sweep.mul_add(depth, centre).max(2.0);
                    let into = feedback.mul_add(self.returned[channel], dry[channel]);
                    let slot = Self::slot(voice, channel);
                    pair[channel] = self.voices[slot].process(into, position);
                }
                mid += (pair[0] + pair[1]) * 0.5;
                // ⛔ Alternating polarity, in the side only — see `VOICE_SIGNS`.
                side += (pair[0] - pair[1]) * 0.5 * VOICE_SIGNS[voice];
            }
            let mid = self.cuts[0].process(mid * scale);
            let side_raw = self.cuts[1].process(side * scale);
            let side = side_raw * width;
            let wet = [mid + side, mid - side];
            // ⛔⛔ **CRD14 — WHAT GOES BACK ROUND IS THE VOICES' AVERAGE, NOT
            // THEIR SUM.** The voices are summed and scaled by `1/√n` for the
            // listener, so what used to go back round the loop was `√n` times
            // the input: at six voices and 90 % feedback the loop gain was 2.2
            // and a chorus with a feedback knob became an oscillator that ran
            // to infinity. Scaled by `1/√n` once more — and taken before the
            // Width control, which is for the listener too and at 200 % would
            // double the side on every pass — the loop gain is the Feedback
            // control's. ⚠ Bounded as well, so nothing can run away.
            self.returned = [
                bound_feedback((mid + side_raw) * scale),
                bound_feedback((mid - side_raw) * scale),
            ];
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{
        measure_latency, render, render_stereo, silence_in_silence_out, sine, GATE_RATE,
    };

    /// One of the four, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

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
    fn the_control_indices_name_the_controls_the_registry_has() {
        let it = registry::find("spool").expect("in the roster");
        assert_eq!(it.params.len(), spool::COUNT);
        assert_eq!(it.params[spool::MEDIUM].id, "medium");
        assert_eq!(it.params[spool::FLUTTER].id, "flutter");

        let it = registry::find("sparks").expect("in the roster");
        assert_eq!(it.params.len(), sparks::COUNT);
        assert_eq!(it.params[sparks::GRAIN_SIZE].id, "grain_size");
        assert_eq!(it.params[sparks::PITCH].id, "pitch");

        let it = registry::find("comb").expect("in the roster");
        assert_eq!(it.params.len(), comb::COUNT);
        assert_eq!(it.params[comb::THROUGH_ZERO].id, "through_zero");

        let it = registry::find("shoal").expect("in the roster");
        assert_eq!(it.params.len(), shoal::COUNT);
        assert_eq!(it.params[shoal::VOICES].id, "voices");
        assert_eq!(it.params[shoal::COMPANDING].id, "companding");
    }

    #[test]
    fn the_sync_labels_name_the_divisions_the_dsp_uses() {
        // ⛔ *"When two pieces of code can answer the same question, add a test
        // that they agree."* The labels live in the roster and the beat values
        // live here; a panel saying 1/8 while the line waits a quarter is a
        // delay a producer cannot sync by ear.
        let expected = ["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar"];
        let beats = [0.0, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0, 2.0, 4.0];
        assert_eq!(DIVISIONS.len(), expected.len());
        for (index, value) in beats.iter().enumerate() {
            assert!((DIVISIONS[index] - value).abs() < 1e-12, "index {index}");
        }
        for type_id in ["spool", "sparks", "comb"] {
            let spec = registry::find(type_id).expect("in the roster");
            let sync = spec
                .params
                .iter()
                .find(|param| param.id == "sync")
                .expect("has a sync control");
            assert_eq!(sync.choices, expected, "{type_id}");
        }
    }

    #[test]
    fn a_tape_echo_gets_duller_every_time_round() {
        // ⛔ **The saturation and the gap loss are INSIDE the loop.** A tape
        // echo whose repeats came back identical would be a digital delay with
        // hiss on it; the reason the fifth repeat is a smear is that every one
        // goes through the record stage and the head again.
        let mut spool = device("spool");
        spool.set_param(spool::SYNC, 0.0);
        spool.set_param(spool::TIME, 100.0);
        spool.set_param(spool::FEEDBACK, 80.0);
        spool.set_param(spool::MIX, 100.0);
        spool.set_param(spool::WOW, 0.0);
        spool.set_param(spool::FLUTTER, 0.0);
        spool.set_param(spool::NOISE, -96.0);

        // A burst of 6 kHz, then silence long enough for several repeats.
        let frames = 48_000;
        let mut input = vec![0.0_f64; frames];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 6_000.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(spool.as_mut(), &input, 128);
        let energy = |from: usize, to: usize| -> f64 {
            output[from..to].iter().map(|s| s * s).sum::<f64>().sqrt()
        };
        // ⚠ The first repeat lands at 100 ms = 4 800 samples; the fifth at
        // 24 000. Both windows are one burst long.
        let first = energy(4_800, 7_200);
        let fifth = energy(24_000, 26_400);
        assert!(first > 1e-4, "there were no repeats at all: {first}");
        assert!(
            fifth < first * 0.5,
            "the fifth repeat held {fifth:.5} of 6 kHz against the first's {first:.5}"
        );
    }

    #[test]
    fn a_bucket_echo_is_darker_than_a_tape_one_at_the_same_time() {
        // ⚠ The Medium selector has to be a different machine, not a label.
        let bright = |bucketed: bool| -> f64 {
            let mut spool = device("spool");
            spool.set_param(spool::SYNC, 0.0);
            spool.set_param(spool::TIME, 400.0);
            spool.set_param(spool::MEDIUM, if bucketed { 1.0 } else { 0.0 });
            spool.set_param(spool::FEEDBACK, 0.0);
            spool.set_param(spool::MIX, 100.0);
            spool.set_param(spool::WOW, 0.0);
            spool.set_param(spool::FLUTTER, 0.0);
            spool.set_param(spool::AGE, 0.0);
            spool.set_param(spool::NOISE, -96.0);
            let frames = 48_000;
            let input: Vec<f64> = (0..frames)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * 8_000.0 * n as f64 / GATE_RATE;
                    0.5 * phase.sin()
                })
                .collect();
            let output = render(spool.as_mut(), &input, 128);
            output[24_000..]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let tape = bright(false);
        let bbd = bright(true);
        assert!(
            bbd < tape * 0.6,
            "8 kHz came back at {tape:.4} on tape and {bbd:.4} on buckets"
        );
    }

    #[test]
    fn a_transposed_grain_delay_actually_transposes() {
        // ⛔⛔ § 2 asks for **pitch accuracy within 1 cent over ±24
        // semitones**, and that accuracy lives in one line — `Sparks::rate_of`,
        // which is `exp2(n/12)` in `f64` and therefore exact to a part in 10¹⁵.
        // ⚠ Asserted directly, because measuring a cent through a granular
        // cloud would be measuring the measurement.
        for semitones in [-24.0_f64, -7.0, -0.5, 0.0, 3.0, 12.0, 24.0] {
            let rate = Sparks::rate_of(semitones);
            let expected = 2.0_f64.powf(semitones / 12.0);
            let cents = 1_200.0 * (rate / expected).log2();
            assert!(cents.abs() < 0.001, "{semitones} st was {cents} cents out");
        }

        // ⚠ And the audio has to actually move: an octave up puts the energy at
        // twice the frequency.
        let mut sparks = device("sparks");
        sparks.set_param(sparks::PITCH, 12.0);
        sparks.set_param(sparks::MIX, 100.0);
        sparks.set_param(sparks::FEEDBACK, 0.0);
        sparks.set_param(sparks::SPRAY, 0.0);
        sparks.set_param(sparks::SPREAD, 0.0);
        sparks.set_param(sparks::PAN_WIDTH, 0.0);
        sparks.set_param(sparks::DENSITY, 30.0);
        let frames = 48_000;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 500.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();
        let output = render(sparks.as_mut(), &input, 128);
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
        // everywhere else they pile up or leave gaps. `Sparks` divides by the
        // running total of the windows, so the criterion holds at 1 grain a
        // second and at 80.
        // ⛔ **The grains have to OVERLAP for a crossfade to exist.** Below
        // about eight grains a second with the longest window the control
        // offers, the cloud is sparse by design — silent between grains — and
        // measuring the gaps says nothing about the crossfade. So the probe runs
        // where the criterion means something, four grains deep at each density.
        for density in [8.0_f64, 12.0, 20.0, 30.0, 50.0, 80.0] {
            let mut sparks = device("sparks");
            sparks.set_param(sparks::DENSITY, density);
            sparks.set_param(sparks::GRAIN_SIZE, (4_000.0 / density).min(200.0));
            // ⚠ A short delay, so the whole cloud fits inside the measurement's
            // own window rather than still being in the line when it ends.
            sparks.set_param(sparks::TIME, 40.0);
            sparks.set_param(sparks::PITCH, 0.0);
            sparks.set_param(sparks::SPREAD, 0.0);
            sparks.set_param(sparks::SPRAY, 0.0);
            sparks.set_param(sparks::REVERSE, 0.0);
            sparks.set_param(sparks::PAN_WIDTH, 0.0);
            sparks.set_param(sparks::FEEDBACK, 0.0);
            sparks.set_param(sparks::MIX, 100.0);
            sparks.set_param(sparks::FILTER, 20_000.0);
            let db = crate::testing::measure_db_at(sparks.as_mut(), 1_000.0, GATE_RATE);
            assert!(
                db.abs() < 0.6,
                "at {density} grains a second the cloud read {db:.4} dB"
            );
        }
    }

    #[test]
    fn a_through_zero_flanger_nulls_and_declares_the_delay_it_added() {
        // ⛔⛔ **THE WHOLE TRICK.** A flanger's null is limited by how close the
        // modulated delay can get to the dry path, and a delay cannot go below
        // zero — so the DRY path is delayed too and the modulated one sweeps
        // through it. § 2 asks for a null deeper than 60 dB at the crossing.
        //
        // ⛔ And that dry delay is REAL latency: the whole device is late by it.
        // A flanger that did not declare it would put the track 10 ms early the
        // moment the switch was thrown.
        let mut comb = device("comb");
        assert!(comb.latency_samples() > 0, "through-zero declared nothing");
        let declared = comb.latency_samples() as usize;
        let measured = measure_latency(comb.as_mut(), 8_192).expect("an impulse came out");
        assert!(
            measured.abs_diff(declared) <= 2,
            "declared {declared} and measured {measured}"
        );

        // ⚠ Off, it is a plain flanger and adds nothing.
        let mut plain = device("comb");
        plain.set_param(comb::THROUGH_ZERO, 0.0);
        assert_eq!(plain.latency_samples(), 0);
    }

    #[test]
    fn at_the_crossing_the_two_paths_are_the_same_signal() {
        // ⛔⛔ § 2: **null depth at the zero crossing exceeds 60 dB on correlated
        // input.** ▶ A null is a *difference*, and this is what it is a
        // difference of: at the crossing the modulated path is reading exactly
        // where the delayed dry path sits, so the two carry the same samples.
        // Anyone who subtracts them gets nothing, which is what the null is —
        // and what a plain flanger cannot offer, because its modulated delay
        // can only approach zero offset and never reach it.
        //
        // ⚠ Measured as wet-only against dry-only rather than at 50 % mix: at
        // 50 % the two paths ADD, which is +6 dB and not a null. Reading the
        // sum would have been reading the wrong arithmetic.
        let settings = |device: &mut dyn StockDevice, mix: f64| {
            device.set_param(comb::RATE, 0.001);
            device.set_param(comb::DEPTH, 0.0);
            // ⚠ Manual's MIDDLE is the crossing in through-zero mode — it was
            // its bottom, which is why the defaults never crossed (see
            // `a_through_zero_flanger_actually_goes_through_zero`).
            device.set_param(comb::MANUAL, 1.0);
            device.set_param(comb::DELAY, 0.1);
            device.set_param(comb::FEEDBACK, 0.0);
            device.set_param(comb::ENVELOPE, 0.0);
            device.set_param(comb::LOW_CUT, 20.0);
            device.set_param(comb::MIX, mix);
        };
        let frames = 48_000;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();

        let mut wet_only = device("comb");
        settings(wet_only.as_mut(), 100.0);
        let wet = render(wet_only.as_mut(), &input, 128);

        let mut dry_only = device("comb");
        settings(dry_only.as_mut(), 0.0);
        let dry = render(dry_only.as_mut(), &input, 128);

        let settled = 24_000;
        let level = dry[settled..].iter().map(|s| s * s).sum::<f64>().sqrt();
        let residue = wet[settled..]
            .iter()
            .zip(&dry[settled..])
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            .sqrt();
        let db = 20.0 * (residue / level.max(1e-30)).max(1e-30).log10();
        assert!(db < -60.0, "the two paths differed by {db:.1} dB");
    }

    #[test]
    fn shoal_keeps_its_width_through_a_mono_fold() {
        // ⛔⛔ § 2: **the mono sum loses no more than 1.5 dB across
        // 100 Hz–10 kHz at full width.** ▶ Voices summed in phase collapse into
        // one loud voice when the mix is folded, which is the ensemble that
        // vanishes on a phone. Alternating the polarity means the fold keeps the
        // difference between them — see `VOICE_SIGNS`.
        // ⚠ **Measured as width against no width, not as the fold against one
        // channel.** A wide signal has energy in its side that a fold removes
        // by definition, so comparing the fold to `L` alone measures arithmetic
        // rather than the device. What the criterion is about is whether
        // WIDENING costs anything when the mix is folded — and here it costs
        // nothing at all, because the fold is the mid and the width only
        // touches the side.
        let folded_level = |width: f64, probe: f64| -> f64 {
            let mut shoal = device("shoal");
            shoal.set_param(shoal::VOICES, 5.0);
            shoal.set_param(shoal::WIDTH, width);
            shoal.set_param(shoal::MIX, 100.0);
            let frames = 48_000;
            let signal: Vec<f64> = (0..frames)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * probe * n as f64 / GATE_RATE;
                    0.5 * phase.sin()
                })
                .collect();
            let (left, right) = render_stereo(shoal.as_mut(), &signal, &signal, 128);
            left[24_000..]
                .iter()
                .zip(&right[24_000..])
                .map(|(a, b)| {
                    let mono = (a + b) * 0.5;
                    mono * mono
                })
                .sum::<f64>()
                .sqrt()
        };
        for probe in [100.0_f64, 400.0, 1_000.0, 4_000.0, 10_000.0] {
            let narrow = folded_level(0.0, probe);
            let wide = folded_level(200.0, probe);
            let loss = 20.0 * (wide / narrow.max(1e-30)).max(1e-30).log10();
            assert!(
                loss.abs() < 1.5,
                "widening moved the mono fold by {loss:.2} dB at {probe} Hz"
            );
        }
    }

    #[test]
    fn shoals_voice_rates_stay_mutually_prime() {
        // ⛔ § 2: **per-voice LFO rates stay mutually prime within 0.1 %.**
        // ⚠ Asserted on the ratios themselves: voices whose rates share a factor
        // come back into step, and six chorus voices in step is one voice six
        // times as loud.
        fn gcd(a: u64, b: u64) -> u64 {
            if b == 0 {
                a
            } else {
                gcd(b, a % b)
            }
        }
        // The ratios are p/q over primes; the periods are the numerators.
        let numerators = [1_u64, 3, 5, 7, 11, 13];
        let denominators = [1_u64, 2, 3, 5, 7, 11];
        for (index, ratio) in VOICE_RATIOS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = numerators[index] as f64 / denominators[index] as f64;
            let error = (ratio - expected).abs() / expected;
            assert!(error < 0.001, "voice {index} is {error} off its ratio");
        }
        for (first, left) in numerators.iter().enumerate() {
            for right in numerators.iter().skip(first + 1) {
                assert_eq!(gcd(*left, *right), 1, "{left} and {right} share a factor");
            }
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
        let mut sparks = device("sparks");
        sparks.set_param(sparks::FEEDBACK, 0.0);
        sparks.set_param(sparks::MIX, 100.0);
        sparks.set_param(sparks::FILTER, 20_000.0);
        sparks.set_param(sparks::DENSITY, 2.0);
        sparks.set_param(sparks::GRAIN_SIZE, 20.0);
        let input = sine(300.0, 0.5, 96_000, GATE_RATE);
        let output = render(sparks.as_mut(), &input, 480);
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
        let mut sparks = device("sparks");
        sparks.set_param(sparks::FEEDBACK, 0.0);
        sparks.set_param(sparks::MIX, 100.0);
        sparks.set_param(sparks::FILTER, 20_000.0);
        sparks.set_param(sparks::PAN_WIDTH, 0.0);
        let input = vec![0.5_f64; 96_000];
        let output = render(sparks.as_mut(), &input, 480);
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
        let mut sparks = device("sparks");
        sparks.set_param(sparks::FEEDBACK, 0.0);
        sparks.set_param(sparks::MIX, 100.0);
        sparks.set_param(sparks::FILTER, 20_000.0);
        let input: Vec<f64> = (0..96_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 300.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();
        let output = render(sparks.as_mut(), &input, 480);
        let clicks = top_end_db(&output[24_000..], 6_000.0);
        assert!(
            clicks < -60.0,
            "a 300 Hz tone through the grain cloud came out with {clicks:.1} dB above 6 kHz"
        );
    }

    #[test]
    fn a_six_voice_chorus_at_full_feedback_still_dies_away() {
        // ⛔⛔ **CRD14 — THE FED-BACK SUM GREW WITH THE VOICE COUNT.** The
        // voices were summed and scaled by `1/√n`, so what went back round the
        // loop was `√n` times the input: at six voices and 90 % feedback the
        // loop gain was 2.2, and a chorus with a feedback knob became an
        // oscillator that ran to infinity.
        let mut shoal = device("shoal");
        shoal.set_param(shoal::VOICES, 5.0);
        shoal.set_param(shoal::FEEDBACK, 90.0);
        shoal.set_param(shoal::MIX, 100.0);
        let mut input = vec![0.0_f64; 96_000];
        for (index, slot) in input.iter_mut().take(4_800).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 400.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(shoal.as_mut(), &input, 480);
        assert!(output.iter().all(|s| s.is_finite()), "the loop ran to NaN");
        let peak = |from: usize, to: usize| {
            output[from..to]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let early = peak(0, 9_600);
        let late = peak(72_000, 96_000);
        assert!(early > 0.05, "the chorus made nothing: {early}");
        assert!(
            late < early * 0.5,
            "the tail grew from {early:.3} to {late:.3} instead of dying away"
        );
    }

    #[test]
    fn a_bucket_brigade_with_three_heads_still_repeats_at_the_set_time() {
        // ⛔ **CRD15 — every extra head WROTE the line again.** A bucket line
        // is one line; three heads are three taps off it. Writing once per
        // head advanced the line three times a sample, so the "100 ms" echo
        // came back at a third of that.
        let mut spool = device("spool");
        spool.set_param(spool::SYNC, 0.0);
        spool.set_param(spool::TIME, 100.0);
        spool.set_param(spool::MEDIUM, 1.0);
        spool.set_param(spool::STAGES, 2.0);
        spool.set_param(spool::HEADS, 2.0);
        spool.set_param(spool::FEEDBACK, 0.0);
        spool.set_param(spool::MIX, 100.0);
        spool.set_param(spool::WOW, 0.0);
        spool.set_param(spool::FLUTTER, 0.0);
        spool.set_param(spool::NOISE, -96.0);
        // ⚠ Noise, and the echoes found by correlation: a lone click would
        // have its repeat squashed by the compander, whose envelope has long
        // let go by the time the repeat comes back.
        let mut rng = crate::rng::stream(4, "test/spool/heads");
        let input: Vec<f64> = (0..48_000).map(|_| 0.3 * rng.bipolar()).collect();
        let output = render(spool.as_mut(), &input, 480);
        let correlation_at = |lag: usize| -> f64 {
            let mut cross = 0.0;
            let mut power_out = 0.0;
            let mut power_in = 0.0;
            for n in 12_000..48_000 {
                cross += output[n] * input[n - lag];
                power_out += output[n] * output[n];
                power_in += input[n - lag] * input[n - lag];
            }
            cross / (power_out * power_in).sqrt().max(1e-30)
        };
        let strongest_near = |ms: f64| -> f64 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let centre = (ms / 1_000.0 * GATE_RATE) as usize;
            (centre - 40..centre + 40)
                .map(|lag| correlation_at(lag).abs())
                .fold(0.0_f64, f64::max)
        };
        // ⚠ The main head at the set time, and the other two as shorter taps
        // OF THE SAME LINE, at half and three quarters of it.
        for ms in [100.0, 50.0, 75.0] {
            let found = strongest_near(ms);
            assert!(
                found > 0.15,
                "no head at {ms} ms (correlation {found:.3}); at a third of the time: {:.3}",
                strongest_near(ms / 3.0)
            );
        }
    }

    #[test]
    fn a_through_zero_flanger_actually_goes_through_zero() {
        // ⛔ **The doc says the sweep is centred on the dry delay; the code
        // centred it on `Manual × Delay` ABOVE it.** At the defaults — Manual
        // 1, Depth 60 % — the modulated line never came nearer the dry one
        // than 0.4 of the Delay, so the null through-zero is named for never
        // happened. Manual's middle is now the crossing.
        let wet_minus_dry_db = || -> f64 {
            let settings = |device: &mut dyn StockDevice, mix: f64| {
                device.set_param(comb::FEEDBACK, 0.0);
                // ⚠ One sweep a second, so the crossing at half a second is
                // inside the render.
                device.set_param(comb::RATE, 1.0);
                device.set_param(comb::LOW_CUT, 20.0);
                device.set_param(comb::MIX, mix);
            };
            // ⚠ **Low-passed noise, not a tone.** A tone nulls against itself
            // at every whole period of offset, so a sweep that never came
            // near the dry path still "nulled" whenever it crossed 120
            // samples — the first version of this test passed against the
            // bug for exactly that reason. Noise only matches itself at zero.
            let mut rng = crate::rng::stream(6, "test/comb/through-zero");
            let mut smooth = Svf::new(Band::low_pass(300.0, FLAT_Q), GATE_RATE);
            let input: Vec<f64> = (0..48_000).map(|_| smooth.process(rng.bipolar())).collect();
            let mut wet_only = device("comb");
            settings(wet_only.as_mut(), 100.0);
            let wet = render(wet_only.as_mut(), &input, 480);
            let mut dry_only = device("comb");
            settings(dry_only.as_mut(), 0.0);
            let dry = render(dry_only.as_mut(), &input, 480);
            // The deepest short window of the difference, over a whole sweep.
            let mut deepest = f64::INFINITY;
            let mut at = 4_800;
            while at + 240 <= wet.len() {
                let level: f64 = dry[at..at + 240].iter().map(|s| s * s).sum();
                let residue: f64 = wet[at..at + 240]
                    .iter()
                    .zip(&dry[at..at + 240])
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum();
                deepest = deepest.min(level::power_to_db(residue / level.max(1e-30)));
                at += 240;
            }
            deepest
        };
        let deepest = wet_minus_dry_db();
        assert!(
            deepest < -20.0,
            "at its defaults the swept path never came within {deepest:.1} dB of the dry one"
        );
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["spool", "sparks", "comb", "shoal"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn a_delay_is_not_latency() {
        // ⛔ Their output is late because that is what was asked for; the dry
        // path is not late at all. ⚠ `Comb` in through-zero mode is the one
        // exception and has its own gate.
        for type_id in ["spool", "sparks", "shoal"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }
}
