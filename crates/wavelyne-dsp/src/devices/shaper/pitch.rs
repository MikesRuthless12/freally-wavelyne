//! ⛔⛔ **The pitch shaper** — a drawn transposition, up to two octaves either way (TASK-649).
//!
//! The curve's middle is the pitch it came in at, its top and bottom the range either way, snapped
//! to whole semitones unless the snap is off. ⛔ **On the crate's one real-time pitch shifter**
//! (`crate::shift`: two Hann-windowed taps on a ring, half a grain apart) — never a second engine.
//! A grain short, medium or long trades the attack's smear against the low end's warble.
//!
//! ⚠ **Its latency is the shifter's: half a grain and two frames**, declared by the device while
//! the shaper is on; the dry it mixes against is delayed by the same, so a mix under 100 % is a
//! blend and not a comb. Formant control and the reference's other algorithms are a named gap:
//! they wait on the pitch engine's real-time path (TASK-650's), never a second one here.

use super::bands::Splitter;
use super::common::{blend, Ctx, KindCommon};
use super::state::BANDS;
use crate::device::CHANNELS;
use crate::devices::DryPath;
use crate::shift::Shifter;

/// The grains, ms, in the selector's order.
const GRAINS_MS: [f64; 3] = [20.0, 40.0, 80.0];

/// ⛔ The pitch shaper's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PitchSettings {
    /// How far the curve's top and bottom transpose, semitones.
    pub(crate) range: f64,
    /// Which grain.
    pub(crate) grain: usize,
    /// Whole semitones.
    pub(crate) snap: bool,
}

/// ⛔ **The pitch shaper's state.**
#[derive(Clone, Debug)]
pub(crate) struct PitchShaper {
    /// The input's recent past, per channel — a power of two long.
    rings: [Vec<f64>; CHANNELS],
    /// Where the next frame is written.
    write: usize,
    /// `[band][channel]`.
    shifters: [[Shifter; CHANNELS]; BANDS],
    /// What each is tuned to, cents.
    tuned: [[f64; CHANNELS]; BANDS],
    /// Each band taken back out of what was shifted.
    extractors: [[Splitter; CHANNELS]; BANDS],
    /// The dry, delayed by the shifter's latency.
    dry: [DryPath; CHANNELS],
    /// The grain, frames (even).
    grain: f64,
    /// The rate.
    rate: f64,
}

/// ⛔ A grain of `ms` at `rate`, in frames — even, so half of it is whole.
fn grain_frames(ms: f64, rate: f64) -> f64 {
    2.0 * (ms / 2_000.0 * rate).round().max(2.0)
}

impl PitchShaper {
    /// A pitch shaper at `rate`. Allocates its rings.
    pub(crate) fn new(rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = grain_frames(GRAINS_MS[2], rate) as usize + 16;
        let length = longest.next_power_of_two();
        let extractor = || Splitter::new(200.0, 2_500.0, rate);
        let mut dry = [DryPath::default(), DryPath::default()];
        for path in &mut dry {
            path.prepare(longest);
        }
        Self {
            rings: [vec![0.0; length], vec![0.0; length]],
            write: 0,
            shifters: [[Shifter::new(); CHANNELS]; BANDS],
            tuned: [[0.0; CHANNELS]; BANDS],
            extractors: core::array::from_fn(|_| [extractor(), extractor()]),
            dry,
            grain: grain_frames(GRAINS_MS[1], rate),
            rate,
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        for ring in &mut self.rings {
            ring.fill(0.0);
        }
        self.write = 0;
        for shifter in self.shifters.iter_mut().flatten() {
            shifter.restart();
            shifter.tune(0.0, self.grain);
        }
        self.tuned = [[0.0; CHANNELS]; BANDS];
        for extractor in self.extractors.iter_mut().flatten() {
            extractor.reset();
        }
        for path in &mut self.dry {
            path.reset();
        }
    }

    /// ⛔ **The latency at `grain`**: half a grain and the two frames the read keeps clear.
    pub(crate) fn latency_at(grain: usize, rate: f64) -> u32 {
        let frames = grain_frames(GRAINS_MS[grain.min(GRAINS_MS.len() - 1)], rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = (frames / 2.0 + 2.0) as u32;
        latency
    }

    /// Set the grain (and the dry's delay to match), on change only.
    fn set_grain(&mut self, grain: usize) {
        let frames = grain_frames(GRAINS_MS[grain.min(GRAINS_MS.len() - 1)], self.rate);
        if frames != self.grain {
            self.grain = frames;
            for (band, pair) in self.shifters.iter_mut().enumerate() {
                for (channel, shifter) in pair.iter_mut().enumerate() {
                    shifter.restart();
                    shifter.tune(self.tuned[band][channel], frames);
                }
            }
        }
        let latency = Self::latency_at(grain, self.rate) as usize;
        for path in &mut self.dry {
            path.set_delay(latency);
        }
    }

    /// ⛔⛔ **The pitch shaper over a piece.**
    pub(crate) fn run(
        &mut self,
        common: &mut KindCommon,
        ctx: &Ctx<'_>,
        settings: &PitchSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        self.set_grain(settings.grain);
        let frames = left.len().min(right.len()).min(ctx.beats.len());
        let depth = common.settings.depth;
        let split = common.settings.split;
        let bands = if split { BANDS } else { 1 };
        let mask = self.rings[0].len() - 1;
        for i in 0..frames {
            let x = common.step(ctx, i);
            let input = [left[i], right[i]];
            self.rings[0][self.write] = input[0];
            self.rings[1][self.write] = input[1];
            self.write = (self.write + 1) & mask;
            let delayed = [self.dry[0].tick(input[0]), self.dry[1].tick(input[1])];
            let mix = common.mix.advance();
            let (split_l, split_r) = if split {
                (
                    common.splitters[0].split(delayed[0]),
                    common.splitters[1].split(delayed[1]),
                )
            } else {
                ([delayed[0], 0.0, 0.0], [delayed[1], 0.0, 0.0])
            };
            let (mut dry_l, mut dry_r, mut wet_l, mut wet_r) = (0.0, 0.0, 0.0, 0.0);
            for band in 0..bands {
                let band_mix = if split {
                    common.band_mix[band].advance()
                } else {
                    1.0
                };
                let (bl, br) = (split_l[band], split_r[band]);
                let env = common.follow(ctx, i, band, bl.abs().max(br.abs()));
                let y = common.value(ctx, 0, band, x, env);
                let mut semitones = 2.0f64.mul_add(y, -1.0) * settings.range * depth;
                if settings.snap {
                    semitones = semitones.round();
                }
                let cents = semitones * 100.0;
                let mut shifted = [0.0; CHANNELS];
                for (channel, out) in shifted.iter_mut().enumerate() {
                    if (cents - self.tuned[band][channel]).abs() > 0.01 {
                        self.shifters[band][channel].tune(cents, self.grain);
                        self.tuned[band][channel] = cents;
                    }
                    let raw = self.shifters[band][channel].read(
                        &self.rings[channel],
                        self.write,
                        self.grain,
                    );
                    *out = if split {
                        self.extractors[band][channel].split(raw)[band]
                    } else {
                        raw
                    };
                }
                if split && common.settings.solo.is_some_and(|solo| solo != band) {
                    continue;
                }
                dry_l += bl;
                dry_r += br;
                wet_l += band_mix.mul_add(shifted[0] - bl, bl);
                wet_r += band_mix.mul_add(shifted[1] - br, br);
            }
            (left[i], right[i]) = blend(mix, (dry_l, dry_r), (wet_l, wet_r));
        }
    }
}
