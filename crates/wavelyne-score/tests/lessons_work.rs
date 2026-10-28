//! Making steps checked on real work (PRD FR-127–FR-134): each target against a real song
//! with words typed, a notebook page and a lesson loop's mix, seen passing and failing; a part
//! switched off in one section and back; named versions and their diff; and the Nashville chart
//! read against the chords the song plays.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** "a generated song" was pop-2020s' at seed 7 (and three
//! more styles for the charts). No generator came into Wavelyne, so the song is built by hand
//! (`common::song`, and the ten of `common::SONG_CLASSICS` for the charts) — a real form with
//! a hook, a verse, chords, a melody, a bass and drums. The targets and their verdicts are
//! unchanged; the part taken out of the whole song for the diff is the Bass (the hand-built
//! songs have no counter-melody; Handscore's took the Counter out).

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use engine::pattern::{Part as EnginePart, SectionKind};
use wavelyne_score::lessons::day::Tool;
use wavelyne_score::lessons::make::{Strip, Target};
use wavelyne_score::lessons::work::{check, Measured, MixWork, StripState, Work};
use wavelyne_score::model::{bar_ticks, PartKind};
use wavelyne_score::song::edit::{apply, name_of, parked, SongEdit};
use wavelyne_score::song::{chords_of, craft, nashville, versions, SongDoc};

fn run(doc: Option<&SongDoc>, tool: Tool, targets: &[&str]) -> Vec<bool> {
    run_with(doc, tool, targets, "", None)
}

fn run_with(
    doc: Option<&SongDoc>,
    tool: Tool,
    targets: &[&str],
    notebook: &str,
    mix: Option<&MixWork>,
) -> Vec<bool> {
    let parsed: Vec<Target> = targets
        .iter()
        .map(|t| Target::parse(t, tool).unwrap())
        .collect();
    let texts: Vec<String> = targets.iter().map(|t| (*t).to_string()).collect();
    let work = Work {
        notebook,
        open_seconds: 610,
        minutes: Some(10),
        song: doc,
        mix,
        rapped: None,
    };
    check(&parsed, &texts, &work)
        .into_iter()
        .map(|f| f.pass)
        .collect()
}

/// The song with `lines` typed into the bars of its first hook, one a bar, and its title.
fn with_hook_words(mut doc: SongDoc, lines: &[&str], title: &str) -> SongDoc {
    let hook = doc
        .song
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Hook)
        .expect("a pop song has a hook")
        .start_bar as usize;
    let mut bars: Vec<String> = vec![String::new(); hook + lines.len()];
    for (i, l) in lines.iter().enumerate() {
        bars[hook + i] = (*l).to_string();
    }
    doc.words = Some(bars.join("\n"));
    doc.title = Some(title.into());
    doc
}

#[test]
fn the_notebook_and_the_timer() {
    assert_eq!(
        run_with(
            None,
            Tool::Notebook,
            &["words:3", "items:2", "timer"],
            "one two three",
            None
        ),
        vec![true, false, true]
    );
    assert_eq!(
        run_with(
            None,
            Tool::Notebook,
            &["items:2"],
            "a title\n\nanother title",
            None
        ),
        vec![true]
    );
}

#[test]
fn the_form_targets_read_the_sections() {
    let doc = common::song();
    let kinds: Vec<SectionKind> = doc.song.sections.iter().map(|s| s.kind).collect();
    assert_eq!(
        run(
            Some(&doc),
            Tool::Song,
            &["song", "sections:2", "sections:99", "has:hook"]
        ),
        vec![true, true, false, kinds.contains(&SectionKind::Hook)]
    );
    assert_eq!(
        run(None, Tool::Song, &["song", "has:hook"]),
        vec![false, false]
    );
}

#[test]
fn energy_and_parts_say_what_the_measures_say() {
    let doc = common::song();
    let (_, m) = craft::measure(&doc).unwrap();
    let first = |k| craft::first_of(&m, k);
    if let (Some(h), Some(v)) = (first(SectionKind::Hook), first(SectionKind::Verse)) {
        assert_eq!(
            run(
                Some(&doc),
                Tool::Song,
                &["energy:hook:verse", "more-parts:hook:verse"]
            ),
            vec![h.energy > v.energy, h.parts.len() > v.parts.len()]
        );
    }
    assert!(m.iter().all(|s| (1..=5).contains(&s.energy)));
}

#[test]
fn the_title_lines_scheme_and_person_of_a_typed_hook() {
    let doc = with_hook_words(
        common::song(),
        &[
            "Golden hour on the train",
            "faces turning in the rain",
            "you look up, you say my name",
            "nothing here will be the same",
        ],
        "Golden Hour",
    );
    assert_eq!(
        run(
            Some(&doc),
            Tool::Lyrics,
            &[
                "title:first",
                "title:last",
                "title:hook",
                "lines:hook:4",
                "scheme:hook:AAAA",
                "scheme:hook:ABAB",
                "rhyme:perfect",
                "pov:hook:second",
                "cliches:0",
            ]
        ),
        vec![true, false, true, true, true, false, true, true, true]
    );
    let stock = with_hook_words(
        common::song(),
        &[
            "you set me free",
            "you broke my heart",
            "now I'm falling apart",
        ],
        "Free",
    );
    assert_eq!(
        run(Some(&stock), Tool::Lyrics, &["cliches:0", "cliches:5"]),
        vec![false, true]
    );
}

#[test]
fn the_mix_targets_read_the_strips_and_the_print() {
    let mix = MixWork {
        strips: vec![
            (
                Strip::Bass,
                StripState {
                    pan: 0.0,
                    ..StripState::default()
                },
            ),
            (
                Strip::Chords,
                StripState {
                    pan: -0.4,
                    low: -4.0,
                    comp: true,
                    room: 0.3,
                    ..StripState::default()
                },
            ),
        ],
        measured: Some(Measured {
            peak_db: -7.5,
            lufs: Some(-14.4),
            true_peak_db: -1.6,
            stems: vec![(Strip::Melody, Some(-16.0)), (Strip::Chords, Some(-21.0))],
        }),
    };
    assert_eq!(
        run_with(
            None,
            Tool::Mixer,
            &[
                "pan:bass:centre",
                "pan:chords:wide",
                "eq:chords:low-cut",
                "eq:chords:high-boost",
                "comp:chords",
                "comp:bass",
                "send:chords:room",
                "peak-db:-6",
                "lufs:-14:1",
                "true-peak:-1",
                "lead:melody:3",
                "lead:melody:6",
            ],
            "",
            Some(&mix)
        ),
        vec![true, true, true, false, true, false, true, true, true, true, true, false]
    );
}

#[test]
fn a_part_switched_off_comes_back_as_it_was() {
    let mut doc = common::song();
    let i = doc
        .song
        .sections
        .iter()
        .position(|s| s.patterns.contains_key(&EnginePart::Melody))
        .unwrap();
    let before = doc.song.sections[i].patterns[&EnginePart::Melody].clone();
    let name = name_of(&doc.song.sections[i]).map(str::to_owned);
    apply(
        &mut doc.song,
        &SongEdit::PartOff {
            index: i,
            part: EnginePart::Melody,
        },
    )
    .unwrap();
    assert!(!doc.song.sections[i]
        .patterns
        .contains_key(&EnginePart::Melody));
    assert_eq!(parked(&doc.song.sections[i]).len(), 1);
    assert_eq!(name_of(&doc.song.sections[i]).map(str::to_owned), name);
    wavelyne_score::song::edit::prune(&mut doc.song);
    assert!(
        doc.song.patterns.contains_key(&before.pattern_id),
        "a parked clip is kept"
    );
    assert!(doc.check().is_ok());
    apply(
        &mut doc.song,
        &SongEdit::Rename {
            index: i,
            name: "Verse A".into(),
        },
    )
    .unwrap();
    assert_eq!(name_of(&doc.song.sections[i]), Some("Verse A"));
    assert_eq!(
        parked(&doc.song.sections[i]).len(),
        1,
        "a rename keeps the parked clip"
    );
    apply(
        &mut doc.song,
        &SongEdit::PartOn {
            index: i,
            part: EnginePart::Melody,
        },
    )
    .unwrap();
    assert_eq!(doc.song.sections[i].patterns[&EnginePart::Melody], before);
    assert!(parked(&doc.song.sections[i]).is_empty());
    assert!(apply(
        &mut doc.song,
        &SongEdit::PartOn {
            index: i,
            part: EnginePart::Melody,
        },
    )
    .is_err());

    // Switched off, another clip played into it, switched off again: the newest comes back.
    let off = SongEdit::PartOff {
        index: i,
        part: EnginePart::Melody,
    };
    apply(&mut doc.song, &off).unwrap();
    let newer = doc
        .song
        .sections
        .iter()
        .filter_map(|s| s.patterns.get(&EnginePart::Chords))
        .next()
        .unwrap()
        .clone();
    doc.song.sections[i]
        .patterns
        .insert(EnginePart::Melody, newer.clone());
    apply(&mut doc.song, &off).unwrap();
    assert_eq!(
        parked(&doc.song.sections[i]).len(),
        1,
        "only the newest is kept"
    );
    apply(
        &mut doc.song,
        &SongEdit::PartOn {
            index: i,
            part: EnginePart::Melody,
        },
    )
    .unwrap();
    assert_eq!(doc.song.sections[i].patterns[&EnginePart::Melody], newer);
}

#[test]
fn a_version_and_what_changed_since() {
    let mut doc = common::song();
    doc.words = Some("first line\nsecond line".into());
    versions::save(&mut doc, "Draft 1").unwrap();
    assert!(versions::save(&mut doc, "").is_err());
    doc.words = Some("first line\na better second line".into());
    let bars = doc.song.sections[0].bars;
    apply(
        &mut doc.song,
        &SongEdit::ResizeSection {
            index: 0,
            bars: bars + 4,
        },
    )
    .unwrap();
    apply(
        &mut doc.song,
        &SongEdit::Rename {
            index: 1,
            name: "Second look".into(),
        },
    )
    .unwrap();
    let v = &doc.versions.as_ref().unwrap()[0];
    let d = versions::diff(v, &doc);
    assert_eq!(d.words.len(), 1);
    assert_eq!(d.words[0].bar, 1);
    assert!(d
        .sections
        .iter()
        .any(|c| matches!(c, versions::SectionChange::Resized { index: 0, .. })));
    // A section renamed in its place is renamed, not removed and added.
    assert!(d.sections.iter().any(
        |c| matches!(c, versions::SectionChange::Renamed { index: 1, now, .. } if now.name.as_deref() == Some("Second look"))
    ));
    assert!(!d.sections.iter().any(|c| matches!(
        c,
        versions::SectionChange::Removed { .. } | versions::SectionChange::Added { .. }
    )));
    // A song kept aside twice under one label is kept twice, never once over the other.
    versions::save_new(&mut doc, "Before Day 5").unwrap();
    versions::save_new(&mut doc, "Before Day 5").unwrap();
    let names: Vec<&str> = doc
        .versions
        .as_ref()
        .unwrap()
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    assert_eq!(
        names[names.len() - 2..],
        ["Before Day 5", "Before Day 5 (2)"]
    );
    for n in 0..20 {
        versions::save(&mut doc, &format!("v{n}")).unwrap();
    }
    assert_eq!(doc.versions.as_ref().unwrap().len(), versions::MAX_VERSIONS);
}

/// A part gone from the whole song since a version is a change in every section it left, and
/// the drums are compared like any part.
#[test]
fn a_part_gone_from_the_whole_song_is_in_the_diff() {
    let mut doc = common::song();
    versions::save(&mut doc, "Draft 1").unwrap();
    for i in 0..doc.song.sections.len() {
        if doc.song.sections[i]
            .patterns
            .contains_key(&EnginePart::Bass)
        {
            apply(
                &mut doc.song,
                &SongEdit::PartOff {
                    index: i,
                    part: EnginePart::Bass,
                },
            )
            .unwrap();
        }
    }
    let d = versions::diff(&doc.versions.as_ref().unwrap()[0], &doc);
    assert!(d.sections.iter().any(|c| matches!(
        c,
        versions::SectionChange::Notes { part: EnginePart::Bass, added: 0, removed, .. } if *removed > 0
    )));
    // Nothing else moved: no drum change is reported.
    assert!(!d.sections.iter().any(|c| matches!(
        c,
        versions::SectionChange::Notes {
            part: EnginePart::Drums,
            ..
        }
    )));
}

#[test]
fn the_chart_numbers_are_the_chords_the_song_plays() {
    for style in common::SONG_CLASSICS {
        let doc = common::song_of(style);
        let Some(chart) = nashville::chart(&doc) else {
            continue;
        };
        let stage = doc.stage(None).unwrap();
        let chords = chords_of(
            &stage
                .parts
                .iter()
                .find(|p| p.kind == PartKind::Chords)
                .unwrap()
                .notes,
        );
        let bar = bar_ticks(stage.time_sig);
        for (s, section) in doc.song.sections.iter().zip(&chart.sections) {
            assert_eq!(section.bars.len(), usize::from(s.bars), "{style}");
            for (b, cb) in section.bars.iter().enumerate() {
                let at = (s.start_bar + b as u32) * bar;
                let Some(first) = cb.chords.first() else {
                    continue;
                };
                // The chord sounding at the bar line (or pushed into it) has this root.
                let sounding = chords
                    .iter()
                    .find(|c| {
                        (c.start_tick <= at && c.start_tick + c.len_ticks > at)
                            || c.start_tick + 480 == at
                    })
                    .unwrap();
                assert!(
                    sounding.tones.contains(&first.root),
                    "{style} bar {}: {:?} vs {:?}",
                    s.start_bar + b as u32 + 1,
                    first,
                    sounding.tones
                );
            }
        }
    }
}

/// The lead sheet's chord symbols (PRD FR-131) are the chords the song strikes, each named by
/// its root's letter (spelled for the key) and its quality, the same chord struck again left
/// out.
#[test]
fn the_lead_sheets_symbols_are_the_chords_struck() {
    const LETTERS: [(char, u8); 7] = [
        ('C', 0),
        ('D', 2),
        ('E', 4),
        ('F', 5),
        ('G', 7),
        ('A', 9),
        ('B', 11),
    ];
    for style in common::SONG_CLASSICS {
        let doc = common::song_of(style);
        let stage = doc.stage(None).unwrap();
        let symbols = nashville::symbols(&stage);
        let Some(part) = stage.parts.iter().find(|p| p.kind == PartKind::Chords) else {
            continue;
        };
        let chords = chords_of(&part.notes);
        assert!(!symbols.is_empty(), "{style}");
        assert!(symbols
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1));
        for (tick, name) in &symbols {
            let chord = chords.iter().find(|c| c.start_tick == *tick).unwrap();
            let mut chars = name.chars();
            let letter = chars.next().unwrap();
            let natural = LETTERS.iter().find(|(l, _)| *l == letter).unwrap().1;
            let rest = chars.as_str();
            let (shift, quality) = if let Some(q) = rest.strip_prefix(['♯', '#']) {
                (1, q)
            } else if let Some(q) = rest.strip_prefix(['♭', 'b']) {
                (11, q)
            } else {
                (0, rest)
            };
            let root = (natural + shift) % 12;
            assert!(chord.tones.contains(&root), "{style} {name}");
            assert!(
                ["", "m", "7", "maj7", "m7", "dim", "aug", "sus4", "sus2", "5"].contains(&quality),
                "{style} {name}"
            );
        }
    }
}

/// TASK-362: the hit-readiness grade coaches each songwriting-side course — a real Day's hook
/// lesson in each fails on a song whose hook comes back too rarely, and passes once it returns
/// three times; its finding carries the check's own count.
#[test]
fn each_courses_hook_lesson_is_coached_by_the_grade() {
    use wavelyne_score::lessons::{self, day::Step};
    for id in ["songwriting", "lyrics", "rap", "arrangement"] {
        let course = lessons::course(id).unwrap();
        let (tool, target) = course
            .days()
            .iter()
            .flat_map(|d| &d.steps)
            .find_map(|s| match s {
                Step::Make { tool, targets, .. } => targets
                    .iter()
                    .find(|t| *t == "grade:hookReturns")
                    .map(|t| (*tool, t.clone())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id} has a hook lesson"));
        let parsed = [Target::parse(&target, tool).unwrap()];
        let texts = [target.clone()];
        let hooks = |doc: &SongDoc| {
            doc.song
                .sections
                .iter()
                .filter(|s| s.kind == SectionKind::Hook)
                .count()
        };
        let mut doc = common::song();
        // One hook only: too rarely.
        while hooks(&doc) > 1 {
            let i = doc
                .song
                .sections
                .iter()
                .rposition(|s| s.kind == SectionKind::Hook)
                .unwrap();
            apply(&mut doc.song, &SongEdit::DeleteSection { index: i }).unwrap();
        }
        let work = |doc: &SongDoc| {
            check(
                &parsed,
                &texts,
                &Work {
                    song: Some(doc),
                    ..Work::default()
                },
            )
            .remove(0)
        };
        let rare = work(&doc);
        assert!(!rare.pass, "{id}: one hook passes");
        assert_eq!(
            rare.args.get("count").map(String::as_str),
            Some("1"),
            "{id}"
        );
        // Three hooks: the common form.
        while hooks(&doc) < 3 {
            let i = doc
                .song
                .sections
                .iter()
                .position(|s| s.kind == SectionKind::Hook)
                .unwrap();
            apply(&mut doc.song, &SongEdit::CloneSection { index: i }).unwrap();
        }
        assert!(work(&doc).pass, "{id}: three hooks fail");
    }
}

/// A rapped take in which no syllable was heard (the input silent, or closed) fails the pocket
/// target saying so — never as a pocket of 0 ms, which reads as perfect timing.
#[test]
fn a_rapped_take_with_nothing_heard_says_nothing_was_heard() {
    let doc = with_hook_words(
        common::song(),
        &["wake up step out", "the bus pulls up I'm climbing on"],
        "Bus",
    );
    let target = Target::parse("pocket:60", Tool::Flow).unwrap();
    let pocket = |rapped: Option<&[u32]>| {
        let work = Work {
            notebook: "",
            open_seconds: 610,
            minutes: Some(10),
            song: Some(&doc),
            mix: None,
            rapped,
        };
        check(
            std::slice::from_ref(&target),
            &["pocket:60".to_string()],
            &work,
        )
        .remove(0)
    };
    let silent = pocket(Some(&[]));
    assert!(!silent.pass);
    assert_eq!(silent.key, "rapNotHeard");
    assert!(silent.args.is_empty(), "{:?}", silent.args);
    // With no take, the placed syllables' own pocket is read as before.
    assert_eq!(pocket(None).key, "pocket");
}
