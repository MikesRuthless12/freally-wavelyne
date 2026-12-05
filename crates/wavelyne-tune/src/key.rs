//! Auto Key (PRD FR-043, US-009; roadmap TASK-049): the key a voice is
//! singing in, heard as it sings.
//!
//! The voice's pitch classes are counted as it holds them — every voiced
//! reading adds its time to its nearest semitone's bin, weighted by how
//! clearly it was pitched — and the whole count fades with a 20-second time
//! constant, so a song that modulates is followed. The profile is matched to
//! the twenty-four keys by Krumhansl–Schmuckler (Pearson's r against the
//! Krumhansl–Kessler profiles: `freally_extract::chroma::key_fits`, Freally
//! MIDI Master's, shared). That is the classic algorithm's own input — the
//! durations of each pitch class — read from the tracker, because a sung line
//! is one note at a time.
//!
//! ⛔ **A relative major and minor are one answer here.** C major and A minor
//! are the same seven notes, so they tune a voice identically; the key is
//! settled when one *set of notes* clearly beats every other set, and named by
//! whichever of its two keys fits better. Until it settles, Tune runs
//! chromatic (FR-043) — and once it has, another key takes over only when it
//! wins by a wider margin, so a borrowed chord's note does not flip it.

use freally_extract::chroma::key_fits;

use crate::scale::{Key, Scale};

/// The profile's time constant, in seconds.
pub const DECAY: f32 = 20.0;
/// Voiced seconds heard before a key may be named.
const MIN_HEARD: f32 = 1.2;
/// The best set of notes' fit, and its lead over the next, to settle.
const MIN_FIT: f32 = 0.55;
const MIN_LEAD: f32 = 0.04;
/// The lead another set needs to replace a settled key.
const CHANGE_LEAD: f32 = 0.12;
/// A reading this far from a semitone (a slide, a scoop) is not counted.
const IN_TUNE: f32 = 0.4;

/// Auto Key's state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AutoKey {
    profile: [f32; 12],
    /// Voiced seconds heard, fading with the profile.
    heard: f32,
    /// Seconds sung while no key has settled — never faded.
    unsettled: f32,
    settled: Option<Key>,
}

impl AutoKey {
    /// Forgets the key heard so far.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The key, once settled.
    pub fn key(&self) -> Option<Key> {
        self.settled
    }

    /// Seconds sung — voiced, in tune or not — since Auto Key last had a key
    /// (from the start, if it never has): what "No key heard yet" waits for
    /// (PRD § 12 Feature: Tune). Not faded, as `heard` is: a fading total
    /// levels off under its time constant and would never reach the hint's 20
    /// seconds.
    pub fn unsettled(&self) -> f32 {
        self.unsettled
    }

    /// One reading, `dt` seconds after the last: the voice at `midi` (none:
    /// unvoiced), pitched with `clarity`.
    pub fn add(&mut self, midi: Option<f32>, clarity: f32, dt: f32) {
        self.fade(dt);
        let Some(midi) = midi.filter(|m| m.is_finite()) else {
            return;
        };
        if self.settled.is_none() {
            self.unsettled += dt;
        }
        let note = midi.round();
        if (midi - note).abs() > IN_TUNE {
            return;
        }
        self.profile[(note as i32).rem_euclid(12) as usize] += dt * clarity.clamp(0.0, 1.0);
        self.heard_for(dt);
    }

    /// `dt` seconds of harmony heard as pitch classes (`profile`, any scale:
    /// it is normalised), from a sidechain — the beat's chords
    /// ([`crate::sidechain`]) rather than a voice's notes. An empty profile
    /// (silence) only lets the profile fade.
    pub fn add_profile(&mut self, profile: &[f32; 12], dt: f32) {
        self.fade(dt);
        let total: f32 = profile.iter().filter(|v| v.is_finite()).sum();
        if total <= f32::EPSILON {
            return;
        }
        if self.settled.is_none() {
            self.unsettled += dt;
        }
        for (bin, &v) in self.profile.iter_mut().zip(profile) {
            if v.is_finite() && v > 0.0 {
                *bin += dt * v / total;
            }
        }
        self.heard_for(dt);
    }

    /// The profile and the time heard, faded over `dt`: what was heard long
    /// ago counts for less.
    fn fade(&mut self, dt: f32) {
        let fade = (-dt / DECAY).exp();
        for bin in &mut self.profile {
            *bin *= fade;
        }
        self.heard *= fade;
    }

    /// `dt` more seconds heard toward a key: decided once there is enough.
    fn heard_for(&mut self, dt: f32) {
        self.heard += dt;
        if self.heard >= MIN_HEARD {
            self.decide();
        }
    }

    /// Settle, keep or change the key from the profile.
    fn decide(&mut self) {
        let fits = key_fits(&self.profile);
        // each set of notes, by its major key: the better fit of it and its
        // relative minor
        let set = |tonic: u8| {
            let major = Key {
                tonic,
                scale: Scale::Major,
            };
            let minor = Key {
                tonic: (tonic + 9) % 12,
                scale: Scale::Minor,
            };
            let (a, b) = (fits[major.index()], fits[minor.index()]);
            if b > a {
                (b, minor)
            } else {
                (a, major)
            }
        };
        let (mut best, mut second) = ((f32::NEG_INFINITY, Key::default()), f32::NEG_INFINITY);
        for (fit, key) in (0..12).map(set) {
            if fit > best.0 {
                second = best.0;
                best = (fit, key);
            } else if fit > second {
                second = fit;
            }
        }
        let (fit, key) = best;
        let needed = match self.settled {
            Some(k) if !k.same_notes(&key) => CHANGE_LEAD,
            _ => MIN_LEAD,
        };
        if fit >= MIN_FIT && fit - second >= needed
            || self.settled.is_some_and(|k| k.same_notes(&key))
        {
            // settled, changed — or still the same notes, its name kept current
            self.settled = Some(key);
            self.unsettled = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.006;

    /// Hold each `(note, seconds)` in turn.
    fn sing(auto: &mut AutoKey, line: &[(f32, f32)]) {
        for &(note, seconds) in line {
            for _ in 0..(seconds / DT) as usize {
                auto.add(Some(note), 0.95, DT);
            }
        }
    }

    #[test]
    fn a_c_major_line_settles_on_its_notes() {
        let mut a = AutoKey::default();
        let line = [
            (60.0, 0.4),
            (62.0, 0.2),
            (64.0, 0.4),
            (65.0, 0.2),
            (67.0, 0.6),
            (69.0, 0.2),
            (71.0, 0.2),
            (72.0, 0.6),
            (67.0, 0.3),
            (64.0, 0.3),
            (60.0, 0.6),
        ];
        sing(&mut a, &line);
        let key = a.key().expect("settled");
        assert!(
            key == Key {
                tonic: 0,
                scale: Scale::Major
            } || key
                == Key {
                    tonic: 9,
                    scale: Scale::Minor
                },
            "{key:?}"
        );
    }

    #[test]
    fn nothing_is_named_before_a_second_of_voice_or_from_a_slide() {
        let mut a = AutoKey::default();
        sing(&mut a, &[(60.0, 0.5), (67.0, 0.5)]);
        assert_eq!(a.key(), None);
        let mut a = AutoKey::default();
        sing(&mut a, &[(60.5, 3.0)]);
        assert_eq!(a.key(), None, "between semitones: not counted");
        assert_eq!(a.heard, 0.0);
        assert!(
            (a.unsettled() - 3.0).abs() < 1e-3,
            "but sung: {}",
            a.unsettled()
        );
    }

    /// ⛔ Twenty seconds sung without a key are twenty seconds (code review,
    /// v0.4.0): the faded total levelled off just under its 20-second time
    /// constant — lower still with breaths between the notes — so the "No key
    /// heard yet" hint never showed.
    #[test]
    fn singing_without_a_key_is_counted_whole() {
        let mut a = AutoKey::default();
        for i in 0..100 {
            sing(&mut a, &[(60.0 + (i % 12) as f32, 0.25)]);
            for _ in 0..(0.05 / DT) as usize {
                a.add(None, 0.0, DT);
            }
        }
        // 30 s, 25 of them sung, every semitone alike: no key
        assert_eq!(a.key(), None);
        assert!(a.unsettled() >= 20.0, "{}", a.unsettled());
    }

    /// A settled key holds through one borrowed note and yields to a song
    /// that has clearly moved.
    #[test]
    fn a_settled_key_holds_then_follows_a_modulation() {
        let c = [
            (60.0, 0.4),
            (64.0, 0.4),
            (67.0, 0.4),
            (65.0, 0.3),
            (62.0, 0.3),
            (71.0, 0.3),
            (72.0, 0.4),
        ];
        let mut a = AutoKey::default();
        sing(&mut a, &c);
        sing(&mut a, &c);
        let settled = a.key().expect("settled");
        sing(&mut a, &[(66.0, 0.3)]);
        assert_eq!(a.key(), Some(settled), "one F# does not move it");
        // E major for long enough to outweigh the fading C
        let e = [
            (64.0, 0.4),
            (68.0, 0.4),
            (71.0, 0.4),
            (69.0, 0.3),
            (66.0, 0.3),
            (75.0, 0.3),
            (76.0, 0.4),
        ];
        for _ in 0..12 {
            sing(&mut a, &e);
        }
        let key = a.key().expect("settled");
        assert!(
            key == Key {
                tonic: 4,
                scale: Scale::Major
            } || key
                == Key {
                    tonic: 1,
                    scale: Scale::Minor
                },
            "{key:?}"
        );
    }
}
