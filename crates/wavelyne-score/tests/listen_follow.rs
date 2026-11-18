//! The lessons hear (PRD FR-164; roadmap TASK-262, TASK-371): what a listener hears, read as keys
//! by `follow::heard`, judged by the same following and checks as the keys of a MIDI keyboard.
//!
//! Each case of the follow fixtures (`follow_fixtures.rs`: correct, early, late, a wrong note, a
//! missed chord tone, an extra) is heard as a perfect listener would hear it — a note at each
//! note's onset, a chord's onset chroma where several sound together — and comes out as on MIDI:
//! the same outcome for every note, the deltas within 20 ms (a chord is heard at its first
//! string). The pedal is not judged by ear; Wait mode moves on as on MIDI; the stage's own notes
//! are not the learner's. The other courses: the drum kit's groove by its strokes, a one-key
//! rhythm by any onset (a tap, a syllable), an interval sung in any octave.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::follow::checks::{self, Miss};
use wavelyne_score::follow::feedback::summarize;
use wavelyne_score::follow::heard::{self, by_ear, Detection, Expect, Key, CLEAR};
use wavelyne_score::follow::timeline::{expected, Clock, Expected};
use wavelyne_score::follow::{timed, Matched, Outcome, Played, Step, Waiter};
use wavelyne_score::lessons::day::{Check, Exercise, PedalRule};
use wavelyne_score::lessons::realize::{realize, Score};
use wavelyne_score::lessons::{self, notes};
use wavelyne_score::listen::{Detected, ListenKind};
use wavelyne_score::model::{bar_ticks, beat_ticks, PPQ};

const BPM: f64 = 60.0; // a beat a second: ticks are easy to read as ms
const BEAT: f64 = 1000.0;
const WINDOW: f64 = 120.0;
/// A chord's strings are heard as one strum: their spread may move its notes this far.
const STRUM_MS: f64 = 20.0;

fn ms_per_tick() -> f64 {
    60_000.0 / BPM / f64::from(PPQ)
}

/// C4 D4 E4, then a C–E–G chord, in quarters (4/4) — the follow fixtures' score.
fn score() -> Vec<Expected> {
    let right = notes::read("C4 q 1, D4 q 2, E4 q 3, C4+E4+G4 q 1+3+5", (4, 4), 0).unwrap();
    let clock = Clock {
        bpm: BPM,
        bar: PPQ * 4,
        swing: false,
        rit_bars: 0,
        end: PPQ * 4,
    };
    expected(&right, &[], &clock, 0, PPQ)
}

const RIGHT: [(u8, f64); 6] = [
    (60, 0.0),
    (62, 1000.0),
    (64, 2000.0),
    (60, 3000.0),
    (64, 3005.0),
    (67, 3010.0),
];

fn take(keys: &[(u8, f64)]) -> Vec<Played> {
    keys.iter()
        .map(|&(pitch, on)| Played {
            pitch,
            on,
            off: Some(on + 800.0),
            velocity: 80,
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn tick(ms: f64) -> u32 {
    (ms / ms_per_tick()).round() as u32
}

fn note(midi: u8, clarity: u8) -> Detected {
    Detected::Note {
        at: 0,
        midi,
        cents: 0,
        level_db: -20,
        clarity,
    }
}

fn chord(names: &[u8]) -> Detected {
    let mut chroma = [0u8; 12];
    for &n in names {
        chroma[usize::from(n % 12)] = 255;
    }
    Detected::Chord {
        at: 0,
        chroma,
        bass: None,
        level_db: -20,
    }
}

/// What a perfect listener hears of `played`: each note at its onset — clearly — and, where
/// notes sound together (within 30 ms), one chord's onset chroma at the first; each note's end.
fn listen(played: &[Played]) -> Vec<Detection> {
    let mut sorted = played.to_vec();
    sorted.sort_by(|a, b| a.on.total_cmp(&b.on));
    let mut out = Vec::new();
    let mut i = 0;
    while i < sorted.len() {
        let strum: Vec<&Played> = sorted[i..]
            .iter()
            .take_while(|p| p.on - sorted[i].on < 30.0)
            .collect();
        let detected = if strum.len() > 1 {
            chord(&strum.iter().map(|p| p.pitch).collect::<Vec<_>>())
        } else {
            note(strum[0].pitch, 250)
        };
        out.push(Detection {
            detected,
            tick: Some(tick(sorted[i].on)),
        });
        i += strum.len();
    }
    for p in played {
        if let Some(off) = p.off {
            out.push(Detection {
                detected: Detected::NoteOff {
                    at: 0,
                    midi: p.pitch,
                },
                tick: Some(tick(off)),
            });
        }
    }
    out.sort_by_key(|d| d.tick);
    out
}

/// The keys heard, as notes on the take's clock — as the plugin's `played_of` reads keys.
fn played_of(keys: &[Key]) -> Vec<Played> {
    let mut played: Vec<Played> = Vec::new();
    for k in keys {
        let Some(t) = k.tick else { continue };
        let at = f64::from(t) * ms_per_tick();
        if k.down {
            played.push(Played {
                pitch: k.pitch,
                on: at,
                off: None,
                velocity: k.vel,
            });
        } else if let Some(p) = played
            .iter_mut()
            .rev()
            .find(|p| p.pitch == k.pitch && p.off.is_none())
        {
            p.off = Some(at);
        }
    }
    played
}

/// `det` heard against `expect` in a take of `kind`.
fn hear(
    det: &[Detection],
    kind: ListenKind,
    expected: &[Expected],
    stage: &[Expected],
) -> Vec<Played> {
    let mut keys = Vec::new();
    heard::keys(
        det,
        kind,
        Expect::Take {
            expected,
            stage,
            ms_per_tick: ms_per_tick(),
            window: WINDOW,
        },
        &mut keys,
    );
    played_of(&keys)
}

/// An outcome's kind and its delta (ms, late positive).
fn kind_of(o: &Outcome) -> (&'static str, Option<f64>) {
    match *o {
        Outcome::OnTime { delta, .. } => ("onTime", Some(delta)),
        Outcome::Early { by, .. } => ("early", Some(-by)),
        Outcome::Late { by, .. } => ("late", Some(by)),
        Outcome::Missed => ("missed", None),
    }
}

/// Heard and played on MIDI come out the same: each note's outcome, its delta within `slack`,
/// the extras, the stops and the teacher's words.
fn same(midi: &[Played], ear: &[Played], expected: &[Expected], slack: f64, case: &str) {
    let m: Matched = timed(expected, midi, WINDOW, BEAT);
    let e: Matched = timed(expected, ear, WINDOW, BEAT);
    for (i, (a, b)) in m.outcomes.iter().zip(&e.outcomes).enumerate() {
        let ((ka, da), (kb, db)) = (kind_of(a), kind_of(b));
        assert_eq!(ka, kb, "{case}: note {i}: MIDI {a:?}, by ear {b:?}");
        if let (Some(da), Some(db)) = (da, db) {
            assert!(
                (da - db).abs() <= slack,
                "{case}: note {i}: {da} ms vs {db} ms"
            );
        }
    }
    assert_eq!(m.extra.len(), e.extra.len(), "{case}: extras");
    assert_eq!(m.stops, e.stops, "{case}: stops");
    let plain = Check::default();
    let words = |played: &[Played], matched: &Matched| {
        let misses = checks::run(&plain, expected, played, &[], matched, BEAT);
        summarize(expected, matched, &misses, 60).issues
    };
    assert_eq!(words(midi, &m), words(ear, &e), "{case}: the feedback");
}

fn cases() -> Vec<(&'static str, Vec<Played>)> {
    let mut early_late = RIGHT;
    early_late[1].1 = 1000.0 - 180.0;
    early_late[2].1 = 2000.0 + 200.0;
    let mut wrong = RIGHT;
    wrong[1].0 = 63;
    let chord: Vec<(u8, f64)> = RIGHT
        .iter()
        .copied()
        .filter(|&(p, on)| !(p == 67 && on > 2500.0))
        .collect();
    let mut extra = take(&RIGHT);
    extra.push(take(&[(72, 1500.0)])[0]);
    let mut stop = RIGHT;
    stop[1].1 = 3600.0;
    stop[2].1 = 3700.0;
    vec![
        ("correct", take(&RIGHT)),
        ("early and late", take(&early_late)),
        ("a wrong note", take(&wrong)),
        ("a missed chord tone", take(&chord)),
        ("an extra note", extra),
        ("a stop", take(&stop)),
    ]
}

#[test]
fn every_follow_fixture_heard_is_judged_as_on_midi() {
    let expected = score();
    for (case, played) in cases() {
        let ear = hear(&listen(&played), ListenKind::Notes, &expected, &[]);
        same(&played, &ear, &expected, STRUM_MS, case);
    }
}

#[test]
fn a_chord_is_heard_as_the_set_of_its_names() {
    let expected = score();
    // The chord heard as names only (the listener's strongest octave is a low one): the score's
    // octave is the one judged.
    let det = [Detection {
        detected: chord(&[48, 52, 55]),
        tick: Some(tick(3000.0)),
    }];
    let ear = hear(&det, ListenKind::Chords, &expected, &[]);
    let pitches: Vec<u8> = ear.iter().map(|p| p.pitch).collect();
    assert_eq!(pitches, [60, 64, 67]);
    // A name the chord does not hold, strong: a wrong note beside it.
    let mut chroma = [0u8; 12];
    for n in [0, 4, 7] {
        chroma[n] = 255;
    }
    chroma[6] = 200;
    let det = [Detection {
        detected: Detected::Chord {
            at: 0,
            chroma,
            bass: None,
            level_db: -20,
        },
        tick: Some(tick(3000.0)),
    }];
    let ear = hear(&det, ListenKind::Chords, &expected, &[]);
    let m = timed(&expected, &ear, WINDOW, BEAT);
    assert!(m.outcomes[3..].iter().all(Outcome::hit), "{:?}", m.outcomes);
    assert_eq!(m.extra.len(), 1, "the F♯ is wrong: {ear:?}");
    assert_eq!(ear[m.extra[0]].pitch % 12, 6, "an F♯ by the chord");
}

#[test]
fn an_unclear_note_is_taken_by_its_name_a_clear_one_exactly() {
    let expected = score();
    // D heard an octave low: unclear, it is the score's D; clear, it is the D played.
    for (clarity, pitch) in [(CLEAR - 40, 62), (CLEAR + 10, 50)] {
        let det = [Detection {
            detected: note(50, clarity),
            tick: Some(tick(1000.0)),
        }];
        let ear = hear(&det, ListenKind::Notes, &expected, &[]);
        assert_eq!(ear[0].pitch, pitch, "clarity {clarity}");
    }
}

#[test]
fn the_pedal_is_not_judged_by_ear() {
    let expected = score();
    let pedal = Check {
        pedal: Some(PedalRule::DownUp),
        ..Check::default()
    };
    let played = take(&RIGHT);
    let m = timed(&expected, &played, WINDOW, BEAT);
    let held = [wavelyne_score::follow::Pedal {
        at: -10.0,
        down: true,
    }];
    // On MIDI the held pedal is caught …
    let misses = checks::run(&pedal, &expected, &played, &held, &m, BEAT);
    assert!(misses.iter().any(|x| matches!(x, Miss::Pedal { .. })));
    // … by ear, nothing of the pedal is heard or judged.
    let ear = hear(&listen(&played), ListenKind::Notes, &expected, &[]);
    let e = timed(&expected, &ear, WINDOW, BEAT);
    let misses = checks::run(&by_ear(&pedal), &expected, &ear, &[], &e, BEAT);
    assert!(misses.is_empty(), "{misses:?}");
    assert!(summarize(&expected, &e, &misses, 60).issues.is_empty());
}

/// Wait mode's steps for `det`, each heard against the keys still waited for then.
fn wait(w: &mut Waiter, det: Detected, kind: ListenKind) -> Vec<Step> {
    let mut keys = Vec::new();
    heard::keys(
        &[Detection {
            detected: det,
            tick: None,
        }],
        kind,
        Expect::Group(&w.pending()),
        &mut keys,
    );
    assert!(keys.iter().all(|k| k.down), "Wait never lets a key go");
    keys.iter().map(|k| w.press(k.pitch)).collect()
}

#[test]
fn wait_mode_moves_on_by_ear_as_on_midi() {
    let mut w = Waiter::new(&score());
    assert_eq!(
        wait(&mut w, note(61, 250), ListenKind::Notes),
        [Step::Wrong]
    );
    assert_eq!(
        wait(&mut w, note(60, 250), ListenKind::Notes),
        [Step::Advance]
    );
    // An unclear D an octave low is the D waited for.
    assert_eq!(
        wait(&mut w, note(50, 120), ListenKind::Notes),
        [Step::Advance]
    );
    assert_eq!(
        wait(&mut w, note(64, 250), ListenKind::Notes),
        [Step::Advance]
    );
    // The chord: its names heard together complete it.
    assert_eq!(
        wait(&mut w, chord(&[60, 64, 67]), ListenKind::Chords),
        [Step::Part, Step::Part, Step::Done]
    );
    assert_eq!(w.wrong, vec![(0, 61)], "as on MIDI");
}

#[test]
fn a_chord_waited_for_adds_up_a_name_at_a_time() {
    let mut w = Waiter::new(&score());
    for p in [60, 62, 64] {
        w.press(p);
    }
    // Two of its names first, the third after: the chord is complete only then.
    assert_eq!(
        wait(&mut w, chord(&[60, 64]), ListenKind::Chords),
        [Step::Part, Step::Part]
    );
    assert_eq!(wait(&mut w, chord(&[67]), ListenKind::Chords), [Step::Done]);
    // A strong name the chord does not hold is marked against the chord, not the next.
    let mut w = Waiter::new(&score());
    for p in [60, 62, 64] {
        w.press(p);
    }
    let mut chroma = [0u8; 12];
    for n in [0, 4, 7, 6] {
        chroma[n] = 255;
    }
    let steps = wait(
        &mut w,
        Detected::Chord {
            at: 0,
            chroma,
            bass: None,
            level_db: -20,
        },
        ListenKind::Chords,
    );
    assert_eq!(steps, [Step::Wrong, Step::Part, Step::Part, Step::Done]);
    assert_eq!(w.wrong, vec![(3, 54)], "an F♯ at the chord's octave");
}

#[test]
fn the_stages_own_notes_are_not_the_learners() {
    let expected = score();
    // The stage plays the left hand: C3 on beat one, C3 and C4 on beat three.
    let left = notes::read("C3 h 5, C3+C4 h 5+1", (4, 4), 0).unwrap();
    let clock = Clock {
        bpm: BPM,
        bar: PPQ * 4,
        swing: false,
        rit_bars: 0,
        end: PPQ * 4,
    };
    let stage = expected_left(&left, &clock);
    let mut det = listen(&take(&RIGHT));
    // The microphone hears the stage's C3s and its C4 beside the learner's E — and a C3 on
    // beat two, where the stage plays nothing: the learner's own slip.
    for (midi, ms) in [(48, 0.0), (48, 2000.0), (60, 2005.0), (48, 1000.0)] {
        det.push(Detection {
            detected: note(midi, 250),
            tick: Some(tick(ms)),
        });
    }
    det.sort_by_key(|d| d.tick);
    let ear = hear(&det, ListenKind::Notes, &expected, &stage);
    let m = timed(&expected, &ear, WINDOW, BEAT);
    assert!(m.outcomes.iter().all(Outcome::hit), "{:?}", m.outcomes);
    let extra: Vec<(u8, f64)> = m.extra.iter().map(|&i| (ear[i].pitch, ear[i].on)).collect();
    assert_eq!(extra.len(), 1, "the stage's notes dropped: {extra:?}");
    assert_eq!(extra[0].0, 48);
    assert!((extra[0].1 - 1000.0).abs() < 1.0);
    // A note the learner was asked to play, at its time, counts though the stage plays it too.
    let both = expected_left(&notes::read("C4 q 1, r q, r h", (4, 4), 0).unwrap(), &clock);
    let ear = hear(&listen(&take(&RIGHT)), ListenKind::Notes, &expected, &both);
    assert!(timed(&expected, &ear, WINDOW, BEAT).outcomes[0].hit());
}

fn expected_left(left: &[notes::Written], clock: &Clock) -> Vec<Expected> {
    expected(&[], left, clock, 0, PPQ)
}

// ─── The other courses (TASK-371) ────────────────────────────────────────────────────────────

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).expect("an exercise reads")
}

/// `score` on the clock at its own tempo, ms from its first beat, and that clock's tick length.
fn on_clock(score: &Score, bpm: u16) -> (Vec<Expected>, f64) {
    let clock = Clock {
        bpm: f64::from(bpm),
        bar: bar_ticks(score.meter),
        swing: false,
        rit_bars: 0,
        end: score.length,
    };
    (
        expected(
            &score.right,
            &score.left,
            &clock,
            score.pickup,
            beat_ticks(score.meter),
        ),
        clock.ms_per_tick(),
    )
}

/// Keys heard at the clock's own tick length (not the fixtures' second-long beat).
fn hear_at(det: &[Detection], kind: ListenKind, expected: &[Expected], mpt: f64) -> Vec<Played> {
    let mut keys = Vec::new();
    heard::keys(
        det,
        kind,
        Expect::Take {
            expected,
            stage: &[],
            ms_per_tick: mpt,
            window: WINDOW,
        },
        &mut keys,
    );
    keys.iter()
        .filter(|k| k.down)
        .map(|k| Played {
            pitch: k.pitch,
            on: f64::from(k.tick.unwrap()) * mpt,
            off: None,
            velocity: k.vel,
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn tick_at(ms: f64, mpt: f64) -> u32 {
    (ms / mpt).round() as u32
}

const GROOVE: &str = r#"id = "groove"
tempo = 90
kit = { steps = 8, hat = "xxxxxxxx", snare = "..X...X.", kick = "x...xx..", tom3 = ".......x" }"#;

#[test]
fn a_kit_groove_is_judged_by_its_strokes_as_on_midi() {
    let score = realize(&exercise(GROOVE), 1).unwrap();
    let (expected, mpt) = on_clock(&score, 90);
    // Played on MIDI: every hit, the third onset 150 ms late and the tom forgotten.
    let late = expected[4].on;
    let tom = expected
        .iter()
        .find(|e| e.pitch == 45)
        .map(|e| e.on)
        .unwrap();
    let midi: Vec<Played> = expected
        .iter()
        .filter(|e| e.pitch != 45)
        .map(|e| Played {
            pitch: e.pitch,
            on: if (e.on - late).abs() < 1.0 {
                e.on + 150.0
            } else {
                e.on
            },
            off: None,
            velocity: 90,
        })
        .collect();
    // Heard: one stroke an onset, holding what sounded there; a stray stroke on the tom's
    // place a beat early is an extra of the family "other".
    let mut det: Vec<Detection> = Vec::new();
    let mut ons: Vec<f64> = midi.iter().map(|p| p.on).collect();
    ons.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    for on in ons {
        let here: Vec<u8> = midi
            .iter()
            .filter(|p| (p.on - on).abs() < 1.0)
            .map(|p| p.pitch)
            .collect();
        det.push(Detection {
            detected: Detected::Stroke {
                at: 0,
                kick: here.contains(&36),
                snare: here.contains(&38),
                hat: here.contains(&42),
                other: false,
                level_db: -18,
            },
            tick: Some(tick_at(on, mpt)),
        });
    }
    let ear = hear_at(&det, ListenKind::Kit, &expected, mpt);
    let m = timed(&expected, &midi, WINDOW, BEAT);
    let e = timed(&expected, &ear, WINDOW, BEAT);
    let kinds = |m: &Matched| m.outcomes.iter().map(kind_of).collect::<Vec<_>>();
    let (a, b) = (kinds(&m), kinds(&e));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.0, y.0, "{a:?}\n{b:?}");
        if let (Some(dx), Some(dy)) = (x.1, y.1) {
            assert!((dx - dy).abs() <= 1.0);
        }
    }
    assert!(
        b.iter().any(|k| k.0 == "late"),
        "the late onset is late by ear too"
    );
    // A tom heard on its place counts by its time alone.
    let det = [Detection {
        detected: Detected::Stroke {
            at: 0,
            kick: false,
            snare: false,
            hat: false,
            other: true,
            level_db: -18,
        },
        tick: Some(tick_at(tom + 20.0, mpt)),
    }];
    let ear = hear_at(&det, ListenKind::Kit, &expected, mpt);
    assert_eq!(ear[0].pitch, 45);
    // A snare-family stroke where a cross-stick is asked is the cross-stick; a hat where the
    // open hat is asked, the open hat.
    let crossed = realize(
        &exercise(
            r#"id = "x"
tempo = 90
kit = { steps = 4, crossstick = "x...", openhat = "..x." }"#,
        ),
        1,
    )
    .unwrap();
    let (expected, mpt) = on_clock(&crossed, 90);
    let strokes = [(0, true, false), (2, false, true)].map(|(at, snare, hat)| Detection {
        detected: Detected::Stroke {
            at: 0,
            kick: false,
            snare,
            hat,
            other: false,
            level_db: -18,
        },
        tick: Some(at * PPQ),
    });
    let ear = hear_at(&strokes, ListenKind::Kit, &expected, mpt);
    assert_eq!(ear.iter().map(|p| p.pitch).collect::<Vec<_>>(), [37, 46]);
}

#[test]
fn a_one_key_rhythm_is_heard_by_any_onset_as_by_taps() {
    let score = realize(
        &exercise(
            r#"id = "taps"
tempo = 80
rhythm = { key = "C4", pattern = "q e e q q | e e q h" }"#,
        ),
        1,
    )
    .unwrap();
    let (expected, mpt) = on_clock(&score, 80);
    // Tapped: the second note 150 ms late (outside the window), one note left out.
    let taps: Vec<Played> = expected
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 5)
        .map(|(i, e)| Played {
            pitch: 60,
            on: e.on + if i == 1 { 150.0 } else { 0.0 },
            off: None,
            velocity: 80,
        })
        .collect();
    for kind in [ListenKind::Onsets, ListenKind::Syllables] {
        let det: Vec<Detection> = taps
            .iter()
            .map(|p| Detection {
                detected: Detected::Onset {
                    at: 0,
                    level_db: -24,
                },
                tick: Some(tick_at(p.on, mpt)),
            })
            .collect();
        let ear = hear_at(&det, kind, &expected, mpt);
        let m = timed(&expected, &taps, WINDOW, BEAT);
        let e = timed(&expected, &ear, WINDOW, BEAT);
        let kinds = |m: &Matched| m.outcomes.iter().map(|o| kind_of(o).0).collect::<Vec<_>>();
        assert_eq!(kinds(&m), kinds(&e), "{kind:?}");
        assert_eq!(e.notes_share(), m.notes_share());
        assert_eq!(e.timing_share(), m.timing_share());
    }
}

#[test]
fn an_answer_is_sung_in_any_octave_a_wrong_note_refused() {
    let score = realize(
        &exercise(
            r#"id = "fifths"
tempo = 80
ear = { kind = "interval", seed = 3, intervals = ["P5", "M3"], count = 4 }"#,
        ),
        1,
    )
    .unwrap();
    let (expected, _) = on_clock(&score, 80);
    // Every note an octave down, as a low voice sings it: the drill moves on as on the keys.
    let mut w = Waiter::new(&expected);
    let mut steps = Vec::new();
    while let Some(group) = w.next().map(<[u8]>::to_vec) {
        for p in group {
            steps.extend(wait(&mut w, note(p - 12, 150), ListenKind::Sung));
        }
    }
    assert!(w.finished(), "{steps:?}");
    assert!(w.wrong.is_empty());
    // A note the answer does not hold is refused, in whatever octave it is sung.
    let mut w = Waiter::new(&expected);
    let first = w.next().unwrap()[0];
    assert_eq!(
        wait(&mut w, note(first + 1 - 24, 250), ListenKind::Sung),
        [Step::Wrong]
    );
    assert_eq!(w.at(), 0, "not taken");
    // Two notes sung together are sung one at a time, in either order.
    let both = notes::read("C4+G4 h 1+5, r h", (4, 4), 0).unwrap();
    let clock = Clock {
        bpm: 80.0,
        bar: PPQ * 4,
        swing: false,
        rit_bars: 0,
        end: PPQ * 4,
    };
    let mut w = Waiter::new(&expected_right(&both, &clock));
    assert_eq!(wait(&mut w, note(55, 200), ListenKind::Sung), [Step::Part]);
    assert_eq!(wait(&mut w, note(48, 200), ListenKind::Sung), [Step::Done]);
    // An octave sung as its two Cs: the second C is the one not yet sung.
    let octave = notes::read("C4+C5 h 1+5, r h", (4, 4), 0).unwrap();
    let mut w = Waiter::new(&expected_right(&octave, &clock));
    assert_eq!(wait(&mut w, note(48, 200), ListenKind::Sung), [Step::Part]);
    assert_eq!(wait(&mut w, note(60, 200), ListenKind::Sung), [Step::Done]);
}

fn expected_right(right: &[notes::Written], clock: &Clock) -> Vec<Expected> {
    expected(right, &[], clock, 0, PPQ)
}

#[test]
fn the_courses_listen_for_what_they_teach() {
    let course = |id: &str| lessons::course(id).unwrap();
    let kind = |id: &str, toml: &str| {
        let e = exercise(toml);
        let score = realize(&e, 1).unwrap();
        course(id).listens_to(&e, &score)
    };
    let one_key = r#"id = "a"
tempo = 80
rhythm = { key = "C4", pattern = "q q h" }"#;
    let two_keys = r#"id = "a"
tempo = 80
rhythm = { key = "C4", pattern = "q q h", left = "h h" }"#;
    let melody = r#"id = "a"
tempo = 80
right = "C4 q 1, E4 q 3, G4 h 5""#;
    let chords = r#"id = "a"
tempo = 80
right = "C4+E4+G4 w 1+3+5""#;
    let ear_rhythm = r#"id = "a"
tempo = 80
ear = { kind = "rhythm", seed = 1, rhythms = ["q q h"] }"#;
    let interval = r#"id = "a"
tempo = 80
ear = { kind = "interval", seed = 1, intervals = ["P5"] }"#;
    assert_eq!(kind("piano", melody), Some(ListenKind::Notes));
    assert_eq!(kind("reading", melody), Some(ListenKind::Notes));
    assert_eq!(kind("theory", chords), Some(ListenKind::Chords));
    assert_eq!(kind("piano", ear_rhythm), Some(ListenKind::Onsets));
    assert_eq!(kind("ear", interval), Some(ListenKind::Sung));
    assert_eq!(kind("ear", ear_rhythm), Some(ListenKind::Onsets));
    assert_eq!(kind("ear", one_key), Some(ListenKind::Onsets));
    assert_eq!(kind("rhythm", one_key), Some(ListenKind::Onsets));
    assert_eq!(
        kind("rhythm", two_keys),
        None,
        "two keys an onset cannot tell apart"
    );
    assert_eq!(kind("rap", one_key), Some(ListenKind::Syllables));
    assert_eq!(kind("rap", two_keys), None);
    assert_eq!(kind("drumkit", GROOVE), Some(ListenKind::Kit));
    assert_eq!(kind("fingerdrumming", one_key), None, "its pads are MIDI");
    assert_eq!(kind("songwriting", melody), None);
    // The guitar courses hear the learner's own guitar (v0.13.0).
    assert_eq!(kind("classicalguitar", melody), Some(ListenKind::Notes));
    let listening: Vec<&str> = lessons::COURSES
        .iter()
        .filter(|c| c.listens().is_some())
        .map(|c| c.id)
        .collect();
    assert_eq!(
        listening,
        [
            "piano",
            "reading",
            "rhythm",
            "ear",
            "theory",
            "rap",
            "drumkit",
            "guitar",
            "classicalguitar",
            "bass",
            // ⛔ Phase M14.2 (TASK-961): each family's own instrument heard by its notes — not
            // the hand percussion, whose zones no microphone tells apart.
            "keys",
            "reeds",
            "folkstrings",
            "harp",
            "mallets",
            "bowed",
            "woodwinds",
            "brass"
        ]
    );
}

#[test]
fn accents_are_heard_against_the_takes_own_levels() {
    let expected = score();
    // The same take heard quietly and loudly: the same velocities, its accent on the loudest.
    for offset in [-40i8, -10] {
        let det: Vec<Detection> = RIGHT[..3]
            .iter()
            .enumerate()
            .map(|(i, &(p, on))| Detection {
                detected: Detected::Note {
                    at: 0,
                    midi: p,
                    cents: 0,
                    level_db: offset + if i == 1 { 8 } else { 0 },
                    clarity: 250,
                },
                tick: Some(tick(on)),
            })
            .collect();
        let ear = hear(&det, ListenKind::Notes, &expected, &[]);
        let vels: Vec<u8> = ear.iter().map(|p| p.velocity).collect();
        assert_eq!(vels, [64, 80, 64], "at {offset} dB");
    }
}
