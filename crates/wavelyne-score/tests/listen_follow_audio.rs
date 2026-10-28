//! The lessons hear real audio (PRD FR-164's acceptance; roadmap TASK-262, TASK-371): what
//! `listen_follow.rs` proves with a perfect listener, proved again through the detectors
//! themselves — each take synthesized by `tools/listensynth` (a piano through a microphone in a
//! room, the Studio kit through its overheads, a voice rapping, a voice singing), fed to a
//! [`Listener`] in the plugin's blocks, its detections placed on the take's ticks by the sample
//! each began on, read as keys by `follow::heard` and judged by the same following and checks
//! as the keys of a MIDI keyboard.
//!
//! Each case of the follow fixtures (correct, early and late, a wrong note, a missed chord
//! tone, an extra, a stop) comes out as on MIDI: the same outcome for every note, the deltas
//! within 20 ms of MIDI's (a chord is heard at its first key). The pedal is not judged by ear;
//! Wait mode moves on as on MIDI; the stage's own notes, heard through the speakers, are not the
//! learner's. The other courses: the drum kit's groove by its strokes, a one-key rhythm by a
//! rapper's syllables as by taps, an interval sung an octave down (a wrong note refused).
//!
//! The take's clock runs a beat before the score's first note, so a note heard a hair before
//! its beat is still on it (before the clock, a detection is the count-in's and is dropped — on
//! MIDI as by ear). Each test prints what it measured (the worst delta against MIDI's), so a
//! change of the detectors' thresholds shows its effect here.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_listensynth::{fixture, piano, studio_hit, voice};
use wavelyne_score::follow::checks::{self, Miss};
use wavelyne_score::follow::feedback::summarize;
use wavelyne_score::follow::heard::{self, by_ear, Detection, Expect, Key};
use wavelyne_score::follow::timeline::{expected, Clock, Expected, Hand};
use wavelyne_score::follow::{timed, Matched, Outcome, Pedal, Played, Step, Waiter};
use wavelyne_score::lessons::day::{Check, Exercise, PedalRule};
use wavelyne_score::lessons::notes;
use wavelyne_score::lessons::realize::{realize, Score};
use wavelyne_score::listen::{Detected, ListenKind, Listener};
use wavelyne_score::model::{bar_ticks, beat_ticks, PPQ};

const BPM: f64 = 60.0; // a beat a second: ticks are easy to read as ms
const BEAT: f64 = 1000.0;
const WINDOW: f64 = 120.0;
/// The PRD's tolerance: a note's delta by ear within this of its delta on MIDI (ms).
const DELTA_MS: f64 = 20.0;
/// The rates heard at.
const RATES: [f32; 2] = [48_000.0, 44_100.0];
/// The room alone before the take's clock starts (ms): the listener measures its floor there.
const LEAD_MS: f64 = 1_000.0;
/// The plugin's block (samples): the listener is fed as the audio thread feeds it.
const BLOCK: usize = 128;

fn ms_per_tick() -> f64 {
    60_000.0 / BPM / f64::from(PPQ)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn tick_at(ms: f64, mpt: f64) -> u32 {
    (ms / mpt).round() as u32
}

/// `ms` from the audio's start, in samples at `rate`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn samples(ms: f64, rate: f32) -> u64 {
    (ms * f64::from(rate) / 1_000.0).round() as u64
}

/// Sample `at` in ms from the audio's start.
#[allow(clippy::cast_precision_loss)]
fn ms(at: u64, rate: f32) -> f64 {
    at as f64 * 1_000.0 / f64::from(rate)
}

/// What a listener of `kind` hands on from `x`, fed in the plugin's blocks: each detection, and
/// how many samples had been fed when it came.
fn listen(x: &[f32], rate: f32, kind: ListenKind) -> Vec<(Detected, u64)> {
    let mut listener = Listener::new(rate, kind);
    let mut out = Vec::new();
    for block in x.chunks(BLOCK) {
        let mut new = Vec::new();
        listener.feed(block, &mut |d| new.push(d));
        let seen = listener.seen();
        out.extend(new.into_iter().map(|d| (d, seen)));
    }
    out
}

/// The detections on the take's ticks as the plugin places them, by the sample each began on —
/// the clock starting `zero` ms into the audio, `None` before it.
fn placed(heard: &[(Detected, u64)], rate: f32, mpt: f64, zero: f64) -> Vec<Detection> {
    heard
        .iter()
        .map(|&(detected, _)| {
            let on = ms(detected.at(), rate) - zero;
            Detection {
                detected,
                tick: (on >= 0.0).then(|| tick_at(on, mpt)),
            }
        })
        .collect()
}

fn show(case: &str, rate: f32, heard: &[(Detected, u64)], zero: f64) {
    eprintln!("{case} at {rate}:");
    for (d, seen) in heard {
        let at = ms(d.at(), rate);
        eprintln!(
            "  {d:?} at {:.1} ms, told {:.1} ms later",
            at - zero,
            ms(*seen, rate) - at
        );
    }
}

/// The keys heard, as notes on the take's clock — as the plugin's `played_of` reads keys.
fn played_of(keys: &[Key], mpt: f64) -> Vec<Played> {
    let mut played: Vec<Played> = Vec::new();
    for k in keys {
        let Some(t) = k.tick else { continue };
        let at = f64::from(t) * mpt;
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

/// `det` read as keys against `expected` (and the stage's `stage`) in a take of `kind`.
fn hear(
    det: &[Detection],
    kind: ListenKind,
    expected: &[Expected],
    stage: &[Expected],
    mpt: f64,
) -> Vec<Played> {
    let mut keys = Vec::new();
    heard::keys(
        det,
        kind,
        Expect::Take {
            expected,
            stage,
            ms_per_tick: mpt,
            window: WINDOW,
        },
        &mut keys,
    );
    played_of(&keys, mpt)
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

/// Heard and played on MIDI come out the same: each note's outcome, its delta within
/// [`DELTA_MS`] of MIDI's, the extras, the stops and the teacher's words — what differs onto
/// `problems`. The worst difference of a delta (ms).
fn same(
    midi: &[Played],
    ear: &[Played],
    expected: &[Expected],
    case: &str,
    problems: &mut Vec<String>,
) -> f64 {
    let m: Matched = timed(expected, midi, WINDOW, BEAT);
    let e: Matched = timed(expected, ear, WINDOW, BEAT);
    let mut worst = 0.0f64;
    for (i, (a, b)) in m.outcomes.iter().zip(&e.outcomes).enumerate() {
        let ((ka, da), (kb, db)) = (kind_of(a), kind_of(b));
        if ka != kb {
            problems.push(format!("{case}: note {i}: {ka} on MIDI, {kb} by ear"));
        }
        if let (Some(da), Some(db)) = (da, db) {
            worst = worst.max((da - db).abs());
            if (da - db).abs() > DELTA_MS {
                problems.push(format!(
                    "{case}: note {i}: {da:.1} ms on MIDI, {db:.1} ms by ear"
                ));
            }
        }
    }
    let extras = |m: &Matched, played: &[Played]| {
        m.extra
            .iter()
            .map(|&i| (played[i].pitch, played[i].on.round()))
            .collect::<Vec<_>>()
    };
    if m.extra.len() != e.extra.len() {
        problems.push(format!(
            "{case}: extras {:?} on MIDI, {:?} by ear",
            extras(&m, midi),
            extras(&e, ear)
        ));
    }
    if m.stops != e.stops {
        problems.push(format!(
            "{case}: {} stops on MIDI, {} by ear",
            m.stops, e.stops
        ));
    }
    let plain = Check::default();
    let words = |played: &[Played], matched: &Matched| {
        let misses = checks::run(&plain, expected, played, &[], matched, BEAT);
        summarize(expected, matched, &misses, 60).issues
    };
    let (a, b) = (words(midi, &m), words(ear, &e));
    if a != b {
        problems.push(format!("{case}: the feedback {a:?} on MIDI, {b:?} by ear"));
    }
    worst
}

/// Every problem found, each on its own line.
fn none(problems: &[String]) {
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

/// `expected` a beat of `beat` ms later: the take's clock starts a beat before the score.
fn later(expected: Vec<Expected>, beat: f64) -> Vec<Expected> {
    expected
        .into_iter()
        .map(|e| Expected {
            on: e.on + beat,
            ..e
        })
        .collect()
}

// ─── The piano course: the follow fixtures ──────────────────────────────────────────────────

fn bar_clock() -> Clock {
    Clock {
        bpm: BPM,
        bar: PPQ * 4,
        swing: false,
        rit_bars: 0,
        end: PPQ * 4,
    }
}

/// C4 D4 E4, then a C–E–G chord, in quarters (4/4) — the follow fixtures' score.
fn score() -> Vec<Expected> {
    let right = notes::read("C4 q 1, D4 q 2, E4 q 3, C4+E4+G4 q 1+3+5", (4, 4), 0).unwrap();
    later(expected(&right, &[], &bar_clock(), 0, PPQ), BEAT)
}

const RIGHT: [(u8, f64); 6] = [
    (60, 0.0),
    (62, 1000.0),
    (64, 2000.0),
    (60, 3000.0),
    (64, 3005.0),
    (67, 3010.0),
];

/// Keys played `ms` from the score's first beat, each held 800 ms.
fn take(keys: &[(u8, f64)]) -> Vec<Played> {
    keys.iter()
        .map(|&(pitch, on)| Played {
            pitch,
            on: BEAT + on,
            off: Some(BEAT + on + 800.0),
            velocity: 80,
        })
        .collect()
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

/// `played` on `piano-melody`'s piano through its microphone in its room, the take's clock
/// [`LEAD_MS`] in.
fn on_the_piano(played: &[Played], rate: f32, seed: u64) -> Vec<f32> {
    let keys: Vec<(u64, u64, u8, u8)> = played
        .iter()
        .map(|p| {
            let on = samples(LEAD_MS + p.on, rate);
            let off = samples(LEAD_MS + p.off.unwrap_or(p.on + 800.0), rate);
            (on, off - on, p.pitch, p.velocity)
        })
        .collect();
    piano(&keys, rate, true, seed)
}

/// `played` heard on the piano at `rate` by the piano course's listener, read as keys.
fn heard_on_the_piano(
    played: &[Played],
    rate: f32,
    seed: u64,
    stage: &[Expected],
    case: &str,
) -> Vec<Played> {
    let heard = listen(&on_the_piano(played, rate, seed), rate, ListenKind::Notes);
    show(case, rate, &heard, LEAD_MS);
    let det = placed(&heard, rate, ms_per_tick(), LEAD_MS);
    hear(&det, ListenKind::Notes, &score(), stage, ms_per_tick())
}

/// FR-164: each follow fixture played on the piano through a microphone in a room and heard by
/// the piano course's listener — every note's outcome as on MIDI, its delta within 20 ms of
/// MIDI's, the same extras, stops and words.
#[test]
fn every_follow_fixture_heard_is_judged_as_on_midi() {
    let expected = score();
    let mut problems = Vec::new();
    for rate in RATES {
        let mut worst = 0.0f64;
        for (seed, (case, played)) in (1u64..).zip(cases()) {
            let ear = heard_on_the_piano(&played, rate, seed, &[], case);
            let case = format!("{case} at {rate}");
            worst = worst.max(same(&played, &ear, &expected, &case, &mut problems));
        }
        eprintln!("the follow fixtures at {rate}: worst {worst:.1} ms from MIDI's deltas");
    }
    none(&problems);
}

/// FR-164: the pedal held through a take is caught on MIDI; heard on the piano, every note is on
/// time and the pedal is not judged.
#[test]
fn the_pedal_is_not_judged_by_ear() {
    let expected = score();
    let pedal = Check {
        pedal: Some(PedalRule::DownUp),
        ..Check::default()
    };
    let played = take(&RIGHT);
    let m = timed(&expected, &played, WINDOW, BEAT);
    let held = [Pedal {
        at: BEAT - 10.0,
        down: true,
    }];
    // On MIDI the held pedal is caught …
    let misses = checks::run(&pedal, &expected, &played, &held, &m, BEAT);
    assert!(misses.iter().any(|x| matches!(x, Miss::Pedal { .. })));
    // … by ear, nothing of the pedal is heard or judged.
    let ear = heard_on_the_piano(&played, 48_000.0, 7, &[], "the pedal");
    let e = timed(&expected, &ear, WINDOW, BEAT);
    assert!(e.outcomes.iter().all(Outcome::hit), "{:?}", e.outcomes);
    let misses = checks::run(&by_ear(&pedal), &expected, &ear, &[], &e, BEAT);
    assert!(misses.is_empty(), "{misses:?}");
    assert!(summarize(&expected, &e, &misses, 60).issues.is_empty());
}

/// Wait mode's steps for one detection, heard against the keys still waited for then.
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

/// `keys` played to a Wait run of `score` on MIDI and on the piano, each detection heard as it
/// comes against the keys waited for then: the same steps, the same wrong keys.
fn waits_as_on_midi(score: &[Expected], keys: &[Played], case: &str) {
    let mut w = Waiter::new(score);
    let midi: Vec<Step> = keys.iter().map(|k| w.press(k.pitch)).collect();
    let midi_wrong = w.wrong.clone();
    let mut problems = Vec::new();
    for rate in RATES {
        let heard = listen(&on_the_piano(keys, rate, 11), rate, ListenKind::Notes);
        show(case, rate, &heard, LEAD_MS);
        let mut w = Waiter::new(score);
        let mut steps = Vec::new();
        // How long after each key the run moved on (ms).
        let mut moved = Vec::new();
        for &(d, seen) in &heard {
            let at = w.at();
            steps.extend(wait(&mut w, d, ListenKind::Notes));
            if w.at() != at {
                moved.push((ms(seen, rate) - ms(d.at(), rate)).round());
            }
        }
        eprintln!("{case} at {rate}: {steps:?}, moved on {moved:?} ms after each key");
        if steps != midi || w.wrong != midi_wrong {
            problems.push(format!(
                "{case} at {rate}: {midi:?} (wrong {midi_wrong:?}) on MIDI, {steps:?} (wrong \
                 {:?}) by ear",
                w.wrong
            ));
        }
    }
    none(&problems);
}

/// FR-164: a Wait run of the follow fixtures' score — a wrong key, the notes, the chord — moves
/// on by ear as on MIDI, step for step.
#[test]
fn wait_mode_moves_on_by_ear_as_on_midi() {
    // A wrong key first, then the score's notes and its chord, a second apart.
    let keys = take(&[
        (61, 0.0),
        (60, 1000.0),
        (62, 2000.0),
        (64, 3000.0),
        (60, 4000.0),
        (64, 4005.0),
        (67, 4010.0),
    ]);
    waits_as_on_midi(&score(), &keys, "Wait");
}

/// FR-164: a Wait run whose chord has notes after it moves on by ear as on MIDI — nothing heard
/// of the chord is marked against the note after it.
#[test]
fn wait_mode_moves_on_past_a_chord_by_ear_as_on_midi() {
    // The chord first, then single notes: what is heard of the chord is the chord's alone.
    let right = notes::read("C4+E4+G4 q 1+3+5, D4 q 2, E4 q 3, C4 q 1", (4, 4), 0).unwrap();
    let score = later(expected(&right, &[], &bar_clock(), 0, PPQ), BEAT);
    let keys = take(&[
        (60, 0.0),
        (64, 5.0),
        (67, 10.0),
        (62, 1000.0),
        (64, 2000.0),
        (60, 3000.0),
    ]);
    waits_as_on_midi(&score, &keys, "Wait past a chord");
}

/// FR-164 (decision 9): the stage's left hand through the speakers, in the same room as the
/// learner's right — judged as the learner's right alone on MIDI: none of the stage's notes
/// counted, none of the learner's lost under them.
#[test]
fn the_stages_own_notes_through_the_speakers_are_not_the_learners() {
    // The stage plays the left hand: C3 under the learner's C4, G2 on beat two's off-beat
    // where the learner plays nothing, C3 and C4 under the learner's E.
    let left = notes::read("C3 q 5, r e, G2 e 1, C3+C4 h 5+1", (4, 4), 0).unwrap();
    let stage = later(expected(&[], &left, &bar_clock(), 0, PPQ), BEAT);
    let learner = take(&RIGHT);
    // The speakers' notes in the same room, softer than the learner's piano.
    let mut both = learner.clone();
    for e in &stage {
        both.push(Played {
            pitch: e.pitch,
            on: e.on,
            off: Some(e.on + e.len),
            velocity: 60,
        });
    }
    let mut problems = Vec::new();
    for rate in RATES {
        let ear = heard_on_the_piano(&both, rate, 13, &stage, "the stage");
        let case = format!("the stage's bleed at {rate}");
        let worst = same(&learner, &ear, &score(), &case, &mut problems);
        eprintln!("{case}: worst {worst:.1} ms from MIDI's deltas");
    }
    none(&problems);
}

// ─── The other courses (TASK-371) ────────────────────────────────────────────────────────────

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).expect("an exercise reads")
}

/// `score` on the clock at its own tempo, ms from the take's clock (a beat before its first
/// beat), and that clock's tick length.
fn on_clock(score: &Score, bpm: u16) -> (Vec<Expected>, f64) {
    let clock = Clock {
        bpm: f64::from(bpm),
        bar: bar_ticks(score.meter),
        swing: false,
        rit_bars: 0,
        end: score.length,
    };
    let notes = expected(
        &score.right,
        &score.left,
        &clock,
        score.pickup,
        beat_ticks(score.meter),
    );
    (later(notes, 60_000.0 / f64::from(bpm)), clock.ms_per_tick())
}

const GROOVE: &str = r#"id = "groove"
tempo = 90
kit = { steps = 8, hat = "xxxxxxxx", snare = "..X...X.", kick = "x...xx..", tom3 = ".......x" }"#;

/// The Studio kit's sound for a General MIDI drum note the groove plays.
fn sound_of(note: u8) -> &'static str {
    match note {
        36 => "kick",
        38 => "snare",
        42 => "hat_closed",
        45 => "tom3",
        _ => panic!("no sound for {note}"),
    }
}

/// `played` on the Studio kit as `kit-strokes`' microphone hears it — each hit (its room's
/// floor with it) arriving on its time, the take's clock [`LEAD_MS`] in; an accent on the hard
/// layer, each piece alternating its round robins.
fn on_the_kit(played: &[(Played, bool)], rate: f32) -> Vec<f32> {
    let mut x: Vec<f32> = Vec::new();
    let mut robins = [0usize; 128];
    for (p, accent) in played {
        let robin = robins[usize::from(p.pitch)] % 2;
        robins[usize::from(p.pitch)] += 1;
        let layer = if *accent { 2 } else { 1 };
        let (hit, arrives) = studio_hit(sound_of(p.pitch), layer, robin, rate).expect("a hit");
        let first = usize::try_from(samples(LEAD_MS + p.on, rate) - arrives).unwrap();
        if x.len() < first + hit.len() {
            x.resize(first + hit.len(), 0.0);
        }
        for (y, s) in x[first..].iter_mut().zip(&hit) {
            *y += s;
        }
    }
    x
}

/// FR-164, FR-160: the drum-kit course's groove on the Studio kit through its microphone — one
/// onset 150 ms late, the tom forgotten — judged by its strokes as on MIDI.
#[test]
fn a_kit_groove_is_judged_by_its_strokes_as_on_midi() {
    let score = realize(&exercise(GROOVE), 1).unwrap();
    let (expected, mpt) = on_clock(&score, 90);
    // Played: every hit, the third onset 150 ms late and the tom forgotten.
    let late = expected[4].on;
    let midi: Vec<(Played, bool)> = expected
        .iter()
        .filter(|e| e.pitch != 45)
        .map(|e| {
            let on = if (e.on - late).abs() < 1.0 {
                e.on + 150.0
            } else {
                e.on
            };
            let p = Played {
                pitch: e.pitch,
                on,
                off: None,
                velocity: 90,
            };
            (p, e.accent)
        })
        .collect();
    let keys: Vec<Played> = midi.iter().map(|(p, _)| *p).collect();
    let mut problems = Vec::new();
    for rate in RATES {
        let heard = listen(&on_the_kit(&midi, rate), rate, ListenKind::Kit);
        show("the groove", rate, &heard, LEAD_MS);
        let det = placed(&heard, rate, mpt, LEAD_MS);
        let ear = hear(&det, ListenKind::Kit, &expected, &[], mpt);
        let case = format!("the groove at {rate}");
        let worst = same(&keys, &ear, &expected, &case, &mut problems);
        let e = timed(&expected, &ear, WINDOW, BEAT);
        assert!(
            e.outcomes.iter().any(|o| kind_of(o).0 == "late"),
            "the late onset is late by ear too"
        );
        eprintln!("{case}: worst {worst:.1} ms from MIDI's deltas");
    }
    none(&problems);
}

/// FR-164, FR-161: a one-key rhythm drill rapped at 70, 90 and 110 BPM (the `syllables-*`
/// fixtures: each syllable up to 30 ms off its sixteenth, two breaths) judged by its syllables
/// as by taps where each vowel begins — the same outcomes, deltas within 20 ms, the same extra
/// and missed note.
#[test]
fn a_one_key_rhythm_is_heard_by_syllables_as_by_taps() {
    let mut problems = Vec::new();
    for (name, bpm) in [
        ("syllables-70", 70.0),
        ("syllables-90", 90.0),
        ("syllables-110", 110.0),
    ] {
        for rate in RATES {
            let f = fixture(name, rate).expect("the rapper's take");
            let t = &f.truth;
            let beat = 60_000.0 / bpm;
            let sixteenth = beat / 4.0;
            let mpt = beat / f64::from(PPQ);
            // The take's clock starts a beat before the rapper's first sixteenth.
            let zero = ms(t.slots[0], rate) - beat;
            let on = |at: u64| ms(at, rate) - zero;
            // The drill: a one-key rhythm on the sixteenths the rapper takes — but the fourth,
            // which he adds — and on the one after his last, which he leaves out.
            let mut ons: Vec<f64> = t.slots.iter().map(|&s| on(s)).collect();
            ons.remove(3);
            ons.push(on(*t.slots.last().unwrap()) + sixteenth);
            let expected: Vec<Expected> = (0..)
                .zip(&ons)
                .map(|(written, &on)| Expected {
                    pitch: 60,
                    on,
                    len: sixteenth,
                    hand: Hand::Right,
                    bar: 1,
                    beat: 1.0,
                    accent: false,
                    ghost: false,
                    written,
                })
                .collect();
            // Tapped on MIDI where each syllable's vowel begins.
            let taps: Vec<Played> = t
                .syllables
                .iter()
                .map(|&s| Played {
                    pitch: 60,
                    on: on(s),
                    off: None,
                    velocity: 80,
                })
                .collect();
            let heard = listen(&f.samples, rate, ListenKind::Syllables);
            let det = placed(&heard, rate, mpt, zero);
            let ear = hear(&det, ListenKind::Syllables, &expected, &[], mpt);
            let case = format!("{name} at {rate}");
            let worst = same(&taps, &ear, &expected, &case, &mut problems);
            let (m, e) = (
                timed(&expected, &taps, WINDOW, BEAT),
                timed(&expected, &ear, WINDOW, BEAT),
            );
            if (e.notes_share(), e.timing_share()) != (m.notes_share(), m.timing_share()) {
                problems.push(format!("{case}: the shares"));
            }
            eprintln!(
                "{case}: {} syllables, worst {worst:.1} ms from the taps' deltas",
                t.syllables.len()
            );
        }
    }
    none(&problems);
}

/// A low voice's lowest note: E2.
const LOWEST: u8 = 40;

/// `notes` sung one after another by a low voice — each an octave down where that is still in
/// its range, else as written — half a second each.
fn sung_answer(notes: &[u8], rate: f32) -> Vec<f32> {
    let sung: Vec<(u64, u64, u8)> = (0u32..)
        .zip(notes)
        .map(|(i, &p)| {
            let at = LEAD_MS + 750.0 * f64::from(i);
            let low = if p - 12 >= LOWEST { p - 12 } else { p };
            (samples(at, rate), samples(500.0, rate), low)
        })
        .collect();
    voice(&sung, rate, 3)
}

/// FR-164 (decision 7): an interval drill's answers sung by a low voice, an octave down where
/// its range allows, take the drill to its end with nothing wrong; a note the answer does not
/// hold, sung an octave down, is refused and not taken.
#[test]
fn an_answer_sung_an_octave_down_is_taken_a_wrong_note_refused() {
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
    // The answers' notes, in order.
    let mut answers: Vec<u8> = Vec::new();
    let mut w = Waiter::new(&expected);
    while let Some(group) = w.next().map(<[u8]>::to_vec) {
        for p in group {
            w.press(p);
            answers.push(p);
        }
    }
    for rate in RATES {
        // Sung by a low voice: the drill moves on as on the keys.
        let heard = listen(&sung_answer(&answers, rate), rate, ListenKind::Sung);
        show("the answers", rate, &heard, LEAD_MS);
        let mut w = Waiter::new(&expected);
        let mut steps = Vec::new();
        for &(d, _) in &heard {
            steps.extend(wait(&mut w, d, ListenKind::Sung));
        }
        eprintln!("the answers at {rate}: {answers:?} sung as {steps:?}");
        assert!(w.finished(), "{steps:?}");
        assert!(w.wrong.is_empty(), "{:?}", w.wrong);
        // A note the answer does not hold is refused, an octave down as well.
        let heard = listen(
            &sung_answer(&[answers[0] + 1], rate),
            rate,
            ListenKind::Sung,
        );
        let mut w = Waiter::new(&expected);
        let steps: Vec<Step> = heard
            .iter()
            .flat_map(|&(d, _)| wait(&mut w, d, ListenKind::Sung))
            .collect();
        assert_eq!(steps, [Step::Wrong], "at {rate}");
        assert_eq!(w.at(), 0, "not taken");
    }
}
