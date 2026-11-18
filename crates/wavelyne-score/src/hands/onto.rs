//! ⛔ **A line onto a short keyboard's keys** (TASK-951): the synth's 61 keys, C2 to C7, hold
//! less than a track may play — an 808's sub an octave under them, a lead over them. A synth
//! player reaches it with the octave buttons, a phrase at a time, and the stage does the same:
//! each phrase moves by whole octaves onto the keys, and the plan keeps the shift
//! ([`crate::model::OctaveShift`]) so the synth's lamps show it.
//!
//! ⛔ **The sound is the track's, untouched.** Only the stage's copy of the song moves, as a
//! guitar's line moves onto its neck (`wavelyne-app`'s `on_the_neck`): the keys the hands
//! press and the octave the lamps show are, together, the notes heard.

use crate::model::{Arrangement, OctaveShift, Voicing};

/// The farthest a phrase is moved, in octaves either way: the synth's own buttons (−2 to +2).
pub const MOST_OCTAVES: i8 = 2;

/// Every note of `arrangement`'s parts off the keys `low..=high` moved by whole octaves onto
/// them, a phrase at a time: a rest of a beat or more ends a phrase, and each phrase takes the
/// shift that keeps the most of its notes on the keys, the smallest such shift, the lower of
/// two. Returns the shifts, from the first that is not none, each where it changes: the sound
/// is the keys pressed, `octaves` octaves away. A note a phrase cannot hold even shifted stays
/// where it is: the keyboard planner leaves it unplayed.
pub fn onto(arrangement: &mut Arrangement, (low, high): (u8, u8)) -> Vec<OctaveShift> {
    // Every note, by when it starts: (start, end, part, index).
    let mut notes: Vec<(u32, u32, usize, usize)> = arrangement
        .parts
        .iter()
        .enumerate()
        .flat_map(|(p, part)| {
            part.notes
                .iter()
                .enumerate()
                .map(move |(i, n)| (n.start_tick, n.start_tick.saturating_add(n.len_ticks), p, i))
        })
        .collect();
    notes.sort_unstable();
    let beat = arrangement.ppq.max(1);
    let mut shifts = Vec::new();
    let mut current = 0i8;
    let mut moved = false;
    let mut first = 0;
    while first < notes.len() {
        // The phrase: every note until a rest of a beat or more.
        let mut last = first;
        let mut sounding_to = notes[first].1;
        while last + 1 < notes.len() && notes[last + 1].0 < sounding_to.saturating_add(beat) {
            last += 1;
            sounding_to = sounding_to.max(notes[last].1);
        }
        let phrase = &notes[first..=last];
        let pitch = |&(_, _, p, i): &(u32, u32, usize, usize)| arrangement.parts[p].notes[i].pitch;
        let fits = |k: i8| {
            phrase
                .iter()
                .filter(|n| {
                    let key = i16::from(pitch(n)) + 12 * i16::from(k);
                    (i16::from(low)..=i16::from(high)).contains(&key)
                })
                .count()
        };
        // The most notes on the keys; then the smallest move; then the lower.
        let k = (-MOST_OCTAVES..=MOST_OCTAVES)
            .max_by_key(|&k| (fits(k), std::cmp::Reverse(k.unsigned_abs()), -k))
            .unwrap_or(0);
        if k != 0 {
            moved = true;
            for &(_, _, p, i) in phrase {
                let note = &mut arrangement.parts[p].notes[i];
                let key = i16::from(note.pitch) + 12 * i16::from(k);
                if (i16::from(low)..=i16::from(high)).contains(&key) {
                    note.pitch = key as u8;
                    note.slide_to = note
                        .slide_to
                        .map(|to| (i16::from(to) + 12 * i16::from(k)).clamp(0, 127) as u8);
                }
            }
        }
        // ⛔ The lamps: the sound is the key `-k` octaves away.
        if -k != current {
            current = -k;
            shifts.push(OctaveShift {
                tick: notes[first].0,
                octaves: current,
            });
        }
        first = last + 1;
    }
    if moved {
        arrangement.voicing = Voicing::Playable;
        for part in &mut arrangement.parts {
            part.notes.sort_by_key(|n| (n.start_tick, n.pitch));
        }
    }
    shifts
}

/// ⛔ Every note of `arrangement` pressed `octaves` octaves under the note heard (TASK-952): a
/// celesta's keys are written an octave under what it sounds. A note that would leave the MIDI
/// range stays where it is.
pub fn written(arrangement: &mut Arrangement, octaves: i8) {
    if octaves == 0 {
        return;
    }
    let by = 12 * i16::from(octaves);
    for part in &mut arrangement.parts {
        for note in &mut part.notes {
            let key = i16::from(note.pitch) - by;
            if (0..=127).contains(&key) {
                note.pitch = key as u8;
                note.slide_to = note
                    .slide_to
                    .map(|to| (i16::from(to) - by).clamp(0, 127) as u8);
            }
        }
    }
    arrangement.voicing = Voicing::Playable;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Origin, Part, PartKind, PlayedNote, Scale};

    const SYNTH: (u8, u8) = (36, 96);

    fn note(id: u32, start: u32, len: u32, pitch: u8) -> PlayedNote {
        PlayedNote::new(id, start, len, pitch, 100)
    }

    fn song(notes: Vec<PlayedNote>) -> Arrangement {
        Arrangement {
            id: 0,
            origin: Origin::Hand,
            bpm: 120.0,
            time_sig: (4, 4),
            key_root: 0,
            scale: Scale::Major,
            bars: 2,
            ppq: 480,
            voicing: Voicing::Raw,
            parts: vec![Part::new(PartKind::Bass, notes)],
            loop_ticks: 3840,
            lyrics: Vec::new(),
            drums: None,
        }
    }

    fn pitches(a: &Arrangement) -> Vec<u8> {
        a.parts[0].notes.iter().map(|n| n.pitch).collect()
    }

    #[test]
    fn a_line_on_the_keys_is_left_as_it_is() {
        let mut a = song(vec![note(1, 0, 480, 48), note(2, 480, 480, 60)]);
        assert!(onto(&mut a, SYNTH).is_empty());
        assert_eq!(pitches(&a), [48, 60]);
        assert_eq!(a.voicing, Voicing::Raw);
    }

    #[test]
    fn a_sub_under_the_keys_is_played_an_octave_up_and_the_lamp_says_down_one() {
        // An 808 line around E1 and G1: under C2, the synth's lowest key.
        let mut a = song(vec![
            note(1, 0, 240, 28),
            note(2, 240, 240, 31),
            note(3, 480, 240, 33),
        ]);
        let shifts = onto(&mut a, SYNTH);
        assert_eq!(pitches(&a), [40, 43, 45]);
        assert_eq!(
            shifts,
            [OctaveShift {
                tick: 0,
                octaves: -1
            }]
        );
        assert_eq!(a.voicing, Voicing::Playable);
    }

    #[test]
    fn each_phrase_takes_its_own_shift_and_a_rest_of_a_beat_ends_one() {
        // A high phrase, a beat's rest, a phrase on the keys, a beat's rest, a low one.
        let mut a = song(vec![
            note(1, 0, 240, 100),
            note(2, 240, 240, 103),
            note(3, 960, 240, 60),
            note(4, 1920, 240, 30),
        ]);
        let shifts = onto(&mut a, SYNTH);
        assert_eq!(pitches(&a), [88, 91, 60, 42]);
        assert_eq!(
            shifts,
            [
                OctaveShift {
                    tick: 0,
                    octaves: 1
                },
                OctaveShift {
                    tick: 960,
                    octaves: 0
                },
                OctaveShift {
                    tick: 1920,
                    octaves: -1
                },
            ]
        );
    }

    #[test]
    fn notes_close_together_stay_one_phrase_and_move_together() {
        // A run from E1 up into the keys: moving it keeps it whole, one octave for all of it.
        let mut a = song(vec![
            note(1, 0, 120, 28),
            note(2, 120, 120, 40),
            note(3, 240, 120, 52),
        ]);
        let shifts = onto(&mut a, SYNTH);
        assert_eq!(pitches(&a), [40, 52, 64]);
        assert_eq!(
            shifts,
            [OctaveShift {
                tick: 0,
                octaves: -1
            }]
        );
    }

    #[test]
    fn a_celesta_presses_each_note_an_octave_under_the_one_heard() {
        let mut a = song(vec![note(1, 0, 240, 84), note(2, 240, 240, 96)]);
        written(&mut a, 1);
        assert_eq!(pitches(&a), [72, 84]);
        assert_eq!(a.voicing, Voicing::Playable);
    }

    #[test]
    fn a_phrase_wider_than_the_keys_keeps_the_most_on_them_and_leaves_the_rest() {
        // Six octaves and more: no shift holds C0 and C8 together on 61 keys.
        let mut a = song(vec![
            note(1, 0, 120, 12),
            note(2, 120, 120, 60),
            note(3, 240, 120, 108),
        ]);
        let _ = onto(&mut a, SYNTH);
        let p = pitches(&a);
        assert_eq!(
            p.iter().filter(|&&k| (36..=96).contains(&k)).count(),
            2,
            "{p:?}"
        );
    }
}
