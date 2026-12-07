//! The Song view's edits (PRD FR-113; roadmap TASK-281): MIDI Master's clip rules (its
//! `clips.test.ts` cases, read from its code) and Handscore's own — sections added, inserted,
//! moved, re-kinded, renamed and deleted, a clip made unique — each one undo step.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the clips come from the song built by hand
//! (`common::song`) rather than boom-bap's generated songs at seeds 7 and 3: no generator came
//! into Wavelyne. Every edit and every promise is unchanged.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeMap;

use engine::pattern::{Fade, Part, PatternRef, Section, SectionKind, Song};
use wavelyne_score::song::edit::{
    apply, Clip, Copied, History, SongEdit, MAX_DROP_OUT_BEATS, MAX_SECTIONS, MAX_UNDO,
};

/// Three sections — a verse (8 bars: chords A, melody B), a hook (8: chords A) and an outro
/// (4: nothing) — over two clips of 4 bars from a real song: the song built by hand's verse
/// chords and melody, cut to their first four bars.
fn fixture() -> Song {
    let mut song = common::song().song;
    let four = 4 * song.ticks_per_bar();
    let cut = |id: &str, to: &str| {
        let mut p = song.patterns[id].clone();
        (p.id, p.bars) = (to.into(), 4);
        for lane in &mut p.lanes {
            lane.notes.retain(|n| n.start_tick < four);
            for n in &mut lane.notes {
                n.len_ticks = n.len_ticks.min(four - n.start_tick);
            }
        }
        p
    };
    let (a, b) = (cut("verse-chords", "A"), cut("verse-melody", "B"));
    song.patterns = BTreeMap::from([("A".into(), a), ("B".into(), b)]);
    let r = |id: &str| PatternRef {
        pattern_id: id.into(),
        bars: None,
        fade: None,
    };
    let section = |kind, start_bar, bars, patterns: Vec<(Part, PatternRef)>| Section {
        kind,
        start_bar,
        bars,
        patterns: patterns.into_iter().collect(),
        drop_out_beats: 0,
        decay: false,
        markers: Vec::new(),
    };
    song.sections = vec![
        section(
            SectionKind::Verse,
            0,
            8,
            vec![(Part::Chords, r("A")), (Part::Melody, r("B"))],
        ),
        section(SectionKind::Hook, 8, 8, vec![(Part::Chords, r("A"))]),
        section(SectionKind::Outro, 16, 4, vec![]),
    ];
    (song.time_sig_num, song.time_sig_den) = (4, 4);
    song
}

fn edited(edit: SongEdit) -> Song {
    let mut song = fixture();
    apply(&mut song, &edit).unwrap();
    song
}

fn starts(song: &Song) -> Vec<(u32, u16)> {
    song.sections
        .iter()
        .map(|s| (s.start_bar, s.bars))
        .collect()
}

fn clip(section: usize, part: Part) -> Clip {
    Clip { section, part }
}

#[test]
fn a_resize_moves_what_follows_and_never_empties_a_section() {
    let song = edited(SongEdit::ResizeSection { index: 0, bars: 4 });
    assert_eq!(starts(&song), [(0, 4), (4, 8), (12, 4)]);
    let song = edited(SongEdit::ResizeSection { index: 1, bars: 0 });
    assert_eq!(song.sections[1].bars, 1, "one bar at least");
    assert_eq!(
        edited(SongEdit::ResizeSection { index: 0, bars: 8 }),
        fixture()
    );
}

#[test]
fn a_clone_lands_after_its_section_sharing_its_clips() {
    let song = edited(SongEdit::CloneSection { index: 0 });
    assert_eq!(starts(&song), [(0, 8), (8, 8), (16, 8), (24, 4)]);
    assert_eq!(song.sections[1].patterns, song.sections[0].patterns);
    assert_eq!(song.patterns.len(), 2, "no notes copied");
}

#[test]
fn a_deleted_clip_leaves_its_section_and_a_deleted_section_closes_up() {
    let song = edited(SongEdit::DeleteClips {
        clips: vec![clip(0, Part::Melody)],
    });
    assert_eq!(song.sections.len(), 3);
    assert!(!song.sections[0].patterns.contains_key(&Part::Melody));
    assert!(
        !song.patterns.contains_key("B"),
        "the store keeps only what plays"
    );
    let song = edited(SongEdit::DeleteSection { index: 0 });
    assert_eq!(starts(&song), [(0, 8), (8, 4)]);
    let mut song = fixture();
    assert!(apply(&mut song, &SongEdit::DeleteSection { index: 9 }).is_err());
}

#[test]
fn a_paste_lands_whole_and_refuses_a_clip_the_song_no_longer_holds() {
    let copied = |id: &str, bars| Copied {
        part: Part::Melody,
        reference: PatternRef {
            pattern_id: id.into(),
            bars,
            fade: None,
        },
    };
    let song = edited(SongEdit::PasteClips {
        section: 2,
        clips: vec![copied("B", Some(2))],
    });
    assert_eq!(song.sections[2].patterns[&Part::Melody].bars, Some(2));
    let song = edited(SongEdit::PasteClips {
        section: 2,
        clips: vec![copied("gone", None)],
    });
    assert_eq!(song, fixture(), "nothing dangling");
}

#[test]
fn a_move_keeps_every_clips_distance_and_falls_off_no_end() {
    // One clip, onto another section.
    let song = edited(SongEdit::MoveClips {
        clips: vec![clip(0, Part::Melody)],
        from: 0,
        to: 2,
    });
    assert!(!song.sections[0].patterns.contains_key(&Part::Melody));
    assert_eq!(song.sections[2].patterns[&Part::Melody].pattern_id, "B");
    // Two of one part move together and both survive.
    let song = edited(SongEdit::MoveClips {
        clips: vec![clip(0, Part::Chords), clip(1, Part::Chords)],
        from: 0,
        to: 1,
    });
    assert!(!song.sections[0].patterns.contains_key(&Part::Chords));
    assert!(song.sections[1].patterns.contains_key(&Part::Chords));
    assert!(song.sections[2].patterns.contains_key(&Part::Chords));
    // Held at the end rather than pushed off it.
    let song = edited(SongEdit::MoveClips {
        clips: vec![clip(0, Part::Chords), clip(1, Part::Chords)],
        from: 0,
        to: 2,
    });
    assert!(song.sections[2].patterns.contains_key(&Part::Chords));
    assert!(song.sections[1].patterns.contains_key(&Part::Chords));
    // Nowhere is no edit; a section that is not there is refused.
    assert_eq!(
        edited(SongEdit::MoveClips {
            clips: vec![clip(0, Part::Melody)],
            from: 0,
            to: 0
        }),
        fixture()
    );
    let mut song = fixture();
    let far = SongEdit::MoveClips {
        clips: vec![clip(0, Part::Melody)],
        from: 0,
        to: 7,
    };
    assert!(apply(&mut song, &far).is_err());
    // ⛔ A clip named past the song's sections (a stale pick) is refused, never a panic.
    for clips in [
        vec![clip(0, Part::Chords), clip(3, Part::Melody)],
        vec![clip(2, Part::Chords), clip(usize::MAX, Part::Melody)],
    ] {
        let mut song = fixture();
        let stale = SongEdit::MoveClips {
            clips,
            from: 0,
            to: 1,
        };
        assert!(apply(&mut song, &stale).is_err());
        assert_eq!(song, fixture(), "nothing moved");
    }
}

#[test]
fn a_drop_out_is_held_to_a_bar_and_decay_toggles_without_moving_a_bar() {
    let song = edited(SongEdit::SetDropOut {
        index: 1,
        beats: 200,
    });
    assert_eq!(song.sections[1].drop_out_beats, MAX_DROP_OUT_BEATS);
    assert_eq!(song.sections[0].drop_out_beats, 0);
    assert_eq!(starts(&song), starts(&fixture()));
    let song = edited(SongEdit::SetDecay { index: 2, on: true });
    assert!(song.sections[2].decay);
    // ⛔ Never the whole section: a one-bar 4/4 section keeps a beat, and a section shortened
    // under its drop-out takes it in.
    let mut song = fixture();
    apply(&mut song, &SongEdit::ResizeSection { index: 2, bars: 1 }).unwrap();
    apply(&mut song, &SongEdit::SetDropOut { index: 2, beats: 8 }).unwrap();
    assert_eq!(song.sections[2].drop_out_beats, 3);
    let mut song = fixture();
    apply(&mut song, &SongEdit::SetDropOut { index: 2, beats: 8 }).unwrap();
    apply(&mut song, &SongEdit::ResizeSection { index: 2, bars: 1 }).unwrap();
    assert_eq!(song.sections[2].drop_out_beats, 3);
}

#[test]
fn a_fade_is_held_inside_its_section_and_none_is_no_field() {
    let fade = |in_beats, out_beats| Fade {
        in_beats,
        out_beats,
        in_curve: 0.0,
        out_curve: 0.0,
    };
    let set = |fade| SongEdit::SetFade {
        clip: clip(0, Part::Chords),
        fade,
    };
    let song = edited(set(fade(4.0, 0.0)));
    assert_eq!(
        song.sections[0].patterns[&Part::Chords].fade,
        Some(fade(4.0, 0.0))
    );
    assert_eq!(edited(set(fade(0.0, 0.0))), fixture(), "no fade, no field");
    // 8 bars of 4/4 are 32 beats: 40 + 24 shrink in proportion and never cross.
    let held = edited(set(fade(40.0, 24.0))).sections[0].patterns[&Part::Chords]
        .fade
        .unwrap();
    assert!(
        (held.in_beats + held.out_beats - 32.0).abs() < 1e-3,
        "{held:?}"
    );
    assert!((held.in_beats / held.out_beats - 40.0 / 24.0).abs() < 1e-3);
    assert_eq!(edited(set(fade(f32::NAN, 0.0))), fixture());
    // ⛔ In 6/8 a bar is three quarter notes, as the tiling counts it.
    let mut song = fixture();
    (song.time_sig_num, song.time_sig_den) = (6, 8);
    apply(&mut song, &set(fade(100.0, 0.0))).unwrap();
    let held = song.sections[0].patterns[&Part::Chords].fade.unwrap();
    assert!((held.in_beats - 24.0).abs() < 1e-3, "{held:?}");
}

#[test]
fn a_clip_loops_on_fewer_bars_and_back_at_its_length_is_no_resize() {
    let resize = |bars| SongEdit::ResizeClip {
        clip: clip(0, Part::Chords),
        bars,
    };
    assert_eq!(
        edited(resize(2)).sections[0].patterns[&Part::Chords].bars,
        Some(2)
    );
    assert_eq!(edited(resize(4)), fixture());
    assert_eq!(edited(resize(99)), fixture(), "no longer than the clip");
    let mut song = fixture();
    let none = SongEdit::ResizeClip {
        clip: clip(2, Part::Chords),
        bars: 2,
    };
    assert!(apply(&mut song, &none).is_err());
}

#[test]
fn sections_are_added_inserted_moved_rekinded_and_renamed_by_hand() {
    let add = |at| SongEdit::AddSection {
        at,
        kind: SectionKind::Bridge,
        bars: 4,
    };
    let song = edited(add(1));
    assert_eq!(song.sections[1].kind, SectionKind::Bridge);
    assert!(song.sections[1].patterns.is_empty());
    assert_eq!(starts(&song), [(0, 8), (8, 4), (12, 8), (20, 4)]);
    assert_eq!(
        edited(add(99)).sections[3].kind,
        SectionKind::Bridge,
        "last"
    );
    let mut full = fixture();
    while full.sections.len() < MAX_SECTIONS {
        apply(&mut full, &add(0)).unwrap();
    }
    assert!(apply(&mut full, &add(0)).is_err(), "64 at most");

    let song = edited(SongEdit::MoveSection { from: 0, to: 2 });
    let kinds: Vec<_> = song.sections.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [SectionKind::Hook, SectionKind::Outro, SectionKind::Verse]
    );
    assert_eq!(starts(&song), [(0, 8), (8, 4), (12, 8)]);

    let song = edited(SongEdit::SetKind {
        index: 2,
        kind: SectionKind::Intro,
    });
    assert_eq!(song.sections[2].kind, SectionKind::Intro);

    let name = |name: &str| SongEdit::Rename {
        index: 1,
        name: name.into(),
    };
    assert_eq!(edited(name("  Hook 2 ")).sections[1].markers, ["Hook 2"]);
    assert!(edited(name("")).sections[1].markers.is_empty());
    let mut song = fixture();
    assert!(apply(&mut song, &name(&"x".repeat(41))).is_err());
}

#[test]
fn a_clip_made_unique_no_longer_shares_and_plays_the_same_notes() {
    let song = edited(SongEdit::MakeUnique {
        clips: vec![clip(1, Part::Chords)],
    });
    let (first, second) = (
        &song.sections[0].patterns[&Part::Chords],
        &song.sections[1].patterns[&Part::Chords],
    );
    assert_eq!(first.pattern_id, "A");
    assert_ne!(second.pattern_id, "A");
    assert_eq!(
        song.patterns[&second.pattern_id].lanes,
        song.patterns["A"].lanes
    );
    assert_eq!(song.patterns[&second.pattern_id].id, second.pattern_id);
}

#[test]
fn every_step_is_taken_back_and_done_again_and_nothing_is_no_step() {
    use wavelyne_score::model::{Origin, Voicing};
    use wavelyne_score::song::SongDoc;
    let mut history = History::default();
    let mut doc = SongDoc {
        song: fixture(),
        origin: Origin::Classic { id: "test".into() },
        voicing: Voicing::Playable,
        words: None,
        title: None,
        versions: None,
    };
    for edit in [
        SongEdit::ResizeSection { index: 0, bars: 4 },
        SongEdit::SetKind {
            index: 1,
            kind: SectionKind::Bridge,
        },
        SongEdit::ResizeSection { index: 0, bars: 4 },
    ] {
        let before = doc.song.clone();
        apply(&mut doc.song, &edit).unwrap();
        history.record(before, &doc.song);
    }
    assert_eq!(history.can(), (true, false));
    let edited = doc.song.clone();
    assert!(history.undo(&mut doc) && history.undo(&mut doc));
    assert_eq!(doc.song, fixture(), "two steps: the third changed nothing");
    assert!(!history.undo(&mut doc));
    assert!(history.redo(&mut doc) && history.redo(&mut doc));
    assert_eq!(doc.song, edited);

    // A step that changed the words and title with the song (a version brought back) puts
    // them back with it, and does them again.
    doc.words = Some("our words".into());
    doc.title = Some("Ours".into());
    let before = doc.clone();
    let mut restored = doc.with_song(fixture());
    restored.words = None;
    restored.title = None;
    history.record_with_text(&before, &restored);
    doc = restored;
    assert!(history.undo(&mut doc));
    assert_eq!(
        (doc.song.clone(), doc.words.as_deref(), doc.title.as_deref()),
        (edited.clone(), Some("our words"), Some("Ours"))
    );
    assert!(history.redo(&mut doc));
    assert_eq!((doc.words.as_deref(), doc.title.as_deref()), (None, None));
    assert_eq!(doc.song, fixture());

    for n in 0..=MAX_UNDO {
        let before = doc.song.clone();
        apply(
            &mut doc.song,
            &SongEdit::ResizeSection {
                index: 2,
                bars: 1 + (n % 7) as u16,
            },
        )
        .unwrap();
        history.record(before, &doc.song);
    }
    let mut steps = 0;
    while history.undo(&mut doc) {
        steps += 1;
    }
    assert!(steps <= MAX_UNDO);
}

/// The part editor in the song (PRD FR-080, FR-113; roadmap TASK-321): a clip's notes added,
/// moved and taken away in the clip itself — every section sharing it hears it — and notes
/// copied from one section's clip pasted into another's; the drums and an empty cell refused.
#[test]
fn a_clips_notes_are_edited_in_the_clip_and_pasted_across_sections() {
    use wavelyne_score::edit::{Edit, NewNote};
    use wavelyne_score::song::edit::clip_notes;

    let mut song = common::song().song;
    let shared = |song: &Song, clip: Clip| {
        let id = &song.sections[clip.section].patterns[&clip.part].pattern_id;
        song.sections
            .iter()
            .filter(|s| {
                s.patterns
                    .get(&clip.part)
                    .is_some_and(|r| &r.pattern_id == id)
            })
            .count()
    };
    let with = |song: &Song, part: Part| {
        (0..song.sections.len())
            .find(|&i| song.sections[i].patterns.contains_key(&part))
            .map(|section| Clip { section, part })
            .expect("a clip of that part")
    };
    let melody = with(&song, Part::Melody);
    let (_, before, length) = clip_notes(&song, melody).unwrap();
    assert!(!before.is_empty());

    // A note added lands in the clip.
    let note = NewNote {
        start_tick: 0,
        len_ticks: 240,
        pitch: 100,
        vel: 90,
    };
    apply(
        &mut song,
        &SongEdit::Notes {
            clip: melody,
            edit: Edit::Add { notes: vec![note] },
        },
    )
    .unwrap();
    let (_, after, _) = clip_notes(&song, melody).unwrap();
    assert_eq!(after.len(), before.len() + 1);
    assert!(after.iter().any(|n| n.start_tick == 0 && n.pitch == 100));
    // Every section playing the clip hears the note: it is the clip's own.
    let id = &song.sections[melody.section].patterns[&melody.part].pattern_id;
    for (i, s) in song.sections.iter().enumerate() {
        if s.patterns
            .get(&melody.part)
            .is_some_and(|r| &r.pattern_id == id)
        {
            let (_, notes, _) = clip_notes(&song, clip(i, melody.part)).unwrap();
            assert!(
                notes.iter().any(|n| n.start_tick == 0 && n.pitch == 100),
                "{i}"
            );
        }
    }
    assert!(shared(&song, melody) >= 1);

    // Moved by a beat and up a key, then taken away.
    let added = after
        .iter()
        .find(|n| n.pitch == 100 && n.start_tick == 0)
        .unwrap()
        .id;
    apply(
        &mut song,
        &SongEdit::Notes {
            clip: melody,
            edit: Edit::Move {
                ids: vec![added],
                ticks: 960,
                keys: 1,
            },
        },
    )
    .unwrap();
    let (_, moved, _) = clip_notes(&song, melody).unwrap();
    let id = moved
        .iter()
        .find(|n| n.pitch == 101 && n.start_tick == 960)
        .expect("moved")
        .id;
    apply(
        &mut song,
        &SongEdit::Notes {
            clip: melody,
            edit: Edit::Remove { ids: vec![id] },
        },
    )
    .unwrap();
    let (_, gone, _) = clip_notes(&song, melody).unwrap();
    assert_eq!(gone.len(), before.len());

    // Copied from one section's clip and pasted into another's (made its own first).
    let target = (0..song.sections.len())
        .find(|&i| i != melody.section && song.sections[i].patterns.contains_key(&Part::Melody))
        .map(|section| Clip {
            section,
            part: Part::Melody,
        });
    if let Some(target) = target {
        apply(
            &mut song,
            &SongEdit::MakeUnique {
                clips: vec![target],
            },
        )
        .unwrap();
        let (_, there, target_length) = clip_notes(&song, target).unwrap();
        let copied: Vec<NewNote> = gone
            .iter()
            .take(3)
            .map(|n| NewNote {
                start_tick: n.start_tick % target_length,
                len_ticks: n.len_ticks,
                pitch: n.pitch,
                vel: n.vel,
            })
            .collect();
        apply(
            &mut song,
            &SongEdit::Notes {
                clip: target,
                edit: Edit::Add {
                    notes: copied.clone(),
                },
            },
        )
        .unwrap();
        let (_, pasted, _) = clip_notes(&song, target).unwrap();
        assert_eq!(pasted.len(), there.len() + copied.len());
        // The source clip is untouched.
        assert_eq!(clip_notes(&song, melody).unwrap().1.len(), gone.len());
    }
    assert!(length > 0);

    // The drums have no editor here, and an empty cell nothing to edit.
    if let Some(drums) = (0..song.sections.len())
        .find(|&i| song.sections[i].patterns.contains_key(&Part::Drums))
        .map(|section| Clip {
            section,
            part: Part::Drums,
        })
    {
        let refused = apply(
            &mut song,
            &SongEdit::Notes {
                clip: drums,
                edit: Edit::Add { notes: vec![note] },
            },
        );
        assert!(refused.is_err());
    }
    let empty = (0..song.sections.len())
        .find(|&i| !song.sections[i].patterns.contains_key(&Part::Counter))
        .map(|section| Clip {
            section,
            part: Part::Counter,
        });
    if let Some(empty) = empty {
        assert!(apply(
            &mut song,
            &SongEdit::Notes {
                clip: empty,
                edit: Edit::Add { notes: vec![note] }
            }
        )
        .is_err());
    }
}
