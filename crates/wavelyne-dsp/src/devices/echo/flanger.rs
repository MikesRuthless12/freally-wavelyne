// ─────────────────────────────────────────────────────────────────────────────
// Comb
// ─────────────────────────────────────────────────────────────────────────────

use super::{flanger, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed, DIVISIONS};
use crate::filter::{Band, Svf};

// `Wavelyne Flanger`'s control indices, in panel order.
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

/// ⛔ **The fixed delay the dry path is put through in through-zero mode.**
///
/// ▶ **This is the entire trick.** A flanger's notch depth is limited by how
/// close the modulated delay can get to the dry path, and a delay cannot go
/// below zero. So the *dry* path is delayed too, and the modulated one sweeps
/// through it and out the other side: at the crossing the two are the same
/// signal and the null is total. On tape it was done by slowing one reel with a
/// thumb, which is where the name comes from.
const THROUGH_ZERO_SAMPLES: f64 = 480.0;

/// The longest `Wavelyne Flanger` sweeps, in milliseconds.
const MAX_COMB_MS: f64 = 25.0;

/// `Wavelyne Flanger` — the through-zero flanger.
pub(crate) struct Flanger {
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

impl Flanger {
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

impl StockDevice for Flanger {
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
        self.mix.jump(self.params.get(flanger::MIX) / 100.0);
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
        if self.params.on(flanger::THROUGH_ZERO) {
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
        let through_zero = self.params.on(flanger::THROUGH_ZERO);
        let centre = self.params.get(flanger::DELAY) / 1_000.0 * self.sample_rate;
        let depth = self.params.get(flanger::DEPTH) / 100.0;
        let manual = self.params.get(flanger::MANUAL);
        let feedback = self.params.get(flanger::FEEDBACK) / 100.0;
        let envelope_amount = self.params.get(flanger::ENVELOPE);
        let offset = self.params.get(flanger::STEREO_OFFSET) / 360.0;
        let division = self.params.index_at(flanger::SYNC);
        let beats = DIVISIONS.get(division).copied().unwrap_or(0.0);
        let rate_hz = if beats <= 0.0 {
            self.params.get(flanger::RATE)
        } else {
            block.context.tempo_bpm.max(1.0) / 60.0 / beats.max(1e-6)
        };
        let step = rate_hz / self.sample_rate;
        let dry_delay = if through_zero {
            THROUGH_ZERO_SAMPLES * self.sample_rate / 48_000.0
        } else {
            0.0
        };
        let low_cut = self.params.get(flanger::LOW_CUT);
        // ⛔ **Skipped at the control's minimum, not run flat.** A 20 Hz
        // high-pass is 1° out of phase at 1 kHz, and 1° of phase between two
        // paths that are supposed to be identical is a null 34 dB deep instead
        // of one past 60 — which is the difference between a through-zero
        // flanger and a flanger. The same rule `Wavelyne Utility` follows, and here it is
        // the specification's acceptance criterion.
        let cutting = self
            .params
            .spec()
            .params
            .get(flanger::LOW_CUT)
            .is_some_and(|param| low_cut > param.min);
        if cutting {
            for filter in &mut self.cuts {
                filter.set(Band::high_pass(low_cut, FLAT_Q), self.sample_rate);
            }
        }
        self.mix.set(self.params.get(flanger::MIX) / 100.0);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::echo::test_util::device;
    use crate::level;
    use crate::testing::{measure_latency, render, GATE_RATE};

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
        let mut comb = device("flanger");
        assert!(comb.latency_samples() > 0, "through-zero declared nothing");
        let declared = comb.latency_samples() as usize;
        let measured = measure_latency(comb.as_mut(), 8_192).expect("an impulse came out");
        assert!(
            measured.abs_diff(declared) <= 2,
            "declared {declared} and measured {measured}"
        );

        // ⚠ Off, it is a plain flanger and adds nothing.
        let mut plain = device("flanger");
        plain.set_param(flanger::THROUGH_ZERO, 0.0);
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
            device.set_param(flanger::RATE, 0.001);
            device.set_param(flanger::DEPTH, 0.0);
            // ⚠ Manual's MIDDLE is the crossing in through-zero mode — it was
            // its bottom, which is why the defaults never crossed (see
            // `a_through_zero_flanger_actually_goes_through_zero`).
            device.set_param(flanger::MANUAL, 1.0);
            device.set_param(flanger::DELAY, 0.1);
            device.set_param(flanger::FEEDBACK, 0.0);
            device.set_param(flanger::ENVELOPE, 0.0);
            device.set_param(flanger::LOW_CUT, 20.0);
            device.set_param(flanger::MIX, mix);
        };
        let frames = 48_000;
        let input: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();

        let mut wet_only = device("flanger");
        settings(wet_only.as_mut(), 100.0);
        let wet = render(wet_only.as_mut(), &input, 128);

        let mut dry_only = device("flanger");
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
    fn a_through_zero_flanger_actually_goes_through_zero() {
        // ⛔ **The doc says the sweep is centred on the dry delay; the code
        // centred it on `Manual × Delay` ABOVE it.** At the defaults — Manual
        // 1, Depth 60 % — the modulated line never came nearer the dry one
        // than 0.4 of the Delay, so the null through-zero is named for never
        // happened. Manual's middle is now the crossing.
        let wet_minus_dry_db = || -> f64 {
            let settings = |device: &mut dyn StockDevice, mix: f64| {
                device.set_param(flanger::FEEDBACK, 0.0);
                // ⚠ One sweep a second, so the crossing at half a second is
                // inside the render.
                device.set_param(flanger::RATE, 1.0);
                device.set_param(flanger::LOW_CUT, 20.0);
                device.set_param(flanger::MIX, mix);
            };
            // ⚠ **Low-passed noise, not a tone.** A tone nulls against itself
            // at every whole period of offset, so a sweep that never came
            // near the dry path still "nulled" whenever it crossed 120
            // samples — the first version of this test passed against the
            // bug for exactly that reason. Noise only matches itself at zero.
            let mut rng = crate::rng::stream(6, "test/comb/through-zero");
            let mut smooth = Svf::new(Band::low_pass(300.0, FLAT_Q), GATE_RATE);
            let input: Vec<f64> = (0..48_000).map(|_| smooth.process(rng.bipolar())).collect();
            let mut wet_only = device("flanger");
            settings(wet_only.as_mut(), 100.0);
            let wet = render(wet_only.as_mut(), &input, 480);
            let mut dry_only = device("flanger");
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
}
