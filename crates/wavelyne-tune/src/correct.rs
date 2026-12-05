//! Correction (PRD FR-041; roadmap TASK-046): from the pitch sung to the pitch
//! wanted, one reading at a time.
//!
//! - **The target** is the key's note nearest the voice, held with
//!   hysteresis: a voice drifting toward the midpoint between two notes stays
//!   on the one it was on until it is clearly nearer the other, so a wide
//!   vibrato never flips between them.
//! - **Retune speed** (0–400 ms) is the time constant of the correction's
//!   glide toward the target: 0 lands every reading on the note (the hard,
//!   stepped sound), 400 lets most of the singer's own movement through.
//! - **Humanize** (0–100 %) slows the glide on a note held past 150 ms, by up
//!   to 250 ms more: short notes still snap, long ones breathe.
//! - **Flex** (0–100 %) corrects less the further the voice is from its
//!   target — a scoop into a note or the swing of a vibrato is kept — while a
//!   voice near its note is still landed on it.
//!
//! Between phrases (unvoiced) the correction lets go, so the next note's
//! onset is heard as sung and then pulled in at the retune speed.

use crate::scale::Key;

/// How much nearer another note the voice must be before the target moves to
/// it, in semitones.
const HYSTERESIS: f32 = 0.2;
/// Humanize's most extra glide, in seconds, and the hold after which it
/// begins and the time over which it grows.
const HUMANIZE_MAX: f32 = 0.25;
const SUSTAIN_FROM: f32 = 0.15;
const SUSTAIN_OVER: f32 = 0.35;
/// Flex leaves deviations under this alone (always corrected), and is fully
/// open past it plus the span, in semitones.
const FLEX_FROM: f32 = 0.25;
const FLEX_OVER: f32 = 0.5;

/// The correction's controls, in their own units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// 0–400 ms.
    pub retune_ms: f32,
    /// 0–1.
    pub humanize: f32,
    /// 0–1.
    pub flex: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            retune_ms: 20.0,
            humanize: 0.0,
            flex: 0.0,
        }
    }
}

/// The corrector's state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Corrector {
    target: Option<i32>,
    /// Seconds on the current target.
    held: f32,
    /// The correction applied, in semitones.
    applied: f32,
}

impl Corrector {
    /// The note the voice is being pulled to, if voiced.
    pub fn target(&self) -> Option<i32> {
        self.target
    }

    /// Starts again from no pitch (a new phrase).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The correction for the next reading, `dt` seconds after the last: the
    /// semitones to shift a voice at `midi` (none: unvoiced) in `key`.
    pub fn next(&mut self, midi: Option<f32>, key: &Key, s: &Settings, dt: f32) -> f32 {
        let Some(midi) = midi.filter(|m| m.is_finite()) else {
            self.reset();
            return 0.0;
        };
        let nearest = key.nearest(midi);
        let target = match self.target {
            Some(t)
                if key.contains(t)
                    && (midi - t as f32).abs() <= (midi - nearest as f32).abs() + HYSTERESIS =>
            {
                t
            }
            _ => {
                self.held = 0.0;
                nearest
            }
        };
        self.target = Some(target);

        let deviation = target as f32 - midi;
        let open = ((deviation.abs() - FLEX_FROM) / FLEX_OVER).clamp(0.0, 1.0);
        let wanted = deviation * (1.0 - s.flex.clamp(0.0, 1.0) * open);

        let sustain = ((self.held - SUSTAIN_FROM) / SUSTAIN_OVER).clamp(0.0, 1.0);
        let tau = s.retune_ms.max(0.0) * 1e-3 + s.humanize.clamp(0.0, 1.0) * HUMANIZE_MAX * sustain;
        let step = if tau <= 0.0 {
            1.0
        } else {
            1.0 - (-dt / tau).exp()
        };
        self.applied += (wanted - self.applied) * step;
        self.held += dt;
        self.applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::{Scale, CHROMATIC};

    const C_MAJOR: Key = Key {
        tonic: 0,
        scale: Scale::Major,
    };
    const DT: f32 = 0.006;

    fn settings(retune_ms: f32, humanize: f32, flex: f32) -> Settings {
        Settings {
            retune_ms,
            humanize,
            flex,
        }
    }

    /// At 0 ms a voice 30 cents sharp is pulled exactly onto its note, from
    /// the first reading.
    #[test]
    fn at_zero_ms_every_reading_lands_on_the_note() {
        let mut c = Corrector::default();
        for _ in 0..10 {
            let shift = c.next(Some(64.3), &C_MAJOR, &settings(0.0, 0.0, 0.0), DT);
            assert!((shift + 0.3).abs() < 1e-4, "{shift}");
        }
        assert_eq!(c.target(), Some(64));
    }

    /// The retune speed is the glide's time constant: 63 % of the way after
    /// one of it.
    #[test]
    fn the_retune_speed_is_the_glides_time_constant() {
        let mut c = Corrector::default();
        let s = settings(60.0, 0.0, 0.0);
        let mut shift = 0.0;
        for _ in 0..10 {
            shift = c.next(Some(64.5 - 0.01), &C_MAJOR, &s, DT);
        }
        // ten readings of 6 ms: one time constant
        let wanted = -0.49;
        assert!((shift / wanted - 0.632).abs() < 0.01, "{shift}");
    }

    /// Hysteresis: a voice drifting past the midpoint stays on its note
    /// until it is 0.2 semitones nearer the next.
    #[test]
    fn the_target_holds_until_the_voice_is_clearly_nearer_another() {
        let mut c = Corrector::default();
        let s = settings(0.0, 0.0, 0.0);
        c.next(Some(60.2), &CHROMATIC, &s, DT);
        assert_eq!(c.target(), Some(60));
        c.next(Some(60.55), &CHROMATIC, &s, DT);
        assert_eq!(c.target(), Some(60), "just past the midpoint: held");
        c.next(Some(60.65), &CHROMATIC, &s, DT);
        assert_eq!(c.target(), Some(61), "clearly nearer 61");
    }

    /// Humanize slows a held note's correction and leaves a short one's.
    #[test]
    fn humanize_slows_only_the_sustained_notes() {
        let run = |humanize: f32, readings: usize| {
            let mut c = Corrector::default();
            let s = settings(10.0, humanize, 0.0);
            let mut shift = 0.0;
            for i in 0..readings {
                // the voice moves 40 cents sharp once the note is held
                let midi = if i * 6 < 300 { 64.0 } else { 64.4 };
                shift = c.next(Some(midi), &C_MAJOR, &s, DT);
            }
            shift
        };
        // early in the note both snap alike
        assert!((run(0.0, 20) - run(1.0, 20)).abs() < 1e-3);
        // 30 ms after the drift on a held note: humanized lags far behind
        let (plain, human) = (run(0.0, 55), run(1.0, 55));
        assert!(plain < -0.37, "{plain}");
        assert!(human > -0.2, "{human}");
    }

    /// Flex keeps a scoop (far from the note) and still lands a near voice.
    #[test]
    fn flex_keeps_the_far_movement_and_lands_the_near() {
        let s = settings(0.0, 0.0, 1.0);
        let mut c = Corrector::default();
        let near = c.next(Some(64.1), &C_MAJOR, &s, DT);
        assert!((near + 0.1).abs() < 1e-4, "{near}");
        let mut c = Corrector::default();
        let far = c.next(Some(63.1), &C_MAJOR, &s, DT);
        assert_eq!(c.target(), Some(64), "63.1 is nearest E in C major");
        assert!(far.abs() < 1e-6, "{far}: 0.9 semitones off, fully flexed");
    }

    /// Unvoiced lets go; the next note starts from no correction.
    #[test]
    fn between_phrases_the_correction_lets_go() {
        let mut c = Corrector::default();
        let s = settings(100.0, 0.0, 0.0);
        for _ in 0..50 {
            c.next(Some(64.4), &C_MAJOR, &s, DT);
        }
        assert_eq!(c.next(None, &C_MAJOR, &s, DT), 0.0);
        assert_eq!(c.target(), None);
        let first = c.next(Some(64.4), &C_MAJOR, &s, DT);
        assert!(first.abs() < 0.04, "{first}");
    }
}
