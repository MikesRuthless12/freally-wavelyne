//! A `.mid` as the loop (PRD FR-035; roadmap TASK-099): a type-1 file of a melody, chords and
//! channel-10 drums comes on stage as its melody and chords — two sheets and the score — at the
//! tempo and metre the file declares; a 6/8 file stays in 6/8; a 40-bar file is cut to 32 and
//! says so; a drum file alone brings nothing.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use midly::num::{u15, u24, u28, u4, u7};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use wavelyne_score::import::{from_midi, ImportError, IMPORT_MAX_BARS};
use wavelyne_score::model::{Origin, PartKind, Voicing};

const PPQ: u32 = 480;

/// One note: its start and length in the file's ticks, its channel, its key.
#[derive(Clone, Copy)]
struct Note {
    at: u32,
    len: u32,
    channel: u8,
    key: u8,
}

/// A type-1 file at `bpm` in `num`/`den`: a tempo track, then a track a channel.
fn file(bpm: f64, (num, den): (u8, u8), tracks: &[Vec<Note>]) -> Vec<u8> {
    let tempo = (60_000_000.0 / bpm).round() as u32;
    let mut all: Vec<Vec<TrackEvent>> = vec![vec![
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(tempo))),
        },
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::TimeSignature(
                num,
                den.trailing_zeros() as u8,
                24,
                8,
            )),
        },
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        },
    ]];
    for notes in tracks {
        let mut events: Vec<(u32, bool, Note)> = notes
            .iter()
            .flat_map(|n| [(n.at, true, *n), (n.at + n.len, false, *n)])
            .collect();
        // Offs before ons at one tick, so a repeated key is struck again.
        events.sort_by_key(|(at, on, n)| (*at, *on, n.key));
        let mut track = Vec::new();
        let mut last = 0;
        for (at, on, n) in events {
            let message = if on {
                MidiMessage::NoteOn {
                    key: u7::new(n.key),
                    vel: u7::new(96),
                }
            } else {
                MidiMessage::NoteOff {
                    key: u7::new(n.key),
                    vel: u7::new(0),
                }
            };
            track.push(TrackEvent {
                delta: u28::new(at - last),
                kind: TrackEventKind::Midi {
                    channel: u4::new(n.channel),
                    message,
                },
            });
            last = at;
        }
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        all.push(track);
    }
    let smf = Smf {
        header: Header::new(Format::Parallel, Timing::Metrical(u15::new(PPQ as u16))),
        tracks: all,
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}

/// `bars` of a melody (quarter notes, high) on channel 1, a held triad a bar on channel 2, and
/// a kick on every beat and a snare on 2 and 4 on channel 10, in bars of `beats` quarters.
fn song(bars: u32, beats: u32) -> Vec<Vec<Note>> {
    let bar = beats * PPQ;
    let melody = [76u8, 79, 81, 79, 77, 76, 74, 72];
    let mut lead = Vec::new();
    let mut chords = Vec::new();
    let mut drums = Vec::new();
    for b in 0..bars {
        for beat in 0..beats {
            let at = b * bar + beat * PPQ;
            lead.push(Note {
                at,
                len: PPQ * 9 / 10,
                channel: 0,
                key: melody[((b * beats + beat) as usize) % melody.len()],
            });
            drums.push(Note {
                at,
                len: PPQ / 4,
                channel: 9,
                key: if beat % 2 == 1 { 38 } else { 36 },
            });
        }
        for key in [[60u8, 64, 67], [65, 69, 72]][(b % 2) as usize] {
            chords.push(Note {
                at: b * bar,
                len: bar - PPQ / 8,
                channel: 1,
                key,
            });
        }
    }
    vec![lead, chords, drums]
}

#[test]
fn a_melody_chords_and_drums_file_comes_on_as_its_melody_and_chords_at_its_tempo() {
    let imported = from_midi(&file(70.0, (4, 4), &song(4, 4)), "hook.mid").unwrap();
    assert_eq!(imported.found, vec![PartKind::Chords, PartKind::Melody]);
    let a = &imported.arrangement;
    assert_eq!(
        a.origin,
        Origin::ImportedMidi {
            file_name: "hook.mid".into(),
            check: None,
        }
    );
    assert_eq!(a.voicing, Voicing::Raw);
    assert_eq!(a.bpm, 70.0, "the file's tempo, as a DAW shows it");
    assert_eq!(a.time_sig, (4, 4));
    assert_eq!(a.bars, 4);
    assert!(
        a.drums.is_none(),
        "the drummer's drums are generated, never the file's"
    );
    let melody = a.parts.iter().find(|p| p.kind == PartKind::Melody).unwrap();
    assert_eq!(melody.notes.len(), 16);
    assert_eq!(imported.truncated_from, None);
}

#[test]
fn a_file_in_six_eight_stays_in_six_eight() {
    let imported = from_midi(&file(90.0, (6, 8), &song(4, 3)), "waltz.mid").unwrap();
    assert_eq!(imported.arrangement.time_sig, (6, 8));
    assert_eq!(imported.arrangement.bars, 4);
}

#[test]
fn a_file_longer_than_32_bars_is_cut_and_says_how_long_it_was() {
    let imported = from_midi(&file(120.0, (4, 4), &song(40, 4)), "long.mid").unwrap();
    assert_eq!(imported.arrangement.bars, IMPORT_MAX_BARS);
    assert_eq!(imported.truncated_from, Some(40));
}

#[test]
fn a_drum_file_alone_brings_nothing_and_a_broken_file_is_refused() {
    let drums = song(4, 4).pop().unwrap();
    assert_eq!(
        from_midi(&file(120.0, (4, 4), &[drums]), "beat.mid"),
        Err(ImportError::Empty)
    );
    assert!(matches!(
        from_midi(b"MThd not really", "broken.mid"),
        Err(ImportError::Refused(_))
    ));
}

/// TASK-317 (owner instructions 52, 53, 56): a classic's own MIDI brought in is checked as any
/// song is — its melody locked, its chords free to leave, no whole song — and carries that check,
/// so thinning the melody until no window of it matches never frees it.
#[test]
fn a_classics_own_midi_leaves_only_its_chords_even_once_edited() {
    use wavelyne_score::{classics, matching, smf};
    let classic = classics::by_id("ode-to-joy").unwrap();
    let bytes = smf::song_to_smf(&classic.arrangement(), "classic", |k| format!("{k:?}"));
    let imported = from_midi(&bytes, "ode.mid").unwrap();
    let a = imported.arrangement;
    let report = matching::check(&a);
    assert_eq!(report.locked, vec![PartKind::Melody]);
    assert!(report.may_leave(PartKind::Chords) && !report.whole_song);
    assert!(report
        .matches
        .iter()
        .any(|m| m.part == PartKind::Melody && m.song.as_deref() == Some(classic.title.as_str())));
    let Origin::ImportedMidi {
        check: Some(own), ..
    } = &a.origin
    else {
        panic!("the import carries its check: {:?}", a.origin);
    };
    assert_eq!(own, &report);
    // Every third note taken away: no window of the tune is left, yet the melody stays locked.
    let mut edited = a.clone();
    let melody = edited
        .parts
        .iter_mut()
        .find(|p| p.kind == PartKind::Melody)
        .unwrap();
    let mut n = 0;
    melody.notes.retain(|_| {
        n += 1;
        n % 3 != 0
    });
    let mut bare = edited.clone();
    bare.origin = Origin::ImportedMidi {
        file_name: "ode.mid".into(),
        check: None,
    };
    assert!(
        matching::check(&bare).locked.is_empty(),
        "the edit broke every window"
    );
    assert_eq!(matching::check(&edited).locked, vec![PartKind::Melody]);
    // And with the project: the check round-trips with the arrangement.
    let back: wavelyne_score::model::Arrangement =
        serde_json::from_value(serde_json::to_value(&edited).unwrap()).unwrap();
    assert_eq!(matching::check(&back).locked, vec![PartKind::Melody]);
}
