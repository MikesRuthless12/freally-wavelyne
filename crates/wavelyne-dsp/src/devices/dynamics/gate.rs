//! ⛔⛔ **`Wavelyne Gate` — and the one gate engine both of Wavelyne's gates run on**
//! (TASK-627).
//!
//! ▶ **One engine, two gates.** `Wavelyne Gate` and `Wavelyne Smart Gate` decide the same
//! thing — how far to open at this level — and two independently written gates would be two
//! answers to "6 dB of hysteresis at −40", found by A/B-ing them on one snare. So the detector,
//! the open/close state, the hold and the gain law live here once ([`GateLane`], [`GateLaw`]),
//! and each device only says what it hears and what it keeps for itself:
//!
//! - **`Wavelyne Gate`** keeps the audio look-ahead and the oversampling (both cost latency),
//!   the stereo link from linked to cross-linked, left/right or mid/side, separate wet and dry
//!   levels, a held note on another track opening it, and the two styles no other gate has —
//!   *Lift* (upward expansion) and *Duck* (inverted gating on its own detector).
//! - **`Wavelyne Smart Gate`** keeps what makes it itself — it opens for a note the arrangement
//!   says is coming — at zero latency, with the downward styles of this engine.
//!
//! ## ⛔ The styles, by behaviour (names ours)
//!
//! 1. **Gate** — the classic channel-strip gate and expander: a peak detector, two thresholds
//!    (hysteresis), a hold, and below the closing point a downward expansion at the ratio,
//!    floored at the range. Above about 5:1 it is a gate. **This is the device as it was**: at
//!    its old controls it renders bit for bit what it rendered before (`legacy_*` tests). ⚠ Its
//!    detector rises and falls at the Attack alike, so on a steady tone it reads the average
//!    rectified level (a sine 3.9 dB under its peak) — kept, because changing it would move
//!    every saved threshold.
//! 2. **Smooth** — the low-flutter, low-distortion gate: it does not follow the waveform below
//!    the threshold at all, it only opens and closes, crossfading in the linear domain between
//!    the range and unity, and it decides by how open it already is (over half open is open), so
//!    a gate halfway through opening never snaps shut. **This is `Wavelyne Smart Gate` as it
//!    was**, which is why that device defaults to it.
//! 3. **Voice** — opens softly on breaths and closes gently: an RMS detector, a soft knee of at
//!    least 12 dB (a breath just under the threshold is turned down, not cut), an attack of at
//!    least a millisecond and twice the release.
//! 4. **Expander** — follows a string's decay (best at 2:1–5:1): an RMS detector and a
//!    continuous downward expansion with no open/closed jump, so the gain falls with the note.
//! 5. **Lift** — an upward expander: what is above the threshold is raised by the Ratio Up,
//!    up to the range (24 dB at most); below it nothing happens.
//! 6. **Duck** — inverted gating: where the gate would open, the signal is turned down to the
//!    range, with the gate's own hysteresis, hold and look-ahead. ⚠ Never `Wavelyne Ducker`'s
//!    sound: that one is the keyed compressor-style ducker (`wavelyne_studio::ducker`); this one
//!    is a gate turned upside down.
//!
//! ⚠ **Programme-dependent times in the four new styles** (Voice, Expander, Lift, Duck): the
//! attack shortens the further over the threshold a hit lands (`/ (1 + over / 12 dB)`), and the
//! release after a short burst is half the set release, growing to all of it once the gate has
//! been open half a second. The two old styles keep fixed times, so no saved project moves.
//!
//! ⛔ **Patents**: gates, expanders and duckers with hysteresis, hold and look-ahead are hardware
//! practice since the early 1980s (`patents-M12-M14.md`: clear).

use super::{expansion_below_db, ms_to_samples, MAX_LOOKAHEAD_MS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{butterworth_q, Band, Svf};
use crate::level;
use crate::oversample::Oversampler;

// ─────────────────────────────────────────────────────────────────────────────
// The engine
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ `Wavelyne Gate`'s styles, in panel order — see the module note for each. ⚠ The registry
/// spells them out (it cannot reach this module); the index test holds the two together.
#[cfg(test)]
pub(crate) const STYLES: [&str; 6] = ["Gate", "Smooth", "Voice", "Expander", "Lift", "Duck"];

/// ⛔ The sidechain filter's slopes, in panel order — held to the registry's the same way.
#[cfg(test)]
pub(crate) const SLOPES: [&str; 3] = ["12 dB/oct", "24 dB/oct", "48 dB/oct"];

/// How many second-order sections each slope is.
const SLOPE_SECTIONS: [usize; 3] = [1, 2, 4];

/// The most sections one side of the key filter runs (48 dB/oct).
const MAX_KEY_SECTIONS: usize = 4;

/// ⛔ The softest knee *Voice* runs, in decibels — a breath just under the threshold is turned
/// down, not cut.
const VOICE_KNEE_DB: f64 = 12.0;

/// ⛔ The most *Lift* raises anything, in decibels (the old Ratio Up's own cap).
const LIFT_CAP_DB: f64 = 24.0;

/// ⚠ How far over the threshold halves a new style's attack, in decibels.
const ATTACK_DRIVE_DB: f64 = 12.0;

/// ⚠ How long a new style must have been open before its release is the full set release.
const RELEASE_GROWS_OVER_S: f64 = 0.5;

/// ⛔ **What a gate does with a level** — one of `STYLES`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GateStyle {
    /// The classic channel-strip gate and expander. The old `Wavelyne Gate`.
    #[default]
    Gate,
    /// Open or closed, crossfaded in the linear domain. The old `Wavelyne Smart Gate`.
    Smooth,
    /// Soft on breaths, gentle on the close.
    Voice,
    /// A continuous downward expander that follows a decay.
    Expander,
    /// An upward expander.
    Lift,
    /// Inverted gating.
    Duck,
}

impl GateStyle {
    /// The style at `index` of `STYLES`; ⚠ anything past the end is the first.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Smooth,
            2 => Self::Voice,
            3 => Self::Expander,
            4 => Self::Lift,
            5 => Self::Duck,
            _ => Self::Gate,
        }
    }

    /// ⛔ **The detector each style hears through**: its law, attack and release in seconds.
    ///
    /// ⚠ *Gate* is the old `Wavelyne Gate`'s exactly (a peak follower whose attack and release
    /// are both the gate's own Attack) and *Smooth* the old `Wavelyne Smart Gate`'s (1 ms and
    /// 50 ms), so neither old device's detector moved.
    ///
    /// ⚠ *Lift* is a continuous curve, so its peak detector lets go over 50 ms rather than at
    /// the attack: a detector that fell between a sine's peaks would read it several decibels
    /// low and lift it less than its curve says.
    fn detector(self, attack_s: f64) -> (Detection, f64, f64) {
        match self {
            Self::Gate | Self::Duck => (Detection::Peak, attack_s, attack_s),
            Self::Lift => (Detection::Peak, attack_s, 0.05),
            Self::Smooth => (Detection::Peak, 0.001, 0.05),
            Self::Voice => (Detection::Rms, attack_s.max(0.005), 0.06),
            Self::Expander => (Detection::Rms, 0.01, 0.05),
        }
    }

    /// Whether this style's attack and release follow the programme (the four new ones).
    const fn programme_dependent(self) -> bool {
        matches!(self, Self::Voice | Self::Expander | Self::Lift | Self::Duck)
    }
}

/// ⛔ **A gate's settings, as one block reads them.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GateSettings {
    /// What it does with a level.
    pub(crate) style: GateStyle,
    /// Where it opens, in dB.
    pub(crate) threshold_db: f64,
    /// How far below the threshold it closes, in dB.
    pub(crate) hysteresis_db: f64,
    /// The downward ratio (1 is off; above about 5 it is a gate).
    pub(crate) ratio: f64,
    /// *Lift*'s upward ratio, and the classic style's when open.
    pub(crate) ratio_up: f64,
    /// The knee, in dB.
    pub(crate) knee_db: f64,
    /// The range: the most it takes off (and *Lift*'s and *Duck*'s depth), in dB, ≤ 0.
    pub(crate) floor_db: f64,
    /// Attack, in milliseconds.
    pub(crate) attack_ms: f64,
    /// Hold, in milliseconds.
    pub(crate) hold_ms: f64,
    /// Release, in milliseconds.
    pub(crate) release_ms: f64,
}

/// ⛔ **The downward expansion below `threshold_db`**, in dB (≤ 0 below the threshold).
///
/// ⚠ **The knee is the one gain computer's**: [`expansion_below_db`], the one set of mirrors
/// every dynamics device shares — never a second knee. With no knee it is the old `Wavelyne
/// Gate`'s expression to the bit, `(level − threshold) · (ratio − 1)`, which is positive above
/// the threshold: callers that can be above it clamp.
pub(crate) fn expansion_db(level_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let slope = ratio.max(1.0) - 1.0;
    if knee_db <= 0.0 {
        return (level_db - threshold_db) * slope;
    }
    expansion_below_db(level_db, threshold_db, slope, knee_db)
}

impl GateSettings {
    /// The knee the style actually runs.
    fn knee(&self) -> f64 {
        if self.style == GateStyle::Voice {
            self.knee_db.max(VOICE_KNEE_DB)
        } else {
            self.knee_db
        }
    }

    /// What *Lift* may raise by, in dB.
    fn lift_cap(&self) -> f64 {
        (-self.floor_db).clamp(0.0, LIFT_CAP_DB)
    }

    /// ⛔ **The static curve: the gain this style settles to at a steady `level_db`**, the gate
    /// taken as open at or above the threshold and closed below it (hysteresis is a matter of
    /// history, which a static curve has none of). The face draws it; the tests hold the audio
    /// to it. ⚠ Test-only until the face (TASK-635) draws it.
    #[cfg(test)]
    pub(crate) fn transfer_db(&self, level_db: f64) -> f64 {
        let open = level_db >= self.threshold_db;
        let closed = expansion_db(level_db, self.threshold_db, self.ratio, self.knee())
            .min(0.0)
            .max(self.floor_db);
        match self.style {
            GateStyle::Gate => {
                if open {
                    ((level_db - self.threshold_db).max(0.0) * (self.ratio_up - 1.0)).min(24.0)
                } else {
                    closed
                }
            }
            GateStyle::Smooth => {
                if open {
                    0.0
                } else {
                    self.floor_db
                }
            }
            GateStyle::Voice | GateStyle::Expander => {
                if open {
                    0.0
                } else {
                    closed
                }
            }
            GateStyle::Lift => ((level_db - self.threshold_db).max(0.0) * (self.ratio_up - 1.0))
                .min(self.lift_cap()),
            GateStyle::Duck => self.floor_db - if open { 0.0 } else { closed },
        }
    }
}

/// The one-pole coefficient for `seconds` — the old `Wavelyne Gate`'s expression exactly.
fn coefficient(seconds: f64, sample_rate: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * sample_rate)).exp()
    }
}

/// ⛔ **A block's worth of a gate's law**: the settings, and everything derived from them once
/// a block rather than once a sample.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GateLaw {
    /// What it was made from.
    settings: GateSettings,
    /// The rate.
    sample_rate: f64,
    /// The detector's law.
    detection: Detection,
    /// The detector's attack, in seconds.
    detect_attack_s: f64,
    /// The detector's release, in seconds.
    detect_release_s: f64,
    /// The fixed-time styles' attack coefficient.
    attack_coefficient: f64,
    /// The fixed-time styles' release coefficient.
    release_coefficient: f64,
    /// *Smooth*'s attack, in samples (its step is `1 / steps`).
    attack_steps: f64,
    /// *Smooth*'s release, in samples.
    release_steps: f64,
    /// The hold, in whole samples.
    hold_samples: usize,
    /// *Smooth*'s hold, in samples, unrounded (as the old `Wavelyne Smart Gate` held it).
    hold_steps: f64,
    /// *Smooth*'s floor, as a gain.
    floor_gain: f64,
    /// The knee the style runs.
    knee_db: f64,
}

impl GateLaw {
    /// ⛔ The law for `settings` at `sample_rate`. Arithmetic only: the audio thread may call it.
    pub(crate) fn new(settings: GateSettings, sample_rate: f64) -> Self {
        let attack_s = settings.attack_ms / 1_000.0;
        let release_s = settings.release_ms / 1_000.0;
        let (detection, detect_attack_s, detect_release_s) = settings.style.detector(attack_s);
        Self {
            settings,
            sample_rate,
            detection,
            detect_attack_s,
            detect_release_s,
            attack_coefficient: coefficient(attack_s, sample_rate),
            release_coefficient: coefficient(release_s, sample_rate),
            attack_steps: (settings.attack_ms / 1_000.0 * sample_rate).max(1.0),
            release_steps: (settings.release_ms / 1_000.0 * sample_rate).max(1.0),
            hold_samples: ms_to_samples(settings.hold_ms, sample_rate),
            hold_steps: settings.hold_ms / 1_000.0 * sample_rate,
            floor_gain: level::from_db(settings.floor_db),
            knee_db: settings.knee(),
        }
    }

    /// ⛔ A programme-dependent attack coefficient: faster the further `over_db` the hit is.
    fn attack_for(&self, over_db: f64) -> f64 {
        let base = if self.settings.style == GateStyle::Voice {
            self.settings.attack_ms.max(1.0)
        } else {
            self.settings.attack_ms
        };
        let seconds = base / 1_000.0 / (1.0 + over_db.max(0.0) / ATTACK_DRIVE_DB);
        coefficient(seconds, self.sample_rate)
    }

    /// ⛔ A programme-dependent release coefficient: half the set release after a short burst,
    /// all of it once the gate has been open [`RELEASE_GROWS_OVER_S`].
    fn release_for(&self, open_for: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let open_s = open_for as f64 / self.sample_rate.max(1.0);
        let scale = 0.5f64.mul_add((open_s / RELEASE_GROWS_OVER_S).min(1.0), 0.5);
        let gentle = if self.settings.style == GateStyle::Voice {
            2.0
        } else {
            1.0
        };
        coefficient(
            self.settings.release_ms / 1_000.0 * scale * gentle,
            self.sample_rate,
        )
    }
}

/// ⛔⛔ **One detector and one gain** — a gate on one channel, or on a linked pair.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GateLane {
    /// What it measures.
    follower: Follower,
    /// Whether the two-threshold state is open.
    open: bool,
    /// Samples of hold left (the classic state).
    held: usize,
    /// Samples of hold left (*Smooth*'s, kept unrounded as it always was).
    holding: f64,
    /// The gain, in dB (every style but *Smooth*).
    gain_db: f64,
    /// *Smooth*'s openness, `0 ..= 1`.
    openness: f64,
    /// How many samples it has been open since it last opened (programme dependence).
    open_for: usize,
    /// The detector's last level, in dB, for the face.
    level_db: f64,
    /// The gain it last applied.
    applied: f64,
}

impl GateLane {
    /// A lane at `sample_rate`, closed for *Smooth* and open (0 dB) for the rest — each as the
    /// device it came from started.
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            follower: Follower::new(Detection::Peak, 0.0005, 0.1, sample_rate),
            open: false,
            held: 0,
            holding: 0.0,
            gain_db: 0.0,
            openness: 0.0,
            open_for: 0,
            level_db: level::to_db(0.0),
            applied: 1.0,
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        self.follower.reset();
        self.open = false;
        self.held = 0;
        self.holding = 0.0;
        self.gain_db = 0.0;
        self.openness = 0.0;
        self.open_for = 0;
        self.level_db = level::to_db(0.0);
        self.applied = 1.0;
    }

    /// ⛔ **Point the detector at `law`'s style**, once a block. ⚠ The same times every block
    /// leave the follower bit for bit as it was (`set_times` and `new` are the same arithmetic).
    pub(crate) fn hear_through(&mut self, law: &GateLaw) {
        self.follower.set_detection(law.detection);
        self.follower
            .set_times(law.detect_attack_s, law.detect_release_s, law.sample_rate);
    }

    /// The detector's last level, in dB.
    pub(crate) const fn level_db(&self) -> f64 {
        self.level_db
    }

    /// Whether it is open now.
    pub(crate) const fn is_open(&self) -> bool {
        self.open
    }

    /// The gain it last applied, linear.
    pub(crate) const fn applied(&self) -> f64 {
        self.applied
    }

    /// ⛔⛔ **One sample**: `sensed` is the rectified key it hears, `forced` holds it open (a
    /// note the arrangement or another track says is sounding). Answers the gain to apply.
    pub(crate) fn tick(&mut self, sensed: f64, forced: bool, law: &GateLaw) -> f64 {
        let envelope = self.follower.process(sensed);
        let level_db = level::to_db(envelope);
        self.level_db = level_db;
        let gain = match law.settings.style {
            GateStyle::Smooth => self.smooth(level_db, forced, law),
            GateStyle::Gate => {
                self.two_thresholds(level_db, forced, law);
                let target = self.gate_target(level_db, law);
                self.glide(
                    target,
                    target > self.gain_db,
                    law.attack_coefficient,
                    law.release_coefficient,
                )
            }
            GateStyle::Voice => {
                self.two_thresholds(level_db, forced, law);
                let target = if self.open {
                    0.0
                } else {
                    self.closed_db(level_db, law)
                };
                self.programme_glide(target, target > self.gain_db, level_db, law)
            }
            GateStyle::Expander => {
                let s = &law.settings;
                let target = if forced || level_db >= s.threshold_db {
                    self.held = law.hold_samples;
                    self.open_for = if self.open { self.open_for + 1 } else { 0 };
                    self.open = true;
                    0.0
                } else if self.held > 0 {
                    self.held -= 1;
                    0.0
                } else {
                    self.open = false;
                    self.closed_db(level_db, law)
                };
                self.programme_glide(target, target > self.gain_db, level_db, law)
            }
            GateStyle::Lift => {
                let s = &law.settings;
                let target =
                    ((level_db - s.threshold_db).max(0.0) * (s.ratio_up - 1.0)).min(s.lift_cap());
                self.open = level_db >= s.threshold_db;
                self.open_for = if self.open { self.open_for + 1 } else { 0 };
                self.programme_glide(target, target > self.gain_db, level_db, law)
            }
            GateStyle::Duck => {
                self.two_thresholds(level_db, forced, law);
                let gate = if self.open {
                    0.0
                } else {
                    self.closed_db(level_db, law)
                };
                let target = law.settings.floor_db - gate;
                // ⚠ The attack is the duck going IN (the gain falling), the release coming back.
                self.programme_glide(target, target < self.gain_db, level_db, law)
            }
        };
        self.applied = gain;
        gain
    }

    /// ⛔ **The classic two-threshold state** — the old `Wavelyne Gate`'s, a held note added.
    ///
    /// ⛔ **Hysteresis is two thresholds, not one.** A single threshold on a signal sitting at it
    /// makes the gate chatter, and chatter is the one artefact a gate must never have.
    fn two_thresholds(&mut self, level_db: f64, forced: bool, law: &GateLaw) {
        let s = &law.settings;
        if self.open {
            if level_db < s.threshold_db - s.hysteresis_db && !forced {
                if self.held == 0 {
                    self.open = false;
                } else {
                    self.held -= 1;
                }
            } else {
                self.held = law.hold_samples;
            }
            self.open_for = self.open_for.saturating_add(1);
        } else if level_db >= s.threshold_db || forced {
            self.open = true;
            self.held = law.hold_samples;
            self.open_for = 0;
        }
    }

    /// The closed gain: the expansion, floored at the range.
    fn closed_db(&self, level_db: f64, law: &GateLaw) -> f64 {
        let s = &law.settings;
        expansion_db(level_db, s.threshold_db, s.ratio, law.knee_db)
            .min(0.0)
            .max(s.floor_db)
    }

    /// The classic style's target — the old `Wavelyne Gate`'s expressions, to the bit.
    fn gate_target(&self, level_db: f64, law: &GateLaw) -> f64 {
        let s = &law.settings;
        if self.open {
            // ⚠ Upward expansion above the threshold, when asked for.
            ((level_db - s.threshold_db).max(0.0) * (s.ratio_up - 1.0)).min(24.0)
        } else if law.knee_db <= 0.0 {
            ((level_db - s.threshold_db) * (s.ratio - 1.0)).max(s.floor_db)
        } else {
            self.closed_db(level_db, law)
        }
    }

    /// One step of the dB glide towards `target` — attacking when `attacking`.
    fn glide(&mut self, target: f64, attacking: bool, attack: f64, release: f64) -> f64 {
        let coefficient = if attacking { attack } else { release };
        self.gain_db = coefficient.mul_add(self.gain_db - target, target);
        level::from_db(self.gain_db)
    }

    /// The same, with the new styles' programme-dependent times.
    fn programme_glide(
        &mut self,
        target: f64,
        attacking: bool,
        level_db: f64,
        law: &GateLaw,
    ) -> f64 {
        debug_assert!(law.settings.style.programme_dependent());
        let coefficient = if attacking {
            law.attack_for(level_db - law.settings.threshold_db)
        } else {
            law.release_for(self.open_for)
        };
        self.gain_db = coefficient.mul_add(self.gain_db - target, target);
        level::from_db(self.gain_db)
    }

    /// ⛔ **Smooth** — the old `Wavelyne Smart Gate`'s law, to the bit.
    fn smooth(&mut self, level_db: f64, forced: bool, law: &GateLaw) -> f64 {
        let s = &law.settings;
        // ⛔ **Hysteresis: it closes lower than it opens**, decided by how open it is.
        let open = if self.openness > 0.5 {
            level_db > s.threshold_db - s.hysteresis_db
        } else {
            level_db > s.threshold_db
        } || forced;
        if open {
            self.holding = law.hold_steps;
            self.openness += (1.0 - self.openness) / law.attack_steps;
        } else if self.holding > 0.0 {
            self.holding -= 1.0;
        } else {
            self.openness += (0.0 - self.openness) / law.release_steps;
        }
        self.open = open;
        law.floor_gain + (1.0 - law.floor_gain) * self.openness.clamp(0.0, 1.0)
    }
}

/// ⛔ **The key each channel's detector hears from a stereo link** of `link`, `-1 ..= 1`:
/// `1` is fully linked (the louder of the two, the old behaviour), `0` each its own, `-1`
/// cross-linked (each channel opened by the other — the left keying the right).
pub(crate) fn linked(own: f64, other: f64, link: f64) -> f64 {
    if link >= 0.0 {
        own.max(link * other)
    } else {
        ((1.0 + link) * own).max(-link * other)
    }
}

/// ⛔⛔ **The key filter — each channel high- and low-passed, THEN rectified (CRD9)**, at 12, 24
/// or 48 dB/oct.
///
/// ⚠ At 12 dB/oct it is `dynamics::Sidechain` to the bit (the same SVF, the same Butterworth Q,
/// the same rule that a low-pass near Nyquist is not run), so neither old gate's detector moved;
/// the steeper slopes are Butterworth cascades of the same core. ⚠ Fixed arrays, so nothing is
/// allocated, and the coefficients are recomputed only when a corner moves.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KeyFilter {
    /// The high-pass stages, per channel.
    high: [[Svf; MAX_KEY_SECTIONS]; CHANNELS],
    /// The low-pass stages, per channel.
    low: [[Svf; MAX_KEY_SECTIONS]; CHANNELS],
    /// How many stages run.
    sections: usize,
    /// Whether the low-pass runs at all.
    low_active: bool,
    /// What the coefficients were computed for.
    tuned: Option<(f64, f64, usize, f64)>,
}

impl KeyFilter {
    /// ⛔ Point it: the high-pass at `high_hz`, the low-pass at `low_hz`, slope `slope` of
    /// `SLOPES`. Arithmetic only.
    pub(crate) fn set(&mut self, high_hz: f64, low_hz: f64, slope: usize, sample_rate: f64) {
        let sections = SLOPE_SECTIONS[slope.min(SLOPE_SECTIONS.len() - 1)];
        let wanted = (high_hz, low_hz, sections, sample_rate);
        if self.tuned == Some(wanted) {
            return;
        }
        // ⚠ Stages coming into use start empty rather than with whatever they held.
        if sections > self.sections {
            for channel in 0..CHANNELS {
                for stage in self.sections..sections {
                    self.high[channel][stage].reset();
                    self.low[channel][stage].reset();
                }
            }
        }
        for stage in 0..sections {
            let q = butterworth_q(stage, sections);
            let high = Band::high_pass(high_hz, q).coefficients(sample_rate);
            let low = Band::low_pass(low_hz, q).coefficients(sample_rate);
            for channel in 0..CHANNELS {
                self.high[channel][stage].set_coefficients(high);
                self.low[channel][stage].set_coefficients(low);
            }
        }
        self.sections = sections;
        // ⚠ A low-pass at the top of the range is bypassed rather than run — the old
        // `Sidechain`'s rule, kept.
        self.low_active = low_hz < sample_rate * 0.45;
        self.tuned = Some(wanted);
    }

    /// Empty every stage.
    pub(crate) fn reset(&mut self) {
        for stage in self.high.iter_mut().chain(self.low.iter_mut()).flatten() {
            stage.reset();
        }
    }

    /// ⛔ **The band each channel's detector hears — signed, not rectified.** Listen plays it.
    pub(crate) fn filter(&mut self, inputs: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let mut out = [0.0_f64; CHANNELS];
        for (channel, input) in inputs.into_iter().enumerate() {
            let mut sample = input;
            for stage in &mut self.high[channel][..self.sections] {
                sample = stage.process(sample);
            }
            if self.low_active {
                for stage in &mut self.low[channel][..self.sections] {
                    sample = stage.process(sample);
                }
            }
            out[channel] = sample;
        }
        out
    }

    /// ⛔ One sample of what a linked detector hears: each channel filtered, THEN rectified,
    /// and the louder of the two.
    pub(crate) fn sense(&mut self, inputs: [f64; CHANNELS]) -> f64 {
        let [left, right] = self.filter(inputs);
        left.abs().max(right.abs())
    }
}

/// ⛔ A key's sample, silence where it is not a number (a broken key is one silent sample —
/// `Wavelyne Ducker`'s 425.2) or past its end.
pub(crate) fn key_sample(lane: &[f64], index: usize) -> f64 {
    let sample = lane.get(index).copied().unwrap_or(0.0);
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// Left and right to mid and side.
fn encode([left, right]: [f64; CHANNELS]) -> [f64; CHANNELS] {
    [(left + right) * 0.5, (left - right) * 0.5]
}

/// Mid and side back to left and right.
fn decode([mid, side]: [f64; CHANNELS]) -> [f64; CHANNELS] {
    [mid + side, mid - side]
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Gate
// ─────────────────────────────────────────────────────────────────────────────

// `Wavelyne Gate`'s control indices, in panel order.
/// Threshold.
pub(super) const THRESHOLD: usize = 0;
/// How far below the threshold it closes.
pub(super) const HYSTERESIS: usize = 1;
/// Downward expansion ratio.
pub(super) const RATIO_DOWN: usize = 2;
/// Upward expansion ratio.
pub(super) const RATIO_UP: usize = 3;
/// Attack.
pub(super) const ATTACK: usize = 4;
/// Hold.
pub(super) const HOLD: usize = 5;
/// Release.
pub(super) const RELEASE: usize = 6;
/// The most it will attenuate (the range).
pub(super) const FLOOR: usize = 7;
/// Look-ahead.
pub(super) const LOOKAHEAD: usize = 8;
/// Sidechain high-pass.
pub(super) const SIDECHAIN_HPF: usize = 9;
/// Sidechain low-pass.
pub(super) const SIDECHAIN_LPF: usize = 10;
/// Listen to the sidechain instead.
pub(super) const LISTEN: usize = 11;
/// Dry/wet.
pub(super) const MIX: usize = 12;
// ⛔⛔ TASK-627 from here, APPENDED: the thirteen above keep their places, ids and ranges, so a
// project saved before opens as it was saved (`legacy_*` tests).
/// Which of `STYLES`.
pub(super) const STYLE: usize = 13;
/// The knee.
pub(super) const KNEE: usize = 14;
/// What opens it: its input, or the key routed to it.
pub(super) const TRIGGER: usize = 15;
/// The stereo link, −100 % (cross) to 100 % (linked).
pub(super) const STEREO_LINK: usize = 16;
/// Left/right or mid/side.
pub(super) const CHANNEL_MODE: usize = 17;
/// The sidechain filter's slope.
pub(super) const SIDECHAIN_SLOPE: usize = 18;
/// The gated signal's level.
pub(super) const WET_LEVEL: usize = 19;
/// The ungated signal's level beside it (off at its minimum).
pub(super) const DRY_LEVEL: usize = 20;
/// The track whose held notes open it (0 is off).
pub(super) const NOTE_TRIGGER: usize = 21;
/// Off, 2× or 4×.
pub(super) const OVERSAMPLING: usize = 22;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = OVERSAMPLING + 1;

/// ⛔ The oversampling choices' factors, in panel order.
const FACTORS: [usize; 3] = [1, 2, 4];

/// ⛔ `Wavelyne Gate`'s readings for its face ([`StockDevice::readings`]).
pub(crate) mod reading {
    /// The gain applied at the end of the block, in dB (the lower channel's).
    pub(crate) const GAIN_DB: usize = 0;
    /// What the detector heard, in dB.
    pub(crate) const LEVEL_DB: usize = 1;
    /// Whether it is open, 1 or 0.
    pub(crate) const OPEN: usize = 2;
    /// The input's peak over the block, in dBFS.
    pub(crate) const IN_PEAK_DB: usize = 3;
    /// The output's peak over the block, in dBFS.
    pub(crate) const OUT_PEAK_DB: usize = 4;
}

/// `Wavelyne Gate` — the gate, expander, upward expander and ducker.
pub(crate) struct Gate {
    /// Its controls.
    params: Params,
    /// What it hears through.
    key: KeyFilter,
    /// ⛔ One detector and gain per channel; linked, the first serves both.
    lanes: [GateLane; CHANNELS],
    /// The main path, delayed by the look-ahead — per channel. ⚠ And the dry path at 1×, for
    /// the reason `Compressor::delay` gives.
    delay: [DryPath; CHANNELS],
    /// ⛔ The dry path oversampled, delayed by the look-ahead AND the oversampler's round trip.
    late_dry: [DryPath; CHANNELS],
    /// ⛔ Per channel, a 2× and a 4× oversampler, sized at `prepare`.
    oversamplers: [[Oversampler; 2]; CHANNELS],
    /// ⛔ The gains, per channel, as a ring — read inside the oversampler, a kernel's latency
    /// late, so the gain meets the very sample it was computed for.
    gains: [Vec<f64>; CHANNELS],
    /// Where the next sample's gain goes in [`Self::gains`].
    written: usize,
    /// The dry path of one oversampled block, per channel.
    dry_scratch: [Vec<f64>; CHANNELS],
    /// Which factor ran last, so a newly chosen one starts empty.
    last_factor: usize,
    /// The gated signal's level, smoothed.
    wet_level: Smoothed,
    /// The ungated signal's level, smoothed (0 is off).
    dry_level: Smoothed,
    /// Dry/wet, smoothed. ⚠ At rest it is the control's value exactly, so the old path's
    /// arithmetic is unchanged.
    mix: Smoothed,
    /// The readings of the last block.
    shown: [f32; READINGS],
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The longest block it was prepared for.
    max_block: usize,
}

impl Gate {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            key: KeyFilter::default(),
            lanes: [GateLane::new(48_000.0); CHANNELS],
            delay: core::array::from_fn(|_| DryPath::default()),
            late_dry: core::array::from_fn(|_| DryPath::default()),
            oversamplers: core::array::from_fn(|_| {
                [Oversampler::new(2, 1), Oversampler::new(4, 1)]
            }),
            gains: core::array::from_fn(|_| vec![1.0; 1]),
            written: 0,
            dry_scratch: core::array::from_fn(|_| vec![0.0; 1]),
            last_factor: 1,
            wet_level: Smoothed::glide(1.0),
            dry_level: Smoothed::glide(0.0),
            mix: Smoothed::glide(1.0),
            shown: [0.0; READINGS],
            sample_rate: 48_000.0,
            max_block: 1,
        }
    }

    /// ⛔ The engine's settings, from the controls.
    fn settings(&self) -> GateSettings {
        GateSettings {
            style: GateStyle::from_index(self.params.index_at(STYLE)),
            threshold_db: self.params.get(THRESHOLD),
            hysteresis_db: self.params.get(HYSTERESIS),
            ratio: self.params.get(RATIO_DOWN),
            ratio_up: self.params.get(RATIO_UP),
            knee_db: self.params.get(KNEE),
            floor_db: self.params.get(FLOOR),
            attack_ms: self.params.get(ATTACK),
            hold_ms: self.params.get(HOLD),
            release_ms: self.params.get(RELEASE),
        }
    }

    /// The oversampling factor chosen.
    fn factor(&self) -> usize {
        FACTORS[self.params.index_at(OVERSAMPLING).min(FACTORS.len() - 1)]
    }

    /// ⛔ The oversampler's round trip at `factor`, in whole samples.
    fn round_trip(factor: usize) -> usize {
        if factor <= 1 {
            0
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (2.0 * Oversampler::kernel_latency_at(factor)).round() as usize;
            samples
        }
    }

    /// The level the dry path is added at — 0 at the control's minimum, which is off.
    fn dry_gain(&self) -> f64 {
        let db = self.params.get(DRY_LEVEL);
        let floor = self.params.spec().params[DRY_LEVEL].min;
        if db <= floor {
            0.0
        } else {
            level::from_db(db)
        }
    }

    /// ⛔⛔ **One block, keyed by `key` when there is one.**
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let law = GateLaw::new(self.settings(), self.sample_rate);
        for lane in &mut self.lanes {
            lane.hear_through(&law);
        }
        self.key.set(
            self.params.get(SIDECHAIN_HPF),
            self.params.get(SIDECHAIN_LPF),
            self.params.index_at(SIDECHAIN_SLOPE),
            self.sample_rate,
        );
        let lookahead = ms_to_samples(self.params.get(LOOKAHEAD), self.sample_rate);
        let factor = self.factor();
        for path in &mut self.delay {
            path.set_delay(lookahead);
        }
        for path in &mut self.late_dry {
            path.set_delay(lookahead + Self::round_trip(factor));
        }
        if factor != self.last_factor {
            // ⚠ A factor coming into use starts empty rather than with what it held — its
            // oversampler, its late dry path and the gains it reads back.
            for pair in &mut self.oversamplers {
                for oversampler in pair.iter_mut() {
                    oversampler.reset();
                }
            }
            for path in &mut self.late_dry {
                path.reset();
            }
            for gains in &mut self.gains {
                gains.fill(1.0);
            }
            self.last_factor = factor;
        }
        self.wet_level
            .set(level::from_db(self.params.get(WET_LEVEL)));
        self.dry_level.set(self.dry_gain());
        self.mix.set(self.params.get(MIX) / 100.0);

        let track = self.params.index_at(NOTE_TRIGGER);
        // ⛔ A held note on that track opens it fully — the arrangement's notes, as
        // `Wavelyne MIDI Modulator` and `Wavelyne Harmony` read theirs.
        let forced = track > 0 && !block.context.sounding_on(track).is_empty();
        let keyed = key.filter(|_| self.params.index_at(TRIGGER) == 1);

        let frames = block.frames();
        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let mut at = 0;
        while at < frames {
            let take = (frames - at).min(self.max_block.max(1));
            let [left, right] = &mut block.lanes;
            for index in at..at + take {
                in_peak = in_peak.max(left[index].abs()).max(right[index].abs());
            }
            if factor > 1 {
                self.chunk_oversampled(
                    [&mut left[at..at + take], &mut right[at..at + take]],
                    keyed.map(|[l, r]| [tail(l, at), tail(r, at)]),
                    forced,
                    &law,
                    factor,
                );
            } else {
                self.chunk(
                    [&mut left[at..at + take], &mut right[at..at + take]],
                    keyed.map(|[l, r]| [tail(l, at), tail(r, at)]),
                    forced,
                    &law,
                );
            }
            for index in at..at + take {
                out_peak = out_peak.max(left[index].abs()).max(right[index].abs());
            }
            at += take;
        }
        self.read_out(in_peak, out_peak);
    }

    /// ⛔ **The key and the gains for one sample**: the band the detector hears (signed), and
    /// the gain for each channel.
    fn gains_at(
        &mut self,
        proc_in: [f64; CHANNELS],
        key: Option<[&[f64]; CHANNELS]>,
        index: usize,
        forced: bool,
        law: &GateLaw,
        mid_side: bool,
    ) -> ([f64; CHANNELS], [f64; CHANNELS]) {
        let key_in = match key {
            Some([left, right]) => {
                let raw = [key_sample(left, index), key_sample(right, index)];
                if mid_side {
                    encode(raw)
                } else {
                    raw
                }
            }
            None => proc_in,
        };
        // ⛔ Each channel filtered, THEN rectified (CRD9).
        let band = self.key.filter(key_in);
        let link = self.params.get(STEREO_LINK) / 100.0;
        let gains = if link >= 1.0 {
            // ⛔ **Linked, and for a gate it matters more than for anything else**: two
            // independent gates on a stereo pair open and close at different moments, which is
            // heard as the image flicking sideways on every quiet passage.
            let sensed = band[0].abs().max(band[1].abs());
            let gain = self.lanes[0].tick(sensed, forced, law);
            [gain, gain]
        } else {
            let (left, right) = (band[0].abs(), band[1].abs());
            [
                self.lanes[0].tick(linked(left, right, link), forced, law),
                self.lanes[1].tick(linked(right, left, link), forced, law),
            ]
        };
        (band, gains)
    }

    /// ⛔ One chunk at the base rate — ⚠ the old `Wavelyne Gate`'s arithmetic, in its order.
    fn chunk(
        &mut self,
        lanes: [&mut [f64]; CHANNELS],
        key: Option<[&[f64]; CHANNELS]>,
        forced: bool,
        law: &GateLaw,
    ) {
        let listen = self.params.on(LISTEN);
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let [left, right] = lanes;
        for index in 0..left.len() {
            let inputs = [left[index], right[index]];
            let proc_in = if mid_side { encode(inputs) } else { inputs };
            let (band, gains) = self.gains_at(proc_in, key, index, forced, law, mid_side);
            let wet_level = self.wet_level.advance();
            let dry_level = self.dry_level.advance();
            let mix = self.mix.advance();
            let mut out = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                // ⚠ The delayed input is the dry as well — see `Gate::delay`.
                let dry = self.delay[channel].tick(proc_in[channel]);
                // ⛔ **Listen is the BAND, per channel and signed** — it used to be the
                // rectified detector level, a 1 kHz tone heard as a 2 kHz buzz (CRD9).
                let wet = if listen {
                    band[channel]
                } else {
                    dry * gains[channel] * wet_level
                };
                let mut sample = mix.mul_add(wet - dry, dry);
                if dry_level != 0.0 {
                    sample = dry_level.mul_add(dry, sample);
                }
                out[channel] = sample;
            }
            let out = if mid_side { decode(out) } else { out };
            left[index] = out[0];
            right[index] = out[1];
        }
        self.keep_linked();
    }

    /// ⛔⛔ **One chunk oversampled**: the gains at the base rate, laid in a ring; the delayed
    /// audio up, multiplied by the gain interpolated a kernel's latency late, and back down — so
    /// a gate that slams shut in a sample makes its sidebands at the high rate, where the
    /// decimator takes away what would have folded back.
    fn chunk_oversampled(
        &mut self,
        lanes: [&mut [f64]; CHANNELS],
        key: Option<[&[f64]; CHANNELS]>,
        forced: bool,
        law: &GateLaw,
        factor: usize,
    ) {
        let listen = self.params.on(LISTEN);
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let [left, right] = lanes;
        let frames = left.len();
        let start = self.written;
        let mask = self.gains[0].len() - 1;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            let proc_in = if mid_side { encode(inputs) } else { inputs };
            let (band, gains) = self.gains_at(proc_in, key, index, forced, law, mid_side);
            let wet_level = self.wet_level.advance();
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let delayed = self.delay[channel].tick(proc_in[channel]);
                self.dry_scratch[channel][index] = self.late_dry[channel].tick(proc_in[channel]);
                self.gains[channel][(start + index) & mask] = gains[channel] * wet_level;
                lane[index] = if listen { band[channel] } else { delayed };
            }
        }
        self.written = start.wrapping_add(frames);
        if !listen {
            let slot = usize::from(factor > 2);
            let late = Self::round_trip(factor) / 2;
            #[allow(clippy::cast_precision_loss)]
            let step = 1.0 / factor as f64;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let ring = &self.gains[channel];
                // ⚠ Refused only for a block over `max_block`, which `run` never hands it.
                let _ = self.oversamplers[channel][slot].run(lane, |high| {
                    for (at, sample) in high.iter_mut().enumerate() {
                        // ⛔ High-rate sample `n·factor + j` is the input at `n − late + j/factor`.
                        let base = start.wrapping_add(at / factor).wrapping_sub(late);
                        let from = ring[base & mask];
                        let to = ring[base.wrapping_add(1) & mask];
                        #[allow(clippy::cast_precision_loss)]
                        let fraction = (at % factor) as f64 * step;
                        *sample *= fraction.mul_add(to - from, from);
                    }
                });
            }
        }
        for index in 0..frames {
            let dry_level = self.dry_level.advance();
            let mix = self.mix.advance();
            let mut out = [0.0_f64; CHANNELS];
            for (channel, slot) in out.iter_mut().enumerate() {
                let dry = self.dry_scratch[channel][index];
                let wet = if channel == 0 {
                    left[index]
                } else {
                    right[index]
                };
                let mut sample = mix.mul_add(wet - dry, dry);
                if dry_level != 0.0 {
                    sample = dry_level.mul_add(dry, sample);
                }
                *slot = sample;
            }
            let out = if mid_side { decode(out) } else { out };
            left[index] = out[0];
            right[index] = out[1];
        }
        self.keep_linked();
    }

    /// ⚠ Linked, the second lane follows the first, so unlinking mid-song starts from where the
    /// pair was rather than from a lane that never ran.
    fn keep_linked(&mut self) {
        if self.params.get(STEREO_LINK) >= 100.0 {
            self.lanes[1] = self.lanes[0];
        }
    }

    /// The block's readings, for the face.
    #[allow(clippy::cast_possible_truncation)]
    fn read_out(&mut self, in_peak: f64, out_peak: f64) {
        let lane = if self.lanes[0].applied() <= self.lanes[1].applied() {
            &self.lanes[0]
        } else {
            &self.lanes[1]
        };
        self.shown[reading::GAIN_DB] = level::to_db(lane.applied().max(1e-9)) as f32;
        self.shown[reading::LEVEL_DB] = lane.level_db() as f32;
        self.shown[reading::OPEN] = if lane.is_open() { 1.0 } else { 0.0 };
        self.shown[reading::IN_PEAK_DB] = level::to_db(in_peak) as f32;
        self.shown[reading::OUT_PEAK_DB] = level::to_db(out_peak) as f32;
    }
}

/// `lane` from `at` on, or nothing past its end.
fn tail(lane: &[f64], at: usize) -> &[f64] {
    lane.get(at..).unwrap_or(&[])
}

impl StockDevice for Gate {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.max_block = max_block.max(1);
        let round_trip = Self::round_trip(FACTORS[FACTORS.len() - 1]);
        let reserve = ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate) + 2;
        for path in &mut self.delay {
            path.prepare(reserve);
        }
        for path in &mut self.late_dry {
            path.prepare(reserve + round_trip);
        }
        for pair in &mut self.oversamplers {
            *pair = [
                Oversampler::new(2, self.max_block),
                Oversampler::new(4, self.max_block),
            ];
        }
        let ring = (self.max_block + round_trip + 8).next_power_of_two();
        for gains in &mut self.gains {
            *gains = vec![1.0; ring];
        }
        for scratch in &mut self.dry_scratch {
            *scratch = vec![0.0; self.max_block];
        }
        self.written = 0;
        self.lanes = [GateLane::new(sample_rate); CHANNELS];
        for smoothed in [&mut self.wet_level, &mut self.dry_level, &mut self.mix] {
            smoothed.prepare(sample_rate);
        }
        self.settle();
    }

    fn settle(&mut self) {
        self.wet_level
            .jump(level::from_db(self.params.get(WET_LEVEL)));
        self.dry_level.jump(self.dry_gain());
        self.mix.jump(self.params.get(MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        let lookahead = ms_to_samples(self.params.get(LOOKAHEAD), self.sample_rate);
        u32::try_from(lookahead + Self::round_trip(self.factor())).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.key.reset();
        for lane in &mut self.lanes {
            lane.reset();
        }
        for path in self.delay.iter_mut().chain(self.late_dry.iter_mut()) {
            path.reset();
        }
        for pair in &mut self.oversamplers {
            for oversampler in pair.iter_mut() {
                oversampler.reset();
            }
        }
        for gains in &mut self.gains {
            gains.fill(1.0);
        }
        self.written = 0;
        self.shown = [0.0; READINGS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn reduction_db(&self) -> Option<f64> {
        let gain = self.lanes[0].applied().min(self.lanes[1].applied());
        Some(level::to_db(gain.max(1e-9)))
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.shown;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, PitchSet};
    use crate::devices::dynamics::gain_reduction_db;
    use crate::devices::dynamics::test_util::steady_gain_db;
    use crate::registry;
    use crate::testing::{magnitude_at, measure_latency, render, render_stereo, sine, GATE_RATE};

    fn gate() -> Gate {
        let spec = registry::find("gate").expect("in the roster");
        let mut device = Gate::new(spec);
        device.prepare(GATE_RATE, 512);
        device
    }

    fn with(settings: &[(usize, f64)]) -> Gate {
        let mut device = gate();
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("gate").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (STYLE, "style"),
            (KNEE, "knee"),
            (TRIGGER, "trigger"),
            (STEREO_LINK, "stereo_link"),
            (CHANNEL_MODE, "channel_mode"),
            (SIDECHAIN_SLOPE, "sidechain_slope"),
            (WET_LEVEL, "wet_level"),
            (DRY_LEVEL, "dry_level"),
            (NOTE_TRIGGER, "note_trigger"),
            (OVERSAMPLING, "oversampling"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        assert_eq!(spec.params[STYLE].choices, STYLES);
        assert_eq!(spec.params[SIDECHAIN_SLOPE].choices, SLOPES);
        assert_eq!(spec.params[OVERSAMPLING].choices.len(), FACTORS.len());
    }

    // ── The old device, kept to the bit ─────────────────────────────────────

    /// ⛔ **The old `Wavelyne Gate`, exactly as it was** (b52fb990), as a reference the new one
    /// is held to: one linked detector, the two-threshold state, the dB glide, the look-ahead.
    struct Legacy {
        sidechain: crate::devices::dynamics::Sidechain,
        follower: Follower,
        delay: [DryPath; CHANNELS],
        open: bool,
        held: usize,
        gain_db: f64,
    }

    impl Legacy {
        fn new() -> Self {
            let mut delay: [DryPath; CHANNELS] = core::array::from_fn(|_| DryPath::default());
            for path in &mut delay {
                path.prepare(ms_to_samples(MAX_LOOKAHEAD_MS, GATE_RATE) + 2);
            }
            Self {
                sidechain: crate::devices::dynamics::Sidechain::default(),
                follower: Follower::new(Detection::Peak, 0.0005, 0.1, GATE_RATE),
                delay,
                open: false,
                held: 0,
                gain_db: 0.0,
            }
        }

        #[allow(clippy::too_many_lines)]
        fn process(&mut self, p: &[f64; 13], left: &mut [f64], right: &mut [f64]) {
            let rate = GATE_RATE;
            let (threshold, hysteresis, ratio_down, ratio_up) = (p[0], p[1], p[2], p[3]);
            let floor = p[7];
            let listen = p[11] >= 1.0;
            let mix = p[12] / 100.0;
            let hold_samples = ms_to_samples(p[5], rate);
            let attack_s = p[4] / 1_000.0;
            let release_s = p[6] / 1_000.0;
            self.follower.set_times(attack_s, attack_s, rate);
            self.sidechain.set(p[9], Some(p[10]), rate);
            let lookahead = ms_to_samples(p[8], rate);
            for path in &mut self.delay {
                path.set_delay(lookahead);
            }
            let attack_coefficient = if attack_s <= 0.0 {
                0.0
            } else {
                (-1.0 / (attack_s * rate)).exp()
            };
            let release_coefficient = if release_s <= 0.0 {
                0.0
            } else {
                (-1.0 / (release_s * rate)).exp()
            };
            for index in 0..left.len() {
                let inputs = [left[index], right[index]];
                let band = self.sidechain.filter(inputs);
                let sensed = band[0].abs().max(band[1].abs());
                let envelope = self.follower.process(sensed);
                let level_db = level::to_db(envelope);
                if self.open {
                    if level_db < threshold - hysteresis {
                        if self.held == 0 {
                            self.open = false;
                        } else {
                            self.held -= 1;
                        }
                    } else {
                        self.held = hold_samples;
                    }
                } else if level_db >= threshold {
                    self.open = true;
                    self.held = hold_samples;
                }
                let target_db = if self.open {
                    ((level_db - threshold).max(0.0) * (ratio_up - 1.0)).min(24.0)
                } else {
                    ((level_db - threshold) * (ratio_down - 1.0)).max(floor)
                };
                let coefficient = if target_db > self.gain_db {
                    attack_coefficient
                } else {
                    release_coefficient
                };
                self.gain_db = coefficient.mul_add(self.gain_db - target_db, target_db);
                let gain = level::from_db(self.gain_db);
                for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let dry = self.delay[channel].tick(inputs[channel]);
                    let wet = if listen { band[channel] } else { dry * gain };
                    lane[index] = mix.mul_add(wet - dry, dry);
                }
            }
        }
    }

    /// A stereo test signal: different on each side, loud and quiet stretches and silence.
    fn programme(frames: usize) -> (Vec<f64>, Vec<f64>) {
        crate::testing::host_signal(frames)
    }

    #[test]
    fn legacy_settings_render_bit_for_bit_what_the_old_gate_rendered() {
        // ⛔⛔ **An old project must not change sound on load.** Every one of the thirteen old
        // controls moved, the new ten at their defaults, in uneven blocks: the samples are the
        // old device's to the bit.
        let spec = registry::find("gate").expect("in the roster");
        let defaults: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
        let cases: [&[(usize, f64)]; 5] = [
            &[],
            &[(THRESHOLD, -30.0), (HYSTERESIS, 6.0), (RATIO_DOWN, 2.5)],
            &[
                (RATIO_UP, 2.0),
                (ATTACK, 3.0),
                (HOLD, 40.0),
                (RELEASE, 30.0),
            ],
            &[(FLOOR, -12.0), (LOOKAHEAD, 4.0), (SIDECHAIN_HPF, 300.0)],
            &[(SIDECHAIN_LPF, 3_000.0), (MIX, 40.0), (LISTEN, 1.0)],
        ];
        let (left, right) = programme(24_000);
        for case in cases {
            let mut values = defaults.clone();
            for (index, value) in case {
                values[*index] = *value;
            }
            let mut device = gate();
            for (index, value) in values.iter().enumerate() {
                device.set_param(index, *value);
            }
            device.settle();
            let (new_left, new_right) = render_stereo(&mut device, &left, &right, 441);

            let mut legacy = Legacy::new();
            let old: [f64; 13] = core::array::from_fn(|index| values[index]);
            let (mut old_left, mut old_right) = (left.clone(), right.clone());
            for (l, r) in old_left.chunks_mut(441).zip(old_right.chunks_mut(441)) {
                legacy.process(&old, l, r);
            }
            let bits = |s: &[f64]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&new_left), bits(&old_left), "left differs at {case:?}");
            assert_eq!(
                bits(&new_right),
                bits(&old_right),
                "right differs at {case:?}"
            );
        }
    }

    // ── The task's Verify ───────────────────────────────────────────────────

    use crate::devices::dynamics::decaying_tone;

    /// How many times the gate's state changed over `signal`.
    fn state_changes(device: &mut Gate, signal: &[f64]) -> usize {
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let mut changes = 0;
        let mut was = None;
        for piece in signal.chunks(16) {
            let (mut l, mut r) = (piece.to_vec(), piece.to_vec());
            device.process(&mut Block {
                lanes: [&mut l, &mut r],
                notes: &[],
                context,
            });
            let now = device.lanes[0].is_open();
            if was.is_some_and(|before| before != now) {
                changes += 1;
            }
            was = Some(now);
        }
        changes
    }

    #[test]
    fn hysteresis_stops_chatter_on_a_planted_decaying_tone_in_every_two_threshold_style() {
        // ⛔ TASK-627's Verify. A decaying tone wobbling across −30 dB: with no hysteresis the
        // state flips on every wobble; with 8 dB it closes once, when the decay is past.
        // ⚠ *Smooth* is not here: it decides by how open it is rather than by a latched state
        // (the old `Wavelyne Smart Gate`'s law, kept), so its hold is what keeps it steady —
        // `smart_gate`'s own test holds it to that.
        for style in [0.0, 2.0, 5.0] {
            let tone = decaying_tone();
            let settings = |hysteresis: f64| {
                vec![
                    (STYLE, style),
                    (THRESHOLD, -30.0),
                    (HYSTERESIS, hysteresis),
                    (HOLD, 0.0),
                    (ATTACK, 20.0),
                    (LOOKAHEAD, 0.0),
                ]
            };
            let chattering = state_changes(&mut with(&settings(0.0)), &tone);
            let steady = state_changes(&mut with(&settings(8.0)), &tone);
            assert!(
                chattering >= 4,
                "style {style}: with no hysteresis it changed only {chattering} times — the tone is not on the edge"
            );
            assert!(
                steady <= 2,
                "style {style}: with 8 dB of hysteresis it still changed {steady} times"
            );
        }
    }

    // ── The styles' static curves ───────────────────────────────────────────

    #[test]
    fn every_style_settles_on_its_own_static_curve() {
        // ⛔ Each style's steady gain on a 1 kHz tone at levels either side of the threshold is
        // the curve `transfer_db` draws, within half a decibel.
        let threshold = -30.0;
        for (style, extra) in [
            (0.0, vec![(RATIO_DOWN, 3.0), (RATIO_UP, 1.0)]),
            (1.0, vec![]),
            (2.0, vec![(RATIO_DOWN, 4.0)]),
            (3.0, vec![(RATIO_DOWN, 2.5)]),
            (4.0, vec![(RATIO_UP, 1.5)]),
            (5.0, vec![(RATIO_DOWN, 50.0)]),
        ] {
            for level_db in [-50.0, -38.0, -33.0, -24.0, -12.0] {
                // ⚠ A 20 ms attack: *Gate* and *Duck* let their peak detector go at the attack,
                // and one that fell between a 1 kHz tone's peaks would read it low.
                let mut settings = vec![
                    (STYLE, style),
                    (THRESHOLD, threshold),
                    (HYSTERESIS, 0.0),
                    (FLOOR, -40.0),
                    (KNEE, 0.0),
                    (LOOKAHEAD, 0.0),
                    (ATTACK, 20.0),
                    (RELEASE, 20.0),
                ];
                settings.extend(extra.iter().copied());
                // ⚠ *Lift*'s detector attacks at the Attack and lets go over 50 ms: a fast attack
                // reads the peak.
                if style == 4.0 {
                    settings.push((ATTACK, 0.5));
                }
                let mut device = with(&settings);
                let curve = device.settings();
                // ⚠ What each detector reads of a sine: *Voice* and *Expander* its RMS, 3.01 dB
                // under the peak; *Gate* and *Duck* its average rectified level, 3.92 dB under
                // (their detector rises and falls at the Attack alike — the old gate's, kept);
                // *Smooth* and *Lift* its peak.
                let heard = match curve.style {
                    GateStyle::Voice | GateStyle::Expander => level_db - 3.01,
                    GateStyle::Gate | GateStyle::Duck => level_db - 3.92,
                    GateStyle::Smooth | GateStyle::Lift => level_db,
                };
                let expected = curve.transfer_db(heard);
                let measured = steady_gain_db(&mut device, level_db);
                assert!(
                    (measured - expected).abs() < 0.6,
                    "style {style} at {level_db} dB: measured {measured:.2}, the curve says {expected:.2}"
                );
            }
        }
    }

    #[test]
    fn the_knee_is_the_one_gain_computers_knee_mirrored() {
        // ⛔ Never a second knee: below the threshold the expansion is `gain_reduction_db` at
        // ∞:1 mirrored about the threshold, times the ratio less one — continuous in its slope.
        let knee = 12.0;
        for level_db in [-60.0, -40.0, -36.0, -31.0, -30.0, -29.0, -24.0] {
            let expected = 2.0 * gain_reduction_db(-60.0 - level_db, -30.0, f64::INFINITY, knee);
            let got = expansion_db(level_db, -30.0, 3.0, knee);
            assert!(
                (got - expected).abs() < 1e-9,
                "at {level_db}: {got} against {expected}"
            );
        }
        // And none: the old expression.
        assert!((expansion_db(-40.0, -30.0, 3.0, 0.0) - -20.0).abs() < 1e-12);
        // Continuous in its slope across the knee.
        let slope = |db: f64| {
            (expansion_db(db + 1e-4, -30.0, 3.0, knee) - expansion_db(db - 1e-4, -30.0, 3.0, knee))
                / 2e-4
        };
        let mut previous = slope(-50.0);
        let mut db = -50.0;
        while db < -10.0 {
            let now = slope(db);
            assert!((now - previous).abs() < 0.02, "the slope jumped at {db}");
            previous = now;
            db += 0.05;
        }
    }

    #[test]
    fn the_duck_style_turns_down_what_the_gate_would_let_through() {
        // ⛔ Inverted gating: a loud passage is turned down by the range, a quiet one passes.
        let settings = [
            (STYLE, 5.0),
            (THRESHOLD, -30.0),
            (FLOOR, -18.0),
            (RATIO_DOWN, 50.0),
            (LOOKAHEAD, 0.0),
        ];
        let loud = steady_gain_db(&mut with(&settings), -12.0);
        let quiet = steady_gain_db(&mut with(&settings), -50.0);
        assert!(
            (loud - -18.0).abs() < 0.5,
            "a loud passage ducked {loud:.2} dB"
        );
        assert!(
            quiet.abs() < 0.5,
            "a quiet passage came through at {quiet:.2} dB"
        );
    }

    #[test]
    fn the_duck_style_ducks_a_track_by_its_key_and_lets_it_back() {
        // ⛔ Keyed: a bass under kicks on the key, ducked while each kick sounds and back after
        // the hold and the release — the key heard, the bass's own level not.
        let mut device = with(&[
            (STYLE, 5.0),
            (TRIGGER, 1.0),
            (THRESHOLD, -30.0),
            (FLOOR, -20.0),
            (RATIO_DOWN, 50.0),
            (HOLD, 10.0),
            (ATTACK, 0.5),
            (RELEASE, 20.0),
            (LOOKAHEAD, 0.0),
        ]);
        let frames = 48_000;
        let bass = sine(60.0, 0.5, frames, GATE_RATE);
        let key: Vec<f64> = (0..frames)
            .map(|n| {
                if n % 24_000 < 4_800 {
                    0.5 * (core::f64::consts::TAU * 80.0 * n as f64 / GATE_RATE).sin()
                } else {
                    0.0
                }
            })
            .collect();
        let out = keyed_render(&mut device, &bass, &key, 480);
        let level_at = |from: usize| magnitude_at(&out[from..from + 2_400], 60.0, GATE_RATE) / 0.5;
        let under = level::to_db(level_at(2_000));
        let back = level::to_db(level_at(14_000));
        assert!(
            (under - -20.0).abs() < 1.5,
            "under a kick the bass sat at {under:.1} dB"
        );
        assert!(
            back.abs() < 0.5,
            "between kicks the bass came back to {back:.1} dB"
        );
    }

    #[test]
    fn the_lift_style_raises_what_is_above_the_threshold_and_stops_at_the_range() {
        let settings = |ratio_up: f64| {
            vec![
                (STYLE, 4.0),
                (THRESHOLD, -30.0),
                (RATIO_UP, ratio_up),
                (FLOOR, -6.0),
                (LOOKAHEAD, 0.0),
            ]
        };
        // 6 dB over at 1.5:1 is 3 dB of lift; 18 dB over would be 9 dB, held at the 6 dB range.
        let some = steady_gain_db(&mut with(&settings(1.5)), -24.0);
        let capped = steady_gain_db(&mut with(&settings(1.5)), -12.0);
        let under = steady_gain_db(&mut with(&settings(1.5)), -40.0);
        assert!((some - 3.0).abs() < 0.4, "6 dB over lifted {some:.2} dB");
        assert!(
            (capped - 6.0).abs() < 0.4,
            "18 dB over lifted {capped:.2} dB"
        );
        assert!(
            under.abs() < 0.2,
            "below the threshold it moved {under:.2} dB"
        );
    }

    #[test]
    fn the_new_styles_times_follow_the_programme_and_the_old_ones_do_not() {
        // ⛔ A hit landing 24 dB over the threshold is taken three times as fast as the set
        // attack; one landing on it, at the set attack. A release after a 30 ms burst is half the
        // set release, after a long note all of it. (A smaller coefficient is a faster glide.)
        for style in [
            GateStyle::Voice,
            GateStyle::Expander,
            GateStyle::Lift,
            GateStyle::Duck,
        ] {
            let law = GateLaw::new(
                GateSettings {
                    style,
                    threshold_db: -30.0,
                    hysteresis_db: 3.0,
                    ratio: 4.0,
                    ratio_up: 1.5,
                    knee_db: 0.0,
                    floor_db: -40.0,
                    attack_ms: 9.0,
                    hold_ms: 0.0,
                    release_ms: 200.0,
                },
                GATE_RATE,
            );
            let set_attack = coefficient(0.009, GATE_RATE);
            assert!(
                (law.attack_for(0.0) - set_attack).abs() < 1e-12,
                "{style:?}"
            );
            assert!(
                (law.attack_for(24.0) - coefficient(0.003, GATE_RATE)).abs() < 1e-12,
                "{style:?}"
            );
            let gentle = if style == GateStyle::Voice { 2.0 } else { 1.0 };
            assert!(
                (law.release_for(1_440) - coefficient(0.2 * gentle * 0.53, GATE_RATE)).abs() < 1e-9,
                "{style:?}"
            );
            assert!(
                (law.release_for(96_000) - coefficient(0.2 * gentle, GATE_RATE)).abs() < 1e-12,
                "{style:?}"
            );
            assert!(style.programme_dependent());
        }
        assert!(!GateStyle::Gate.programme_dependent());
        assert!(!GateStyle::Smooth.programme_dependent());
    }

    #[test]
    fn the_new_styles_release_follows_the_programme() {
        // ⛔ After a 30 ms burst the release is about half the set release; after a two-second
        // note it is the whole of it.
        let release = |burst: usize| {
            let mut device = with(&[
                (STYLE, 3.0),
                (THRESHOLD, -30.0),
                (FLOOR, -60.0),
                (RATIO_DOWN, 10.0),
                (HOLD, 0.0),
                (RELEASE, 200.0),
                (LOOKAHEAD, 0.0),
            ]);
            let mut input = sine(1_000.0, 0.3, burst, GATE_RATE);
            // Then a quiet tone, 30 dB under the threshold, whose fall the release shapes.
            input.extend(sine(1_000.0, level::from_db(-60.0), 48_000, GATE_RATE));
            let out = render(&mut device, &input, 64);
            // Pieces from the burst's end until the gain is 20 dB down from open.
            let quiet = level::from_db(-60.0);
            out.chunks(480)
                .skip(burst / 480)
                .position(|piece| {
                    let peak = piece.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
                    peak < quiet * 0.1
                })
                .unwrap_or(usize::MAX)
        };
        let short = release(1_440);
        let long = release(96_000);
        assert!(
            short < long,
            "after a short burst it took {short} pieces to close and after a long note {long}"
        );
    }

    // ── Keys, links and channels ────────────────────────────────────────────

    fn keyed_render(device: &mut Gate, signal: &[f64], key: &[f64], block: usize) -> Vec<f64> {
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let end = (at + block).min(signal.len());
            let (mut l, mut r) = (signal[at..end].to_vec(), signal[at..end].to_vec());
            device.process_keyed(
                &mut Block {
                    lanes: [&mut l, &mut r],
                    notes: &[],
                    context,
                },
                [&key[at..end], &key[at..end]],
            );
            out.extend_from_slice(&l);
            at = end;
        }
        out
    }

    #[test]
    fn an_external_key_opens_it_and_the_input_trigger_ignores_the_key() {
        // ⛔ A quiet pad, a loud key: keyed it opens; on its own input it stays shut.
        let pad = sine(500.0, level::from_db(-50.0), 24_000, GATE_RATE);
        let key = sine(100.0, 0.5, 24_000, GATE_RATE);
        let settings = |trigger: f64| {
            [
                (TRIGGER, trigger),
                (THRESHOLD, -30.0),
                (FLOOR, -60.0),
                (LOOKAHEAD, 0.0),
            ]
        };
        let opened = keyed_render(&mut with(&settings(1.0)), &pad, &key, 480);
        let shut = keyed_render(&mut with(&settings(0.0)), &pad, &key, 480);
        let level = |out: &[f64]| magnitude_at(&out[12_000..], 500.0, GATE_RATE);
        let went_in = magnitude_at(&pad[12_000..], 500.0, GATE_RATE);
        assert!(
            (level(&opened) / went_in - 1.0).abs() < 0.05,
            "keyed it passed {:.3}",
            level(&opened) / went_in
        );
        assert!(
            level(&shut) / went_in < 0.01,
            "on its own input it passed {:.3}",
            level(&shut) / went_in
        );
        assert!(registry::takes_key("gate"));
        assert!(gate().takes_key());
    }

    #[test]
    fn the_stereo_link_runs_from_linked_through_unlinked_to_cross_linked() {
        // A loud left, a quiet right.
        let frames = 24_000;
        let loud = sine(400.0, 0.5, frames, GATE_RATE);
        let quiet = sine(400.0, level::from_db(-50.0), frames, GATE_RATE);
        let run = |link: f64| {
            let mut device = with(&[
                (STEREO_LINK, link),
                (THRESHOLD, -30.0),
                (FLOOR, -60.0),
                (LOOKAHEAD, 0.0),
            ]);
            let (l, r) = render_stereo(&mut device, &loud, &quiet, 480);
            let gain = |out: &[f64], went: &[f64]| {
                level::to_db(
                    magnitude_at(&out[12_000..], 400.0, GATE_RATE)
                        / magnitude_at(&went[12_000..], 400.0, GATE_RATE),
                )
            };
            (gain(&l, &loud), gain(&r, &quiet))
        };
        let (left, right) = run(100.0);
        assert!(
            left.abs() < 0.5 && right.abs() < 0.5,
            "linked: {left:.1} / {right:.1}"
        );
        let (left, right) = run(0.0);
        assert!(
            left.abs() < 0.5 && right < -50.0,
            "unlinked: {left:.1} / {right:.1}"
        );
        // ⛔ Cross-linked: each side opened by the other — the left keys the right.
        let (left, right) = run(-100.0);
        assert!(
            left < -50.0 && right.abs() < 0.5,
            "cross-linked: {left:.1} / {right:.1}"
        );
    }

    #[test]
    fn mid_side_gates_the_side_on_its_own() {
        // ⛔ A loud mid and a quiet side, unlinked in mid/side: the side is gated, the mid not.
        let frames = 24_000;
        let mid = sine(300.0, 0.4, frames, GATE_RATE);
        let side = sine(2_000.0, level::from_db(-50.0), frames, GATE_RATE);
        let left: Vec<f64> = mid.iter().zip(&side).map(|(m, s)| m + s).collect();
        let right: Vec<f64> = mid.iter().zip(&side).map(|(m, s)| m - s).collect();
        let mut device = with(&[
            (CHANNEL_MODE, 1.0),
            (STEREO_LINK, 0.0),
            (THRESHOLD, -30.0),
            (FLOOR, -60.0),
            (LOOKAHEAD, 0.0),
        ]);
        let (l, r) = render_stereo(&mut device, &left, &right, 480);
        let out_mid: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
        let out_side: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (a - b) * 0.5).collect();
        let mid_gain = magnitude_at(&out_mid[12_000..], 300.0, GATE_RATE) / 0.4;
        let side_gain =
            magnitude_at(&out_side[12_000..], 2_000.0, GATE_RATE) / level::from_db(-50.0);
        assert!(
            (mid_gain - 1.0).abs() < 0.02,
            "the mid came through at {mid_gain:.3}"
        );
        assert!(side_gain < 0.01, "the side came through at {side_gain:.3}");
    }

    #[test]
    fn the_steeper_slopes_keep_more_of_a_tone_out_of_the_key() {
        // ⛔ A 100 Hz tone two octaves under a 400 Hz high-pass: 12 dB/oct lets −24 dB of it
        // through to Listen, 24 dB/oct −48, 48 dB/oct under −90.
        let tone = sine(100.0, 0.5, 48_000, GATE_RATE);
        let heard = |slope: f64| {
            let mut device = with(&[
                (LISTEN, 1.0),
                (SIDECHAIN_HPF, 400.0),
                (SIDECHAIN_SLOPE, slope),
                (LOOKAHEAD, 0.0),
            ]);
            let out = render(&mut device, &tone, 480);
            level::to_db(magnitude_at(&out[24_000..], 100.0, GATE_RATE) / 0.5)
        };
        let gentle = heard(0.0);
        let steep = heard(1.0);
        let steepest = heard(2.0);
        assert!(
            (gentle - -24.0).abs() < 1.5,
            "12 dB/oct heard {gentle:.1} dB"
        );
        assert!((steep - -48.0).abs() < 2.0, "24 dB/oct heard {steep:.1} dB");
        assert!(steepest < -85.0, "48 dB/oct heard {steepest:.1} dB");
    }

    #[test]
    fn the_dry_level_softens_the_gate_beside_the_wet_level() {
        // ⛔ Shut, the gated path is the range down; the dry beside it at −10 dB is what is
        // heard. And the wet level scales the open gate.
        let quiet = -50.0;
        let shut = steady_gain_db(
            &mut with(&[
                (THRESHOLD, -30.0),
                (FLOOR, -80.0),
                (DRY_LEVEL, -10.0),
                (LOOKAHEAD, 0.0),
            ]),
            quiet,
        );
        assert!((shut - -10.0).abs() < 0.3, "shut, it passed {shut:.2} dB");
        let open = steady_gain_db(
            &mut with(&[(THRESHOLD, -30.0), (WET_LEVEL, -6.0), (LOOKAHEAD, 0.0)]),
            -12.0,
        );
        assert!(
            (open - -6.0).abs() < 0.2,
            "open at −6 dB wet, it passed {open:.2} dB"
        );
    }

    #[test]
    fn a_held_note_on_the_chosen_track_opens_it_fully() {
        // ⛔ The note trigger: a quiet pad under the threshold, and track 2 holding a note.
        let pad = sine(500.0, level::from_db(-50.0), 24_000, GATE_RATE);
        let mut chord = PitchSet::new();
        chord.insert(60);
        let sounding = [PitchSet::new(), PitchSet::new(), chord];
        let run = |track: f64, sounding: &[PitchSet]| {
            let mut device = with(&[
                (NOTE_TRIGGER, track),
                (THRESHOLD, -30.0),
                (FLOOR, -60.0),
                (LOOKAHEAD, 0.0),
            ]);
            let context = Context {
                sample_rate: GATE_RATE,
                rolling: true,
                sounding,
                ..Context::default()
            };
            let mut out = Vec::new();
            for piece in pad.chunks(480) {
                let (mut l, mut r) = (piece.to_vec(), piece.to_vec());
                device.process(&mut Block {
                    lanes: [&mut l, &mut r],
                    notes: &[],
                    context,
                });
                out.extend_from_slice(&l);
            }
            magnitude_at(&out[12_000..], 500.0, GATE_RATE) / level::from_db(-50.0)
        };
        assert!(
            (run(2.0, &sounding) - 1.0).abs() < 0.02,
            "a held note left it at {:.3}",
            run(2.0, &sounding)
        );
        assert!(run(1.0, &sounding) < 0.01, "a silent track opened it");
        assert!(run(0.0, &sounding) < 0.01, "off, a note opened it");
    }

    // ── Oversampling ────────────────────────────────────────────────────────

    #[test]
    fn every_oversampling_declares_the_latency_it_measures() {
        for factor in [0.0, 1.0, 2.0] {
            for lookahead in [0.0, 1.0, 5.0] {
                let mut device = with(&[(OVERSAMPLING, factor), (LOOKAHEAD, lookahead)]);
                let declared = device.latency_samples() as usize;
                let measured = measure_latency(&mut device, 8_192);
                assert_eq!(
                    Some(declared),
                    measured,
                    "at {factor} and {lookahead} ms it declared {declared} and measured {measured:?}"
                );
            }
        }
        assert_eq!(
            with(&[(OVERSAMPLING, 1.0), (LOOKAHEAD, 0.0)]).latency_samples(),
            32
        );
        assert_eq!(
            with(&[(OVERSAMPLING, 2.0), (LOOKAHEAD, 0.0)]).latency_samples(),
            48
        );
    }

    #[test]
    fn oversampled_and_open_it_passes_the_signal_through() {
        // ⛔ Open the whole time, the round trip is transparent below the band edge.
        let tone = sine(3_000.0, 0.5, 24_000, GATE_RATE);
        for factor in [1.0, 2.0] {
            let mut device = with(&[(OVERSAMPLING, factor), (THRESHOLD, -80.0), (LOOKAHEAD, 0.0)]);
            let out = render(&mut device, &tone, 441);
            let gain = magnitude_at(&out[12_000..], 3_000.0, GATE_RATE) / 0.5;
            assert!((gain - 1.0).abs() < 0.01, "at {factor} it passed {gain:.4}");
        }
    }

    #[test]
    fn oversampling_keeps_a_slammed_gate_from_folding_back() {
        // ⛔ A 20 kHz tone gated hard and fast by a 700 Hz key: the gain's sidebands above
        // 24 kHz fold back at 1× (to 21.7 kHz and 23.1 kHz, between the real sidebands), and
        // at 4× the decimator takes them away first.
        let frames = 48_000;
        let tone = sine(20_000.0, 0.5, frames, GATE_RATE);
        // ⚠ The key: 5 kHz bursts switched on and off 700 times a second.
        let key: Vec<f64> = (0..frames)
            .map(|n| {
                if (n * 1_400 / 48_000) % 2 == 0 {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / GATE_RATE;
                    0.5 * (core::f64::consts::TAU * 5_000.0 * t).sin()
                } else {
                    0.0
                }
            })
            .collect();
        let folded = |factor: f64| {
            let mut device = with(&[
                (OVERSAMPLING, factor),
                (TRIGGER, 1.0),
                (THRESHOLD, -20.0),
                (FLOOR, -80.0),
                (RATIO_DOWN, 50.0),
                (ATTACK, 0.02),
                (RELEASE, 5.0),
                (HOLD, 0.3),
                (LOOKAHEAD, 0.0),
            ]);
            let out = keyed_render(&mut device, &tone, &key, 480);
            magnitude_at(&out[4_800..], 23_100.0, GATE_RATE)
                + magnitude_at(&out[4_800..], 21_700.0, GATE_RATE)
        };
        let plain = folded(0.0);
        let four = folded(2.0);
        assert!(
            level::to_db(four / plain) < -10.0,
            "4× left the folded sidebands at {:.1} dB of 1×'s",
            level::to_db(four / plain)
        );
    }

    #[test]
    fn its_readings_are_the_gain_it_applied() {
        let mut device = with(&[(THRESHOLD, -30.0), (FLOOR, -40.0), (LOOKAHEAD, 0.0)]);
        let quiet = sine(1_000.0, level::from_db(-50.0), 24_000, GATE_RATE);
        let _ = render(&mut device, &quiet, 480);
        let mut shown = [0.0_f32; READINGS];
        assert!(device.readings(&mut shown));
        assert!(
            (f64::from(shown[reading::GAIN_DB]) - -40.0).abs() < 0.5,
            "{shown:?}"
        );
        assert_eq!(shown[reading::OPEN], 0.0);
        assert!((device.reduction_db().unwrap_or(0.0) - -40.0).abs() < 0.5);
    }
}
