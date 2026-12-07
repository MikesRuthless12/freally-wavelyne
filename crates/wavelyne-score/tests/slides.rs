//! MIDI Master's 808 slides on the bass (roadmap TASK-091, PRD FR-067, US-032): a trap 808
//! line with three slides, each plucked once and slid by the finger that frets it along its
//! string to the target fret — string, fret, finger, and the tick it crosses each wire, exact.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeSet;

use midly::{MidiMessage, Smf, TrackEventKind};
use wavelyne_score::arrange::guitar::GuitarStyle;
use wavelyne_score::frets::{plan_styled, BASS_COSTS};
use wavelyne_score::model::{
    Arrangement, InstrumentId, Origin, Part, PartAssignment, PartKind, PlayedNote, Scale, Voicing,
    PPQ,
};

fn slid(id: u32, start: u32, len: u32, pitch: u8, to: Option<u8>, ms: Option<u16>) -> PlayedNote {
    PlayedNote {
        slide_to: to,
        slide_ms: ms,
        ..PlayedNote::new(id, start, len, pitch, 100)
    }
}

/// G1 slid up a tone over 60 ms, B♭1, A1 slid down a tone over the rest of its note, G1 slid
/// up a fifth over 220 ms — at 140 BPM.
fn trap_808() -> Arrangement {
    let notes = vec![
        slid(0, 0, 2 * PPQ, 31, Some(33), Some(60)),
        slid(1, 2 * PPQ, PPQ, 34, None, None),
        slid(2, 3 * PPQ, PPQ, 33, Some(31), None),
        slid(3, 4 * PPQ, 2 * PPQ, 31, Some(38), Some(220)),
    ];
    Arrangement {
        id: 1,
        origin: Origin::Classic {
            id: "fixture".into(),
        },
        bpm: 140.0,
        time_sig: (4, 4),
        key_root: 4,
        scale: Scale::NaturalMinor,
        bars: 2,
        ppq: PPQ,
        voicing: Voicing::Playable,
        parts: vec![Part::new(PartKind::Bass, notes)],
        loop_ticks: 8 * PPQ,
        lyrics: Vec::new(),
        drums: None,
    }
}

#[test]
fn a_trap_808_line_slides_along_the_strings() {
    let a = trap_808();
    let assignment = PartAssignment::default_for(InstrumentId::PluckBass);
    let plan = plan_styled(&a, &assignment, GuitarStyle::Open, &BASS_COSTS);
    let got: Vec<String> = plan
        .frets
        .iter()
        .map(|e| {
            format!(
                "{}:{}:{} {} {:?} {:?}",
                e.string, e.fret, e.finger, e.technique, e.slide_to, e.steps
            )
        })
        .collect();
    // Every slide plucked once, its finger on one string from its fret to its target's — the
    // slide over the rest of its note arriving 60 ms (134 ticks) before its end.
    for (e, (to, steps)) in plan.frets.iter().zip([
        (Some(5), vec![1027, 1094]),
        (None, vec![]),
        (Some(3), vec![3533, 3706]),
        (Some(10), vec![4870, 4940, 5011, 5081, 5152, 5222, 5293]),
    ]) {
        assert_eq!(e.technique, "pick", "{got:?}");
        assert_eq!((e.slide_to, e.steps.clone()), (to, steps), "{got:?}");
    }
    // On the E string; each slide on the middle finger (low positions' 1-2-4), the B♭ on the
    // little finger where the first slide left the hand.
    let places: Vec<(u8, u8, u8)> = plan
        .frets
        .iter()
        .map(|e| (e.string, e.fret, e.finger))
        .collect();
    assert_eq!(
        places,
        [(0, 3, 2), (0, 6, 4), (0, 5, 2), (0, 3, 2)],
        "{got:?}"
    );
    // One pluck a note: the slides are not struck again.
    assert_eq!(plan.strokes.len(), 4);
}

/// The stage's review (2026-10-23): a glide's finger is never in two places. A G1 slid up
/// to D2 over the rest of its note, a G1 at once after it, then a G1 slid up to A1 whose
/// string is struck again (the open E) before it ends: each glide arrives at least 60 ms (134 ticks)
/// before its note ends as the hand holds it, and no note into or out of a glide is a
/// hammer-on, a pull-off or a slide — each is plucked.
#[test]
fn a_glide_arrives_before_the_hand_must_leave_and_is_never_slurred() {
    let mut a = trap_808();
    a.parts[0].notes = vec![
        slid(0, 0, PPQ, 31, Some(38), None),
        slid(1, PPQ, PPQ / 2, 31, None, None),
        slid(2, 2 * PPQ, 2 * PPQ, 31, Some(33), None),
        slid(3, 3 * PPQ, PPQ, 28, None, None),
    ];
    let assignment = PartAssignment::default_for(InstrumentId::PluckBass);
    let plan = plan_styled(&a, &assignment, GuitarStyle::Open, &BASS_COSTS);
    let lead = 134;
    for e in &plan.frets {
        assert_eq!(e.technique, "pick", "{e:?}");
        if let Some(&arrives) = e.steps.last() {
            assert!(
                e.steps.first().unwrap() >= &(e.start_tick + e.len_ticks / 2),
                "{e:?}"
            );
            assert!(
                arrives + lead.min(e.len_ticks / 4) <= e.start_tick + e.len_ticks,
                "{e:?}"
            );
        }
    }
    // The second glide's string is struck again a quarter before it ends: it glides over the
    // note as held, its sound ending there too.
    let second = plan.frets.iter().find(|e| e.note_id == 2).unwrap();
    assert_eq!(second.len_ticks, PPQ, "{second:?}");
    let heard = wavelyne_score::strokes::performed(&a, &plan);
    let note = heard.parts[0].notes.iter().find(|n| n.id == 2).unwrap();
    assert_eq!(note.len_ticks, PPQ);
}

/// Every note-on and note-off in a file: (tick, on, key).
fn heard(bytes: &[u8]) -> BTreeSet<(u32, bool, u8)> {
    let smf = Smf::parse(bytes).expect("a MIDI file");
    let mut out = BTreeSet::new();
    for track in &smf.tracks {
        let mut tick = 0u32;
        for e in track {
            tick += e.delta.as_int();
            if let TrackEventKind::Midi { message, .. } = e.kind {
                match message {
                    MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                        out.insert((tick, true, key.as_int()));
                    }
                    MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                        out.insert((tick, false, key.as_int()));
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The dragged bass part writes each slide as the overlapping pair MIDI Master's own writer
/// (`engine::midi`) exports for the same take: every note-on and note-off at the same tick.
#[test]
fn the_dragged_slides_are_midi_masters_pairs() {
    let a = trap_808();
    let ours = wavelyne_score::smf::part_to_smf(&a, PartKind::Bass, "808").unwrap();
    let notes: Vec<engine::pattern::Note> =
        a.parts[0].notes.iter().map(|n| n.to_engine()).collect();
    let pattern: engine::pattern::Pattern = serde_json::from_value(serde_json::json!({
        "id": "take",
        "part": "bass",
        "artistId": "fixture",
        "seed": "1",
        "songSeed": "1",
        "bars": a.bars,
        "bpm": a.bpm,
        "timeSigNum": 4,
        "timeSigDen": 4,
        "keyRoot": a.key_root,
        "scale": "natural_minor",
        "lanes": [{ "lane": "bass", "notes": notes }],
        "ppq": PPQ,
    }))
    .expect("an engine pattern");
    let theirs = engine::midi::pattern_to_smf(&pattern);
    assert_eq!(heard(&ours), heard(&theirs));
    // and it is a pair: the origin held past the target's start
    assert!(heard(&ours).contains(&(960 + 120, false, 31)));
    assert!(heard(&ours).contains(&(960, true, 33)));
}

/// On a keyboard (or a guitar's Backing) a slide is played as MIDI Master's pair, every part
/// numbered again; on a bass its own part keeps the slide to glide.
#[test]
fn a_keyboard_plays_the_pair_and_a_bass_glides() {
    let mut piano = trap_808();
    wavelyne_score::arrange::stage(
        &mut piano,
        &[],
        &PartAssignment::default_for(InstrumentId::default()),
        &[],
    );
    let notes = &piano.parts[0].notes;
    assert_eq!(notes.len(), 7, "three slides, each a pair");
    assert!(notes.iter().all(|n| n.slide_to.is_none()));
    let ids: Vec<u32> = notes.iter().map(|n| n.id).collect();
    assert_eq!(ids, (0..7).collect::<Vec<_>>());
    let mut bass = trap_808();
    wavelyne_score::arrange::stage(
        &mut bass,
        &[],
        &PartAssignment::default_for(InstrumentId::PluckBass),
        &[],
    );
    assert_eq!(bass.parts[0].notes, trap_808().parts[0].notes);
}

/// A trap record whose 808 is its bassline carries the 808's slides on its Bass part (they were
/// dropped before Phase 6), each to another key on the piano.
/// ▶ **Changed in Phase M1 (TASK-315):** Handscore read six generated trap records' 808
/// basslines here. No generator came into Wavelyne, so the 808 is written by hand — the trap
/// line above, on the Drums clip's sub lane of a song with no Bass row — and the promise is the
/// stage's: the 808 plays the bassline, says so, and keeps every slide.
#[test]
fn a_songs_808_bassline_keeps_its_slides() {
    use engine::pattern::{Lane, Part as SongPart};
    use wavelyne_score::parts::BASSLINE_808;
    let mut doc = common::song();
    let sub = trap_808().parts.remove(0).notes;
    let written = sub.iter().filter(|n| n.slide_to.is_some()).count();
    assert!(written > 0);
    // Every section's Bass row gone, and the verse's drums carrying the 808.
    for section in &mut doc.song.sections {
        section.patterns.remove(&SongPart::Bass);
    }
    doc.song.patterns.retain(|id, _| !id.ends_with("-bass"));
    let drums = doc.song.patterns.get_mut("verse-drums").unwrap();
    drums.lanes.push(common::lane(Lane::Sub, &sub));
    doc.check().unwrap();
    let a = doc.stage(None).unwrap();
    let bass = a.parts.iter().find(|p| p.kind == PartKind::Bass).unwrap();
    assert_eq!(bass.label.as_deref(), Some(BASSLINE_808));
    let verses = doc
        .song
        .sections
        .iter()
        .filter(|s| {
            s.patterns.contains_key(&SongPart::Drums)
                && s.patterns[&SongPart::Drums].pattern_id == "verse-drums"
        })
        .count();
    let slides = bass.notes.iter().filter(|n| n.slide_to.is_some()).count();
    assert_eq!(
        slides,
        written * verses,
        "every slide, in every section the clip plays"
    );
}
