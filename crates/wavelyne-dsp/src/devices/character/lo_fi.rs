// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Lo-Fi
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **TASK-647 (Phase M13): six modules, each with its own seeded movement.** Named ours:
//
// | Module | What it is |
// |---|---|
// | **Surface** | the added noise: a bed of our own (hisses, a record's surface, static, a modem's chatter, a crowd's murmur), the crackle, scratches, mains hum and motor rumble; tone, follow, duck, cut, before or after the rest |
// | **Drift** | pitch and speed: the transport's slow and fast wander (Wow and Flutter), its range, stereo, mix, sync, shape, warp, spread and record speed |
// | **Grit** | the groove's wear and a drive of seven characters, an overload, a focus band with cut |
// | **Crush** | bit depth and sample rate, smoothing, a focus band with cut, a cut-out, a drive |
// | **Ambience** | a short room or tail of 34 types on the crate's one network (`crate::fdn`) |
// | **Loss** | the tape's level faults: dropouts, slow wander, level flutter, linked or independent, and a codec's smear |
//
// Each has its own power, amount and **movement** (a seeded smooth drift of that module's own
// parameters); one global Amount scales them all and the finishing section. Then the finishing
// section (input, cuts soft or hard, a tone of four voicings, the record player's era, glue, a
// soft clip, width, varispeed, a record stop, level match, output), an echo whose loop carries
// any of the five movable modules, and oversampling for the drive.
//
// ⛔ **Back to the record**: at its defaults it renders what it always did — the transport, the
// groove's wear, the dropouts, the requantisation and the crackle are the old code, in the old
// order, drawing from the old streams. A project saved before TASK-647 loads its ten controls as
// it left them; the rest start where they change nothing.

use super::FLAT_Q;
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::echo::{reading, BeatClock, SpliceSettings, Splicer};
use crate::devices::{bound_feedback, DryPath, Params, Smoothed, Wobble, DIVISIONS};
use crate::envelope::{Detection, Follower};
use crate::fdn::Fdn;
use crate::filter::{flush_denormal, Band, LinkwitzRiley, Svf};
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};
use crate::{level, rng};

// `Wavelyne Lo-Fi`'s control indices, in panel order.
/// Which medium.
pub(super) const MEDIUM: usize = 0;
/// How old.
pub(super) const AGE: usize = 1;
/// How often it drops out.
pub(super) const DROPOUTS: usize = 2;
/// The slow wobble.
pub(super) const WOW: usize = 3;
/// The fast one.
pub(super) const FLUTTER: usize = 4;
/// Where the groove wear takes the top off.
pub(super) const WEAR_KHZ: usize = 5;
/// How many bits the converter has.
pub(super) const BITS: usize = 6;
/// Whether it is dithered.
pub(super) const DITHER: usize = 7;
/// How loud the crackle is.
pub(super) const CRACKLE: usize = 8;
/// Dry/wet.
pub(super) const MIX: usize = 9;
/// The global amount: every module and the finishing section, dry to full.
pub(super) const AMOUNT: usize = 10;
/// The input level.
pub(super) const INPUT: usize = 11;
/// The output level.
pub(super) const OUTPUT: usize = 12;
/// Surface's power.
pub(super) const SURFACE: usize = 13;
/// Surface's amount.
pub(super) const SURFACE_AMOUNT: usize = 14;
/// The noise bed.
pub(super) const NOISE_BED: usize = 15;
/// Its level.
pub(super) const NOISE_LEVEL: usize = 16;
/// Its tilt.
pub(super) const NOISE_TONE: usize = 17;
/// How much it follows the input.
pub(super) const NOISE_FOLLOW: usize = 18;
/// How much the input's peaks push it down.
pub(super) const NOISE_DUCK: usize = 19;
/// The high-pass on it.
pub(super) const NOISE_CUT: usize = 20;
/// After the rest, or before.
pub(super) const NOISE_ROUTING: usize = 21;
/// Scratches a minute.
pub(super) const SCRATCHES: usize = 22;
/// The mains hum.
pub(super) const HUM: usize = 23;
/// 50 or 60 Hz.
pub(super) const MAINS: usize = 24;
/// The turntable motor's rumble.
pub(super) const MOTOR_RUMBLE: usize = 25;
/// Surface's movement.
pub(super) const SURFACE_MOVEMENT: usize = 26;
/// Drift's power.
pub(super) const DRIFT: usize = 27;
/// Drift's amount.
pub(super) const DRIFT_AMOUNT: usize = 28;
/// How far the drift can pull, which is also latency.
pub(super) const DRIFT_RANGE: usize = 29;
/// How decorrelated the sides are.
pub(super) const DRIFT_STEREO: usize = 30;
/// Drift's mix with the steady signal.
pub(super) const DRIFT_MIX: usize = 31;
/// The slow drift locked to the tempo.
pub(super) const DRIFT_SYNC: usize = 32;
/// Sine to square.
pub(super) const DRIFT_SHAPE: usize = 33;
/// The warp of its wave.
pub(super) const DRIFT_WARP: usize = 34;
/// The phase between the sides.
pub(super) const DRIFT_SPREAD: usize = 35;
/// The record's speed.
pub(super) const RECORD_SPEED: usize = 36;
/// Drift's movement.
pub(super) const DRIFT_MOVEMENT: usize = 37;
/// Grit's power.
pub(super) const GRIT: usize = 38;
/// Grit's amount.
pub(super) const GRIT_AMOUNT: usize = 39;
/// Its character.
pub(super) const GRIT_TYPE: usize = 40;
/// Its drive.
pub(super) const GRIT_DRIVE: usize = 41;
/// The push to the choking point.
pub(super) const OVERLOAD: usize = 42;
/// The focus band's low edge.
pub(super) const GRIT_LOW: usize = 43;
/// Its high edge.
pub(super) const GRIT_HIGH: usize = 44;
/// Whether what lies outside it is cut.
pub(super) const GRIT_CUT: usize = 45;
/// Grit's movement.
pub(super) const GRIT_MOVEMENT: usize = 46;
/// Crush's power.
pub(super) const CRUSH: usize = 47;
/// Crush's amount.
pub(super) const CRUSH_AMOUNT: usize = 48;
/// The sample rate it holds to.
pub(super) const SAMPLE_RATE: usize = 49;
/// The smoothing of its steps.
pub(super) const CRUSH_SMOOTH: usize = 50;
/// The focus band's low edge.
pub(super) const CRUSH_LOW: usize = 51;
/// Its high edge.
pub(super) const CRUSH_HIGH: usize = 52;
/// Whether what lies outside it is cut.
pub(super) const CRUSH_CUT: usize = 53;
/// The failing battery's cut-out.
pub(super) const CUT_OUT: usize = 54;
/// Its drive.
pub(super) const CRUSH_DRIVE: usize = 55;
/// Crush's movement.
pub(super) const CRUSH_MOVEMENT: usize = 56;
/// Ambience's power.
pub(super) const AMBIENCE: usize = 57;
/// Its dry/wet.
pub(super) const AMBIENCE_AMOUNT: usize = 58;
/// Which room or tail.
pub(super) const AMBIENCE_TYPE: usize = 59;
/// How long.
pub(super) const DECAY: usize = 60;
/// Before it starts.
pub(super) const PRE_DELAY: usize = 61;
/// The tail's damping and resonance.
pub(super) const AMBIENCE_FOCUS: usize = 62;
/// The tail's width.
pub(super) const AMBIENCE_WIDTH: usize = 63;
/// The tail's pan.
pub(super) const AMBIENCE_PAN: usize = 64;
/// The tail's length and timbre reshaped.
pub(super) const TAIL_STRETCH: usize = 65;
/// The tail ducked under the source.
pub(super) const AMBIENCE_DUCK: usize = 66;
/// Ambience's movement.
pub(super) const AMBIENCE_MOVEMENT: usize = 67;
/// Loss's power.
pub(super) const LOSS: usize = 68;
/// Its amount.
pub(super) const LOSS_AMOUNT: usize = 69;
/// The worn tape's slow level wander.
pub(super) const WANDER: usize = 70;
/// The capstan's level flutter.
pub(super) const LEVEL_FLUTTER: usize = 71;
/// The sides alike or independent.
pub(super) const LOSS_STEREO: usize = 72;
/// The codec's smear.
pub(super) const CODEC: usize = 73;
/// Loss's movement.
pub(super) const LOSS_MOVEMENT: usize = 74;
/// The finishing EQ's power.
pub(super) const FINISH_EQ: usize = 75;
/// The low cut.
pub(super) const LOW_CUT: usize = 76;
/// The high cut.
pub(super) const HIGH_CUT: usize = 77;
/// Soft or hard.
pub(super) const CUT_SLOPE: usize = 78;
/// The tone.
pub(super) const TONE: usize = 79;
/// What the tone is.
pub(super) const TONE_VOICING: usize = 80;
/// The record player's decade.
pub(super) const ERA: usize = 81;
/// The finishing compressor.
pub(super) const GLUE: usize = 82;
/// The soft clip.
pub(super) const SOFT_CLIP: usize = 83;
/// Stereo width, mono to wide.
pub(super) const WIDTH: usize = 84;
/// Half, quarter or eighth speed, locked to the tempo.
pub(super) const VARISPEED: usize = 85;
/// The output held to the input's level.
pub(super) const LEVEL_MATCH: usize = 86;
/// How long the record takes to stop.
pub(super) const SPIN_DOWN: usize = 87;
/// The record stopped.
pub(super) const RECORD_STOP: usize = 88;
/// The echo's level.
pub(super) const ECHO_MIX: usize = 89;
/// Its time.
pub(super) const ECHO_TIME: usize = 90;
/// Its sync.
pub(super) const ECHO_SYNC: usize = 91;
/// Its feedback, to self-oscillation.
pub(super) const ECHO_FEEDBACK: usize = 92;
/// Its repeats' pitch.
pub(super) const ECHO_PITCH: usize = 93;
/// Its repeats backwards.
pub(super) const ECHO_REVERSE: usize = 94;
/// Which modules sit in its loop (a bit each: Drift, Grit, Crush, Ambience, Loss).
pub(super) const ECHO_LOOP: usize = 95;
/// The drive's oversampling.
pub(super) const OVERSAMPLING: usize = 96;
/// The seed every random movement is drawn under.
pub(super) const SEED: usize = 97;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = SEED + 1;

/// ⛔ **Where each of Wavelyne Lo-Fi's live readings sits** (`StockDevice::readings`) — what each
/// module's own movement is doing now, the record's speed and the drift's head (TASK-654, its
/// face). ⚠ The levels in and out are the face bank's own, every shown device's.
pub mod face_reading {
    /// Surface's movement now, `-1.0 ..= 1.0` scaled by its Movement (0 while it does not move).
    pub const SURFACE: usize = 0;
    /// Drift's.
    pub const DRIFT: usize = 1;
    /// Grit's.
    pub const GRIT: usize = 2;
    /// Crush's.
    pub const CRUSH: usize = 3;
    /// Ambience's.
    pub const AMBIENCE: usize = 4;
    /// Loss's.
    pub const LOSS: usize = 5;
    /// The record's speed, `0.0 ..= 1.0` (below 1 while it stops or spins down).
    pub const PLATTER: usize = 6;
    /// Where the drift's read head sits now, `-1.0 ..= 1.0` of its range (0 while Drift is off):
    /// the wow and flutter as they happen.
    pub const HEAD: usize = 7;
}

/// ⛔ How often the controls are read, in frames of the device's own clock — never at a block's
/// edge — and the piece every module processes at once.
const TICK: usize = 64;

/// ⛔ **How far `Wavelyne Lo-Fi`'s drift can pull the signal** at each Drift Range, in seconds.
///
/// ⚠ It is also latency, for the same reason `Wavelyne Tape`'s is: the read head has to sit
/// back far enough to wander either way. Declared. ⚠ The first is the millisecond it always had.
const DRIFT_RANGES: [f64; 3] = [0.001, 0.008, 0.025];

/// The record speeds' platter rates against a capstan's 0.61 Hz wow: 33⅓, 45 and 78 rpm.
const RECORD_RATES: [f64; 3] = [0.556 / 0.61, 0.75 / 0.61, 1.3 / 0.61];

/// The slow drift's cycle when synced, in quarter notes (`Free` first).
const DRIFT_CYCLES: [f64; 6] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0];

/// ⛔ **The share of the transport's wobble that is its slow wow** — its first weight over the
/// sum of all four (`devices::Wobble`), so a shaped slow drift replaces it at the same depth.
const WOW_SHARE: f64 = 1.0 / 1.86;

/// The modules, by number: what the order and the echo's loop name.
const MODULE_DRIFT: u8 = 0;
/// Grit.
const MODULE_GRIT: u8 = 1;
/// Crush.
const MODULE_CRUSH: u8 = 2;
/// Ambience.
const MODULE_AMBIENCE: u8 = 3;
/// Loss.
const MODULE_LOSS: u8 = 4;

/// ⛔ **The order the five movable modules run in at the defaults** — the old order: the
/// transport, the groove's wear, the dropouts, the requantisation; the room after.
pub(crate) const DEFAULT_ORDER: [u8; 5] = [
    MODULE_DRIFT,
    MODULE_GRIT,
    MODULE_LOSS,
    MODULE_CRUSH,
    MODULE_AMBIENCE,
];

/// ⛔ **The ambience's network, fixed**: the first type's old size, so the default ambience
/// sounds as it did. No control moves it (Tail Stretch scales the decay and the damping only).
const AMBIENCE_SCALE: f64 = 0.45;

/// ⛔ **The 34 ambience types**: decay (× the Decay control), the tail's damping corner,
/// pre-delay added (ms), the bass's decay ratio, and the tail's level — in the registry's
/// `LO_FI_AMBIENCES` order. Ours, every one. ⛔ No size: each type's own network size was a
/// room-size control in effect (a live patent's claim 10; the owner, 2026-12-05: no live patent
/// in any app), so every type plays on the one network of [`AMBIENCE_SCALE`]. ⚠ The level keeps
/// each type as loud as it was: a tail's energy for a given decay goes as one over its lines'
/// length, so a type that ran on longer lines is taken down by `√(0.45 / its old size)` (the
/// preset gate found six presets 3.5–6.5 dB over their window without it).
const AMBIENCE_TYPES: [(f64, f64, f64, f64, f64); 34] = [
    (0.6, 9_000.0, 2.0, 1.0, 1.0000),
    (0.7, 7_000.0, 3.0, 1.1, 0.9045),
    (0.8, 11_000.0, 4.0, 1.0, 0.8660),
    (1.0, 10_000.0, 6.0, 1.0, core::f64::consts::FRAC_1_SQRT_2),
    (0.8, 6_000.0, 4.0, 1.2, 0.8018),
    (1.2, 14_000.0, 3.0, 0.9, 0.8660),
    (1.0, 13_000.0, 2.0, 0.9, 1.0607),
    (0.9, 10_000.0, 3.0, 1.0, 0.9487),
    (1.3, 8_000.0, 8.0, 1.2, core::f64::consts::FRAC_1_SQRT_2),
    (1.1, 4_500.0, 6.0, 1.4, 0.7500),
    (1.6, 9_000.0, 10.0, 1.0, 0.6396),
    (1.2, 7_500.0, 12.0, 1.0, 0.5883),
    (0.4, 5_000.0, 1.0, 1.0, 1.2247),
    (0.3, 6_000.0, 1.0, 0.9, 1.1339),
    (0.3, 4_000.0, 0.5, 1.0, 1.3416),
    (1.2, 8_000.0, 10.0, 1.0, 0.6124),
    (1.8, 7_000.0, 18.0, 1.1, 0.4743),
    (2.2, 6_000.0, 22.0, 1.2, 0.4160),
    (3.0, 5_000.0, 30.0, 1.3, 0.3873),
    (4.0, 4_500.0, 40.0, 1.4, 0.3536),
    (2.5, 7_000.0, 28.0, 1.2, 0.3873),
    (1.6, 8_000.0, 18.0, 1.1, 0.4743),
    (3.2, 6_500.0, 45.0, 1.2, 0.3441),
    (2.8, 5_500.0, 6.0, 1.0, 0.4330),
    (3.5, 3_500.0, 15.0, 1.5, 0.4009),
    (3.0, 9_000.0, 5.0, 0.8, 0.5303),
    (2.4, 12_000.0, 3.0, 0.7, 0.6708),
    (1.8, 15_000.0, 1.0, 0.6, 0.9487),
    (2.0, 6_000.0, 0.5, 0.8, 0.8018),
    (1.8, 16_000.0, 0.5, 0.9, 0.6708),
    (1.8, 5_000.0, 0.5, 1.1, 0.6708),
    (1.0, 4_000.0, 8.0, 1.3, 0.7500),
    (5.0, 8_000.0, 60.0, 1.0, 0.3586),
    (8.0, 10_000.0, 80.0, 1.0, 0.3354),
];

/// ⛔ The record player's decades: the band each passes, high-pass and low-pass corners (Hz).
const ERAS: [(f64, f64); 8] = [
    (0.0, 0.0),
    (200.0, 3_500.0),
    (150.0, 5_000.0),
    (80.0, 8_000.0),
    (50.0, 11_000.0),
    (30.0, 14_000.0),
    (25.0, 16_000.0),
    (20.0, 18_000.0),
];

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ Shared engines: the movement, the crusher, the tape stop
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **A SEEDED, SMOOTH RANDOM MOVEMENT** — each module's own, `-1.0 ..= 1.0`.
///
/// ▶ A fresh random target each period, eased into with a smoothstep, so it wanders rather
/// than steps. ⛔ Drawn from a stream of its own under the device's seed: the same seed is the
/// same movement, sample for sample, on every machine.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Movement {
    /// Its stream.
    dice: rng::Stream,
    /// Where it is coming from.
    from: f64,
    /// Where it is going.
    to: f64,
    /// How far between them, `0.0 .. 1.0`.
    travel: f64,
}

impl Movement {
    /// ⛔ A movement drawn under `seed` in `domain`.
    pub(crate) fn new(seed: u64, domain: &str) -> Self {
        let mut dice = rng::stream(seed, domain);
        let from = dice.bipolar();
        let to = dice.bipolar();
        Self {
            dice,
            from,
            to,
            travel: 0.0,
        }
    }

    /// ⛔ Where it is, without moving it on — the face's reading (TASK-654).
    pub(crate) fn now(&self) -> f64 {
        let eased = self.travel * self.travel * 2.0f64.mul_add(-self.travel, 3.0);
        eased.mul_add(self.to - self.from, self.from)
    }

    /// One sample on at `rate_hz` new targets a second, answering where it is.
    pub(crate) fn next(&mut self, rate_hz: f64, sample_rate: f64) -> f64 {
        self.travel += rate_hz / sample_rate.max(1.0);
        while self.travel >= 1.0 {
            self.travel -= 1.0;
            self.from = self.to;
            self.to = self.dice.bipolar();
        }
        let eased = self.travel * self.travel * 2.0f64.mul_add(-self.travel, 3.0);
        eased.mul_add(self.to - self.from, self.from)
    }
}

/// ⛔ **What one crush asks for.**
#[derive(Clone, Copy, Debug)]
pub(crate) struct CrushSettings {
    /// Bits, `2.0 ..= 24.0` (24 leaves the depth alone).
    pub(crate) bits: f64,
    /// The rate held to, in hertz (at or above the running rate, none).
    pub(crate) rate_hz: f64,
    /// The smoothing of the steps, `0.0 ..= 1.0`.
    pub(crate) smooth: f64,
    /// The drive into it, as a gain.
    pub(crate) drive: f64,
    /// The depth's law: plain, quiet-weighted, loud-weighted, pre-clipped, or the difference.
    pub(crate) bit_mode: usize,
    /// The rate's law: hold, by energy, decaying, or interpolated.
    pub(crate) rate_mode: usize,
}

/// ⛔⛔ **THE CRUSHER** — `Wavelyne Lo-Fi`'s Crush, and the one `Wavelyne Pitch Delay`'s bit
/// reducer and `Wavelyne Stutter`'s crush lane run (never a second).
///
/// ▶ Five laws for the depth — plain steps; finer near silence (a compander's); finer near full
/// scale; clipped before the steps; and the difference from the last output stepped — and four
/// for the rate — a plain hold; a hold that runs faster when the signal is loud; a hold that
/// decays toward silence; and a line between holds.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Crusher {
    /// What is being held, per side.
    held: [f64; CHANNELS],
    /// The hold before it, for the interpolated law.
    before: [f64; CHANNELS],
    /// The last output, per side, for the difference law and the smoothing.
    last: [f64; CHANNELS],
    /// How far through the hold it is.
    phase: f64,
    /// The input's level, for the energy law.
    level: f64,
}

/// The compander's curve for the quiet- and loud-weighted laws.
const COMPANDER: f64 = 64.0;

impl Crusher {
    /// ⛔ **`x` stepped to `bits`** by the law `mode`.
    pub(crate) fn step(x: f64, bits: f64, mode: usize, last: f64) -> f64 {
        if bits >= 24.0 {
            return x;
        }
        let steps = 2.0_f64.powf(bits.clamp(1.0, 24.0)) * 0.5;
        let plain = |value: f64| (value * steps).round() / steps;
        let spread = COMPANDER.ln_1p();
        match mode {
            1 => {
                let squeezed = (COMPANDER * x.abs()).ln_1p() / spread;
                let stepped = plain(squeezed.min(1.0));
                (stepped * spread).exp_m1() / COMPANDER * x.signum()
            }
            2 => {
                let stretched = (x.abs().min(1.0) * spread).exp_m1() / COMPANDER;
                let stepped = plain(stretched);
                (COMPANDER * stepped).ln_1p() / spread * x.signum()
            }
            3 => plain(x.clamp(-1.0, 1.0)),
            // ⚠ The difference from the last output, stepped on a grid four times coarser —
            // stepped on the same grid it would only be the plain law again.
            4 => {
                let coarse = (steps / 4.0).max(1.0);
                last + ((x - last) * coarse).round() / coarse
            }
            _ => plain(x),
        }
    }

    /// ⛔ **One frame through**, both sides. ⚠ Nothing it is not asked for runs.
    pub(crate) fn process(
        &mut self,
        x: [f64; CHANNELS],
        settings: &CrushSettings,
        sample_rate: f64,
    ) -> [f64; CHANNELS] {
        let driven = if (settings.drive - 1.0).abs() > 1e-12 {
            [
                (x[0] * settings.drive).tanh(),
                (x[1] * settings.drive).tanh(),
            ]
        } else {
            x
        };
        let holding = settings.rate_hz < sample_rate * 0.999;
        let mut out = driven;
        if holding {
            self.level = 0.999f64.mul_add(self.level, 0.001 * driven[0].abs().max(driven[1].abs()));
            let rate = if settings.rate_mode == 1 {
                settings.rate_hz * self.level.mul_add(6.0, 0.5).min(2.0)
            } else {
                settings.rate_hz
            };
            self.phase += rate / sample_rate;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
                self.before = self.held;
                self.held = driven;
            } else if settings.rate_mode == 2 {
                self.held = [self.held[0] * 0.997, self.held[1] * 0.997];
            }
            out = if settings.rate_mode == 3 {
                [
                    self.phase
                        .mul_add(self.held[0] - self.before[0], self.before[0]),
                    self.phase
                        .mul_add(self.held[1] - self.before[1], self.before[1]),
                ]
            } else {
                self.held
            };
        }
        for (side, sample) in out.iter_mut().enumerate() {
            *sample = Self::step(*sample, settings.bits, settings.bit_mode, self.last[side]);
            if settings.smooth > 0.0 {
                let keep = settings.smooth.clamp(0.0, 0.98);
                *sample = keep.mul_add(self.last[side] - *sample, *sample);
            }
            self.last[side] = *sample;
        }
        out
    }

    /// Silence.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// ⛔⛔ **A TRANSPORT READ AT ITS OWN SPEED** — the record stop's spin-down and spin-up here,
/// and `Wavelyne Stutter`'s tape-stop lane (one engine). ▶ The read falls behind the write head
/// by `1 − speed` a sample, so slowing to a stop drops the pitch to nothing; a stopped
/// transport is silent (the level follows the speed, as a stylus's does).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TapeStop {
    /// How far behind the head it reads.
    behind: f64,
}

impl TapeStop {
    /// ⛔ One sample at `speed` (`0.0 ..= 4.0`) from `line`, its level following the speed.
    pub(crate) fn read(&mut self, line: &DelayLine, speed: f64) -> f64 {
        let speed = speed.clamp(0.0, 4.0);
        self.behind = (self.behind + 1.0 - speed).clamp(0.0, line.max_delay() - 4.0);
        line.read(self.behind + 2.0) * speed.min(1.0).sqrt()
    }

    /// Back to the head.
    pub(crate) const fn home(&mut self) {
        self.behind = 0.0;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The modules
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ What the controls ask of the modules, read once a tick.
#[derive(Clone, Copy, Debug, Default)]
struct Settings {
    /// The global amount.
    amount: f64,
    /// Each module's power and amount (Surface, Drift, Grit, Crush, Ambience, Loss), the
    /// global amount applied.
    module: [(bool, f64); 6],
    /// Each module's movement.
    movement: [f64; 6],
    // — Drift —
    /// Wow and flutter.
    wow: f64,
    /// Flutter.
    flutter: f64,
    /// The medium's rate.
    rate_scale: f64,
    /// The drift's depth, in samples.
    drift_depth: f64,
    /// The read head's centre.
    centre: f64,
    /// Decorrelation.
    stereo: f64,
    /// The drift's mix.
    drift_mix: f64,
    /// The synced cycle, in quarter notes.
    drift_cycle: f64,
    /// Sine to square.
    drift_shape: f64,
    /// The warp.
    drift_warp: f64,
    /// The phase between the sides.
    drift_spread: f64,
    /// Whether the slow drift is shaped rather than the transport's own.
    shaped: bool,
    // — Grit —
    /// The drive's law.
    grit_type: usize,
    /// The drive, in decibels.
    grit_drive: f64,
    /// The overload.
    overload: f64,
    /// The focus band.
    grit_band: (f64, f64),
    /// Cut outside it.
    grit_cut: bool,
    // — Crush —
    /// Bits.
    bits: f64,
    /// Dithered.
    dithering: bool,
    /// The held rate.
    crush_rate: f64,
    /// Smoothing.
    crush_smooth: f64,
    /// The focus band.
    crush_band: (f64, f64),
    /// Cut outside it.
    crush_cut: bool,
    /// The cut-out.
    cut_out: f64,
    /// The drive, in decibels.
    crush_drive: f64,
    // — Ambience —
    /// The type's numbers.
    ambience: (f64, f64, f64, f64, f64),
    /// The decay, in seconds.
    decay: f64,
    /// The pre-delay, in samples.
    pre_delay: f64,
    /// Focus.
    focus: f64,
    /// Width.
    ambience_width: f64,
    /// Pan.
    ambience_pan: f64,
    /// Stretch.
    stretch: f64,
    /// Duck.
    ambience_duck: f64,
    // — Loss —
    /// Dropouts a sample.
    chance: f64,
    /// Whether a dropout mutes.
    mutes: bool,
    /// Wander.
    wander: f64,
    /// Level flutter.
    level_flutter: f64,
    /// Independent sides.
    independent: bool,
    /// The codec.
    codec: f64,
}

/// ⛔ The modules' state — one set in the chain, and another in the echo's loop.
struct Modules {
    /// Drift's line, per side.
    lines: Vec<DelayLine>,
    /// ⛔ The transport's wobble — ONE for both sides (a wobble is the tape moving under both).
    wobble: Wobble,
    /// The decorrelated right side's.
    wobble_right: Wobble,
    /// ⛔ Where the drift's read head last sat, `-1.0 ..= 1.0` of its range — the face's reading.
    head: f64,
    /// The shaped slow drift's phase, in cycles.
    slow_phase: f64,
    /// The groove's wear, per side.
    groove: [Svf; CHANNELS],
    /// Grit's shapers, per side.
    shapers: [Shaper; CHANNELS],
    /// Grit's focus band: its low and high splits, per side.
    grit_split: [[LinkwitzRiley; 2]; CHANNELS],
    /// Grit's choke follower.
    choke: Follower,
    /// Grit's oversamplers, per side.
    oversamplers: Vec<Oversampler>,
    /// What the oversampler delays the bands Grit leaves alone by, per side.
    band_delay: Vec<DryPath>,
    /// ⛔ The defect map's stream. Seeded, never from a clock.
    defects: rng::Stream,
    /// How many samples the current dropout has left.
    dropout: f64,
    /// How deep it is.
    dropout_depth: f64,
    /// The dither's stream.
    dither: rng::Stream,
    /// The crusher.
    crusher: Crusher,
    /// Crush's focus band splits, per side.
    crush_split: [[LinkwitzRiley; 2]; CHANNELS],
    /// The cut-out's follower.
    battery: Follower,
    /// The cut-out's stream.
    cut_dice: rng::Stream,
    /// How long the current cut-out has left.
    cutting: f64,
    /// The cut-out's gain, smoothed.
    cut_gain: f64,
    /// The network.
    fdn: Option<Fdn>,
    /// The pre-delay, per side.
    pre: Vec<DelayLine>,
    /// The tail's resonance, per side.
    resonance: [Svf; CHANNELS],
    /// The tail's ducking follower.
    tail_duck: Follower,
    /// The network's modulation phase.
    tail_phase: f64,
    /// Wander, per side.
    wander: [Movement; CHANNELS],
    /// Level flutter's phase, per side.
    flutter_phase: [f64; CHANNELS],
    /// The codec's packet clock.
    packet: f64,
    /// The codec's stream.
    codec_dice: rng::Stream,
    /// The last packet, per side, for a repeat.
    packet_store: Vec<Vec<f64>>,
    /// Where in the packet store it is.
    packet_at: usize,
    /// Whether this packet repeats the last, freezes, or plays.
    packet_mode: u8,
    /// How many packets have been repeated or frozen — a reading for the tests and the face.
    lost_packets: u32,
    /// The codec's band limit and resonance, per side.
    codec_filter: [[Svf; 2]; CHANNELS],
    /// Crush's smoothed output, per side.
    crush_last: [f64; CHANNELS],
    /// The bias the drive's shapers were last primed at.
    primed_bias: f64,
    /// Each module's movement.
    movements: [Movement; 6],
    /// Whether these are the echo loop's (their streams are named apart).
    looped: bool,
    /// ⛔ Whether anything has gone through lately, frame by frame of this piece — the dither
    /// rides on it as it always did, so silence in is silence out.
    alive: [bool; TICK],
}

/// A fresh focus split pair: the band's low and high edges.
fn focus_split() -> [LinkwitzRiley; 2] {
    [
        LinkwitzRiley::new(200.0, 2, 48_000.0),
        LinkwitzRiley::new(4_000.0, 2, 48_000.0),
    ]
}

impl Modules {
    /// A set drawn under `seed`. ⛔ Off the audio thread (the focus splits allocate).
    fn new(seed: u64, looped: bool) -> Self {
        let mut modules = Self {
            lines: Vec::new(),
            wobble: Wobble::default(),
            wobble_right: Wobble::turned(0.37),
            head: 0.0,
            slow_phase: 0.0,
            groove: [Svf::default(); CHANNELS],
            shapers: [Shaper::new(Curve::Tanh); CHANNELS],
            grit_split: [focus_split(), focus_split()],
            choke: Follower::new(Detection::Peak, 0.002, 0.08, 48_000.0),
            oversamplers: Vec::new(),
            band_delay: Vec::new(),
            defects: rng::stream(seed, "fx/wear/defect"),
            dropout: 0.0,
            dropout_depth: 1.0,
            dither: rng::stream(seed, "fx/wear/dither"),
            crusher: Crusher::default(),
            crush_split: [focus_split(), focus_split()],
            battery: Follower::new(Detection::Peak, 0.001, 0.03, 48_000.0),
            cut_dice: rng::stream(seed, "fx/wear/cutout"),
            cutting: 0.0,
            cut_gain: 1.0,
            fdn: None,
            pre: Vec::new(),
            resonance: [Svf::default(); CHANNELS],
            tail_duck: Follower::new(Detection::Peak, 0.01, 0.25, 48_000.0),
            tail_phase: 0.0,
            wander: [Movement::new(seed, "fx/wear/wander/l"); CHANNELS],
            flutter_phase: [0.0, 0.31],
            packet: 0.0,
            codec_dice: rng::stream(seed, "fx/wear/codec"),
            packet_store: Vec::new(),
            packet_at: 0,
            packet_mode: 0,
            lost_packets: 0,
            codec_filter: [[Svf::default(); 2]; CHANNELS],
            crush_last: [0.0; CHANNELS],
            primed_bias: f64::NAN,
            movements: [Movement::new(seed, "fx/wear/move/surface"); 6],
            looped,
            alive: [false; TICK],
        };
        modules.reseed(seed);
        modules
    }

    /// ⛔ **Every stream under `seed`**, back to its start. ⚠ The chain's keep the names they
    /// always had, so it draws what it always drew; the echo loop's are named apart.
    fn reseed(&mut self, seed: u64) {
        let name = |plain: &'static str, loop_name: &'static str| {
            if self.looped {
                loop_name
            } else {
                plain
            }
        };
        self.defects = rng::stream(seed, name("fx/wear/defect", "fx/wear/loop/defect"));
        self.dither = rng::stream(seed, name("fx/wear/dither", "fx/wear/loop/dither"));
        self.cut_dice = rng::stream(seed, name("fx/wear/cutout", "fx/wear/loop/cutout"));
        self.codec_dice = rng::stream(seed, name("fx/wear/codec", "fx/wear/loop/codec"));
        self.wander = [
            Movement::new(seed, name("fx/wear/wander/l", "fx/wear/loop/wander/l")),
            Movement::new(seed, name("fx/wear/wander/r", "fx/wear/loop/wander/r")),
        ];
        self.movements = [
            Movement::new(
                seed,
                name("fx/wear/move/surface", "fx/wear/loop/move/surface"),
            ),
            Movement::new(seed, name("fx/wear/move/drift", "fx/wear/loop/move/drift")),
            Movement::new(seed, name("fx/wear/move/grit", "fx/wear/loop/move/grit")),
            Movement::new(seed, name("fx/wear/move/crush", "fx/wear/loop/move/crush")),
            Movement::new(
                seed,
                name("fx/wear/move/ambience", "fx/wear/loop/move/ambience"),
            ),
            Movement::new(seed, name("fx/wear/move/loss", "fx/wear/loop/move/loss")),
        ];
    }

    /// ⛔ Sized for `sample_rate` — off the audio thread.
    fn prepare(&mut self, sample_rate: f64, oversampling: usize) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (DRIFT_RANGES[2] * 2.0 * sample_rate) as usize + 64;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.fdn = Some(Fdn::at_scale(sample_rate, AMBIENCE_SCALE));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pre = (0.3 * sample_rate) as usize + 8;
        self.pre = (0..CHANNELS).map(|_| DelayLine::new(pre)).collect();
        self.oversample(oversampling);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let packet = (0.02 * sample_rate) as usize + 2;
        self.packet_store = (0..CHANNELS).map(|_| vec![0.0; packet]).collect();
        self.choke = Follower::new(Detection::Peak, 0.002, 0.08, sample_rate);
        self.battery = Follower::new(Detection::Peak, 0.001, 0.03, sample_rate);
        self.tail_duck = Follower::new(Detection::Peak, 0.01, 0.25, sample_rate);
    }

    /// ⛔ The drive's oversamplers at `factor`, and the delays that line the rest up with them
    /// (two a side: the bands the drive leaves alone, and the module's dry). Off the audio
    /// thread.
    fn oversample(&mut self, factor: usize) {
        self.oversamplers = (0..CHANNELS)
            .map(|_| Oversampler::new(factor, TICK))
            .collect();
        self.band_delay = (0..CHANNELS * 2).map(|_| DryPath::delayed(64)).collect();
    }

    /// ⛔ **Silence, every stream back to its start.** ⚠ The audio thread may call it (a stop):
    /// it empties what it has and allocates nothing.
    fn reset(&mut self, seed: u64) {
        self.reseed(seed);
        for line in self.lines.iter_mut().chain(self.pre.iter_mut()) {
            line.reset();
        }
        if let Some(fdn) = &mut self.fdn {
            fdn.reset();
        }
        for filter in self.groove.iter_mut().chain(&mut self.resonance) {
            filter.reset();
        }
        for pair in &mut self.codec_filter {
            for filter in pair {
                filter.reset();
            }
        }
        for splits in self
            .grit_split
            .iter_mut()
            .chain(self.crush_split.iter_mut())
        {
            for split in splits {
                split.reset();
            }
        }
        for shaper in &mut self.shapers {
            shaper.reset();
        }
        for oversampler in &mut self.oversamplers {
            oversampler.reset();
        }
        for delay in &mut self.band_delay {
            delay.reset();
        }
        for store in &mut self.packet_store {
            store.fill(0.0);
        }
        self.wobble.reset();
        self.wobble_right = Wobble::turned(0.37);
        self.slow_phase = 0.0;
        self.choke.reset();
        self.battery.reset();
        self.tail_duck.reset();
        self.tail_phase = 0.0;
        self.dropout = 0.0;
        self.dropout_depth = 1.0;
        self.crusher.reset();
        self.cutting = 0.0;
        self.cut_gain = 1.0;
        self.flutter_phase = [0.0, 0.31];
        self.packet = 0.0;
        self.packet_at = 0;
        self.packet_mode = 0;
        self.lost_packets = 0;
        self.crush_last = [0.0; CHANNELS];
        self.primed_bias = f64::NAN;
    }

    /// ⛔ **The modules in `order` over one piece**, the ones `only` names (all, in the chain),
    /// the piece starting `beats` quarter notes into the song.
    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        s: &Settings,
        order: &[u8; 5],
        only: u8,
        beats: (f64, f64),
        sample_rate: f64,
    ) {
        for module in order {
            if only & (1 << module) == 0 {
                continue;
            }
            match *module {
                MODULE_DRIFT => self.drift(left, right, s, beats, sample_rate),
                MODULE_GRIT => self.grit(left, right, s, sample_rate),
                MODULE_CRUSH => self.crush(left, right, s, sample_rate),
                MODULE_AMBIENCE => self.ambience(left, right, s, sample_rate),
                _ => self.loss(left, right, s, sample_rate),
            }
        }
    }

    /// ⛔ **Drift** — the transport. ⚠ Off, the line is still read at its centre, so the
    /// latency never moves with the power switch. `beats` is where the piece starts and how far
    /// a sample moves, in quarter notes.
    fn drift(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        s: &Settings,
        beats: (f64, f64),
        rate: f64,
    ) {
        let (on, amount) = s.module[1];
        let movement = s.movement[1];
        let (mut beats, per_sample) = beats;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let dry = [*l, *r];
            self.lines[0].write(dry[0]);
            self.lines[1].write(dry[1]);
            if !on || amount <= 0.0 {
                self.head = 0.0;
                *l = self.lines[0].read(s.centre.max(1.0));
                *r = self.lines[1].read(s.centre.max(1.0));
                continue;
            }
            let moved = if movement > 0.0 {
                self.movements[1].next(0.3, rate) * movement
            } else {
                0.0
            };
            let speed = s.rate_scale * (moved * 0.5).exp2();
            let depth_scale = if (amount - 1.0).abs() > 0.0 || moved != 0.0 {
                amount * (1.0 + moved * 0.5)
            } else {
                1.0
            };
            let (wow, flutter) = if (depth_scale - 1.0).abs() > 0.0 {
                (s.wow * depth_scale, s.flutter * depth_scale)
            } else {
                (s.wow, s.flutter)
            };
            // ⚠ Once a frame, for both channels, at the medium's own speed.
            let mut flutter_left = 0.0;
            let mut wander = if s.shaped {
                flutter_left = self.wobble.advance_scaled(0.0, flutter, rate, speed);
                let slow = self.shaped_slow(s, beats, 0.0);
                wow.mul_add(WOW_SHARE * slow, flutter_left)
            } else {
                self.wobble.advance_scaled(wow, flutter, rate, speed)
            };
            let mut wander_right = wander;
            if s.stereo > 0.0 {
                // ⚠ Stereo blends in the right side's own, decorrelated transport.
                let other = if s.shaped {
                    let flutter_only = self.wobble_right.advance_scaled(0.0, flutter, rate, speed);
                    let slow = self.shaped_slow(s, beats, s.drift_spread * 0.5);
                    wow.mul_add(WOW_SHARE * slow, flutter_only)
                } else {
                    self.wobble_right.advance_scaled(wow, flutter, rate, speed)
                };
                wander_right = s.stereo.mul_add(other - wander, wander);
            } else if s.shaped && s.drift_spread > 0.0 {
                // ⚠ Spread alone moves the right side's slow wave round its cycle.
                let slow = self.shaped_slow(s, beats, s.drift_spread * 0.5);
                wander_right = wow.mul_add(WOW_SHARE * slow, flutter_left);
            }
            if s.shaped {
                self.slow_phase = (self.slow_phase + 0.61 * speed / rate).rem_euclid(1.0);
            }
            beats += per_sample;
            wander = wander.clamp(-1.0, 1.0);
            self.head = wander;
            let heads = [
                wander.mul_add(s.drift_depth, s.centre).max(1.0),
                wander_right
                    .clamp(-1.0, 1.0)
                    .mul_add(s.drift_depth, s.centre)
                    .max(1.0),
            ];
            let mut wet = [self.lines[0].read(heads[0]), self.lines[1].read(heads[1])];
            if s.drift_mix < 1.0 {
                for (side, sample) in wet.iter_mut().enumerate() {
                    let steady = self.lines[side].read(s.centre.max(1.0));
                    *sample = s.drift_mix.mul_add(*sample - steady, steady);
                }
            }
            *l = wet[0];
            *r = wet[1];
        }
    }

    /// The shaped slow drift: a sine morphed toward a square, its phase warped, synced or free,
    /// `offset` of a turn on.
    fn shaped_slow(&self, s: &Settings, beats: f64, offset: f64) -> f64 {
        let phase = if s.drift_cycle > 0.0 {
            (beats / s.drift_cycle + offset).rem_euclid(1.0)
        } else {
            (self.slow_phase + offset).rem_euclid(1.0)
        };
        let warped = if s.drift_warp > 0.0 {
            phase.powf(3.0f64.mul_add(s.drift_warp, 1.0))
        } else if s.drift_warp < 0.0 {
            1.0 - (1.0 - phase).powf(3.0f64.mul_add(-s.drift_warp, 1.0))
        } else {
            phase
        };
        let sine = (core::f64::consts::TAU * warped).sin();
        if s.drift_shape > 0.0 {
            let hardness = 20.0f64.mul_add(s.drift_shape, 1.0);
            (hardness * sine).tanh() / hardness.tanh()
        } else {
            sine
        }
    }

    /// ⛔ How late the drive's oversampler makes the module, in whole samples (none at 1×).
    fn grit_late(&self) -> usize {
        let late = self
            .oversamplers
            .first()
            .filter(|oversampler| oversampler.factor() > 1)
            .map_or(0.0, Oversampler::latency_samples);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = late.round().max(0.0) as usize;
        whole
    }

    /// ⛔ **Grit** — the groove's wear (the old corner, the old filter), then the drive: seven
    /// characters, an overload that chokes, a focus band (the rest passed clean or cut), ADAA
    /// shapers and, when asked, the oversampler. ⚠ Oversampled, the module is late by the
    /// oversampler whether it is driving or not — and whether it is on — so the latency the
    /// device declares never moves with a knob.
    // ⚠ `channel` indexes the shapers, the bands, the oversamplers and the band delays together.
    #[allow(clippy::too_many_lines, clippy::needless_range_loop)]
    fn grit(&mut self, left: &mut [f64], right: &mut [f64], s: &Settings, rate: f64) {
        let (on, amount) = s.module[2];
        let late = self.grit_late();
        let frames = left.len();
        if !on || amount <= 0.0 {
            if late > 0 {
                for channel in 0..CHANNELS {
                    let lane: &mut [f64] = if channel == 0 { left } else { right };
                    let delay = &mut self.band_delay[CHANNELS + channel];
                    delay.set_delay(late);
                    for sample in lane.iter_mut() {
                        *sample = delay.tick(*sample);
                    }
                }
            }
            return;
        }
        for channel in 0..CHANNELS {
            let lane: &mut [f64] = if channel == 0 { left } else { right };
            for sample in lane.iter_mut() {
                *sample = self.groove[channel].process(*sample);
            }
        }
        let driving = s.grit_drive > 0.0 || s.overload > 0.0 || s.movement[2] > 0.0;
        if !driving && late == 0 {
            return;
        }
        let focused = driving && (s.grit_band.0 > 20.5 || s.grit_band.1 < 19_999.0);
        let mut others = [[0.0; TICK]; CHANNELS];
        let mut band = [[0.0; TICK]; CHANNELS];
        let mut dry = [[0.0; TICK]; CHANNELS];
        for channel in 0..CHANNELS {
            let lane: &[f64] = if channel == 0 { left } else { right };
            for (at, sample) in lane.iter().enumerate() {
                dry[channel][at] = *sample;
                if focused {
                    let (below, rest) = self.grit_split[channel][0].split(*sample);
                    let (middle, above) = self.grit_split[channel][1].split(rest);
                    band[channel][at] = middle;
                    others[channel][at] = if s.grit_cut { 0.0 } else { below + above };
                } else {
                    band[channel][at] = *sample;
                }
            }
        }
        let (curve, bias) = match s.grit_type {
            1 => (Curve::HardClip, 0.0),
            2 => (Curve::Arctan, 0.25),
            3 => (Curve::Cubic, 0.0),
            4 => (Curve::Tanh, 0.12),
            5 => (Curve::Cubic, 0.08),
            6 => (Curve::Fold, 0.0),
            _ => (Curve::Tanh, 0.0),
        };
        let mut drive_db = s.overload.mul_add(18.0, s.grit_drive);
        if s.movement[2] > 0.0 {
            let moved = self.movements[2].next(0.5, rate);
            drive_db = (moved * s.movement[2]).mul_add(12.0, drive_db).max(0.0);
        }
        let gain = level::from_db(drive_db);
        let makeup = 1.0 / gain.sqrt();
        let overload = s.overload;
        // ⚠ A bias moves the shaper's resting point: it is primed there, and the resting value
        // taken off again, so silence in is silence out.
        let resting = if bias == 0.0 {
            0.0
        } else {
            curve.evaluate(bias)
        };
        let reprime = self.primed_bias.to_bits() != bias.to_bits();
        for channel in 0..CHANNELS {
            self.shapers[channel].set_curve(curve);
            if reprime {
                self.shapers[channel].prime(bias);
            }
            let shaper = &mut self.shapers[channel];
            let choke = &mut self.choke;
            let lane = &mut band[channel][..frames];
            let kernel = |piece: &mut [f64]| {
                if !driving {
                    return;
                }
                for sample in piece.iter_mut() {
                    let pushed = sample.mul_add(gain, bias);
                    let mut shaped = (shaper.process(pushed) - resting) * makeup;
                    if overload > 0.0 {
                        let held = choke.process(shaped.abs());
                        shaped /= (overload * 4.0).mul_add(held, 1.0);
                    }
                    *sample = shaped;
                }
            };
            if let Some(oversampler) = self.oversamplers.get_mut(channel) {
                let _ = oversampler.run(lane, kernel);
            }
        }
        self.primed_bias = bias;
        for channel in 0..CHANNELS {
            let lane: &mut [f64] = if channel == 0 { left } else { right };
            for (at, sample) in lane.iter_mut().enumerate() {
                let (rest, original) = if late > 0 {
                    let (first, second) = self.band_delay.split_at_mut(CHANNELS);
                    first[channel].set_delay(late);
                    second[channel].set_delay(late);
                    (
                        first[channel].tick(others[channel][at]),
                        second[channel].tick(dry[channel][at]),
                    )
                } else {
                    (others[channel][at], dry[channel][at])
                };
                let wet = band[channel][at] + rest;
                *sample = if (amount - 1.0).abs() > 0.0 {
                    amount.mul_add(wet - original, original)
                } else {
                    wet
                };
            }
        }
    }

    /// ⛔ **Loss** — the dropouts (the old defect map, the old stream), the slow wander, the
    /// level flutter, and the codec.
    fn loss(&mut self, left: &mut [f64], right: &mut [f64], s: &Settings, rate: f64) {
        let (on, amount) = s.module[5];
        if !on || amount <= 0.0 {
            return;
        }
        let movement = s.movement[5];
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let moved = if movement > 0.0 {
                self.movements[5].next(0.6, rate) * movement
            } else {
                0.0
            };
            let chance = if moved != 0.0 {
                s.chance * (1.0 + moved)
            } else {
                s.chance
            };
            // ⛔ **One defect map for both channels.** A dropout is the tape lifting off the
            // head, and it lifts off both. ⛔ A Poisson process, one draw per sample.
            if self.dropout > 0.0 {
                self.dropout -= 1.0;
            } else if chance > 0.0 && self.defects.unit() < chance {
                // ⚠ 3 to 40 ms, which is § 2's range.
                let length = self.defects.range(3.0, 40.0) / 1_000.0 * rate;
                self.dropout = length;
                let depth = self.defects.range(0.05, 0.6);
                // ⚠ A converter does not lift off a head: a dropout is a mute.
                self.dropout_depth = if s.mutes { 0.0 } else { depth };
            } else {
                self.dropout_depth = 1.0;
            }
            let mut gap = if self.dropout > 0.0 {
                self.dropout_depth
            } else {
                1.0
            };
            if (amount - 1.0).abs() > 0.0 {
                gap = amount.mul_add(gap - 1.0, 1.0);
            }
            *l *= gap;
            *r *= gap;
            if s.wander > 0.0 || s.level_flutter > 0.0 {
                let wander_depth = (s.wander * amount * (1.0 + moved * 0.5)).clamp(0.0, 1.0);
                let left_wander = self.wander[0].next(0.25, rate);
                let right_wander = if s.independent {
                    self.wander[1].next(0.25, rate)
                } else {
                    left_wander
                };
                let mut gains = [
                    level::from_db(-12.0 * wander_depth * (0.5 + 0.5 * left_wander)),
                    level::from_db(-12.0 * wander_depth * (0.5 + 0.5 * right_wander)),
                ];
                if s.level_flutter > 0.0 {
                    for (side, gain) in gains.iter_mut().enumerate() {
                        let phase = if s.independent || side == 0 {
                            self.flutter_phase[side]
                        } else {
                            self.flutter_phase[0]
                        };
                        let wobble = (core::f64::consts::TAU * phase).sin();
                        *gain *= 1.0 - s.level_flutter * amount * 0.25 * (0.5 + 0.5 * wobble);
                    }
                    self.flutter_phase[0] = (self.flutter_phase[0] + 6.3 / rate).rem_euclid(1.0);
                    self.flutter_phase[1] = (self.flutter_phase[1] + 7.1 / rate).rem_euclid(1.0);
                }
                *l *= gains[0];
                *r *= gains[1];
            }
            if s.codec > 0.0 {
                let codec = s.codec * amount;
                self.codec_frame(l, r, codec, rate);
            }
        }
    }

    /// ⛔ **The codec's smear, one frame**: twenty-millisecond packets, each with its own band
    /// limit and a resonance that jumps from packet to packet (the formant shift a starved
    /// codec makes), some repeated or frozen whole (its packet dropouts), and the blur of a
    /// smear over the band.
    fn codec_frame(&mut self, left: &mut f64, right: &mut f64, codec: f64, rate: f64) {
        let packet_len = self.packet_store.first().map_or(0, Vec::len);
        if packet_len == 0 {
            return;
        }
        if self.packet_at >= packet_len - 1 || self.packet == 0.0 {
            self.packet_at = 0;
            self.packet = 1.0;
            let draw = self.codec_dice.unit();
            self.packet_mode = if draw < codec * 0.25 {
                1
            } else if draw < codec * 0.35 {
                2
            } else {
                0
            };
            if self.packet_mode != 0 {
                self.lost_packets = self.lost_packets.saturating_add(1);
            }
            let band = 16_000.0 * (1.0 - codec * 0.75 * self.codec_dice.unit());
            let formant = 600.0 * (self.codec_dice.unit() * 3.0).exp2();
            for filters in &mut self.codec_filter {
                filters[0].set(
                    Band::low_pass(band.clamp(1_500.0, rate * 0.45), FLAT_Q),
                    rate,
                );
                filters[1].set(Band::bell(formant, 4.0, 9.0 * codec), rate);
            }
        }
        let at = self.packet_at;
        let mut frame = [*left, *right];
        for (side, sample) in frame.iter_mut().enumerate() {
            let store = &mut self.packet_store[side];
            // ⚠ A repeat plays the last packet again; a freeze loops its first few
            // milliseconds, the buzz of a stuck decoder.
            match self.packet_mode {
                1 => *sample = store[at],
                2 => *sample = store[at % 96],
                _ => store[at] = *sample,
            }
            let banded = self.codec_filter[side][0].process(*sample);
            let coloured = self.codec_filter[side][1].process(banded);
            *sample = codec.mul_add(coloured - *sample, *sample);
        }
        self.packet_at += 1;
        *left = frame[0];
        *right = frame[1];
    }

    /// ⛔ **Crush** — the drive, the held rate and the requantisation (the old code, dither
    /// BEFORE the round), the smoothing, the focus band, the cut-out.
    fn crush(&mut self, left: &mut [f64], right: &mut [f64], s: &Settings, rate: f64) {
        let (on, amount) = s.module[3];
        if !on || amount <= 0.0 {
            return;
        }
        let moved_any = s.movement[3] > 0.0;
        let steps = 2.0_f64.powf(s.bits.clamp(2.0, 24.0)) * 0.5;
        let focused = s.crush_band.0 > 20.5 || s.crush_band.1 < 19_999.0;
        let reshaping =
            s.crush_rate < rate * 0.999 || s.crush_smooth > 0.0 || s.crush_drive > 0.0 || moved_any;
        for (frame, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let alive = self.alive.get(frame).copied().unwrap_or(false);
            let dry = [*l, *r];
            let mut parts = [[0.0; 3]; CHANNELS];
            let mut signal = dry;
            if focused {
                for (side, sample) in signal.iter_mut().enumerate() {
                    let (below, rest) = self.crush_split[side][0].split(*sample);
                    let (middle, above) = self.crush_split[side][1].split(rest);
                    parts[side] = [below, middle, above];
                    *sample = middle;
                }
            }
            if reshaping {
                let moved = if moved_any {
                    self.movements[3].next(0.4, rate) * s.movement[3]
                } else {
                    0.0
                };
                let settings = CrushSettings {
                    bits: 24.0,
                    rate_hz: s.crush_rate * (moved * 2.0).exp2(),
                    smooth: 0.0,
                    drive: level::from_db(s.crush_drive),
                    bit_mode: 0,
                    rate_mode: 0,
                };
                signal = self.crusher.process(signal, &settings, rate);
            }
            // ⛔ **Requantisation, with the dither BEFORE the round** — the old code, the dither
            // riding on the input's activity as it always did.
            for sample in &mut signal {
                if s.bits < 24.0 {
                    let offset = if s.dithering && alive {
                        (self.dither.unit() + self.dither.unit() - 1.0) / steps
                    } else {
                        0.0
                    };
                    *sample = ((*sample + offset) * steps).round() / steps;
                }
            }
            if s.crush_smooth > 0.0 {
                let keep = (s.crush_smooth * 0.95).clamp(0.0, 0.95);
                for (side, sample) in signal.iter_mut().enumerate() {
                    // ⛔ Flushed — see [`flush_denormal`]. ▶ Once the requantiser rounded a dying
                    // tail to exact zero this decayed by `keep` a sample through the subnormals
                    // and, at a `keep` over one half, stuck on the smallest for good: every
                    // sample after a smoothed crush at ten bits or fewer cost a subnormal's price
                    // (TASK-653's fault).
                    *sample =
                        flush_denormal(keep.mul_add(self.crush_last[side] - *sample, *sample));
                    self.crush_last[side] = *sample;
                }
            }
            if focused {
                for (side, sample) in signal.iter_mut().enumerate() {
                    *sample = if s.crush_cut {
                        *sample
                    } else {
                        parts[side][0] + *sample + parts[side][2]
                    };
                }
            }
            if s.cut_out > 0.0 {
                let held = self.battery.process(dry[0].abs().max(dry[1].abs()));
                if self.cutting > 0.0 {
                    self.cutting -= 1.0;
                } else if self.cut_dice.unit() < s.cut_out * 0.0004 {
                    self.cutting = self.cut_dice.range(0.005, 0.06) * rate;
                }
                let choked = held < s.cut_out * s.cut_out * 0.3 || self.cutting > 0.0;
                let target = if choked { 0.0 } else { 1.0 };
                // ⛔ Flushed the same way: closing, it fell to the smallest subnormal and stayed.
                self.cut_gain = flush_denormal(0.995f64.mul_add(self.cut_gain - target, target));
                for sample in &mut signal {
                    *sample *= self.cut_gain;
                }
            }
            if (amount - 1.0).abs() > 0.0 {
                signal = [
                    amount.mul_add(signal[0] - dry[0], dry[0]),
                    amount.mul_add(signal[1] - dry[1], dry[1]),
                ];
            }
            *l = signal[0];
            *r = signal[1];
        }
    }

    /// ⛔ **Ambience** — a room or a tail on the crate's one network.
    fn ambience(&mut self, left: &mut [f64], right: &mut [f64], s: &Settings, rate: f64) {
        let (on, amount) = s.module[4];
        if !on || amount <= 0.0 {
            return;
        }
        let Some(fdn) = self.fdn.as_mut() else {
            return;
        };
        let (decay_scale, damping, pre_ms, low_ratio, level) = s.ambience;
        let stretch = (s.stretch).exp2();
        // ⚠ Tail Stretch lengthened the lines by its square root too; its loudness is kept the
        // same way as a type's (`AMBIENCE_TYPES`).
        let level = level / stretch.sqrt().sqrt();
        let mut decay = s.decay * decay_scale * stretch;
        if s.movement[4] > 0.0 {
            let moved = self.movements[4].next(0.2, rate) * s.movement[4];
            decay *= (moved * 0.7).exp2();
        }
        fdn.set_decay(decay, rate);
        let corner = damping * (1.0 - s.focus * 0.6) / stretch.sqrt();
        fdn.set_damping(corner.clamp(500.0, rate * 0.44), rate);
        fdn.set_low_decay(low_ratio, 250.0, rate);
        for filter in &mut self.resonance {
            filter.set(
                Band::bell(1_200.0 / stretch.sqrt(), 1.5, 9.0 * (s.focus - 0.5)),
                rate,
            );
        }
        let pre = (s.pre_delay + pre_ms / 1_000.0 * rate).max(1.0);
        let (pan_left, pan_right) = level::balance_gains(s.ambience_pan);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let dry = [*l, *r];
            self.pre[0].write(dry[0]);
            self.pre[1].write(dry[1]);
            let fed = [self.pre[0].read(pre), self.pre[1].read(pre)];
            self.tail_phase = (self.tail_phase + 0.7 / rate).rem_euclid(1.0);
            let tail = fdn.process(fed, 2.0, self.tail_phase);
            let tail = [tail[0] * level, tail[1] * level];
            let mut wet = [
                self.resonance[0].process(tail[0]),
                self.resonance[1].process(tail[1]),
            ];
            let mid = 0.5 * (wet[0] + wet[1]);
            let side = 0.5 * (wet[0] - wet[1]) * s.ambience_width;
            wet = [(mid + side) * pan_left, (mid - side) * pan_right];
            if s.ambience_duck > 0.0 {
                let held = self.tail_duck.process(dry[0].abs().max(dry[1].abs()));
                let duck = 1.0 - s.ambience_duck * (held * 4.0).min(1.0);
                wet = [wet[0] * duck, wet[1] * duck];
            }
            *l = amount.mul_add(wet[0] - dry[0], dry[0]);
            *r = amount.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ Surface — the noise layers
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The noise layers' state**: the bed's generators, the scratches, the hum and the rumble.
struct Surface {
    /// ⛔ The crackle's stream — the old one.
    crackle: rng::Stream,
    /// The bed's stream.
    bed: rng::Stream,
    /// The scratches' stream.
    scratch_dice: rng::Stream,
    /// The rumble's stream.
    rumble_dice: rng::Stream,
    /// The bed's shaping filters, per side: a body and a tilt.
    bed_filters: [[Svf; 3]; CHANNELS],
    /// The crowd's voices: two formants each, per voice.
    voices: [[Svf; 2]; 6],
    /// The crowd's voices' levels.
    voice_level: [f64; 6],
    /// The modem's tone phase and which tone.
    modem: (f64, f64, f64),
    /// The cut on the noise, per side.
    cut: [Svf; CHANNELS],
    /// The tone tilt, per side.
    tilt: [Svf; CHANNELS],
    /// The rumble's low-pass.
    rumble: Svf,
    /// The hum's phase.
    hum_phase: f64,
    /// The current scratch: its age, length and height.
    scratch: (f64, f64, f64),
    /// The follow's follower.
    follow: Follower,
    /// The duck's follower.
    duck: Follower,
    /// The static's burst level.
    burst: f64,
}

impl Surface {
    /// A set drawn under `seed`.
    fn new(seed: u64) -> Self {
        Self {
            crackle: rng::stream(seed, "fx/wear/crackle"),
            bed: rng::stream(seed, "fx/wear/bed"),
            scratch_dice: rng::stream(seed, "fx/wear/scratch"),
            rumble_dice: rng::stream(seed, "fx/wear/rumble"),
            bed_filters: [[Svf::default(); 3]; CHANNELS],
            voices: [[Svf::default(); 2]; 6],
            voice_level: [0.0; 6],
            modem: (0.0, 1_070.0, 0.0),
            cut: [Svf::default(); CHANNELS],
            tilt: [Svf::default(); CHANNELS],
            rumble: Svf::default(),
            hum_phase: 0.0,
            scratch: (0.0, 0.0, 0.0),
            follow: Follower::new(Detection::Rms, 0.05, 0.3, 48_000.0),
            duck: Follower::new(Detection::Peak, 0.03, 0.3, 48_000.0),
            burst: 0.0,
        }
    }

    /// ⛔ The bed's filters for `bed` at `rate`.
    fn shape(&mut self, bed: usize, rate: f64) {
        let bands: [Band; 3] = match bed {
            1 => [
                Band::high_pass(1_500.0, FLAT_Q),
                Band::bell(6_000.0, 0.7, 4.0),
                Band::low_pass(16_000.0, FLAT_Q),
            ],
            2 => [
                Band::high_pass(2_500.0, FLAT_Q),
                Band::bell(8_000.0, 0.9, 6.0),
                Band::low_pass(14_000.0, FLAT_Q),
            ],
            3 => [
                Band::high_pass(800.0, FLAT_Q),
                Band::bell(4_000.0, 1.0, 3.0),
                Band::low_pass(9_000.0, FLAT_Q),
            ],
            4 => [
                Band::high_pass(60.0, FLAT_Q),
                Band::bell(1_200.0, 0.6, -3.0),
                Band::low_pass(6_000.0, FLAT_Q),
            ],
            5 => [
                Band::high_pass(300.0, FLAT_Q),
                Band::bell(2_500.0, 0.8, 2.0),
                Band::low_pass(7_000.0, FLAT_Q),
            ],
            _ => [
                Band::high_pass(300.0, FLAT_Q),
                Band::bell(1_000.0, 0.7, 0.0),
                Band::low_pass(3_400.0, FLAT_Q),
            ],
        };
        for filters in &mut self.bed_filters {
            for (filter, band) in filters.iter_mut().zip(bands) {
                filter.set(band, rate);
            }
        }
    }

    /// ⛔ **One frame of the bed**, both sides, `0.0` for Off.
    fn bed_frame(&mut self, bed: usize, rate: f64) -> [f64; CHANNELS] {
        match bed {
            0 => [0.0; CHANNELS],
            6 => {
                // ⛔ A modem's chatter: tones switching between four pitches every few
                // milliseconds, a scramble of noise under them — made here, from nothing.
                self.modem.2 -= 1.0;
                if self.modem.2 <= 0.0 {
                    self.modem.2 = self.bed.range(0.003, 0.012) * rate;
                    self.modem.1 = [1_070.0, 1_270.0, 2_025.0, 2_225.0]
                        [usize::try_from(self.bed.below(4)).unwrap_or(0)];
                }
                self.modem.0 = (self.modem.0 + self.modem.1 / rate).rem_euclid(1.0);
                let tone = (core::f64::consts::TAU * self.modem.0).sin() * 0.6;
                let hiss = self.bed_filters[0][2].process(self.bed.bipolar()) * 0.2;
                [tone + hiss, tone - hiss]
            }
            7 => {
                // ⛔ A crowd's murmur: six voices, each a noise through two vowel formants that
                // wander, each fading in and out on its own — made here, from nothing.
                let mut sum = [0.0; CHANNELS];
                for (voice, formants) in self.voices.iter_mut().enumerate() {
                    if self.bed.unit() < 4.0 / rate {
                        let first = self.bed.range(300.0, 800.0);
                        let second = self.bed.range(900.0, 2_400.0);
                        formants[0].set(Band::band_pass(first, 6.0), rate);
                        formants[1].set(Band::band_pass(second, 8.0), rate);
                        self.voice_level[voice] = self.bed.range(0.0, 1.0);
                    }
                    let excitation = self.bed.bipolar();
                    let said =
                        formants[0].process(excitation) + 0.6 * formants[1].process(excitation);
                    #[allow(clippy::cast_precision_loss)]
                    let place = voice as f64 / 5.0;
                    sum[0] += said * self.voice_level[voice] * (1.0 - place);
                    sum[1] += said * self.voice_level[voice] * place;
                }
                [sum[0] * 0.8, sum[1] * 0.8]
            }
            _ => {
                let mut frame = [self.bed.bipolar(), self.bed.bipolar()];
                if bed == 4 && self.bed.unit() < 0.002 {
                    frame[0] += self.bed.bipolar() * 6.0;
                    frame[1] += self.bed.bipolar() * 6.0;
                }
                if bed == 5 {
                    if self.bed.unit() < 3.0 / rate {
                        self.burst = self.bed.range(0.2, 1.5);
                    }
                    self.burst *= 0.9995;
                    frame = [frame[0] * (0.3 + self.burst), frame[1] * (0.3 + self.burst)];
                }
                for (side, sample) in frame.iter_mut().enumerate() {
                    for filter in &mut self.bed_filters[side] {
                        *sample = filter.process(*sample);
                    }
                }
                frame
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The order and the locks — the device's own data
// ─────────────────────────────────────────────────────────────────────────────

/// The state blob's first four bytes.
const STATE_MAGIC: &[u8; 4] = b"LFS1";

/// ⛔ **`Wavelyne Lo-Fi`'s own data**: the five movable modules' order (Surface is placed by its
/// routing) and which modules are locked against a preset load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoFiState {
    /// The order, a permutation of the five.
    pub(crate) order: [u8; 5],
    /// The locks, a bit each: Surface, Drift, Grit, Crush, Ambience, Loss.
    pub(crate) locks: u8,
}

impl Default for LoFiState {
    fn default() -> Self {
        Self {
            order: DEFAULT_ORDER,
            locks: 0,
        }
    }
}

impl LoFiState {
    /// The blob — the face writes it ([`face::edit`]).
    #[must_use]
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut out = STATE_MAGIC.to_vec();
        out.extend_from_slice(&self.order);
        out.push(self.locks);
        out
    }

    /// ⛔ **The blob read whole, or `None`.**
    #[must_use]
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != 10 || &bytes[..4] != STATE_MAGIC {
            return None;
        }
        let mut order = [0_u8; 5];
        order.copy_from_slice(&bytes[4..9]);
        let mut seen = [false; 5];
        for module in order {
            let slot = seen.get_mut(usize::from(module))?;
            if *slot {
                return None;
            }
            *slot = true;
        }
        let locks = bytes[9];
        (locks < 64).then_some(Self { order, locks })
    }
}

/// ⛔ **The controls each module owns** — what a lock keeps when a preset loads. ⚠ The medium is
/// the transport's (Drift); the age, the groove's (Grit); the crackle, Surface's.
#[must_use]
pub(crate) fn module_controls(module: usize) -> &'static [usize] {
    const SURFACE_CONTROLS: [usize; 15] = [
        CRACKLE,
        SURFACE,
        SURFACE_AMOUNT,
        NOISE_BED,
        NOISE_LEVEL,
        NOISE_TONE,
        NOISE_FOLLOW,
        NOISE_DUCK,
        NOISE_CUT,
        NOISE_ROUTING,
        SCRATCHES,
        HUM,
        MAINS,
        MOTOR_RUMBLE,
        SURFACE_MOVEMENT,
    ];
    const DRIFT_CONTROLS: [usize; 14] = [
        MEDIUM,
        WOW,
        FLUTTER,
        DRIFT,
        DRIFT_AMOUNT,
        DRIFT_RANGE,
        DRIFT_STEREO,
        DRIFT_MIX,
        DRIFT_SYNC,
        DRIFT_SHAPE,
        DRIFT_WARP,
        DRIFT_SPREAD,
        RECORD_SPEED,
        DRIFT_MOVEMENT,
    ];
    const GRIT_CONTROLS: [usize; 11] = [
        AGE,
        WEAR_KHZ,
        GRIT,
        GRIT_AMOUNT,
        GRIT_TYPE,
        GRIT_DRIVE,
        OVERLOAD,
        GRIT_LOW,
        GRIT_HIGH,
        GRIT_CUT,
        GRIT_MOVEMENT,
    ];
    const CRUSH_CONTROLS: [usize; 12] = [
        BITS,
        DITHER,
        CRUSH,
        CRUSH_AMOUNT,
        SAMPLE_RATE,
        CRUSH_SMOOTH,
        CRUSH_LOW,
        CRUSH_HIGH,
        CRUSH_CUT,
        CUT_OUT,
        CRUSH_DRIVE,
        CRUSH_MOVEMENT,
    ];
    const AMBIENCE_CONTROLS: [usize; 11] = [
        AMBIENCE,
        AMBIENCE_AMOUNT,
        AMBIENCE_TYPE,
        DECAY,
        PRE_DELAY,
        AMBIENCE_FOCUS,
        AMBIENCE_WIDTH,
        AMBIENCE_PAN,
        TAIL_STRETCH,
        AMBIENCE_DUCK,
        AMBIENCE_MOVEMENT,
    ];
    const LOSS_CONTROLS: [usize; 8] = [
        DROPOUTS,
        LOSS,
        LOSS_AMOUNT,
        WANDER,
        LEVEL_FLUTTER,
        LOSS_STEREO,
        CODEC,
        LOSS_MOVEMENT,
    ];
    match module {
        0 => &SURFACE_CONTROLS,
        1 => &DRIFT_CONTROLS,
        2 => &GRIT_CONTROLS,
        3 => &CRUSH_CONTROLS,
        4 => &AMBIENCE_CONTROLS,
        5 => &LOSS_CONTROLS,
        _ => &[],
    }
}

/// ⛔⛔ **A preset loaded over `current`, the locked modules left as they are** — what loading a
/// factory preset hands the device ([`face::hold_locked`]; a module lock is a promise about
/// loading, so it is kept here, beside the controls it names, and tested).
#[must_use]
pub(crate) fn keep_locked(current: &[f64], incoming: &[f64], locks: u8) -> Vec<f64> {
    let mut out = incoming.to_vec();
    for module in 0..6 {
        if locks & (1 << module) == 0 {
            continue;
        }
        for index in module_controls(module) {
            if let (Some(slot), Some(kept)) = (out.get_mut(*index), current.get(*index)) {
                *slot = *kept;
            }
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// The device
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Lo-Fi` — six modules of aging, each with its own seeded movement.
pub(crate) struct LoFi {
    /// Its controls.
    params: Params,
    /// The chain's modules.
    chain: Modules,
    /// The echo loop's modules.
    looped: Modules,
    /// The noise layers.
    surface: Surface,
    /// The order of the movable five.
    state: LoFiState,
    /// What the controls ask for, read once a tick.
    settings: Settings,
    /// Frames until they are read again.
    tick_left: usize,
    /// The transport.
    clock: BeatClock,
    /// ⛔ **How much has gone through lately**, which every noise here rides on (a device that
    /// hisses into silence is one a producer removes; `silence_in_silence_out` catches it).
    activity: f64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The input gain, smoothed.
    input: Smoothed,
    /// The output gain, smoothed.
    output: Smoothed,
    /// The dry, delayed to the wet's latency.
    dry: Vec<DryPath>,
    /// The finishing filters, per side: low cut (two), high cut (two), tone (three), era (two).
    finish: [[Svf; 9]; CHANNELS],
    /// What the finishing filters were last set for.
    finish_key: [f64; 8],
    /// Glue's follower.
    glue: Follower,
    /// The echo's line, per side.
    echo: Vec<DelayLine>,
    /// The echo's splice, per side, for its pitched or reversed repeats.
    echo_splice: [Splicer; CHANNELS],
    /// The echo's splice directions.
    echo_dice: rng::Stream,
    /// The transport line, per side, for the varispeed and the record stop.
    transport: Vec<DelayLine>,
    /// The varispeed's splice, per side.
    varispeed: [Splicer; CHANNELS],
    /// The record stop, per side.
    stop: [TapeStop; CHANNELS],
    /// ⛔ Whether the echo sat out the last piece (no level): it starts from an empty line, never
    /// from whatever it held when it was last heard.
    echo_idle: bool,
    /// The record's speed, `0.0 ..= 1.0`.
    platter: f64,
    /// The crossfade back to the live signal after a stop, `0.0 ..= 1.0` (1 live).
    homing: f64,
    /// The level match: the dry's and the wet's mean squares, and the gain.
    matched: (f64, f64, f64),
    /// The seed the streams were drawn under.
    seeded: u64,
    /// The oversampling the modules were built for.
    oversampled: usize,
    /// Live readings for the face.
    readings: [f32; READINGS],
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The largest block it was prepared for.
    max_block: usize,
}

/// ⛔ **Each medium — the transport, the surface and the gaps.** Tape is the transport as the
/// controls set it; Vinyl an off-centre record (its own wow, little flutter, the surface's
/// crackle doubled); Converter no transport at all, and a dropout is a mute.
#[derive(Clone, Copy, Debug)]
struct LoFiMedium {
    /// How much of the Wow control reaches the transport.
    wow: f64,
    /// And of the Flutter control.
    flutter: f64,
    /// How fast the transport turns against a tape machine's capstan.
    rate_scale: f64,
    /// How much of the Crackle control is heard.
    crackle: f64,
    /// Whether a dropout silences outright.
    mutes: bool,
}

impl LoFiMedium {
    /// The medium the selector's `index` names, at the record speed `speed`.
    fn of(index: usize, speed: usize) -> Self {
        match index {
            1 => Self {
                wow: 1.0,
                flutter: 0.25,
                rate_scale: RECORD_RATES.get(speed).copied().unwrap_or(RECORD_RATES[0]),
                crackle: 2.0,
                mutes: false,
            },
            2 => Self {
                wow: 0.0,
                flutter: 0.0,
                rate_scale: 1.0,
                crackle: 0.0,
                mutes: true,
            },
            _ => Self {
                wow: 1.0,
                flutter: 1.0,
                rate_scale: 1.0,
                crackle: 1.0,
                mutes: false,
            },
        }
    }
}

/// The oversampling factors, in the Oversampling control's order.
const OVERSAMPLING_FACTORS: [usize; 3] = [1, 2, 4];

impl LoFi {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            chain: Modules::new(0, false),
            looped: Modules::new(0, true),
            surface: Surface::new(0),
            state: LoFiState::default(),
            settings: Settings::default(),
            tick_left: 0,
            clock: BeatClock::default(),
            activity: 0.0,
            mix: Smoothed::glide(1.0),
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            dry: Vec::new(),
            finish: [[Svf::default(); 9]; CHANNELS],
            finish_key: [f64::NAN; 8],
            glue: Follower::new(Detection::Rms, 0.01, 0.12, 48_000.0),
            echo: Vec::new(),
            echo_splice: [Splicer::default(); CHANNELS],
            echo_dice: rng::stream(0, "fx/wear/echo"),
            transport: Vec::new(),
            varispeed: [Splicer::default(); CHANNELS],
            stop: [TapeStop::default(); CHANNELS],
            echo_idle: true,
            platter: 1.0,
            homing: 1.0,
            matched: (0.0, 0.0, 1.0),
            seeded: 0,
            oversampled: 1,
            readings: [0.0; READINGS],
            sample_rate: 48_000.0,
            max_block: 512,
        }
    }

    /// ⛔ The seed under the Seed control. ⚠ Zero is the seed every stream always had, so a
    /// project saved before the control existed renders as it did.
    fn seed(&self) -> u64 {
        u64::try_from(self.params.index_at(SEED)).unwrap_or(0)
    }

    /// The oversampling the control asks for.
    fn oversampling(&self) -> usize {
        OVERSAMPLING_FACTORS
            .get(self.params.index_at(OVERSAMPLING))
            .copied()
            .unwrap_or(1)
    }

    /// ⛔ The drift's range, in samples.
    fn drift_depth(&self) -> f64 {
        DRIFT_RANGES
            .get(self.params.index_at(DRIFT_RANGE))
            .copied()
            .unwrap_or(DRIFT_RANGES[0])
            * self.sample_rate
    }

    /// ⛔ **The latency**, in samples: the drift's centre, and the drive's oversampler.
    fn latency(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let centre = (self.drift_depth() + 4.0).round().max(0.0) as usize;
        centre + self.chain.grit_late()
    }

    /// ⛔ **What the controls ask for now** — once a tick.
    #[allow(clippy::too_many_lines)]
    fn refresh(&mut self) {
        let p = &self.params;
        let rate = self.sample_rate;
        let amount = p.get(AMOUNT) / 100.0;
        let power = |index: usize| p.on(index);
        let module_amount = |index: usize| {
            let set = p.get(index) / 100.0;
            if (amount - 1.0).abs() > 0.0 {
                set * amount
            } else {
                set
            }
        };
        let medium = LoFiMedium::of(p.index_at(MEDIUM), p.index_at(RECORD_SPEED));
        let age = p.get(AGE) / 20.0;
        let depth = self.drift_depth();
        let wear_hz = p.get(WEAR_KHZ) * 1_000.0;
        let groove_hz = (wear_hz * (1.0 - age * 0.6)).clamp(1_000.0, rate * 0.45);
        let drift_cycle = DRIFT_CYCLES
            .get(p.index_at(DRIFT_SYNC))
            .copied()
            .unwrap_or(0.0);
        let drift_shape = p.get(DRIFT_SHAPE) / 100.0;
        let drift_warp = p.get(DRIFT_WARP) / 100.0;
        let ambience = AMBIENCE_TYPES
            .get(p.index_at(AMBIENCE_TYPE))
            .copied()
            .unwrap_or(AMBIENCE_TYPES[0]);
        self.settings = Settings {
            amount,
            module: [
                (power(SURFACE), module_amount(SURFACE_AMOUNT)),
                (power(DRIFT), module_amount(DRIFT_AMOUNT)),
                (power(GRIT), module_amount(GRIT_AMOUNT)),
                (power(CRUSH), module_amount(CRUSH_AMOUNT)),
                (power(AMBIENCE), module_amount(AMBIENCE_AMOUNT)),
                (power(LOSS), module_amount(LOSS_AMOUNT)),
            ],
            movement: [
                p.get(SURFACE_MOVEMENT) / 100.0,
                p.get(DRIFT_MOVEMENT) / 100.0,
                p.get(GRIT_MOVEMENT) / 100.0,
                p.get(CRUSH_MOVEMENT) / 100.0,
                p.get(AMBIENCE_MOVEMENT) / 100.0,
                p.get(LOSS_MOVEMENT) / 100.0,
            ],
            wow: p.get(WOW) / 100.0 * medium.wow,
            flutter: p.get(FLUTTER) / 100.0 * medium.flutter,
            rate_scale: medium.rate_scale,
            drift_depth: depth,
            centre: depth + 4.0,
            stereo: p.get(DRIFT_STEREO) / 100.0,
            drift_mix: p.get(DRIFT_MIX) / 100.0,
            drift_cycle,
            drift_shape,
            drift_warp,
            drift_spread: p.get(DRIFT_SPREAD) / 100.0,
            shaped: drift_cycle > 0.0 || drift_shape > 0.0 || drift_warp != 0.0,
            grit_type: p.index_at(GRIT_TYPE),
            grit_drive: p.get(GRIT_DRIVE),
            overload: p.get(OVERLOAD) / 100.0,
            grit_band: (p.get(GRIT_LOW), p.get(GRIT_HIGH).max(p.get(GRIT_LOW))),
            grit_cut: p.on(GRIT_CUT),
            bits: p.get(BITS),
            dithering: p.on(DITHER),
            crush_rate: p.get(SAMPLE_RATE).min(rate),
            crush_smooth: p.get(CRUSH_SMOOTH) / 100.0,
            crush_band: (p.get(CRUSH_LOW), p.get(CRUSH_HIGH).max(p.get(CRUSH_LOW))),
            crush_cut: p.on(CRUSH_CUT),
            cut_out: p.get(CUT_OUT) / 100.0,
            crush_drive: p.get(CRUSH_DRIVE),
            ambience,
            decay: p.get(DECAY),
            pre_delay: p.get(PRE_DELAY) / 1_000.0 * rate,
            focus: p.get(AMBIENCE_FOCUS) / 100.0,
            ambience_width: p.get(AMBIENCE_WIDTH) / 100.0,
            ambience_pan: p.get(AMBIENCE_PAN) / 100.0,
            stretch: p.get(TAIL_STRETCH) / 100.0,
            ambience_duck: p.get(AMBIENCE_DUCK) / 100.0,
            // ⛔ **A Poisson process, one draw per sample**: the chance a defect starts in any
            // one sample is the rate over the sample rate.
            chance: (p.get(DROPOUTS) / 60.0) / rate,
            mutes: medium.mutes,
            wander: p.get(WANDER) / 100.0,
            level_flutter: p.get(LEVEL_FLUTTER) / 100.0,
            independent: p.on(LOSS_STEREO),
            codec: p.get(CODEC) / 100.0,
        };
        for modules in [&mut self.chain, &mut self.looped] {
            for filter in &mut modules.groove {
                filter.set(Band::low_pass(groove_hz, FLAT_Q), rate);
            }
            let (grit_low, grit_high) = self.settings.grit_band;
            let (crush_low, crush_high) = self.settings.crush_band;
            for splits in &mut modules.grit_split {
                splits[0].set_frequency(grit_low.clamp(20.0, rate * 0.45), rate);
                splits[1].set_frequency(grit_high.clamp(20.0, rate * 0.45), rate);
            }
            for splits in &mut modules.crush_split {
                splits[0].set_frequency(crush_low.clamp(20.0, rate * 0.45), rate);
                splits[1].set_frequency(crush_high.clamp(20.0, rate * 0.45), rate);
            }
        }
        let bed = self.params.index_at(NOISE_BED);
        self.surface.shape(bed, rate);
        let cut = self.params.get(NOISE_CUT);
        let tone = self.params.get(NOISE_TONE) / 100.0;
        for side in 0..CHANNELS {
            self.surface.cut[side].set(Band::high_pass(cut, FLAT_Q), rate);
            self.surface.tilt[side].set(Band::high_shelf(1_500.0, FLAT_Q, tone * 12.0), rate);
        }
        self.surface.rumble.set(Band::low_pass(35.0, FLAT_Q), rate);
        self.refresh_finish();
        self.mix.set(self.params.get(MIX) / 100.0);
        let scale_db = |db: f64| {
            if (amount - 1.0).abs() > 0.0 {
                db * amount
            } else {
                db
            }
        };
        self.input
            .set(level::from_db(scale_db(self.params.get(INPUT))));
        self.output
            .set(level::from_db(scale_db(self.params.get(OUTPUT))));
        let seed = self.seed();
        if seed != self.seeded {
            self.reseed(seed);
        }
    }

    /// ⛔ The finishing filters, solved only when something moved.
    fn refresh_finish(&mut self) {
        let p = &self.params;
        let rate = self.sample_rate;
        let amount = p.get(AMOUNT) / 100.0;
        let key = [
            p.get(LOW_CUT),
            p.get(HIGH_CUT),
            p.get(TONE),
            p.get(TONE_VOICING),
            p.get(ERA),
            amount,
            p.get(CUT_SLOPE),
            p.get(FINISH_EQ),
        ];
        if key == self.finish_key {
            return;
        }
        self.finish_key = key;
        // ⚠ The global amount opens the cuts toward nothing as it falls.
        let low = 10.0 * (p.get(LOW_CUT) / 10.0).powf(amount);
        let high = 22_000.0 * (p.get(HIGH_CUT) / 22_000.0).powf(amount);
        let tone = p.get(TONE) / 100.0 * amount;
        let (era_low, era_high) = ERAS.get(p.index_at(ERA)).copied().unwrap_or((0.0, 0.0));
        let tone_bands: [Band; 3] = match p.index_at(TONE_VOICING) {
            1 => [
                Band::bell(1_000.0, 0.7, 9.0 * tone),
                Band::bell(100.0, 0.7, 0.0),
                Band::bell(10_000.0, 0.7, 0.0),
            ],
            2 => {
                let blend = tone.abs();
                [
                    Band::high_shelf(4_500.0, FLAT_Q, -18.0 * blend),
                    Band::low_shelf(300.0, FLAT_Q, -15.0 * blend),
                    Band::bell(2_000.0, 1.2, 6.0 * blend * tone.signum()),
                ]
            }
            3 => {
                let blend = tone.abs();
                [
                    Band::high_shelf(8_000.0, FLAT_Q, -12.0 * blend),
                    Band::low_shelf(150.0, FLAT_Q, -9.0 * blend),
                    Band::bell(3_000.0, 1.0, 5.0 * blend),
                ]
            }
            _ => [
                Band::low_shelf(800.0, FLAT_Q, -9.0 * tone),
                Band::high_shelf(800.0, FLAT_Q, 9.0 * tone),
                Band::bell(1_000.0, 0.7, 0.0),
            ],
        };
        let bands: [Band; 9] = [
            Band::high_pass(low, FLAT_Q),
            Band::high_pass(low, FLAT_Q),
            Band::low_pass(high.min(rate * 0.45), FLAT_Q),
            Band::low_pass(high.min(rate * 0.45), FLAT_Q),
            tone_bands[0],
            tone_bands[1],
            tone_bands[2],
            Band::high_pass(era_low.max(10.0), 0.9),
            Band::low_pass(era_high.clamp(500.0, rate * 0.45), 0.9),
        ];
        for filters in &mut self.finish {
            for (filter, band) in filters.iter_mut().zip(bands) {
                filter.set(band, rate);
            }
        }
    }

    /// ⛔ Every stream under `seed`, back to its start.
    fn reseed(&mut self, seed: u64) {
        self.chain.reset(seed);
        self.looped.reset(seed);
        let surface = Surface::new(seed);
        self.surface.crackle = surface.crackle;
        self.surface.bed = surface.bed;
        self.surface.scratch_dice = surface.scratch_dice;
        self.surface.rumble_dice = surface.rumble_dice;
        self.echo_dice = rng::stream(seed, "fx/wear/echo");
        self.seeded = seed;
    }

    /// ⛔ **The finishing EQ over one frame, one side**: the cuts (a soft slope one pole pair, a
    /// hard one two), the tone and the era.
    fn finish_side(&mut self, side: usize, mut sample: f64) -> f64 {
        let p = &self.params;
        if !p.on(FINISH_EQ) {
            return sample;
        }
        let hard = p.on(CUT_SLOPE);
        let filters = &mut self.finish[side];
        if p.get(LOW_CUT) > 10.0 + 1e-9 {
            sample = filters[0].process(sample);
            if hard {
                sample = filters[1].process(sample);
            }
        }
        if p.get(HIGH_CUT) < 22_000.0 - 1e-6 {
            sample = filters[2].process(sample);
            if hard {
                sample = filters[3].process(sample);
            }
        }
        if p.get(TONE).abs() > 1e-9 {
            for filter in &mut filters[4..7] {
                sample = filter.process(sample);
            }
        }
        if p.index_at(ERA) > 0 {
            sample = filters[7].process(sample);
            sample = filters[8].process(sample);
        }
        sample
    }
}

impl StockDevice for LoFi {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let sample_rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = sample_rate;
        self.max_block = max_block;
        let factor = self.oversampling();
        self.oversampled = factor;
        self.chain.prepare(sample_rate, factor);
        self.looped.prepare(sample_rate, factor);
        self.surface.follow = Follower::new(Detection::Rms, 0.05, 0.3, sample_rate);
        self.surface.duck = Follower::new(Detection::Peak, 0.03, 0.3, sample_rate);
        self.glue = Follower::new(Detection::Rms, 0.01, 0.12, sample_rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = (0.1 * sample_rate) as usize + 64;
        self.dry = (0..CHANNELS)
            .map(|_| {
                let mut path = DryPath::default();
                path.prepare(longest);
                path
            })
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let echo = (4.5 * sample_rate) as usize + 64;
        self.echo = (0..CHANNELS).map(|_| DelayLine::new(echo)).collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let transport = (8.0 * sample_rate) as usize + 64;
        self.transport = (0..CHANNELS).map(|_| DelayLine::new(transport)).collect();
        self.mix.prepare(sample_rate);
        self.input.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.finish_key = [f64::NAN; 8];
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        // ⛔ The oversampling is built off the audio thread: here, after a project's saved values
        // are applied (`registry::build_with`), and in `prepare`. ⚠ A change on the audio thread
        // waits for the next rebuild, as every latency change does.
        let factor = self.oversampling();
        if factor != self.oversampled && !self.chain.lines.is_empty() {
            self.chain.oversample(factor);
            self.looped.oversample(factor);
            self.oversampled = factor;
        }
        let amount = self.params.get(AMOUNT) / 100.0;
        let scale_db = |db: f64| {
            if (amount - 1.0).abs() > 0.0 {
                db * amount
            } else {
                db
            }
        };
        self.mix.jump(self.params.get(MIX) / 100.0);
        self.input
            .jump(level::from_db(scale_db(self.params.get(INPUT))));
        self.output
            .jump(level::from_db(scale_db(self.params.get(OUTPUT))));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    /// ⛔ **The Oversampling is built off the audio thread** ([`Self::settle`]): moved live it
    /// was a stored number the modules never heard, its latency unchanged, until something else
    /// rebuilt the device (review of M13, slice 6). Answering no makes the graph build the
    /// device fresh for it, as Wavelyne Limiter's Crossover Phase is.
    fn param_is_realtime(&self, index: usize) -> bool {
        index != OVERSAMPLING
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.latency()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        let seed = self.seed();
        self.reseed(seed);
        let surface = Surface::new(seed);
        let bed_filters = self.surface.bed_filters;
        let cut = self.surface.cut;
        let tilt = self.surface.tilt;
        let rumble = self.surface.rumble;
        let (follow, duck) = (self.surface.follow, self.surface.duck);
        self.surface = surface;
        self.surface.bed_filters = bed_filters;
        self.surface.cut = cut;
        self.surface.tilt = tilt;
        self.surface.rumble = rumble;
        self.surface.follow = follow;
        self.surface.duck = duck;
        for filters in &mut self.surface.bed_filters {
            for filter in filters {
                filter.reset();
            }
        }
        for filter in self.surface.cut.iter_mut().chain(&mut self.surface.tilt) {
            filter.reset();
        }
        self.surface.rumble.reset();
        self.surface.follow.reset();
        self.surface.duck.reset();
        for filters in &mut self.finish {
            for filter in filters {
                filter.reset();
            }
        }
        for path in &mut self.dry {
            path.reset();
        }
        for line in self.echo.iter_mut().chain(self.transport.iter_mut()) {
            line.reset();
        }
        self.echo_splice = [Splicer::default(); CHANNELS];
        self.echo_idle = true;
        self.varispeed = [Splicer::default(); CHANNELS];
        self.stop = [TapeStop::default(); CHANNELS];
        self.platter = 1.0;
        self.homing = 1.0;
        self.glue.reset();
        self.matched = (0.0, 0.0, 1.0);
        self.activity = 0.0;
        self.tick_left = 0;
        self.clock.reset();
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match LoFiState::decode(state) {
            Some(decoded) => {
                self.state = decoded;
                true
            }
            None => false,
        }
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        (self.state != LoFiState::default()).then_some("loFiModuleOrder")
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.chain.lines.len() < CHANNELS || self.echo.len() < CHANNELS {
            return;
        }
        // ⚠ The oversampling is built in `prepare`; a change waits for the next one (it moves the
        // latency, which the graph reads when it rebuilds).
        let context = block.context;
        let frames = block.frames();
        self.clock.begin(&context, frames, self.sample_rate);
        let latency = self.latency();
        for path in &mut self.dry {
            path.set_delay(latency);
        }
        let rate = self.sample_rate;
        let mut at = 0;
        while at < frames {
            if self.tick_left == 0 {
                self.refresh();
                self.tick_left = TICK;
            }
            let take = self.tick_left.min(frames - at).min(TICK);
            let s = self.settings;
            let mut left = [0.0; TICK];
            let mut right = [0.0; TICK];
            let mut dry = [[0.0; CHANNELS]; TICK];
            let mut mixes = [0.0; TICK];
            let mut alive = [false; TICK];
            let mut lively = [0.0; TICK];
            {
                let [lane_left, lane_right] = &mut block.lanes;
                for piece in 0..take {
                    let index = at + piece;
                    let frame = [lane_left[index], lane_right[index]];
                    dry[piece] = frame;
                    // ⛔ Everything that adds noise rides on this — see `LoFi::activity`.
                    let loudest = frame[0].abs().max(frame[1].abs());
                    self.activity = if loudest > self.activity {
                        loudest
                    } else {
                        (self.activity - loudest).mul_add(0.9999, loudest)
                    };
                    alive[piece] = self.activity > 1e-6;
                    lively[piece] = self.activity;
                    // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
                    mixes[piece] = self.mix.advance();
                    let gain = self.input.advance();
                    left[piece] = frame[0] * gain;
                    right[piece] = frame[1] * gain;
                }
            }
            let (left, right) = (&mut left[..take], &mut right[..take]);
            let (surface_on, surface_amount) = s.module[0];
            let before = self.params.index_at(NOISE_ROUTING) == 1;
            if before && surface_on {
                self.add_surface(
                    left,
                    right,
                    &dry[..take],
                    &alive[..take],
                    &lively[..take],
                    surface_amount,
                );
            }
            let order = self.state.order;
            let beats = (self.clock.beats(), self.clock.per_sample());
            self.chain.alive = alive;
            self.looped.alive = alive;
            self.chain.run(left, right, &s, &order, 0x1F, beats, rate);
            self.run_echo(left, right, &s, &order, beats);
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                *l = self.finish_side(0, *l);
                *r = self.finish_side(1, *r);
            }
            self.finish_dynamics(left, right);
            if !before && surface_on {
                self.add_surface(
                    left,
                    right,
                    &dry[..take],
                    &alive[..take],
                    &lively[..take],
                    surface_amount,
                );
            }
            self.run_transport(left, right, beats);
            self.clock.skip(take);
            let width = self.params.get(WIDTH) / 100.0;
            let matching = self.params.on(LEVEL_MATCH);
            let [lane_left, lane_right] = &mut block.lanes;
            for piece in 0..take {
                let index = at + piece;
                let mut wet = [left[piece], right[piece]];
                if (width - 1.0).abs() > 1e-12 {
                    let mid = 0.5 * (wet[0] + wet[1]);
                    let side = 0.5 * (wet[0] - wet[1]) * width;
                    wet = [mid + side, mid - side];
                }
                let gain = self.output.advance();
                if gain != 1.0 {
                    wet = [wet[0] * gain, wet[1] * gain];
                }
                let delayed = [
                    self.dry[0].tick(dry[piece][0]),
                    self.dry[1].tick(dry[piece][1]),
                ];
                if matching {
                    let (dry_ms, wet_ms, held) = self.matched;
                    let dry_now = delayed[0].mul_add(delayed[0], delayed[1] * delayed[1]);
                    let wet_now = wet[0].mul_add(wet[0], wet[1] * wet[1]);
                    let dry_ms = 0.9995f64.mul_add(dry_ms - dry_now, dry_now);
                    let wet_ms = 0.9995f64.mul_add(wet_ms - wet_now, wet_now);
                    let target = if wet_ms > 1e-12 && dry_ms > 1e-12 {
                        (dry_ms / wet_ms).sqrt().clamp(0.0625, 16.0)
                    } else {
                        held
                    };
                    let held = 0.9995f64.mul_add(held - target, target);
                    self.matched = (dry_ms, wet_ms, held);
                    wet = [wet[0] * held, wet[1] * held];
                }
                let mix = mixes[piece];
                // ⚠ Fully wet is the wet itself, not the wet less the dry plus the dry.
                if mix == 1.0 {
                    lane_left[index] = wet[0];
                    lane_right[index] = wet[1];
                } else {
                    lane_left[index] = mix.mul_add(wet[0] - delayed[0], delayed[0]);
                    lane_right[index] = mix.mul_add(wet[1] - delayed[1], delayed[1]);
                }
            }
            at += take;
            self.tick_left -= take;
        }
        // ⛔ TASK-654: what the modules are doing now, for the face — see `face_reading`.
        let s = self.settings;
        let moving = |module: usize| self.chain.movements[module].now() * s.movement[module];
        self.readings = [
            reading(moving(0)),
            reading(moving(1)),
            reading(moving(2)),
            reading(moving(3)),
            reading(moving(4)),
            reading(moving(5)),
            reading(self.platter),
            reading(self.chain.head),
        ];
    }
}

impl LoFi {
    /// ⛔ **Surface over one piece**: the bed (tone, cut, follow, duck), the old crackle, the
    /// scratches, the hum and the motor's rumble — every one riding on the input's activity, so
    /// silence in is silence out.
    #[allow(clippy::too_many_lines)]
    fn add_surface(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        dry: &[[f64; CHANNELS]],
        alive: &[bool],
        lively: &[f64],
        amount: f64,
    ) {
        let rate = self.sample_rate;
        let p = &self.params;
        let medium = LoFiMedium::of(p.index_at(MEDIUM), p.index_at(RECORD_SPEED));
        let age = p.get(AGE) / 20.0;
        let crackle_db = p.get(CRACKLE);
        let crackle = if crackle_db <= -90.0 {
            0.0
        } else if (amount - 1.0).abs() > 0.0 {
            level::from_db(crackle_db) * medium.crackle * amount
        } else {
            level::from_db(crackle_db) * medium.crackle
        };
        let bed = p.index_at(NOISE_BED);
        let bed_level = if bed == 0 {
            0.0
        } else {
            level::from_db(p.get(NOISE_LEVEL)) * amount
        };
        let follow = p.get(NOISE_FOLLOW) / 100.0;
        let duck = p.get(NOISE_DUCK) / 100.0;
        let tone = p.get(NOISE_TONE).abs() > 1e-9;
        let cut = p.get(NOISE_CUT) > 20.0 + 1e-9;
        let scratches = p.get(SCRATCHES) / 60.0 / rate;
        let hum = if p.get(HUM) <= -90.0 {
            0.0
        } else {
            level::from_db(p.get(HUM)) * amount
        };
        let mains = if p.on(MAINS) { 60.0 } else { 50.0 };
        let rumble = if p.get(MOTOR_RUMBLE) <= -90.0 {
            0.0
        } else {
            level::from_db(p.get(MOTOR_RUMBLE)) * amount
        };
        let movement = self.settings.movement[0];
        for (piece, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let living = alive[piece];
            let activity = lively[piece];
            // ⚠ The beds fade out with the activity rather than stopping dead — and stop for
            // good once nothing has come in for a while.
            let presence = if living {
                (activity / 1e-3).min(1.0)
            } else {
                0.0
            };
            let mut frame = [*l, *r];
            if bed_level > 0.0 || hum > 0.0 || rumble > 0.0 || scratches > 0.0 {
                let mut layer = [0.0; CHANNELS];
                if bed_level > 0.0 {
                    let mut noise = self.surface.bed_frame(bed, rate);
                    let mut gain = bed_level;
                    if movement > 0.0 {
                        let moved = self.chain.movements[0].next(0.7, rate) * movement;
                        gain *= level::from_db(moved * 12.0);
                    }
                    if follow > 0.0 {
                        let level = self
                            .surface
                            .follow
                            .process(dry[piece][0].abs().max(dry[piece][1].abs()));
                        gain *= follow.mul_add((level * 4.0).min(1.0) - 1.0, 1.0);
                    }
                    if duck > 0.0 {
                        let level = self
                            .surface
                            .duck
                            .process(dry[piece][0].abs().max(dry[piece][1].abs()));
                        gain *= 1.0 - duck * (level * 3.0).min(1.0);
                    }
                    for (side, sample) in noise.iter_mut().enumerate() {
                        if tone {
                            *sample = self.surface.tilt[side].process(*sample);
                        }
                        if cut {
                            *sample = self.surface.cut[side].process(*sample);
                        }
                        layer[side] += *sample * gain;
                    }
                }
                if hum > 0.0 {
                    self.surface.hum_phase =
                        (self.surface.hum_phase + mains / rate).rem_euclid(1.0);
                    let angle = core::f64::consts::TAU * self.surface.hum_phase;
                    let tone = 0.3f64
                        .mul_add((3.0 * angle).sin(), angle.sin() + 0.5 * (2.0 * angle).sin());
                    layer[0] += tone * hum;
                    layer[1] += tone * hum;
                }
                if rumble > 0.0 {
                    let low = self
                        .surface
                        .rumble
                        .process(self.surface.rumble_dice.bipolar())
                        * 8.0;
                    layer[0] += low * rumble;
                    layer[1] += low * rumble;
                }
                if scratches > 0.0 {
                    let (age_now, length, height) = self.surface.scratch;
                    if length > 0.0 && age_now < length {
                        let fade = 1.0 - age_now / length;
                        let click = height
                            * fade
                            * fade
                            * if (age_now as u64).is_multiple_of(2) {
                                1.0
                            } else {
                                -0.6
                            };
                        layer[0] += click;
                        layer[1] += click * 0.8;
                        self.surface.scratch.0 += 1.0;
                    } else if self.surface.scratch_dice.unit() < scratches {
                        let length = self.surface.scratch_dice.range(0.0005, 0.004) * rate;
                        let height = self.surface.scratch_dice.range(0.05, 0.5)
                            * amount
                            * self.surface.scratch_dice.bipolar().signum();
                        self.surface.scratch = (0.0, length, height);
                    }
                }
                frame[0] += layer[0] * presence;
                frame[1] += layer[1] * presence;
            }
            // ⛔ The crackle — the old code, the old stream, the old draws, per side.
            for sample in &mut frame {
                if living
                    && crackle > 0.0
                    && self.surface.crackle.unit() < 0.0005 * (1.0 + age * 4.0)
                {
                    *sample += self.surface.crackle.bipolar() * crackle * activity.min(1.0);
                }
            }
            *l = frame[0];
            *r = frame[1];
        }
    }

    /// ⛔ **The echo over one piece**: a feedback delay (free or synced, feedback to
    /// self-oscillation, bounded), its repeats pitched or reversed by the splice engine, and the
    /// modules the loop names working on every repeat, so each degrades further.
    fn run_echo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        s: &Settings,
        order: &[u8; 5],
        beats: (f64, f64),
    ) {
        let p = &self.params;
        let mix = p.get(ECHO_MIX) / 100.0 * s.amount;
        let feedback = p.get(ECHO_FEEDBACK) / 100.0;
        // ⚠ Unheard, it does not run (the defaults' echo is at no level); heard again, it starts
        // from silence.
        if mix <= 0.0 {
            self.echo_idle = true;
            return;
        }
        if self.echo_idle {
            for line in &mut self.echo {
                line.reset();
            }
            self.echo_splice = [Splicer::default(); CHANNELS];
            self.echo_idle = false;
        }
        let rate = self.sample_rate;
        let division = DIVISIONS.get(p.index_at(ECHO_SYNC)).copied().unwrap_or(0.0);
        let time = if division > 0.0 {
            division * self.clock.samples_per_beat()
        } else {
            p.get(ECHO_TIME) / 1_000.0 * rate
        }
        .clamp(TICK as f64 + 4.0, 4.0 * rate);
        let pitch = p.get(ECHO_PITCH);
        let reversed = p.on(ECHO_REVERSE);
        let spliced = pitch.abs() > 1e-9 || reversed;
        let frames = left.len();
        let mut returned = [[0.0; TICK]; CHANNELS];
        // ⚠ The whole piece is read before any of it is written — the time is never shorter
        // than a piece — so frame `piece` reads `piece` nearer the head than the line's own.
        #[allow(clippy::cast_precision_loss)]
        let piece_len = TICK as f64;
        let settings = SpliceSettings {
            period: (time - piece_len).max(64.0),
            fade: (time * 0.125).min(0.02 * rate),
            rate: (pitch / 12.0).exp2(),
            delay: piece_len,
            reverse: if reversed { 1.0 } else { 0.0 },
        };
        for (side, lane) in returned.iter_mut().enumerate() {
            for (piece, slot) in lane.iter_mut().take(frames).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let lag = piece as f64;
                *slot = if spliced {
                    self.echo_splice[side].next_lagged(
                        &self.echo[side],
                        &settings,
                        false,
                        &mut self.echo_dice,
                        lag,
                    )
                } else {
                    self.echo[side].read(time - lag)
                };
            }
        }
        let only = u8::try_from(p.index_at(ECHO_LOOP)).unwrap_or(0) & 0x1F;
        if only != 0 {
            let [first, second] = &mut returned;
            self.looped.run(
                &mut first[..frames],
                &mut second[..frames],
                s,
                order,
                only,
                beats,
                rate,
            );
        }
        for piece in 0..frames {
            for (side, (line, back)) in self.echo.iter_mut().zip(&returned).enumerate() {
                let input = if side == 0 { left[piece] } else { right[piece] };
                line.write(input + bound_feedback(feedback * back[piece]));
            }
            left[piece] = mix.mul_add(returned[0][piece], left[piece]);
            right[piece] = mix.mul_add(returned[1][piece], right[piece]);
        }
    }

    /// ⛔ **Glue and the soft clip** — the finishing section's dynamics.
    fn finish_dynamics(&mut self, left: &mut [f64], right: &mut [f64]) {
        let amount = self.settings.amount;
        let glue = self.params.get(GLUE) / 100.0 * amount;
        let clip = self.params.on(SOFT_CLIP);
        if glue <= 0.0 && !clip {
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if glue > 0.0 {
                let level = self.glue.process(l.abs().max(r.abs()));
                let threshold = (-20.0f64).mul_add(glue, -8.0);
                let ratio = 3.0f64.mul_add(glue, 1.0);
                let reduction =
                    crate::devices::gain_reduction_db(level::to_db(level), threshold, ratio, 6.0);
                let makeup = -threshold * (1.0 - 1.0 / ratio) * 0.4;
                let gain = level::from_db(reduction + makeup);
                *l *= gain;
                *r *= gain;
            }
            if clip {
                *l = Curve::Tanh.evaluate(*l);
                *r = Curve::Tanh.evaluate(*r);
            }
        }
    }

    /// ⛔ **The transport over one piece**: the varispeed (half, quarter or eighth speed, a beat
    /// at a time, locked to the tempo, on the splice engine) and the record stop (slowing to
    /// nothing over the spin-down, and back).
    fn run_transport(&mut self, left: &mut [f64], right: &mut [f64], beats: (f64, f64)) {
        let speed = match self.params.index_at(VARISPEED) {
            1 => 0.5,
            2 => 0.25,
            3 => 0.125,
            _ => 1.0,
        };
        let stopping = self.params.on(RECORD_STOP);
        if speed >= 1.0 && !stopping && self.platter >= 1.0 && self.homing >= 1.0 {
            return;
        }
        let rate = self.sample_rate;
        let spin = self.params.get(SPIN_DOWN).max(0.05) * rate;
        let beat = self.clock.samples_per_beat();
        let (mut now, per_sample) = beats;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            self.transport[0].write(*l);
            self.transport[1].write(*r);
            // ⛔ A new slice of the varispeed on every beat: locked to the tempo.
            let before = now;
            now += per_sample;
            let restart = now.floor() > before.floor();
            let mut frame = [*l, *r];
            if speed < 1.0 {
                for (side, sample) in frame.iter_mut().enumerate() {
                    let settings = SpliceSettings {
                        period: beat,
                        fade: 0.005 * rate,
                        rate: speed,
                        delay: 0.0,
                        reverse: 0.0,
                    };
                    *sample = self.varispeed[side].next(
                        &self.transport[side],
                        &settings,
                        restart,
                        &mut self.echo_dice,
                    );
                }
            }
            if stopping {
                self.platter = (self.platter - 1.0 / spin).max(0.0);
                self.homing = 0.0;
            } else if self.platter < 1.0 {
                self.platter = (self.platter + 4.0 / spin).min(1.0);
            } else if self.homing < 1.0 {
                self.homing = (self.homing + 1.0 / (0.02 * rate)).min(1.0);
            }
            if self.platter < 1.0 || self.homing < 1.0 {
                let speed = self.platter * self.platter;
                for (side, sample) in frame.iter_mut().enumerate() {
                    let slowed = self.stop[side].read(&self.transport[side], speed);
                    *sample = self.homing.mul_add(*sample - slowed, slowed);
                }
                if self.homing >= 1.0 {
                    for stop in &mut self.stop {
                        stop.home();
                    }
                }
            }
            *l = frame[0];
            *r = frame[1];
        }
    }
}

/// ⛔ `Wavelyne Lo-Fi`'s face side: the module order and the locks, read and edited, and a
/// preset laid over the locked modules (TASK-654's seams).
pub mod face;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::character::test_util::device;
    use crate::testing::{measure_latency, render, render_stereo, sine, GATE_RATE};

    /// The device itself, prepared.
    fn concrete() -> LoFi {
        let spec = crate::registry::find("lo_fi").expect("in the roster");
        let mut it = LoFi::new(spec);
        it.prepare(GATE_RATE, 512);
        it
    }

    /// Every module but `keep` switched off, the old wear and wobble with them, so one module
    /// is heard on its own.
    fn alone(device: &mut dyn StockDevice, keep: usize) {
        for (power, index) in [
            (0, SURFACE),
            (1, DRIFT),
            (2, GRIT),
            (3, CRUSH),
            (4, AMBIENCE),
            (5, LOSS),
        ] {
            device.set_param(index, if power == keep { 1.0 } else { 0.0 });
        }
        device.set_param(DROPOUTS, 0.0);
        device.set_param(CRACKLE, -90.0);
        device.set_param(WEAR_KHZ, 20.0);
        device.set_param(AGE, 0.0);
    }

    /// The loudest sample.
    fn peak(signal: &[f64]) -> f64 {
        signal
            .iter()
            .fold(0.0_f64, |most, sample| most.max(sample.abs()))
    }

    /// The largest difference between two takes.
    fn apart(a: &[f64], b: &[f64]) -> f64 {
        a.iter()
            .zip(b)
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
    }

    #[test]
    fn every_control_index_names_the_registrys_control() {
        let spec = crate::registry::find("lo_fi").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (MEDIUM, "medium"),
            (DROPOUTS, "dropouts"),
            (CRACKLE, "crackle"),
            (MIX, "mix"),
            (AMOUNT, "amount"),
            (SURFACE, "surface"),
            (NOISE_BED, "noise_bed"),
            (MOTOR_RUMBLE, "motor_rumble"),
            (SURFACE_MOVEMENT, "surface_movement"),
            (DRIFT, "drift"),
            (RECORD_SPEED, "record_speed"),
            (DRIFT_MOVEMENT, "drift_movement"),
            (GRIT, "grit"),
            (GRIT_MOVEMENT, "grit_movement"),
            (CRUSH, "crush"),
            (CRUSH_MOVEMENT, "crush_movement"),
            (AMBIENCE, "ambience"),
            (AMBIENCE_MOVEMENT, "ambience_movement"),
            (LOSS, "loss"),
            (LOSS_MOVEMENT, "loss_movement"),
            (FINISH_EQ, "finish_eq"),
            (RECORD_STOP, "record_stop"),
            (ECHO_MIX, "echo_mix"),
            (ECHO_LOOP, "echo_loop"),
            (OVERSAMPLING, "oversampling"),
            (SEED, "seed"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        assert_eq!(
            spec.params[AMBIENCE_TYPE].choices.len(),
            AMBIENCE_TYPES.len()
        );
        assert_eq!(spec.params[ERA].choices.len(), ERAS.len());
        assert_eq!(spec.params[DRIFT_SYNC].choices.len(), DRIFT_CYCLES.len());
        assert_eq!(spec.params[DRIFT_RANGE].choices.len(), DRIFT_RANGES.len());
        // ⚠ Every module's controls are its own, none named twice.
        let mut seen = std::collections::BTreeSet::new();
        for module in 0..6 {
            for index in module_controls(module) {
                assert!(seen.insert(*index), "control {index} is in two modules");
            }
        }
    }

    #[test]
    fn the_medium_selector_is_a_different_machine() {
        // ⛔ Tape, Vinyl and Converter each wobble and wear their own way.
        let input = sine(3_000.0, 0.4, 48_000, GATE_RATE);
        let run = |medium: f64| -> Vec<f64> {
            let mut wear = device("lo_fi");
            wear.set_param(MEDIUM, medium);
            wear.set_param(DROPOUTS, 0.0);
            wear.set_param(CRACKLE, -90.0);
            render(wear.as_mut(), &input, 480)
        };
        let media: Vec<Vec<f64>> = (0..3).map(|medium| run(f64::from(medium))).collect();
        for first in 0..3 {
            for second in first + 1..3 {
                assert!(
                    apart(&media[first], &media[second]) > 0.01,
                    "media {first} and {second} rendered the same thing"
                );
            }
        }
    }

    #[test]
    fn requantisation_really_quantises() {
        let input = sine(200.0, 0.5, 8_192, GATE_RATE);
        let mut wear = device("lo_fi");
        wear.set_param(BITS, 6.0);
        wear.set_param(DITHER, 0.0);
        wear.set_param(WOW, 0.0);
        wear.set_param(FLUTTER, 0.0);
        wear.set_param(DROPOUTS, 0.0);
        wear.set_param(CRACKLE, -90.0);
        wear.set_param(AGE, 0.0);
        wear.set_param(WEAR_KHZ, 20.0);
        let out = render(wear.as_mut(), &input, 128);
        let step = 1.0 / (2.0_f64.powi(6) * 0.5);
        let off_grid = out[4_096..]
            .iter()
            .filter(|sample| {
                let steps = *sample / step;
                (steps - steps.round()).abs() > 1e-6
            })
            .count();
        assert_eq!(off_grid, 0, "{off_grid} samples were not on the 6-bit grid");
    }

    #[test]
    fn a_seed_re_renders_identically_and_another_seed_moves_it() {
        // ⛔⛔ **TASK-647's Verify: a seed re-renders identically** — every module's movement
        // on, every random layer on: the same seed twice is the same bytes; another seed is
        // another take.
        let input = sine(250.0, 0.4, 48_000, GATE_RATE);
        let take = |seed: f64| -> Vec<f64> {
            let mut it = device("lo_fi");
            for (index, value) in [
                (DROPOUTS, 90.0),
                (CRACKLE, -30.0),
                (NOISE_BED, 7.0),
                (NOISE_LEVEL, -20.0),
                (SCRATCHES, 60.0),
                (SURFACE_MOVEMENT, 80.0),
                (DRIFT_MOVEMENT, 80.0),
                (GRIT_DRIVE, 12.0),
                (GRIT_MOVEMENT, 80.0),
                (SAMPLE_RATE, 8_000.0),
                (CRUSH_MOVEMENT, 80.0),
                (CUT_OUT, 40.0),
                (AMBIENCE, 1.0),
                (AMBIENCE_MOVEMENT, 80.0),
                (WANDER, 60.0),
                (LOSS_STEREO, 1.0),
                (CODEC, 60.0),
                (LOSS_MOVEMENT, 80.0),
                (ECHO_MIX, 40.0),
                (ECHO_REVERSE, 1.0),
                (ECHO_LOOP, 31.0),
                (SEED, seed),
            ] {
                it.set_param(index, value);
            }
            it.reset();
            render(it.as_mut(), &input, 441)
        };
        let first = take(5.0);
        assert_eq!(first, take(5.0), "the same seed rendered two takes");
        assert!(apart(&first, &take(6.0)) > 1e-3, "the seed reached nothing");
    }

    #[test]
    fn the_defaults_render_what_they_always_did() {
        // ⛔ Back-compat: a fresh device at its defaults is the old chain — the transport, the
        // groove's wear, the dropouts, at the latency it always declared.
        let mut it = device("lo_fi");
        assert_eq!(it.latency_samples(), 52);
        let measured = measure_latency(it.as_mut(), 8_192).expect("an impulse came out");
        assert!(measured.abs_diff(52) <= 8, "{measured}");
    }

    #[test]
    fn each_module_leaves_the_path_at_zero_and_off() {
        // ⛔ At zero (or switched off) a module is a true bypass; the device is then the line's
        // fixed delay and nothing else.
        let input = sine(440.0, 0.4, 24_000, GATE_RATE);
        for (amount_index, power_index, settings) in [
            (GRIT_AMOUNT, GRIT, vec![(GRIT_DRIVE, 24.0)]),
            (CRUSH_AMOUNT, CRUSH, vec![(BITS, 6.0)]),
            (AMBIENCE_AMOUNT, AMBIENCE, vec![(AMBIENCE, 1.0)]),
            (LOSS_AMOUNT, LOSS, vec![(WANDER, 100.0)]),
            (DRIFT_AMOUNT, DRIFT, vec![(WOW, 100.0)]),
        ] {
            let render_with = |extra: &[(usize, f64)]| -> Vec<f64> {
                let mut it = device("lo_fi");
                alone(it.as_mut(), 9);
                for (index, value) in &settings {
                    it.set_param(*index, *value);
                }
                for (index, value) in extra {
                    it.set_param(*index, *value);
                }
                render(it.as_mut(), &input, 128)
            };
            let clean = render_with(&[(power_index, 0.0)]);
            let zero = render_with(&[(power_index, 1.0), (amount_index, 0.0)]);
            let full = render_with(&[(power_index, 1.0), (amount_index, 100.0)]);
            assert!(
                apart(&clean, &zero) < 1e-12,
                "{amount_index} at zero changed the sound"
            );
            assert!(
                apart(&clean, &full) > 1e-3,
                "{amount_index} at full did nothing"
            );
        }
    }

    #[test]
    fn the_global_amount_scales_every_module_from_dry_to_full() {
        let input = sine(330.0, 0.4, 24_000, GATE_RATE);
        let run = |amount: f64| -> Vec<f64> {
            let mut it = device("lo_fi");
            it.set_param(DROPOUTS, 0.0);
            it.set_param(GRIT_DRIVE, 24.0);
            it.set_param(BITS, 6.0);
            it.set_param(AMOUNT, amount);
            render(it.as_mut(), &input, 128)
        };
        let full = run(100.0);
        let half = run(50.0);
        let none = run(0.0);
        // ⚠ At zero only the line's fixed delay is left.
        let mut delayed = vec![0.0; 52];
        delayed.extend_from_slice(&input[..input.len() - 52]);
        assert!(
            apart(&none[2_000..], &delayed[2_000..]) < 0.02,
            "an amount of zero was not dry"
        );
        let distance = |a: &[f64]| apart(&a[2_000..], &delayed[2_000..]);
        assert!(
            distance(&half) < distance(&full),
            "half was not between dry and full"
        );
    }

    #[test]
    fn a_noise_bed_is_made_in_code_and_rides_on_the_input() {
        // ⛔ Every bed sounds, and none sounds into silence.
        for bed in 1..=7 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 0);
            it.set_param(NOISE_BED, f64::from(bed));
            it.set_param(NOISE_LEVEL, -12.0);
            let quiet = vec![0.0; 24_000];
            assert!(
                peak(&render(it.as_mut(), &quiet, 128)) == 0.0,
                "bed {bed} hissed into silence"
            );
            it.reset();
            let mut input = vec![1e-3; 24_000];
            input.extend(vec![0.0; 48_000 * 4]);
            let out = render(it.as_mut(), &input, 128);
            let noise = peak(&out[12_000..24_000]);
            assert!(noise > 0.01, "bed {bed} made {noise}");
            assert!(
                peak(&out[out.len() - 4_800..]) < 1e-9,
                "bed {bed} never faded out"
            );
        }
    }

    #[test]
    fn the_noise_follows_and_ducks_under_the_input() {
        let run = |follow: f64, duck: f64, level: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 0);
            it.set_param(NOISE_BED, 1.0);
            it.set_param(NOISE_LEVEL, -20.0);
            it.set_param(NOISE_FOLLOW, follow);
            it.set_param(NOISE_DUCK, duck);
            it.set_param(MIX, 100.0);
            let input = vec![level; 48_000];
            let out = render(it.as_mut(), &input, 128);
            let noise: Vec<f64> = out[24_000..].iter().map(|sample| sample - level).collect();
            (noise.iter().map(|x| x * x).sum::<f64>() / noise.len() as f64).sqrt()
        };
        // ⚠ Followed: a quiet input has less noise than a loud one.
        assert!(run(100.0, 0.0, 0.01) < 0.5 * run(100.0, 0.0, 0.5));
        // ⚠ Ducked: a loud input pushes it down.
        assert!(run(0.0, 100.0, 0.5) < 0.5 * run(0.0, 0.0, 0.5));
    }

    #[test]
    fn the_noise_goes_before_or_after_the_rest() {
        // ⛔ Before, the crush colours the noise; after, it does not.
        let run = |routing: f64| -> Vec<f64> {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 0);
            it.set_param(CRUSH, 1.0);
            it.set_param(BITS, 6.0);
            it.set_param(DITHER, 0.0);
            it.set_param(NOISE_BED, 1.0);
            it.set_param(NOISE_LEVEL, -30.0);
            it.set_param(NOISE_ROUTING, routing);
            render(it.as_mut(), &vec![0.25; 24_000], 128)
        };
        let step = 1.0 / 32.0;
        let on_grid = |signal: &[f64]| {
            signal[12_000..]
                .iter()
                .all(|sample| ((sample / step) - (sample / step).round()).abs() < 1e-6)
        };
        assert!(on_grid(&run(1.0)), "before, the noise was not crushed");
        assert!(!on_grid(&run(0.0)), "after, the noise was crushed");
    }

    #[test]
    fn scratches_hum_and_rumble_are_heard() {
        for (index, value) in [(SCRATCHES, 120.0), (HUM, -30.0), (MOTOR_RUMBLE, -30.0)] {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 0);
            it.set_param(index, value);
            let input = sine(1_000.0, 0.01, 96_000, GATE_RATE);
            let out = render(it.as_mut(), &input, 128);
            let added: Vec<f64> = out[52..].iter().zip(&input).map(|(o, i)| o - i).collect();
            assert!(
                peak(&added[1_000..]) > 1e-3,
                "control {index} added nothing"
            );
        }
    }

    #[test]
    fn the_drift_range_is_the_latency_and_deeper_pulls_further() {
        let mut it = concrete();
        assert_eq!(it.latency_samples(), 52);
        it.set_param(DRIFT_RANGE, 1.0);
        assert_eq!(it.latency_samples(), 388);
        it.set_param(DRIFT_RANGE, 2.0);
        assert_eq!(it.latency_samples(), 1_204);
        let mut deep = device("lo_fi");
        deep.set_param(DRIFT_RANGE, 2.0);
        deep.set_param(WOW, 0.0);
        deep.set_param(FLUTTER, 0.0);
        let measured = measure_latency(deep.as_mut(), 16_384).expect("an impulse came out");
        assert!(measured.abs_diff(1_204) <= 16, "{measured}");
    }

    #[test]
    fn stereo_drift_decorrelates_the_sides() {
        let input = sine(2_000.0, 0.4, 48_000, GATE_RATE);
        let run = |stereo: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 1);
            it.set_param(WOW, 100.0);
            it.set_param(FLUTTER, 100.0);
            it.set_param(DRIFT_RANGE, 1.0);
            it.set_param(DRIFT_STEREO, stereo);
            let (left, right) = render_stereo(it.as_mut(), &input, &input, 128);
            apart(&left[4_800..], &right[4_800..])
        };
        assert!(run(0.0) < 1e-12);
        assert!(run(100.0) > 0.05);
    }

    #[test]
    fn the_drift_mix_blends_toward_the_steady_signal() {
        let input = sine(2_000.0, 0.4, 48_000, GATE_RATE);
        let run = |mix: f64| -> Vec<f64> {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 1);
            it.set_param(WOW, 100.0);
            it.set_param(DRIFT_RANGE, 1.0);
            it.set_param(DRIFT_MIX, mix);
            render(it.as_mut(), &input, 128)
        };
        let mut steady = vec![0.0; 388];
        steady.extend_from_slice(&input[..input.len() - 388]);
        let full = apart(&run(100.0)[4_800..], &steady[4_800..]);
        let none = apart(&run(0.0)[4_800..], &steady[4_800..]);
        assert!(none < 0.01 && full > 0.05, "{none} {full}");
    }

    #[test]
    fn a_synced_drift_cycles_with_the_tempo_and_its_shape_and_warp_bend_it() {
        // ⛔ The slow drift synced to a beat at 120 BPM cycles every 24,000 samples; shaped
        // toward a square it dwells at its ends; warped it leans.
        let mut it = concrete();
        it.set_param(DRIFT_SYNC, 1.0);
        it.refresh();
        let s = it.settings;
        let value = |beats: f64, shape: f64, warp: f64| -> f64 {
            let mut settings = s;
            settings.drift_shape = shape;
            settings.drift_warp = warp;
            it.chain.shaped_slow(&settings, beats, 0.0)
        };
        assert!((value(0.25, 0.0, 0.0) - 1.0).abs() < 1e-9);
        assert!((value(1.25, 0.0, 0.0) - value(0.25, 0.0, 0.0)).abs() < 1e-9);
        assert!(
            value(0.1, 1.0, 0.0) > 0.95,
            "a square should already be at its top"
        );
        assert!((value(0.25, 0.0, 0.8) - value(0.25, 0.0, 0.0)).abs() > 0.1);
        // ⚠ And it is heard: synced, the drift moves with the tempo.
        let input = sine(2_000.0, 0.4, 48_000, GATE_RATE);
        let run = |sync: f64| -> Vec<f64> {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 1);
            it.set_param(WOW, 100.0);
            it.set_param(DRIFT_RANGE, 1.0);
            it.set_param(DRIFT_SYNC, sync);
            render(it.as_mut(), &input, 128)
        };
        assert!(apart(&run(0.0), &run(1.0)) > 0.01);
        // ⚠ The record speeds turn the vinyl's transport faster.
        let slow = LoFiMedium::of(1, 0).rate_scale;
        let fast = LoFiMedium::of(1, 2).rate_scale;
        assert!(fast > 2.0 * slow);
        // ⚠ The wobble's wow share is what the transport puts at 0.61 Hz.
        let mut wobble = Wobble::default();
        let most = (0..96_000)
            .map(|_| wobble.advance(1.0, 0.0, GATE_RATE).abs())
            .fold(0.0_f64, f64::max);
        assert!((most - WOW_SHARE).abs() < 1e-3, "{most}");
    }

    #[test]
    fn the_grit_drives_harder_only_inside_its_focus_band_and_cuts_outside_it() {
        let low = sine(80.0, 0.5, 48_000, GATE_RATE);
        let run = |focus_low: f64, cut: f64| -> Vec<f64> {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 2);
            it.set_param(GRIT_DRIVE, 30.0);
            it.set_param(GRIT_LOW, focus_low);
            it.set_param(GRIT_HIGH, 20_000.0);
            it.set_param(GRIT_CUT, cut);
            render(it.as_mut(), &low, 128)
        };
        let whole = run(20.0, 0.0);
        let focused = run(1_000.0, 0.0);
        let cut = run(1_000.0, 1.0);
        let harmonics =
            |signal: &[f64]| crate::testing::magnitude_at(&signal[24_000..], 240.0, GATE_RATE);
        assert!(
            harmonics(&focused) < 0.3 * harmonics(&whole),
            "the lows were driven anyway"
        );
        assert!(
            peak(&cut[24_000..]) < 0.1 * peak(&focused[24_000..]),
            "the cut left the lows"
        );
    }

    #[test]
    fn each_grit_character_is_its_own_curve_and_overload_chokes() {
        let input = sine(220.0, 0.5, 24_000, GATE_RATE);
        let takes: Vec<Vec<f64>> = (0..7)
            .map(|kind| {
                let mut it = device("lo_fi");
                alone(it.as_mut(), 2);
                it.set_param(GRIT_DRIVE, 18.0);
                it.set_param(GRIT_TYPE, f64::from(kind));
                render(it.as_mut(), &input, 128)
            })
            .collect();
        for a in 0..7 {
            for b in a + 1..7 {
                assert!(
                    apart(&takes[a], &takes[b]) > 1e-3,
                    "characters {a} and {b} are the same"
                );
            }
        }
        let loud = |overload: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 2);
            it.set_param(GRIT_DRIVE, 6.0);
            it.set_param(OVERLOAD, overload);
            peak(&render(it.as_mut(), &input, 128)[12_000..])
        };
        assert!(loud(100.0) < loud(0.0), "overload did not choke");
    }

    #[test]
    fn the_crusher_holds_its_rate_and_each_law_is_its_own() {
        // ⛔ At 4 kHz the held value changes at most every twelve samples.
        let input = sine(330.0, 0.5, 24_000, GATE_RATE);
        let mut it = device("lo_fi");
        alone(it.as_mut(), 3);
        it.set_param(SAMPLE_RATE, 4_000.0);
        let out = render(it.as_mut(), &input, 128);
        let changes = out[12_000..]
            .windows(2)
            .filter(|pair| pair[0] != pair[1])
            .count();
        assert!(changes <= 12_000 / 12 + 2, "{changes} changes");
        // ⚠ The five depth laws and the four rate laws all differ — over a signal hot enough
        // that clipping before the steps is heard.
        let input: Vec<f64> = input.iter().map(|x| x * 3.0).collect();
        let take = |bit_mode: usize, rate_mode: usize| -> Vec<f64> {
            let mut crusher = Crusher::default();
            let settings = CrushSettings {
                bits: 4.0,
                rate_hz: 6_000.0,
                smooth: 0.0,
                drive: 1.0,
                bit_mode,
                rate_mode,
            };
            input
                .iter()
                .map(|x| crusher.process([*x, *x], &settings, GATE_RATE)[0])
                .collect()
        };
        for a in 0..5 {
            for b in a + 1..5 {
                assert!(
                    apart(&take(a, 0), &take(b, 0)) > 1e-3,
                    "depth laws {a} and {b}"
                );
            }
        }
        for a in 0..4 {
            for b in a + 1..4 {
                assert!(
                    apart(&take(0, a), &take(0, b)) > 1e-3,
                    "rate laws {a} and {b}"
                );
            }
        }
    }

    #[test]
    fn the_crush_smooths_its_steps_and_its_cut_out_chokes() {
        let input = sine(330.0, 0.5, 24_000, GATE_RATE);
        let edges = |smooth: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 3);
            it.set_param(SAMPLE_RATE, 2_000.0);
            it.set_param(CRUSH_SMOOTH, smooth);
            let out = render(it.as_mut(), &input, 128);
            out[12_000..]
                .windows(2)
                .fold(0.0_f64, |most, pair| most.max((pair[1] - pair[0]).abs()))
        };
        assert!(edges(90.0) < 0.5 * edges(0.0));
        let mut it = device("lo_fi");
        alone(it.as_mut(), 3);
        it.set_param(CUT_OUT, 100.0);
        let quiet = sine(330.0, 0.05, 24_000, GATE_RATE);
        let out = render(it.as_mut(), &quiet, 128);
        assert!(
            peak(&out[12_000..]) < 0.01,
            "a failing battery still played {}",
            peak(&out[12_000..])
        );
    }

    #[test]
    fn every_ambience_type_rings_out_its_own_way() {
        let mut impulse = vec![0.0; 48_000];
        impulse[100] = 1.0;
        let mut tails = Vec::new();
        for kind in 0..AMBIENCE_TYPES.len() {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 4);
            it.set_param(AMBIENCE_AMOUNT, 100.0);
            #[allow(clippy::cast_precision_loss)]
            it.set_param(AMBIENCE_TYPE, kind as f64);
            let out = render(it.as_mut(), &impulse, 128);
            let energy: f64 = out[4_800..].iter().map(|x| x * x).sum();
            assert!(energy > 1e-6, "type {kind} rang nothing");
            tails.push(out);
        }
        for a in 0..tails.len() {
            for b in a + 1..tails.len() {
                assert!(
                    apart(&tails[a], &tails[b]) > 1e-6,
                    "types {a} and {b} are the same"
                );
            }
        }
    }

    #[test]
    fn the_ambience_decay_stretch_width_and_duck_shape_the_tail() {
        let mut impulse = vec![0.0; 96_000];
        impulse[100] = 1.0;
        let late_energy = |index: usize, value: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 4);
            it.set_param(AMBIENCE_AMOUNT, 100.0);
            it.set_param(index, value);
            let out = render(it.as_mut(), &impulse, 128);
            out[48_000..].iter().map(|x| x * x).sum()
        };
        assert!(late_energy(DECAY, 4.0) > 4.0 * late_energy(DECAY, 0.5));
        assert!(late_energy(TAIL_STRETCH, 100.0) > late_energy(TAIL_STRETCH, -100.0));
        let side = |width: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 4);
            it.set_param(AMBIENCE_AMOUNT, 100.0);
            it.set_param(AMBIENCE_WIDTH, width);
            let (left, right) = render_stereo(it.as_mut(), &impulse, &impulse, 128);
            apart(&left[4_800..], &right[4_800..])
        };
        assert!(side(0.0) < 1e-12 && side(200.0) > side(100.0));
        let ducked = |duck: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 4);
            it.set_param(AMBIENCE_AMOUNT, 100.0);
            it.set_param(AMBIENCE_DUCK, duck);
            let out = render(it.as_mut(), &sine(200.0, 0.5, 24_000, GATE_RATE), 128);
            peak(&out[12_000..])
        };
        assert!(ducked(100.0) < ducked(0.0));
    }

    #[test]
    fn the_loss_wanders_flutters_and_drops_out_linked_or_apart() {
        let input = vec![0.5; 96_000];
        let run = |index: usize, independent: f64| -> (Vec<f64>, Vec<f64>) {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 5);
            it.set_param(index, 100.0);
            it.set_param(LOSS_STEREO, independent);
            render_stereo(it.as_mut(), &input, &input, 128)
        };
        for index in [WANDER, LEVEL_FLUTTER] {
            let (left, right) = run(index, 0.0);
            let low = left[4_800..].iter().copied().fold(f64::INFINITY, f64::min);
            assert!(low < 0.45, "control {index} did not move the level: {low}");
            assert!(apart(&left, &right) < 1e-12, "linked sides came apart");
            let (left, right) = run(index, 1.0);
            assert!(
                apart(&left, &right) > 1e-3,
                "independent sides moved together"
            );
        }
        let mut it = device("lo_fi");
        alone(it.as_mut(), 5);
        it.set_param(DROPOUTS, 120.0);
        let out = render(it.as_mut(), &input, 128);
        assert!(
            out[4_800..].iter().any(|sample| *sample < 0.4),
            "no dropout in two seconds"
        );
    }

    #[test]
    fn the_codec_smears_repeats_and_freezes_packets() {
        let input = sine(1_000.0, 0.4, 96_000, GATE_RATE);
        let mut it = concrete();
        alone(&mut it, 5);
        it.set_param(CODEC, 100.0);
        let out = render(&mut it, &input, 128);
        let mut delayed = vec![0.0; 52];
        delayed.extend_from_slice(&input[..input.len() - 52]);
        assert!(apart(&out[4_800..], &delayed[4_800..]) > 0.05);
        // ⚠ Two seconds is a hundred packets; at full smear about a third are lost.
        assert!(
            it.chain.lost_packets > 10,
            "{} packets lost",
            it.chain.lost_packets
        );
    }

    #[test]
    fn silence_stays_silent_with_every_module_moving_and_the_dither_on() {
        // ⛔⛔ **TASK-647's Verify: silence stays silent.** The dither rides on the input's
        // activity, as it always did, so a crushed, dithered chain with every module on and
        // moving, every noise source up and the echo carrying all five modules answers silence
        // with silence ...
        let mut it = device("lo_fi");
        for (index, value) in [
            (CRUSH, 1.0),
            (BITS, 8.0),
            (DITHER, 1.0),
            (SAMPLE_RATE, 8_000.0),
            (CRUSH_MOVEMENT, 100.0),
            (SURFACE_MOVEMENT, 100.0),
            (DRIFT_MOVEMENT, 100.0),
            (GRIT, 1.0),
            (GRIT_DRIVE, 12.0),
            (GRIT_MOVEMENT, 100.0),
            (AMBIENCE, 1.0),
            (AMBIENCE_MOVEMENT, 100.0),
            (LOSS, 1.0),
            (WANDER, 60.0),
            (CODEC, 60.0),
            (LOSS_MOVEMENT, 100.0),
            (NOISE_BED, 1.0),
            (NOISE_LEVEL, -20.0),
            (CRACKLE, -30.0),
            (SCRATCHES, 60.0),
            (HUM, -40.0),
            (MOTOR_RUMBLE, -40.0),
            (ECHO_MIX, 50.0),
            (ECHO_FEEDBACK, 60.0),
            (ECHO_LOOP, 31.0),
        ] {
            it.set_param(index, value);
        }
        let out = render(it.as_mut(), &vec![0.0; 96_000], 128);
        assert!(
            out.iter().all(|sample| *sample == 0.0),
            "silence came out at {}",
            peak(&out)
        );
        // ... and once a signal has gone, the dither goes with it: the crushed tail ends in
        // true silence, never in a bed of dither.
        let mut it = device("lo_fi");
        alone(it.as_mut(), 3);
        it.set_param(BITS, 8.0);
        it.set_param(DITHER, 1.0);
        let mut input = sine(330.0, 0.4, 12_000, GATE_RATE);
        input.resize(5 * 48_000, 0.0);
        let out = render(it.as_mut(), &input, 128);
        assert!(peak(&out[1_000..12_000]) > 0.1, "the crush passed nothing");
        let tail = &out[4 * 48_000..];
        assert!(
            tail.iter().all(|sample| *sample == 0.0),
            "the dither outlived the signal at {}",
            peak(tail)
        );
    }

    #[test]
    fn every_module_moves_on_its_own_seeded_movement() {
        let input = sine(330.0, 0.4, 48_000, GATE_RATE);
        for (power, index, setup) in [
            (
                0,
                SURFACE_MOVEMENT,
                vec![(NOISE_BED, 1.0), (NOISE_LEVEL, -20.0)],
            ),
            (1, DRIFT_MOVEMENT, vec![(WOW, 50.0)]),
            (2, GRIT_MOVEMENT, vec![(GRIT_DRIVE, 6.0)]),
            (3, CRUSH_MOVEMENT, vec![(SAMPLE_RATE, 8_000.0)]),
            (4, AMBIENCE_MOVEMENT, vec![(AMBIENCE, 1.0)]),
            (5, LOSS_MOVEMENT, vec![(DROPOUTS, 60.0), (WANDER, 60.0)]),
        ] {
            let run = |movement: f64, seed: f64| -> Vec<f64> {
                let mut it = device("lo_fi");
                alone(it.as_mut(), power);
                for (control, value) in &setup {
                    it.set_param(*control, *value);
                }
                it.set_param(index, movement);
                it.set_param(SEED, seed);
                render(it.as_mut(), &input, 128)
            };
            let moving = run(100.0, 3.0);
            assert!(
                apart(&run(0.0, 3.0), &moving) > 1e-4,
                "movement {index} moved nothing"
            );
            // ⛔ Its own seeded movement: the same seed re-renders it identically, another seed
            // moves it another way.
            assert_eq!(moving, run(100.0, 3.0), "movement {index} is not seeded");
            assert!(
                apart(&moving, &run(100.0, 4.0)) > 1e-6,
                "movement {index} ignored the seed"
            );
        }
        // ⚠ A movement is smooth and stays in its range.
        let mut movement = Movement::new(3, "test/movement");
        let mut last = movement.next(1.0, GATE_RATE);
        for _ in 0..96_000 {
            let now = movement.next(1.0, GATE_RATE);
            assert!(now.abs() <= 1.0 && (now - last).abs() < 1e-3);
            last = now;
        }
    }

    #[test]
    fn the_finishing_cuts_tone_and_era_shape_the_output() {
        let at = |index: usize, value: f64, freq: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 9);
            it.set_param(index, value);
            crate::testing::measure_db_at(it.as_mut(), freq, GATE_RATE)
        };
        assert!(at(LOW_CUT, 500.0, 60.0) < -15.0);
        assert!(at(HIGH_CUT, 2_000.0, 10_000.0) < -20.0);
        assert!(at(TONE, 100.0, 8_000.0) > 5.0);
        assert!(at(ERA, 1.0, 12_000.0) < -15.0);
        // ⚠ Hard is steeper than soft.
        let slope = |hard: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 9);
            it.set_param(HIGH_CUT, 2_000.0);
            it.set_param(CUT_SLOPE, hard);
            crate::testing::measure_db_at(it.as_mut(), 8_000.0, GATE_RATE)
        };
        assert!(slope(1.0) < slope(0.0) - 10.0);
        // ⚠ Each voicing is its own response, and the EQ's power takes it all out.
        let voiced: Vec<f64> = (0..4)
            .map(|voicing| {
                let mut it = device("lo_fi");
                alone(it.as_mut(), 9);
                it.set_param(TONE, 80.0);
                it.set_param(TONE_VOICING, f64::from(voicing));
                crate::testing::measure_db_at(it.as_mut(), 6_000.0, GATE_RATE)
            })
            .collect();
        for a in 0..4 {
            for b in a + 1..4 {
                assert!((voiced[a] - voiced[b]).abs() > 0.5, "voicings {a} and {b}");
            }
        }
        let mut it = device("lo_fi");
        alone(it.as_mut(), 9);
        it.set_param(HIGH_CUT, 2_000.0);
        it.set_param(FINISH_EQ, 0.0);
        assert!(crate::testing::measure_db_at(it.as_mut(), 10_000.0, GATE_RATE).abs() < 0.1);
    }

    #[test]
    fn glue_soft_clip_width_and_level_match_finish_it() {
        let loud = sine(200.0, 0.9, 24_000, GATE_RATE);
        let peak_with = |index: usize, value: f64| -> f64 {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 9);
            it.set_param(INPUT, 12.0);
            it.set_param(index, value);
            peak(&render(it.as_mut(), &loud, 128)[12_000..])
        };
        assert!(peak_with(SOFT_CLIP, 1.0) <= 1.0 + 1e-9);
        assert!(peak_with(GLUE, 100.0) < peak_with(GLUE, 0.0));
        let mut it = device("lo_fi");
        alone(it.as_mut(), 9);
        it.set_param(WIDTH, 0.0);
        let other = sine(300.0, 0.4, 24_000, GATE_RATE);
        let (left, right) = render_stereo(it.as_mut(), &loud, &other, 128);
        assert!(apart(&left, &right) < 1e-12, "a width of zero was not mono");
        let mut it = device("lo_fi");
        alone(it.as_mut(), 9);
        it.set_param(OUTPUT, -12.0);
        it.set_param(LEVEL_MATCH, 1.0);
        let out = render(it.as_mut(), &sine(200.0, 0.5, 96_000, GATE_RATE), 128);
        assert!(
            (peak(&out[72_000..]) - 0.5).abs() < 0.05,
            "matched to {}",
            peak(&out[72_000..])
        );
    }

    #[test]
    fn varispeed_and_the_record_stop_slow_the_transport() {
        let input = sine(1_000.0, 0.5, 96_000, GATE_RATE);
        let mut it = device("lo_fi");
        alone(it.as_mut(), 9);
        it.set_param(VARISPEED, 1.0);
        let out = render(it.as_mut(), &input, 128);
        let half = crate::testing::magnitude_at(&out[48_000..], 500.0, GATE_RATE);
        let whole = crate::testing::magnitude_at(&out[48_000..], 1_000.0, GATE_RATE);
        assert!(
            half > whole,
            "half speed left {whole} at 1 kHz and {half} at 500 Hz"
        );
        let mut it = concrete();
        alone(&mut it, 9);
        it.set_param(RECORD_STOP, 1.0);
        it.set_param(SPIN_DOWN, 0.5);
        let out = render(&mut it, &input, 128);
        assert!(peak(&out[48_000..]) < 1e-3, "a stopped record still played");
        it.set_param(RECORD_STOP, 0.0);
        let back = render(&mut it, &input, 128);
        assert!(
            peak(&back[24_000..]) > 0.45,
            "the record never came back up to speed"
        );
    }

    #[test]
    fn the_echo_repeats_degrades_in_its_loop_and_self_oscillates_bounded() {
        let mut click = vec![0.0; 96_000];
        click[200] = 1.0;
        let run = |settings: &[(usize, f64)]| -> Vec<f64> {
            let mut it = device("lo_fi");
            alone(it.as_mut(), 9);
            it.set_param(ECHO_MIX, 100.0);
            it.set_param(ECHO_TIME, 100.0);
            for (index, value) in settings {
                it.set_param(*index, *value);
            }
            render(it.as_mut(), &click, 128)
        };
        let plain = run(&[(ECHO_FEEDBACK, 50.0)]);
        let first = 200 + 52 + 4_800;
        assert!(
            plain[first - 4..first + 4].iter().any(|x| x.abs() > 0.4),
            "no first repeat"
        );
        // ⛔ The loop carries a module: the crush in the loop steps every repeat again, so the
        // later repeats differ from the same crush outside it.
        let crush = [
            (CRUSH, 1.0),
            (BITS, 6.0),
            (DITHER, 0.0),
            (ECHO_FEEDBACK, 70.0),
        ];
        let outside = run(&crush);
        let mut inside_settings = crush.to_vec();
        inside_settings.push((ECHO_LOOP, 4.0));
        let inside = run(&inside_settings);
        assert!(apart(&outside[first + 4_000..], &inside[first + 4_000..]) > 1e-3);
        // ⛔ Past unity it rings at a level, never running away.
        let ringing = run(&[(ECHO_FEEDBACK, 110.0)]);
        assert!(ringing.iter().all(|x| x.is_finite() && x.abs() < 3.0));
        // ⚠ Pitched, the repeats move.
        let pitched = run(&[(ECHO_FEEDBACK, 0.0), (ECHO_PITCH, 12.0)]);
        assert!(apart(&pitched, &run(&[(ECHO_FEEDBACK, 0.0)])) > 0.1);
    }

    /// ⛔ Review of M13 (slice 6): **the Oversampling moves by a fresh build, never live** — a
    /// live move changed nothing the modules ran until the next rebuild.
    #[test]
    fn the_oversampling_moves_by_a_fresh_build_never_live() {
        let it = device("lo_fi");
        assert!(!it.param_is_realtime(OVERSAMPLING));
        assert!(
            it.param_is_realtime(MIX),
            "every other control still moves live"
        );
    }

    #[test]
    fn oversampling_the_drive_declares_its_latency() {
        let mut it = device("lo_fi");
        it.set_param(OVERSAMPLING, 2.0);
        it.prepare(GATE_RATE, 512);
        let declared = it.latency_samples() as usize;
        assert!(declared > 52, "{declared}");
        let measured = measure_latency(it.as_mut(), 16_384).expect("an impulse came out");
        assert!(
            measured.abs_diff(declared) <= 16,
            "declared {declared}, measured {measured}"
        );
    }

    #[test]
    fn the_module_order_and_the_locks_are_its_own_data() {
        let mut it = concrete();
        assert_eq!(it.recipe_leaves_out(), None);
        let state = LoFiState {
            order: [
                MODULE_CRUSH,
                MODULE_GRIT,
                MODULE_LOSS,
                MODULE_DRIFT,
                MODULE_AMBIENCE,
            ],
            locks: 0b000100,
        };
        assert!(it.load_state(&state.encode()));
        assert_eq!(it.recipe_leaves_out(), Some("loFiModuleOrder"));
        assert!(!it.load_state(&[0; 3]));
        let mut doubled = state.encode();
        doubled[5] = doubled[4];
        assert!(!it.load_state(&doubled));
        // ⛔ The order is heard: crushing before the drive is not driving before the crush.
        let input = sine(220.0, 0.5, 24_000, GATE_RATE);
        let run = |order: [u8; 5]| -> Vec<f64> {
            let mut it = concrete();
            alone(&mut it, 9);
            it.set_param(GRIT, 1.0);
            it.set_param(CRUSH, 1.0);
            it.set_param(GRIT_DRIVE, 24.0);
            it.set_param(BITS, 6.0);
            it.set_param(DITHER, 0.0);
            assert!(it.load_state(&LoFiState { order, locks: 0 }.encode()));
            render(&mut it, &input, 128)
        };
        assert!(apart(&run(DEFAULT_ORDER), &run(state.order)) > 1e-3);
        // ⛔ A locked module keeps its controls through a preset load.
        let spec = crate::registry::find("lo_fi").expect("in the roster");
        let current = spec.defaults();
        let mut incoming = current.clone();
        incoming[GRIT_DRIVE] = 30.0;
        incoming[BITS] = 8.0;
        let loaded = keep_locked(&current, &incoming, 0b000100);
        assert!(
            (loaded[GRIT_DRIVE] - current[GRIT_DRIVE]).abs() < 1e-12,
            "the locked grit moved"
        );
        assert!(
            (loaded[BITS] - 8.0).abs() < 1e-12,
            "an unlocked module did not load"
        );
    }

    /// Whether `x` is subnormal: not zero, and under the smallest normal `f64`.
    fn subnormal(x: f64) -> bool {
        x != 0.0 && x.abs() < f64::MIN_POSITIVE
    }

    /// ⛔⛔ **A smoothed crush dies to zero, never into the subnormals** (TASK-653's fault). ▶ The
    /// smoothing one-pole in [`LoFi::crush`] had no flush: once the requantiser rounded a dying
    /// tail to exact zero, the one-pole decayed by its `keep` a sample down through the
    /// subnormals and, at a `keep` over one half, stuck at the smallest of them for good — the
    /// gate's rule 1 caught it on two drafts. The Cut-Out's gain, the module's other one-pole,
    /// closed the same way. ⛔ After a phrase, ten seconds of silence at ten bits and under:
    /// neither one-pole's state nor any sample out is ever subnormal.
    #[test]
    fn a_smoothed_crush_dies_to_zero_never_into_the_subnormals() {
        let phrase = sine(330.0, 0.5, 24_000, GATE_RATE);
        let silence = vec![0.0; 480];
        for bits in [10.0, 8.0, 4.0] {
            for (smooth, cut_out) in [(60.0, 0.0), (100.0, 0.0), (90.0, 60.0)] {
                let mut it = concrete();
                alone(&mut it, 3);
                it.set_param(BITS, bits);
                it.set_param(CRUSH_SMOOTH, smooth);
                it.set_param(CUT_OUT, cut_out);
                let _ = render_stereo(&mut it, &phrase, &phrase, 128);
                for block in 0..1_000 {
                    let (left, right) = render_stereo(&mut it, &silence, &silence, 128);
                    let stuck = left.iter().chain(&right).find(|x| subnormal(**x));
                    let state = [&it.chain, &it.looped]
                        .iter()
                        .flat_map(|modules| {
                            [
                                modules.crush_last[0],
                                modules.crush_last[1],
                                modules.cut_gain,
                            ]
                        })
                        .find(|x| subnormal(*x));
                    assert!(
                        stuck.is_none() && state.is_none(),
                        "{bits} bits, smooth {smooth} %, cut-out {cut_out} %: subnormal {:?} out, {:?} in its state, {block} blocks into the silence",
                        stuck,
                        state
                    );
                }
            }
        }
    }

    /// ⚠ **Measuring, not a gate** (`-- --ignored --nocapture`): a 480-frame block's cost in the
    /// silence after a smoothed crush's tail, against the same crush unsmoothed — what the
    /// subnormals cost before the flush (TASK-653's fault).
    #[test]
    #[ignore = "measuring: run by hand with --nocapture"]
    fn measure_a_smoothed_crush_in_the_silence() {
        let cost = |smooth: f64| -> f64 {
            let mut it = concrete();
            alone(&mut it, 3);
            it.set_param(BITS, 8.0);
            it.set_param(CRUSH_SMOOTH, smooth);
            let _ = render_stereo(
                &mut it,
                &sine(330.0, 0.5, 24_000, GATE_RATE),
                &sine(330.0, 0.5, 24_000, GATE_RATE),
                480,
            );
            let (mut left, mut right) = (vec![0.0; 480], vec![0.0; 480]);
            let mut run = |blocks: u32| {
                for _ in 0..blocks {
                    left.fill(0.0);
                    right.fill(0.0);
                    let mut block = crate::device::Block {
                        lanes: [&mut left, &mut right],
                        notes: &[],
                        context: crate::device::Context {
                            sample_rate: GATE_RATE,
                            rolling: true,
                            ..crate::device::Context::default()
                        },
                    };
                    it.process(&mut block);
                    std::hint::black_box(&left);
                }
            };
            // Two seconds for the tail to die (or stick), then ten measured.
            run(200);
            let blocks = 1_000;
            let start = std::time::Instant::now();
            run(blocks);
            start.elapsed().as_secs_f64() / f64::from(blocks) * 1e6
        };
        let (plain, smoothed) = (cost(0.0), cost(90.0));
        println!(
            "a 480-frame block of silence after the tail: unsmoothed {plain:.2} us, smoothed {smoothed:.2} us ({:.2}x)",
            smoothed / plain
        );
    }

    #[test]
    fn its_readings_say_what_each_module_and_the_record_are_doing_now() {
        use super::face_reading as at;
        let mut it = concrete();
        it.set_param(WOW, 60.0);
        it.set_param(GRIT_MOVEMENT, 100.0);
        let _ = render(&mut it, &sine(220.0, 0.5, 4_800, GATE_RATE), 480);
        let mut out = [0.0_f32; READINGS];
        assert!(it.readings(&mut out));
        // ⛔ A module that moves reads its movement now; one that does not reads nothing.
        assert!(
            out[at::GRIT] != 0.0 && out[at::GRIT].abs() <= 1.0,
            "{}",
            out[at::GRIT]
        );
        assert!(out[at::CRUSH].abs() < 1e-9, "{}", out[at::CRUSH]);
        assert!(
            (out[at::PLATTER] - 1.0).abs() < 1e-6,
            "{}",
            out[at::PLATTER]
        );
        assert!(
            out[at::HEAD] != 0.0 && out[at::HEAD].abs() <= 1.0,
            "{}",
            out[at::HEAD]
        );
        // ⚠ Drift off, its head sits still at the centre.
        it.set_param(DRIFT, 0.0);
        let _ = render(&mut it, &sine(220.0, 0.5, 4_800, GATE_RATE), 480);
        assert!(it.readings(&mut out));
        assert!(out[at::HEAD].abs() < 1e-9, "{}", out[at::HEAD]);
    }
}
