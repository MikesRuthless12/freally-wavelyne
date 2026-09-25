//! Pitch Mod: one knob, three layers — Lift, Grain and Air.
//!
//! ⛔⛔ **MIKE, 2026-09-24:** *"i do not want it to just be a plain 'Pitch Bend'
//! and that is it"*, pointing at the centre knob of a sample instrument he
//! likes, and then *"i don't want the 'Same EXACT' behavior ... but i want to
//! have that type of vibe"*. So this is this product's own macro in that
//! family, and the way it differs is deliberate rather than accidental:
//!
//! - **Lift** — the pitch layer. An octave-up double, the two sides a few cents
//!   apart and slowly wandering, laid OVER the instrument rather than in place
//!   of it: the body keeps its low end (a gentle trim, never a cut), so a bass
//!   stays a bass at full.
//! - **Grain** — the texture. A small cloud of short grains over the lifted
//!   sound, each one placed somewhere different in the stereo field, so the
//!   width comes from the texture itself.
//! - **Air** — the space. A diffuse room fed from the lift and the cloud, whose
//!   tail climbs a fifth rather than an octave.
//!
//! The three come in on overlapping curves as the knob turns: Lift first, Grain
//! through the middle, Air in the last half.
//!
//! ## ⛔ Zero is the instrument, bit for bit
//!
//! *"0% be the default sample sound"*. At zero the stage hands its input back
//! untouched — not "close", identical — so every project and every instrument
//! that never turns the knob renders exactly as it did before this existed.
//! The engine's own golden tests are what hold that.
//!
//! ⚠ **Per part, after the voices are summed** — one stage per generator
//! whatever the polyphony, the way the delay and the reverb already are.

use std::f32::consts::FRAC_PI_4;

use crate::character_fx::{soft_clip, Drift, PitchShifter, ShimmerReverb};
use crate::note::{cents_to_ratio, semitones_to_ratio};
use crate::resonator::OnePole;
use crate::rng::Rng;

/// How quickly the stage follows the knob, in seconds. Fast enough to feel
/// immediate, slow enough that a jump is never a click.
const SMOOTH_SECONDS: f32 = 0.03;

/// How far back the cloud can reach, in seconds. The grains are short and play
/// near the input's own speed, so a small window is enough — and it is what
/// keeps the stage a few hundred kilobytes rather than megabytes per part.
const CLOUD_SECONDS: f32 = 0.6;

/// The most grains sounding at once.
const MAX_GRAINS: usize = 10;

/// How often the slower parameters are recomputed, in samples.
const RETUNE_EVERY: u32 = 64;

/// Fixed, so a render is the same every time — see [`PitchFx::new`].
const SEED: u64 = 0x5EED_0F1C_A7A0_0001;

/// Smoothstep from `from` to `to`: 0 before, 1 after, S-shaped between.
fn ease(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Default)]
struct Grain {
    active: bool,
    pos: f32,
    step: f32,
    phase: f32,
    inc: f32,
    left: f32,
    right: f32,
}

/// A small stereo grain cloud over a rolling window of the recent past.
struct GrainCloud {
    buf: Vec<f32>,
    write: usize,
    grains: [Grain; MAX_GRAINS],
    spawn: f32,
    rng: Rng,
    seed: u64,
    sample_rate: f32,
}

/// What a grain is launched with.
#[derive(Clone, Copy)]
struct Launch {
    /// Seconds.
    size: f32,
    /// Grains a second.
    density: f32,
    /// How far back a grain may start, beyond its own length, in seconds.
    reach: f32,
    /// Random transposition either way, in semitones.
    detune: f32,
    /// Chance a grain plays backwards.
    reverse: f32,
    /// How far across the field a grain may land, 0..1.
    spread: f32,
}

impl GrainCloud {
    fn new(sample_rate: f32, seed: u64) -> Self {
        Self {
            buf: vec![0.0; (sample_rate * CLOUD_SECONDS) as usize + 8],
            write: 0,
            grains: [Grain::default(); MAX_GRAINS],
            spawn: 0.0,
            rng: Rng::new(seed),
            seed,
            sample_rate,
        }
    }

    fn clear(&mut self) {
        self.buf.iter_mut().for_each(|sample| *sample = 0.0);
        self.write = 0;
        self.grains = [Grain::default(); MAX_GRAINS];
        self.spawn = 0.0;
        self.rng = Rng::new(self.seed);
    }

    fn launch(&mut self, how: Launch) {
        let Some(slot) = self.grains.iter().position(|grain| !grain.active) else {
            return;
        };
        let len = self.buf.len() as f32;
        let size = (how.size * self.sample_rate).max(16.0);
        let rate = semitones_to_ratio(how.detune * self.rng.bipolar());
        let reverse = self.rng.chance(how.reverse);
        // ⚠ **Far enough back that the grain never catches the write head.** A
        // forward grain gains `rate - 1` samples on it every sample; a reverse
        // one sweeps away from it, but must not fall off the far end.
        let margin = 16.0;
        let gain = (rate - 1.0).max(0.0) * size;
        let lo = size * 0.25 + gain + margin;
        let hi = (len - size * (1.0 + rate) - margin).max(lo);
        let back = (lo + self.rng.next_f32() * how.reach * self.sample_rate).min(hi);
        // Equal-power placement: a grain at centre is as loud as one at a side.
        let angle = (how.spread.clamp(0.0, 1.0) * self.rng.bipolar() + 1.0) * FRAC_PI_4;

        let grain = &mut self.grains[slot];
        grain.active = true;
        grain.pos = (self.write as f32 - back).rem_euclid(len);
        grain.step = if reverse { -rate } else { rate };
        grain.phase = 0.0;
        grain.inc = 1.0 / size;
        grain.left = angle.cos();
        grain.right = angle.sin();
    }

    fn process(&mut self, x: f32, how: Launch) -> (f32, f32) {
        let len = self.buf.len();
        self.buf[self.write] = soft_clip(x);
        self.write = (self.write + 1) % len;

        self.spawn += how.density / self.sample_rate;
        if self.spawn >= 1.0 {
            self.spawn = (self.spawn - 1.0).min(1.0);
            self.launch(how);
        }

        let mut left = 0.0;
        let mut right = 0.0;
        for grain in self.grains.iter_mut().filter(|grain| grain.active) {
            let at = grain.pos.rem_euclid(len as f32);
            let i0 = (at as usize).min(len - 1);
            let i1 = (i0 + 1) % len;
            let frac = at - i0 as f32;
            let sample = self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac;
            let window = 0.5 - 0.5 * (std::f32::consts::TAU * grain.phase).cos();
            left += sample * window * grain.left;
            right += sample * window * grain.right;
            grain.pos += grain.step;
            grain.phase += grain.inc;
            if grain.phase >= 1.0 {
                grain.active = false;
            }
        }
        // ⚠ Scaled by how many overlap, so a denser cloud is thicker rather
        // than simply louder.
        let overlap = (how.density * how.size).max(1.0).sqrt();
        (soft_clip(left / overlap), soft_clip(right / overlap))
    }
}

/// The Pitch Mod stage for one part.
pub struct PitchFx {
    smooth: f32,
    amount: f32,
    idle: bool,
    retune: u32,
    lift: [PitchShifter; 2],
    warble: Drift,
    body_low: [OnePole; 2],
    cloud: GrainCloud,
    air: ShimmerReverb,
    air_low: OnePole,
    launch: Launch,
}

impl PitchFx {
    /// A stage at rest.
    ///
    /// ⚠ **Seeded from a constant**, so the same clip at the same setting
    /// renders the same file twice — `SynthEngine::reset` builds a fresh one
    /// before every offline render for exactly that.
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 768_000.0)
        } else {
            48_000.0
        };
        let mut air = ShimmerReverb::new(sample_rate, SEED ^ 0xA1);
        air.set_mix(1.0);
        // ⛔ A fifth, not the octave every shimmer reaches for — this product's
        // own colour on the tail.
        air.set_shimmer_pitch(7.0);
        let mut body_low = [OnePole::default(); 2];
        for band in &mut body_low {
            band.set_cutoff(120.0, sample_rate);
        }
        let mut air_low = OnePole::default();
        air_low.set_cutoff(260.0, sample_rate);
        Self {
            smooth: 1.0 - (-1.0 / (SMOOTH_SECONDS * sample_rate)).exp(),
            amount: 0.0,
            idle: true,
            retune: 0,
            // ⚠ **Two different windows, and these two.** The shifter's two read
            // taps interfere on a steady tone, and where they cancel depends on
            // the pitch and the window — at 42/36 ms one E1 note came out 11 dB
            // down. Measured across 55–587 Hz, 95/70 keeps every note within
            // about 4 dB, and the sides never cancel on the same note.
            lift: [
                PitchShifter::new(sample_rate, 95.0),
                PitchShifter::new(sample_rate, 70.0),
            ],
            warble: Drift::new(0.23, sample_rate, SEED ^ 0x77),
            body_low,
            cloud: GrainCloud::new(sample_rate, SEED ^ 0xC10D),
            air,
            air_low,
            launch: Launch {
                size: 0.075,
                density: 10.0,
                reach: 0.02,
                detune: 0.04,
                reverse: 0.0,
                spread: 0.3,
            },
        }
    }

    /// Whether the stage is handing its input back untouched.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.idle
    }

    /// Forget everything heard, so a re-engaged knob never replays audio from
    /// before it was turned down.
    fn clear(&mut self) {
        for shifter in &mut self.lift {
            shifter.reset();
        }
        for band in &mut self.body_low {
            band.reset();
        }
        self.cloud.clear();
        self.air.reset();
        self.air_low.reset();
        self.retune = 0;
    }

    /// Recompute what moves slowly with the knob.
    fn retune(&mut self, k: f32) {
        // ⚠ The two sides of the double drift apart and back, a few cents,
        // never in step — a chorus of two rather than a copy.
        let cents = (4.0 + 7.0 * k) * (1.0 + 0.35 * self.warble.process());
        self.lift[0].set_ratio(2.0 * cents_to_ratio(cents));
        self.lift[1].set_ratio(2.0 * cents_to_ratio(-cents));
        self.launch = Launch {
            size: 0.075 - 0.045 * k,
            density: 10.0 + 26.0 * k,
            reach: 0.02 + 0.10 * k,
            detune: 0.04 + 0.12 * k,
            reverse: 0.12 * ease(0.7, 1.0, k),
            spread: 0.3 + 0.7 * k,
        };
        self.air.set_size(0.7 + 0.5 * k);
        self.air.set_decay(1.4 + 2.2 * k);
        self.air.set_damping(6_500.0 + 3_500.0 * k);
        self.air.set_shimmer(0.6 * ease(0.7, 1.0, k));
    }

    /// One stereo sample through the stage, with the knob at `target` (0..1).
    #[inline]
    pub fn process(&mut self, l: f32, r: f32, target: f32) -> (f32, f32) {
        let target = if target.is_finite() {
            target.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.amount += (target - self.amount) * self.smooth;
        // ⛔ **Zero is the instrument.** Handed back untouched, not summed with a
        // silent stage — that is what makes an untouched knob bit-identical.
        if target == 0.0 && self.amount < 1e-4 {
            self.amount = 0.0;
            self.idle = true;
            return (l, r);
        }
        if self.idle {
            self.idle = false;
            self.clear();
        }
        // ⚠ Guarded once the stage is live, never before: the bypass above must
        // hand back exactly what it was given, and a NaN must not park in a
        // filter here for good.
        let l = if l.is_finite() {
            l.clamp(-8.0, 8.0)
        } else {
            0.0
        };
        let r = if r.is_finite() {
            r.clamp(-8.0, 8.0)
        } else {
            0.0
        };
        let k = self.amount;
        if self.retune == 0 {
            self.retune(k);
        }
        self.retune = (self.retune + 1) % RETUNE_EVERY;

        let lift = ease(0.0, 0.6, k);
        let grain = ease(0.2, 0.85, k);
        let air = ease(0.45, 1.0, k);
        // ⚠ The body stays: about −5 dB at full, and its lows trimmed by at most
        // 4 dB below ~120 Hz. A bass keeps its floor — an 808 still lands.
        let body = 1.0 - 0.42 * ease(0.1, 1.0, k);
        let trim = 0.35 * ease(0.25, 0.9, k);
        let dry_l = (l - self.body_low[0].process(l) * trim) * body;
        let dry_r = (r - self.body_low[1].process(r) * trim) * body;

        let mid = 0.5 * (l + r);
        let up_l = self.lift[0].process(mid);
        let up_r = self.lift[1].process(mid);
        let up = 0.5 * (up_l + up_r);

        let (grain_l, grain_r) = self.cloud.process(up + 0.4 * mid, self.launch);

        let feed = 0.6 * up + 0.2 * (grain_l + grain_r);
        let feed = feed - self.air_low.process(feed);
        let (air_l, air_r) = self.air.process_stereo(feed, feed);

        (
            dry_l + 0.9 * lift * up_l + 0.75 * grain * grain_l + 0.6 * air * air_l,
            dry_r + 0.9 * lift * up_r + 0.75 * grain * grain_r + 0.6 * air * air_r,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// Two seconds of a sawtooth at `hz`, the same in both channels.
    fn saw(hz: f32) -> Vec<f32> {
        (0..(RATE * 2.0) as usize)
            .map(|i| {
                let t = i as f32 * hz / RATE;
                0.4 * (2.0 * (t - t.floor()) - 1.0)
            })
            .collect()
    }

    fn run(knob: f32, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let mut stage = PitchFx::new(RATE);
        input.iter().map(|&x| stage.process(x, x, knob)).unzip()
    }

    /// RMS in a narrow band around `hz`.
    ///
    /// ⚠ **A band, not a bin.** The double is detuned on purpose and wanders,
    /// so it sits a few hertz off the exact octave; a single-frequency probe
    /// averages that to nothing over a second and reports no lift at all.
    fn energy_at(signal: &[f32], hz: f32) -> f32 {
        let mut band = crate::resonator::Biquad::default();
        band.bandpass(hz, 12.0, RATE);
        let sum: f32 = signal.iter().map(|&x| band.process(x).powi(2)).sum();
        (sum / signal.len() as f32).sqrt()
    }

    fn correlation(a: &[f32], b: &[f32]) -> f32 {
        let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
        for (&x, &y) in a.iter().zip(b) {
            ab += f64::from(x) * f64::from(y);
            aa += f64::from(x) * f64::from(x);
            bb += f64::from(y) * f64::from(y);
        }
        (ab / (aa.sqrt() * bb.sqrt()).max(1e-12)) as f32
    }

    #[test]
    fn zero_is_the_instrument_bit_for_bit() {
        // ⛔ *"0% be the default sample sound."* Not close — identical.
        let input = saw(220.0);
        let (l, r) = run(0.0, &input);
        assert_eq!(l, input);
        assert_eq!(r, input);
    }

    /// Two seconds of a sine at `hz` — nothing at the octave until the stage
    /// puts it there, so the lift is measured rather than the source's own
    /// second harmonic.
    fn sine(hz: f32) -> Vec<f32> {
        (0..(RATE * 2.0) as usize)
            .map(|i| 0.4 * (std::f32::consts::TAU * hz * i as f32 / RATE).sin())
            .collect()
    }

    #[test]
    fn turned_up_it_lifts_an_octave_and_keeps_the_body() {
        for hz in [110.0, 220.0, 440.0] {
            let input = sine(hz);
            let tail = input.len() / 2;
            let (wet, _) = run(1.0, &input);
            // Past the smoothing and the room's first reflections.
            let (dry, wet) = (&input[tail..], &wet[tail..]);
            let root_before = energy_at(dry, hz);
            // ⛔ The double: within ~8 dB of the note it doubles.
            let octave = energy_at(wet, hz * 2.0);
            assert!(
                octave > root_before * 0.4,
                "{hz} Hz: no lift — octave {octave} against {root_before}"
            );
            // ⛔ And the body stays — within ~8 dB — where a cut would lose it.
            let root_after = energy_at(wet, hz);
            assert!(
                root_after > root_before * 0.4,
                "{hz} Hz: the body went — {root_before} → {root_after}"
            );
        }
    }

    #[test]
    fn turned_up_it_opens_the_stereo_field() {
        // A mono source in; at full the two sides must stop being one signal.
        let input = saw(220.0);
        let tail = input.len() / 2;
        let (l, r) = run(1.0, &input);
        let spread = correlation(&l[tail..], &r[tail..]);
        assert!(spread < 0.9, "still mono at full: correlation {spread}");
    }

    #[test]
    fn the_same_setting_renders_the_same_twice() {
        // ⚠ An exported file must not depend on when it was exported.
        let input = saw(330.0);
        assert_eq!(run(0.7, &input), run(0.7, &input));
    }

    #[test]
    fn nothing_it_is_fed_makes_it_blow_up() {
        let mut stage = PitchFx::new(RATE);
        for i in 0..20_000 {
            let x = match i % 4 {
                0 => f32::NAN,
                1 => 1.0e9,
                2 => -1.0e9,
                _ => 0.9,
            };
            let (l, r) = stage.process(x, -x, 1.0);
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() < 16.0 && r.abs() < 16.0, "{l} {r}");
        }
    }

    #[test]
    fn it_goes_back_to_the_instrument_when_turned_down() {
        // Turned up, then down: once it settles it is the input again, exactly.
        let input = saw(220.0);
        let mut stage = PitchFx::new(RATE);
        for &x in &input {
            let _ = stage.process(x, x, 1.0);
        }
        let mut last = (0.0, 0.0);
        for &x in &input {
            last = stage.process(x, x, 0.0);
        }
        assert!(stage.is_idle(), "never settled back to the instrument");
        let x = *input.last().expect("input");
        assert_eq!(last, (x, x));
    }
}
