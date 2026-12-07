//! The MIDI files the drag carries and Export saves (PRD FR-031; owner
//! instruction 55), read back with `midly`: a part's file and the whole
//! song's, every note where it was, the song's tempo, metre and key, the
//! parts' names and channels, and a classic's words as lyric events.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use wavelyne_score::classics;
use wavelyne_score::lyrics::fit;
use wavelyne_score::model::{Arrangement, PartKind, LEVEL_MIN, PPQ};
use wavelyne_score::smf::{
    channel, level_cc, pan_cc, part_to_smf, song_to_smf, song_to_smf_marked, CarriedMix,
    CarriedPart, SESSION_TAG, SESSION_VERSION,
};

fn mary() -> Arrangement {
    classics::by_id("mary-had-a-little-lamb")
        .unwrap()
        .arrangement()
}

/// A track's events at absolute ticks.
fn absolute<'a>(track: &'a [midly::TrackEvent<'a>]) -> Vec<(u32, &'a TrackEventKind<'a>)> {
    let mut at = 0;
    track
        .iter()
        .map(|e| {
            at += e.delta.as_int();
            (at, &e.kind)
        })
        .collect()
}

#[test]
fn a_parts_file_holds_its_notes_its_song_and_its_words() {
    let a = mary();
    let bytes = part_to_smf(&a, PartKind::Melody, "Mary Had a Little Lamb - Melody").unwrap();
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.header.format, Format::SingleTrack);
    assert_eq!(smf.header.timing, Timing::Metrical((PPQ as u16).into()));
    assert_eq!(smf.tracks.len(), 1);
    let events = absolute(&smf.tracks[0]);

    let tempo = events.iter().find_map(|(_, e)| match e {
        TrackEventKind::Meta(MetaMessage::Tempo(t)) => Some(t.as_int()),
        _ => None,
    });
    assert_eq!(
        tempo,
        Some((60_000_000.0 / f64::from(a.bpm)).round() as u32)
    );
    assert!(events.iter().any(|(_, e)| matches!(
        e,
        TrackEventKind::Meta(MetaMessage::TimeSignature(4, 2, 24, 8))
    )));
    assert!(events
        .iter()
        .any(|(_, e)| matches!(e, TrackEventKind::Meta(MetaMessage::KeySignature(0, false)))));
    assert!(events.iter().any(|(_, e)| matches!(
        e,
        TrackEventKind::Meta(MetaMessage::TrackName(name)) if *name == b"Mary Had a Little Lamb - Melody"
    )));
    // Its level and pan: the knobs at rest, 0 dB and the centre.
    for (number, value) in [(7, 127), (10, 64)] {
        assert!(events.iter().any(|(t, e)| *t == 0
            && matches!(e, TrackEventKind::Midi { message: MidiMessage::Controller { controller, value: v }, .. }
                if controller.as_int() == number && v.as_int() == value)));
    }

    // Every note where it was.
    let melody = &a
        .parts
        .iter()
        .find(|p| p.kind == PartKind::Melody)
        .unwrap()
        .notes;
    let ons: Vec<(u32, u8, u8)> = events
        .iter()
        .filter_map(|(t, e)| match e {
            TrackEventKind::Midi {
                message: MidiMessage::NoteOn { key, vel },
                ..
            } => Some((*t, key.as_int(), vel.as_int())),
            _ => None,
        })
        .collect();
    let mut want: Vec<(u32, u8, u8)> = melody
        .iter()
        .map(|n| (n.start_tick, n.pitch, n.vel))
        .collect();
    want.sort();
    assert_eq!(ons, want);
    let offs = events
        .iter()
        .filter(|(_, e)| {
            matches!(
                e,
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOff { .. },
                    ..
                }
            )
        })
        .count();
    assert_eq!(offs, melody.len());

    // Its words, a syllable an onset, a hyphen after one its word goes on from.
    let words = &a.lyrics[0].text;
    let placed = fit(words, melody, a.time_sig, a.bars).placed;
    let lyrics: Vec<(u32, String)> = events
        .iter()
        .filter_map(|(t, e)| match e {
            TrackEventKind::Meta(MetaMessage::Lyric(text)) => {
                Some((*t, String::from_utf8_lossy(text).into_owned()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lyrics.len(), placed.len());
    assert_eq!(lyrics[0], (placed[0].tick, "Ma-".to_string()));
    assert_eq!(lyrics[1].1, "ry ");
}

#[test]
fn the_songs_file_has_a_conductor_and_a_named_track_a_part_on_its_own_channel() {
    let a = mary();
    let bytes = song_to_smf(&a, "Mary Had a Little Lamb", |k| format!("{k:?}"));
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.header.format, Format::Parallel);
    assert_eq!(smf.tracks.len(), 1 + a.parts.len());
    for (track, part) in smf.tracks[1..].iter().zip(&a.parts) {
        let name = format!("{:?}", part.kind);
        assert!(track.iter().any(|e| matches!(
            e.kind,
            TrackEventKind::Meta(MetaMessage::TrackName(n)) if n == name.as_bytes()
        )));
        let notes = track
            .iter()
            .filter(|e| matches!(e.kind, TrackEventKind::Midi { channel: c, message: MidiMessage::NoteOn { .. } } if c.as_int() == channel(part.kind)))
            .count();
        assert_eq!(notes, part.notes.len(), "{name}");
    }
}

#[test]
fn the_same_arrangement_is_always_the_same_bytes() {
    let a = mary();
    assert_eq!(
        part_to_smf(&a, PartKind::Chords, "x"),
        part_to_smf(&a, PartKind::Chords, "x")
    );
    assert_eq!(
        song_to_smf(&a, "x", |_| "p".into()),
        song_to_smf(&a, "x", |_| "p".into())
    );
    assert!(
        part_to_smf(&a, PartKind::Bass, "x").is_none(),
        "a part the song has not"
    );
}

/// PRD FR-110's values: the fader at −∞, −12, 0 and +6 dB, the pan hard left,
/// centre and hard right.
#[test]
fn a_parts_knobs_travel_as_its_level_and_pan() {
    assert_eq!(level_cc(LEVEL_MIN), 0, "−∞ is silence");
    assert_eq!(level_cc(-12.0), 64);
    assert_eq!(level_cc(0.0), 127);
    assert_eq!(level_cc(6.0), 127, "above 0 dB cannot travel");
    assert_eq!(level_cc(-6.0), 90);
    assert_eq!(level_cc(-48.0), 8);
    assert_eq!((pan_cc(-1.0), pan_cc(0.0), pan_cc(1.0)), (0, 64, 127));
    assert_eq!((pan_cc(-0.5), pan_cc(0.5)), (32, 96));
    let mut a = mary();
    for part in &mut a.parts {
        part.level = -6.0;
        part.pan = -1.0;
    }
    let bytes = part_to_smf(&a, PartKind::Melody, "Mary").unwrap();
    let smf = Smf::parse(&bytes).unwrap();
    for (number, value) in [(7, 90), (10, 0), (11, 127)] {
        assert!(smf.tracks[0].iter().any(|e| matches!(e.kind,
            TrackEventKind::Midi { message: MidiMessage::Controller { controller, value: v }, .. }
                if controller.as_int() == number && v.as_int() == value)));
    }
}

/// The mix carried in the file's session blob, read back.
fn carried(track: &[midly::TrackEvent]) -> CarriedMix {
    let payload = track
        .iter()
        .find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::SequencerSpecific(data))
                if data.starts_with(&SESSION_TAG) =>
            {
                Some(data)
            }
            _ => None,
        })
        .expect("the session blob");
    assert_eq!(payload[4], SESSION_VERSION);
    let length = u32::from_be_bytes(payload[5..9].try_into().unwrap()) as usize;
    assert_eq!(length, payload.len() - 9, "the document's own length");
    serde_json::from_slice(&payload[9..]).unwrap()
}

/// PRD FR-110: the parts' faders and pans travel in the file's session blob too, so a file
/// dragged back can restore them — a part's file its own, the song's every part's.
#[test]
fn the_files_session_blob_carries_each_parts_fader_and_pan() {
    let mut a = mary();
    a.parts[0].level = -9.5;
    a.parts[0].pan = 0.25;
    let kind = a.parts[0].kind;
    let bytes = part_to_smf(&a, kind, "x").unwrap();
    let one = Smf::parse(&bytes).unwrap().tracks;
    assert_eq!(
        carried(&one[0]),
        CarriedMix {
            parts: vec![CarriedPart {
                kind,
                level: -9.5,
                pan: 0.25
            }]
        }
    );
    let song = song_to_smf(&a, "x", |_| "p".into());
    let all = carried(&Smf::parse(&song).unwrap().tracks[0]);
    assert_eq!(all.parts.len(), a.parts.len());
    assert!(all
        .parts
        .iter()
        .zip(&a.parts)
        .all(|(c, p)| c.kind == p.kind && c.level == p.level && c.pan == p.pan));
}

/// A song's sections (PRD FR-118): each a marker on the conductor track, where a DAW shows it,
/// and nothing else of the file changed.
#[test]
fn a_songs_sections_are_markers_on_its_conductor_track() {
    let a = mary();
    let markers = vec![(0, "Intro".to_owned()), (3840, "Hook".to_owned())];
    let bytes = song_to_smf_marked(&a, "Mary", |k| format!("{k:?}"), &markers);
    let smf = Smf::parse(&bytes).unwrap();
    let found: Vec<(u32, Vec<u8>)> = {
        let mut tick = 0;
        smf.tracks[0]
            .iter()
            .filter_map(|e| {
                tick += e.delta.as_int();
                match e.kind {
                    TrackEventKind::Meta(MetaMessage::Marker(m)) => Some((tick, m.to_vec())),
                    _ => None,
                }
            })
            .collect()
    };
    assert_eq!(
        found,
        vec![(0, b"Intro".to_vec()), (3840, b"Hook".to_vec())]
    );
    assert_eq!(
        song_to_smf_marked(&a, "Mary", |k| format!("{k:?}"), &[]),
        song_to_smf(&a, "Mary", |k| format!("{k:?}"))
    );
    assert_eq!(smf.tracks.len(), 1 + a.parts.len());
}

/// A song's drums (PRD FR-119) as their own file: General MIDI's drum channel, each hit its
/// drum note, the strip's fader and pan as CC 7 and CC 10; none without drums.
#[test]
fn a_songs_drums_are_a_file_on_the_drum_channel() {
    use wavelyne_score::model::Drums;
    use wavelyne_score::smf::{drums_to_smf, DRUM_CHANNEL};

    let mut a = mary();
    assert!(drums_to_smf(&a, "x").is_none());
    let hit =
        |tick: u32, pitch: u8| wavelyne_score::model::PlayedNote::new(0, tick, 240, pitch, 100);
    a.drums = Some(Drums {
        notes: vec![hit(0, 36), hit(0, 42), hit(960, 38), hit(960, 42)],
        machine: freally_library::drumkit::Machine::Tr808,
        muted: false,
        solo: false,
        level: -6.0,
        pan: -0.5,
        played: false,
        swing: 0.0,
        raw: None,
        off_kit: Vec::new(),
        ..Drums::default()
    });
    let bytes = drums_to_smf(&a, "Mary - Drums").unwrap();
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let ons: Vec<u8> = smf.tracks[0]
        .iter()
        .filter_map(|e| match e.kind {
            TrackEventKind::Midi {
                channel,
                message: MidiMessage::NoteOn { key, .. },
            } if channel.as_int() == DRUM_CHANNEL => Some(key.as_int()),
            _ => None,
        })
        .collect();
    assert_eq!(ons, vec![36, 42, 38, 42]);
    let cc = |n: u8| {
        smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Midi {
                message: MidiMessage::Controller { controller, value },
                ..
            } if controller.as_int() == n => Some(value.as_int()),
            _ => None,
        })
    };
    assert_eq!(cc(7), Some(level_cc(-6.0)));
    assert_eq!(cc(10), Some(pan_cc(-0.5)));
}
