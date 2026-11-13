// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Flanger
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **NINE MODES — TASK-644** (the modulation suite's flanger-side modes,
// matched from public descriptions, every name ours):
//
// | Mode | what moves |
// |---|---|
// | `Sweep` | the flanger it always was: one LFO, through zero when switched |
// | `Barber Pole` | two crossfaded taps ramping one way for ever (the Direction) |
// | `Barber Steps` | the same ramp in jumps |
// | `Barber Split` | the left ramps one way, the right the other |
// | `Barber Split Steps` | the same, in jumps |
// | `Barber Eight` | eight crossfaded taps, smoother still |
// | `Random Zero` | a seeded random walk through zero, the copies added |
// | `Random Zero Inverted` | the same, the copies subtracted |
// | `Triangle Wide` | a triangle sweep, the two channels in opposite phase |
//
// ⛔ **The barber pole is crossfaded delay taps** — Välimäki et al.'s
// synchronised-flanger method (DAFx-15), long published and clear of patents
// (`private/session-2026-11-12/patents-M12-M14.md`). Each tap's delay ramps
// one way through the span and is faded in and out by a Hann window, so the
// taps always sum to one and the notches slide without end. ⚠ Never a second
// frequency shifter: the single-sideband one is the crate's shared unit.
//
// ⚠ Mode 0 is the flanger exactly as it was, so a project saved before
// TASK-644 sounds the same: the new controls are appended and the Sweep path
// reads none but the Pre-Delay, whose default is zero.

use super::{flanger, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{bound_feedback, Params, Smoothed, DIVISIONS};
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
/// ⛔ TASK-644: which of the nine it is — see the module note.
pub(super) const MODE: usize = 11;
/// Which way a barber pole runs.
pub(super) const DIRECTION: usize = 12;
/// Which random walk, beside the project's seed.
pub(super) const SEED: usize = 13;
/// A fixed delay ahead of the modulated path; long settings make echoes.
pub(super) const PRE_DELAY: usize = 14;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = PRE_DELAY + 1;

/// The nine modes, in the Mode selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The flanger it always was.
    Sweep,
    /// Crossfaded taps ramping one way: `phases` of them, in `steps` jumps a
    /// cycle (zero for a smooth ramp), the right channel the other way when
    /// `split`.
    Barber {
        /// How many taps.
        phases: usize,
        /// Whether the ramp jumps.
        stepped: bool,
        /// Whether the right channel runs the other way.
        split: bool,
    },
    /// A seeded walk through zero, the copy added or (`inverted`) subtracted.
    RandomZero {
        /// Whether the copy is subtracted.
        inverted: bool,
    },
    /// A triangle sweep, the channels in opposite phase.
    TriangleWide,
}

impl Mode {
    /// The mode at a selector's index; past the end is the sweep.
    const fn at(index: usize) -> Self {
        match index {
            1 => Self::Barber {
                phases: 2,
                stepped: false,
                split: false,
            },
            2 => Self::Barber {
                phases: 2,
                stepped: true,
                split: false,
            },
            3 => Self::Barber {
                phases: 2,
                stepped: false,
                split: true,
            },
            4 => Self::Barber {
                phases: 2,
                stepped: true,
                split: true,
            },
            5 => Self::Barber {
                phases: BARBER_MOST_PHASES,
                stepped: false,
                split: false,
            },
            6 => Self::RandomZero { inverted: false },
            7 => Self::RandomZero { inverted: true },
            8 => Self::TriangleWide,
            _ => Self::Sweep,
        }
    }

    /// ⛔ Whether the dry path is delayed so the swept one can cross it.
    const fn delays_the_dry(self, through_zero: bool) -> bool {
        match self {
            Self::Sweep | Self::TriangleWide => through_zero,
            Self::RandomZero { .. } => true,
            Self::Barber { .. } => false,
        }
    }
}

/// The most taps a barber pole crossfades.
const BARBER_MOST_PHASES: usize = 8;

/// ⛔ How many jumps a stepped barber pole makes a cycle.
const BARBER_STEPS: f64 = 6.0;

/// The longest Pre-Delay, in milliseconds.
const MAX_PRE_DELAY_MS: f64 = 250.0;

/// ⛔ The stream the random walks are drawn from — its own, so re-rolling it
/// moves nothing else (Gate 4).
const DOMAIN: &str = "fx/flanger/random";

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

/// ⛔ **One channel's random walk** for the `Random Zero` modes: from where it
/// was to a seeded target, eased by a raised cosine, a new target each
/// segment — so it wanders through zero and never steps.
#[derive(Clone, Copy, Debug, Default)]
struct Walk {
    /// Where the segment started, `-1 ..= 1`.
    from: f64,
    /// Where it is going.
    to: f64,
    /// How far through the segment, `0 ..= 1`.
    along: f64,
}

/// `Wavelyne Flanger` — the through-zero flanger, the barber poles and the
/// random walks.
pub(crate) struct Flanger {
    /// Its controls.
    params: Params,
    /// The modulated line, per channel.
    lines: Vec<DelayLine>,
    /// The dry line, per channel. ⚠ Only used when the dry is delayed.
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
    /// ⛔ TASK-644: the random walks, one a channel.
    walks: [Walk; CHANNELS],
    /// Where the walks draw from.
    stream: crate::rng::Stream,
    /// The seed the walks were drawn from; `None` until the first block.
    seeded: Option<u64>,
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
            walks: [Walk::default(); CHANNELS],
            stream: crate::rng::stream(0, DOMAIN),
            seeded: None,
        }
    }

    /// The mode the selector names.
    fn mode(&self) -> Mode {
        Mode::at(self.params.index_at(flanger::MODE))
    }

    /// ⛔ **The walks started again from `seed`** (the project's, with the Seed
    /// control's variation): the same seed, the same walk.
    fn reseed(&mut self, seed: u64) {
        let variation = u64::try_from(self.params.index_at(flanger::SEED)).unwrap_or(0);
        self.stream =
            crate::rng::stream(seed ^ variation.wrapping_mul(0x9E37_79B9_7F4A_7C15), DOMAIN);
        for walk in &mut self.walks {
            walk.from = 0.0;
            walk.to = self.stream.bipolar();
            walk.along = 0.0;
        }
    }

    /// The sweep's rate in hertz: free, or a division of the beat.
    fn rate_hz(&self, tempo_bpm: f64) -> f64 {
        let division = self.params.index_at(flanger::SYNC);
        let beats = DIVISIONS.get(division).copied().unwrap_or(0.0);
        if beats <= 0.0 {
            self.params.get(flanger::RATE)
        } else {
            tempo_bpm.max(1.0) / 60.0 / beats.max(1e-6)
        }
    }

    /// The dry path's delay, in samples, when it is delayed.
    fn dry_delay(&self) -> f64 {
        THROUGH_ZERO_SAMPLES * self.sample_rate / 48_000.0
    }

    /// The Pre-Delay, in samples.
    fn pre_delay(&self) -> f64 {
        self.params.get(flanger::PRE_DELAY) / 1_000.0 * self.sample_rate
    }

    /// ⛔ Whether the low cut is in. ⚠ **Skipped at the control's minimum, not
    /// run flat.** A 20 Hz high-pass is 1° out of phase at 1 kHz, and 1° of
    /// phase between two paths that are supposed to be identical is a null
    /// 34 dB deep instead of one past 60 — which is the difference between a
    /// through-zero flanger and a flanger. The same rule `Wavelyne Utility`
    /// follows, and here it is the specification's acceptance criterion.
    fn cutting(&self) -> bool {
        let low_cut = self.params.get(flanger::LOW_CUT);
        self.params
            .spec()
            .params
            .get(flanger::LOW_CUT)
            .is_some_and(|param| low_cut > param.min)
    }

    /// ⛔ **The flanger it always was** (`Sweep`), and the triangle with its
    /// channels opposed (`Triangle Wide`).
    fn process_sweep(&mut self, block: &mut Block<'_>, triangle: bool) {
        let through_zero = self.params.on(flanger::THROUGH_ZERO);
        let centre = self.params.get(flanger::DELAY) / 1_000.0 * self.sample_rate;
        let depth = self.params.get(flanger::DEPTH) / 100.0;
        let manual = self.params.get(flanger::MANUAL);
        let feedback = self.params.get(flanger::FEEDBACK) / 100.0;
        let envelope_amount = self.params.get(flanger::ENVELOPE);
        let offset = if triangle {
            0.5
        } else {
            self.params.get(flanger::STEREO_OFFSET) / 360.0
        };
        let step = self.rate_hz(block.context.tempo_bpm) / self.sample_rate;
        let dry_delay = if through_zero { self.dry_delay() } else { 0.0 };
        let pre_delay = self.pre_delay();
        let cutting = self.cutting();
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
                let sweep = if triangle {
                    4.0f64.mul_add(-(lfo_phase - 0.5).abs(), 1.0)
                } else {
                    (core::f64::consts::TAU * lfo_phase).sin()
                };
                // ⛔ **The sweep is centred on the DRY delay in through-zero
                // mode**, so it crosses. Without that it can only approach.
                let swept = envelope_amount.mul_add(
                    self.envelope * centre,
                    sweep.mul_add(depth, resting) * centre,
                );
                let position =
                    (dry_delay + pre_delay + swept).clamp(1.0, self.lines[channel].max_delay());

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

    /// ⛔⛔ **THE BARBER POLE** — `phases` taps on each channel's line, each
    /// ramping through the span and faded in and out by a Hann window, so they
    /// always sum to one and the notches slide one way without end.
    ///
    /// ⚠ The span is twice the Delay times the Depth; the Pre-Delay sits ahead
    /// of it. Up is a delay that shortens (the copy rises in pitch and the
    /// notches climb); Down lengthens it.
    fn process_barber(&mut self, block: &mut Block<'_>, phases: usize, stepped: bool, split: bool) {
        let phases = phases.clamp(2, BARBER_MOST_PHASES);
        let span =
            2.0 * self.params.get(flanger::DELAY) * (self.params.get(flanger::DEPTH) / 100.0)
                / 1_000.0
                * self.sample_rate;
        let base = self.pre_delay() + 1.0;
        let feedback = self.params.get(flanger::FEEDBACK) / 100.0;
        let up = self.params.index_at(flanger::DIRECTION) == 0;
        let step = self.rate_hz(block.context.tempo_bpm) / self.sample_rate;
        let cutting = self.cutting();
        #[allow(clippy::cast_precision_loss)]
        let share = 2.0 / phases as f64;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let mix = self.mix.advance();
            let source = [left[index], right[index]];
            self.phase = (self.phase + step).fract();
            // ⛔ A stepped pole holds each position, then jumps: the glitch is
            // the point.
            let at = if stepped {
                (self.phase * BARBER_STEPS).floor() / BARBER_STEPS
            } else {
                self.phase
            };
            let mut out = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let rising = if split && channel == 1 { !up } else { up };
                let into = source[channel] + self.returned[channel] * feedback;
                self.lines[channel].write(into);
                let mut sum = 0.0;
                for tap in 0..phases {
                    #[allow(clippy::cast_precision_loss)]
                    let place = (at + tap as f64 / phases as f64).fract();
                    let weight = (core::f64::consts::PI * place).sin().powi(2) * share;
                    if weight <= 0.0 {
                        continue;
                    }
                    // ⛔ Up: the delay shortens as the place moves on.
                    let travel = if rising { 1.0 - place } else { place };
                    let position = travel
                        .mul_add(span, base)
                        .clamp(1.0, self.lines[channel].max_delay());
                    sum += weight * self.lines[channel].read(position);
                }
                let wet = if cutting {
                    self.cuts[channel].process(sum)
                } else {
                    sum
                };
                // ⛔ Bounded: a pole fed back at 95 % spirals, never runs away.
                self.returned[channel] = bound_feedback(wet);
                out[channel] = mix.mul_add(wet - source[channel], source[channel]);
            }
            left[index] = out[0];
            right[index] = out[1];
        }
    }

    /// ⛔⛔ **THE RANDOM WALK THROUGH ZERO** — each channel's swept line wanders
    /// either side of the delayed dry one by up to the Delay times the Depth,
    /// to a new seeded place every cycle of the Rate, crossing it on the way;
    /// the copy added, or subtracted when `inverted`.
    fn process_random(&mut self, block: &mut Block<'_>, inverted: bool) {
        let reach = self.params.get(flanger::DELAY) / 1_000.0
            * self.sample_rate
            * (self.params.get(flanger::DEPTH) / 100.0);
        let feedback = self.params.get(flanger::FEEDBACK) / 100.0;
        let step = self.rate_hz(block.context.tempo_bpm) / self.sample_rate;
        let dry_delay = self.dry_delay();
        let pre_delay = self.pre_delay();
        let cutting = self.cutting();
        let sign = if inverted { -1.0 } else { 1.0 };

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let mix = self.mix.advance();
            let source = [left[index], right[index]];
            let mut out = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let walk = &mut self.walks[channel];
                walk.along += step;
                if walk.along >= 1.0 {
                    walk.along -= 1.0;
                    walk.from = walk.to;
                    walk.to = self.stream.bipolar();
                }
                let ease = 0.5 - 0.5 * (core::f64::consts::PI * walk.along).cos();
                let place = (walk.to - walk.from).mul_add(ease, walk.from);
                let position = place
                    .mul_add(reach, dry_delay + pre_delay)
                    .clamp(1.0, self.lines[channel].max_delay());
                let into = source[channel] + self.returned[channel] * feedback;
                self.lines[channel].write(into);
                let modulated = self.lines[channel].read(position);
                self.dry_lines[channel].write(source[channel]);
                let aligned = self.dry_lines[channel].read(dry_delay);
                let wet = sign
                    * if cutting {
                        self.cuts[channel].process(modulated)
                    } else {
                        modulated
                    };
                self.returned[channel] = bound_feedback(wet);
                out[channel] = mix.mul_add(wet - aligned, aligned);
            }
            left[index] = out[0];
            right[index] = out[1];
        }
    }
}

impl StockDevice for Flanger {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ Room for the widest barber span (twice the longest Delay), the
        // through-zero dry delay and the longest Pre-Delay.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve =
            ((MAX_COMB_MS * 4.0 + MAX_PRE_DELAY_MS) / 1_000.0 * sample_rate) as usize + 2_048;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.dry_lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.returned = [0.0; CHANNELS];
        self.phase = 0.0;
        self.envelope = 0.0;
        self.mix.prepare(sample_rate);
        self.seeded = None;
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(flanger::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if index == flanger::SEED {
            // ⚠ A new Seed starts a new walk at the next block.
            self.seeded = None;
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A delayed DRY path is real latency**: the whole device is late
        // by it, wet and dry together. A flanger that did not declare it would
        // put the track early by 10 ms the moment through-zero was thrown — or
        // a random-zero mode chosen, which always delays its dry.
        if self
            .mode()
            .delays_the_dry(self.params.on(flanger::THROUGH_ZERO))
        {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = self.dry_delay().round() as u32;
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
        // ⚠ The walk starts again from its seed at the next block.
        self.seeded = None;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS || self.dry_lines.len() < CHANNELS {
            return;
        }
        let low_cut = self.params.get(flanger::LOW_CUT);
        if self.cutting() {
            for filter in &mut self.cuts {
                filter.set(Band::high_pass(low_cut, FLAT_Q), self.sample_rate);
            }
        }
        self.mix.set(self.params.get(flanger::MIX) / 100.0);
        if self.seeded != Some(block.context.seed) {
            self.reseed(block.context.seed);
            self.seeded = Some(block.context.seed);
        }
        match self.mode() {
            Mode::Sweep => self.process_sweep(block, false),
            Mode::TriangleWide => self.process_sweep(block, true),
            Mode::Barber {
                phases,
                stepped,
                split,
            } => self.process_barber(block, phases, stepped, split),
            Mode::RandomZero { inverted } => self.process_random(block, inverted),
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

    /// ⛔ **The frequency of `signal`**, from its first and last rising zero
    /// crossings, each placed between samples.
    fn frequency(signal: &[f64]) -> f64 {
        let mut first: Option<f64> = None;
        let mut last = 0.0;
        let mut crossings = 0_u32;
        for (at, pair) in signal.windows(2).enumerate() {
            if pair[0] < 0.0 && pair[1] >= 0.0 {
                #[allow(clippy::cast_precision_loss)]
                let when = at as f64 + pair[0] / (pair[0] - pair[1]);
                if first.is_none() {
                    first = Some(when);
                } else {
                    crossings += 1;
                }
                last = when;
            }
        }
        f64::from(crossings) * GATE_RATE / (last - first.unwrap_or(0.0)).max(1.0)
    }

    /// ⛔ The probe: a tone whose period is 36 samples, the spacing of the eight
    /// taps over the 6 ms span (and a quarter of the two taps' spacing), so
    /// every tap reads it in phase and a fully wet pole cannot cancel itself.
    /// ⚠ A step of the stepped pole (48 samples) is NOT a whole period, so its
    /// jumps are heard.
    const PROBE: f64 = GATE_RATE / 36.0;

    /// The flanger in `mode`, fully wet on [`PROBE`] with no feedback: its left
    /// and right.
    fn barber(mode: f64, direction: f64) -> (Vec<f64>, Vec<f64>) {
        let mut comb = device("flanger");
        comb.set_param(flanger::MODE, mode);
        comb.set_param(flanger::DIRECTION, direction);
        comb.set_param(flanger::FEEDBACK, 0.0);
        comb.set_param(flanger::RATE, 0.5);
        comb.set_param(flanger::DELAY, 5.0);
        comb.set_param(flanger::DEPTH, 60.0);
        comb.set_param(flanger::LOW_CUT, 20.0);
        comb.set_param(flanger::MIX, 100.0);
        comb.settle();
        let tone = crate::testing::sine(PROBE, 0.3, 192_000, GATE_RATE);
        crate::testing::render_stereo(comb.as_mut(), &tone, &tone, 480)
    }

    #[test]
    fn a_barber_pole_moves_one_way_without_end() {
        // ⛔⛔ **The endless sweep, measured.** Each tap's delay ramps through
        // the 6 ms span once a cycle, so the wet copy is a Doppler shift that
        // NEVER turns round: Up sits above the input for as long as it runs, Down
        // below, by `span × rate` samples a second. ⚠ A sweep that went back and
        // forth would average back to the input's own pitch.
        let span = 2.0 * 5.0 * 0.6 / 1_000.0 * GATE_RATE;
        let expected = span * 0.5 / GATE_RATE;
        for mode in [1.0, 5.0] {
            let (up, _) = barber(mode, 0.0);
            let (down, _) = barber(mode, 1.0);
            let rise = frequency(&up[24_000..]) / PROBE - 1.0;
            let fall = 1.0 - frequency(&down[24_000..]) / PROBE;
            assert!(
                (rise - expected).abs() < expected * 0.05,
                "mode {mode}: Up moved by {rise:.6}, not {expected:.6}"
            );
            assert!(
                (fall - expected).abs() < expected * 0.05,
                "mode {mode}: Down moved by {fall:.6}, not {expected:.6}"
            );
        }
    }

    #[test]
    fn a_split_barber_pole_runs_its_channels_opposite_ways() {
        let (left, right) = barber(3.0, 0.0);
        let rising = frequency(&left[24_000..]);
        let falling = frequency(&right[24_000..]);
        assert!(rising > PROBE + 0.5, "the left did not rise: {rising:.3}");
        assert!(
            falling < PROBE - 0.5,
            "the right did not fall: {falling:.3}"
        );
    }

    #[test]
    fn a_stepped_barber_pole_jumps_where_the_smooth_one_glides() {
        // ⛔ The stepped modes hold a place and then jump: the copy's delay is
        // still for most of a step (no Doppler shift), so over a run it sits
        // nearer the input's pitch than the gliding pole, yet it still moves
        // the same way at each jump — and the jumps are clicks the smooth pole
        // never makes.
        let (smooth, _) = barber(1.0, 0.0);
        let (stepped, _) = barber(2.0, 0.0);
        let jumps = |signal: &[f64]| {
            signal
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0_f64, f64::max)
        };
        assert!(
            jumps(&stepped[24_000..]) > jumps(&smooth[24_000..]) * 1.5,
            "the stepped pole never jumped"
        );
        let difference: f64 = smooth
            .iter()
            .zip(&stepped)
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(difference > 100.0, "the stepped pole was the smooth one");
    }

    #[test]
    fn a_random_walk_crosses_zero_and_the_inverted_one_nulls_there() {
        // ⛔ The random modes wander either side of the delayed dry copy, so
        // they cross it: at 50 % the added copy doubles there and the
        // subtracted one cancels — the deepest moment of the inverted mode is
        // far deeper than the added one's.
        let deepest = |mode: f64| -> f64 {
            let mut comb = device("flanger");
            comb.set_param(flanger::MODE, mode);
            comb.set_param(flanger::FEEDBACK, 0.0);
            comb.set_param(flanger::RATE, 2.0);
            comb.set_param(flanger::LOW_CUT, 20.0);
            comb.set_param(flanger::MIX, 50.0);
            comb.settle();
            let mut rng = crate::rng::stream(6, "test/comb/random");
            let mut smooth = Svf::new(Band::low_pass(300.0, FLAT_Q), GATE_RATE);
            let input: Vec<f64> = (0..96_000).map(|_| smooth.process(rng.bipolar())).collect();
            let out = render(comb.as_mut(), &input, 480);
            let mut lowest = f64::INFINITY;
            let mut at = 4_800;
            while at + 240 <= out.len() {
                let level: f64 = input[at - 480..at - 240].iter().map(|s| s * s).sum();
                let got: f64 = out[at..at + 240].iter().map(|s| s * s).sum();
                lowest = lowest.min(level::power_to_db(got / level.max(1e-30)));
                at += 240;
            }
            lowest
        };
        let added = deepest(6.0);
        let inverted = deepest(7.0);
        assert!(
            inverted < added - 15.0,
            "the inverted walk ({inverted:.1} dB) nulled no deeper than the added one ({added:.1} dB)"
        );
    }

    #[test]
    fn every_mode_declares_the_delay_it_puts_on_the_dry() {
        // ⛔ Gate 2, per mode: the barber poles leave the dry alone, the random
        // walks always delay it, and the sweeps do when through-zero is on.
        for mode in 0..9 {
            let mut comb = device("flanger");
            comb.set_param(flanger::MODE, f64::from(mode));
            comb.set_param(flanger::MIX, 0.0);
            comb.settle();
            let declared = comb.latency_samples() as usize;
            let measured = measure_latency(comb.as_mut(), 8_192).expect("an impulse came out");
            assert!(
                measured.abs_diff(declared) <= 2,
                "mode {mode}: declared {declared} and measured {measured}"
            );
        }
    }

    #[test]
    fn a_random_walk_reprints_from_its_seed() {
        // ⛔ § F-43: every random movement seeded and re-rendered identically;
        // the Seed control moves the walk.
        let run = |seed: f64| {
            let mut comb = device("flanger");
            comb.set_param(flanger::MODE, 6.0);
            comb.set_param(flanger::SEED, seed);
            comb.settle();
            let tone = crate::testing::sine(440.0, 0.3, 48_000, GATE_RATE);
            render(comb.as_mut(), &tone, 480)
        };
        assert_eq!(run(3.0), run(3.0));
        assert_ne!(run(3.0), run(4.0));
    }

    #[test]
    fn triangle_wide_opposes_its_channels() {
        // ⛔ The classic stereo flange: one triangle, the right half a cycle on,
        // so the two channels' notches move apart.
        let mut comb = device("flanger");
        comb.set_param(flanger::MODE, 8.0);
        comb.set_param(flanger::MIX, 50.0);
        comb.settle();
        let tone = crate::testing::sine(1_500.0, 0.3, 96_000, GATE_RATE);
        let (left, right) = crate::testing::render_stereo(comb.as_mut(), &tone, &tone, 480);
        let difference: f64 = left[24_000..]
            .iter()
            .zip(&right[24_000..])
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        let total: f64 = left[24_000..].iter().map(|a| a * a).sum();
        assert!(difference > total * 0.05, "the channels moved together");
    }

    #[test]
    fn a_long_pre_delay_turns_the_copy_into_an_echo() {
        // ⛔ Pre-Delay: a fixed delay ahead of the modulated path — at 200 ms
        // an impulse's copy arrives 200 ms (plus the sweep) behind it.
        let mut comb = device("flanger");
        comb.set_param(flanger::THROUGH_ZERO, 0.0);
        comb.set_param(flanger::PRE_DELAY, 200.0);
        comb.set_param(flanger::DEPTH, 0.0);
        comb.set_param(flanger::MANUAL, 0.0);
        comb.set_param(flanger::FEEDBACK, 0.0);
        comb.set_param(flanger::MIX, 100.0);
        comb.set_param(flanger::LOW_CUT, 20.0);
        comb.settle();
        let mut input = vec![0.0; 24_000];
        input[64] = 1.0;
        let out = render(comb.as_mut(), &input, 480);
        let (peak, _) = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .expect("a copy came out");
        assert!(
            peak.abs_diff(64 + 9_600) <= 4,
            "the copy came out at {peak}, not 200 ms on"
        );
    }
}
