//! Live listening's detectors on the synthesized fixtures (PRD FR-158–162, FR-166; roadmap
//! TASK-259, TASK-260, TASK-369, TASK-370, TASK-261): every fixture `tools/listensynth` renders
//! from its recipe, at 48 kHz and at another rate, held to the PRD's tolerances against its
//! truth.
//!
//! Each test prints what it measured (the worst cents, the worst milliseconds, how many right),
//! so a change of thresholds shows its effect.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_listensynth::{fixture, Fixture, TruthNote};
use wavelyne_score::listen::chords::{name_over, ChordName, Quality};
use wavelyne_score::listen::pitch::{self, Yin};
use wavelyne_score::listen::{analyse, Detected, ListenKind, Listener};

fn render(name: &str, rate: f32) -> Fixture {
    fixture(name, rate).unwrap_or_else(|| panic!("listensynth renders {name} at {rate}"))
}

fn ms(samples: i64, rate: f32) -> f32 {
    samples as f32 / rate * 1_000.0
}

/// A detected note: where it began, and its pitch in cents from MIDI 0.
#[derive(Clone, Copy, Debug)]
struct Heard {
    at: u64,
    cents: i32,
}

fn notes(heard: &[Detected]) -> Vec<Heard> {
    heard
        .iter()
        .filter_map(|d| match *d {
            Detected::Note {
                at, midi, cents, ..
            } => Some(Heard {
                at,
                cents: i32::from(midi) * 100 + i32::from(cents),
            }),
            _ => None,
        })
        .collect()
}

/// What a fixture's notes measured.
#[derive(Debug, Default)]
struct Measured {
    worst_cents: f32,
    worst_ms: f32,
    found: usize,
    asked: usize,
    problems: Vec<String>,
}

/// Each truth note against the notes heard: the one heard nearest its start (within
/// `glide` before it, the portamento a sung note is reached by, and 60 ms either side), its
/// pitch within 10 cents of the note's centre (its octave right) and its start within 20 ms
/// (of the glide); every note heard between `from` and `to` one of the truth's.
fn measure_notes(
    f: &Fixture,
    truth: &[TruthNote],
    heard: &[Heard],
    glide: u64,
    from: u64,
    to: u64,
) -> Measured {
    let rate = f.rate;
    let mut m = Measured {
        asked: truth.len(),
        ..Measured::default()
    };
    let reach = (0.06 * rate) as u64;
    let mut used = vec![false; heard.len()];
    for (k, t) in truth.iter().enumerate() {
        // A legato note after another may be heard where its glide began.
        let early = if k > 0 && truth[k - 1].end + reach >= t.start {
            glide
        } else {
            0
        };
        let lo = t.start.saturating_sub(early);
        let best = heard
            .iter()
            .enumerate()
            .filter(|(i, h)| !used[*i] && h.at + reach >= lo && h.at <= t.start + reach)
            .min_by_key(|(_, h)| {
                if h.at < lo {
                    lo - h.at
                } else {
                    h.at.saturating_sub(t.start)
                }
            });
        let Some((i, h)) = best else {
            m.problems
                .push(format!("note {} at {} not heard", t.midi, t.start));
            continue;
        };
        used[i] = true;
        let off = if h.at < lo {
            -ms((lo - h.at) as i64, rate)
        } else {
            ms(h.at.saturating_sub(t.start) as i64, rate)
        };
        let cents = h.cents as f32 - (f32::from(t.midi) * 100.0 + t.cents);
        m.worst_ms = m.worst_ms.max(off.abs());
        m.worst_cents = m.worst_cents.max(cents.abs());
        if off.abs() > 20.0 || cents.abs() > 10.0 {
            m.problems.push(format!(
                "note {} at {}: heard {} cents off, {off:.1} ms off",
                t.midi, t.start, cents
            ));
        } else {
            m.found += 1;
        }
    }
    for (i, h) in heard.iter().enumerate() {
        if !used[i] && h.at >= from && h.at < to {
            m.problems
                .push(format!("an extra note at {} ({} cents)", h.at, h.cents));
        }
    }
    m
}

fn assert_notes(name: &str, rate: f32, m: &Measured) {
    eprintln!(
        "{name} at {rate}: {}/{} right, worst {:.1} cents, {:.1} ms",
        m.found, m.asked, m.worst_cents, m.worst_ms
    );
    assert!(m.problems.is_empty(), "{name} at {rate}: {:#?}", m.problems);
}

/// FR-158: the sine sweep's eight steady tones, each a known number of cents off its note:
/// named within 10 cents, placed within 20 ms, nothing extra among them.
#[test]
fn sine_sweep_tones() {
    for rate in [48_000.0, 44_100.0, 96_000.0] {
        let f = render("sine-sweep", rate);
        let sweep = f.truth.sweep.clone().expect("a sweep");
        let heard = notes(&analyse(&f.samples, rate, ListenKind::Notes));
        let m = measure_notes(
            &f,
            &f.truth.notes,
            &heard,
            0,
            sweep.end + (0.1 * rate) as u64,
            u64::MAX,
        );
        assert_notes("sine-sweep", rate, &m);
        // The sweep's law: every 20 ms, where the pitch is clear, the pitch read against the
        // sweep's frequency at the middle of what it was read from.
        let (lo, hi) = pitch::range(ListenKind::Notes).expect("a pitched kind");
        let mut yin = Yin::new(rate, lo, hi);
        let (mut worst, mut read) = (0.0f64, 0);
        let mut end = sweep.start as usize + yin.reach();
        while end <= sweep.end as usize {
            if let Some(p) = yin.estimate_slice(&f.samples[..end]) {
                if p.clarity >= 230 {
                    // The estimate is of the window `w` and its lag `τ` before `end`.
                    let (w, tau) = ((yin.span() - 1) / 2, (rate / p.hz) as usize);
                    let middle = (end - (w + tau) / 2) as u64;
                    let cents = 1_200.0 * (f64::from(p.hz) / sweep.hz_at(middle)).log2();
                    worst = worst.max(cents.abs());
                    read += 1;
                }
            }
            end += (0.02 * rate) as usize;
        }
        eprintln!("sine-sweep's law at {rate}: {read} readings, worst {worst:.2} cents");
        assert!(worst <= 10.0 && read > 300, "the sweep at {rate}");
    }
}

/// FR-158: a sung scale by each voice — each note's pitch within 10 cents of its centre, its
/// octave right, its start within 20 ms (a legato note's of where its 40 ms glide began or
/// ended), nothing extra.
#[test]
fn sung_scales() {
    for name in ["sung-scale-female", "sung-scale-male"] {
        for rate in [48_000.0, 44_100.0] {
            let f = render(name, rate);
            let heard = notes(&analyse(&f.samples, rate, ListenKind::Sung));
            let glide = (0.04 * rate) as u64;
            let m = measure_notes(&f, &f.truth.notes, &heard, glide, 0, u64::MAX);
            assert_notes(name, rate, &m);
        }
    }
}

/// FR-158: the plucked bass line, E1 to G2.
#[test]
fn bass_line() {
    for rate in [48_000.0, 44_100.0] {
        let f = render("bass-line", rate);
        let heard = notes(&analyse(&f.samples, rate, ListenKind::Notes));
        let m = measure_notes(&f, &f.truth.notes, &heard, 0, 0, u64::MAX);
        assert_notes("bass-line", rate, &m);
    }
}

/// FR-158: the piano melody through a microphone in a room — its single notes.
#[test]
fn piano_melody_notes() {
    for rate in [48_000.0, 44_100.0] {
        let f = render("piano-melody", rate);
        let first_chord = f.truth.chords.first().map_or(u64::MAX, |c| c.at);
        // The single notes: those that start before the first two-note chord.
        let singles: Vec<TruthNote> = f
            .truth
            .notes
            .iter()
            .filter(|n| n.start < first_chord - (0.5 * rate) as u64)
            .cloned()
            .collect();
        let until = singles.last().map_or(0, |n| n.end);
        let heard = notes(&analyse(&f.samples, rate, ListenKind::Notes));
        let m = measure_notes(&f, &singles, &heard, 0, 0, until);
        assert_notes("piano-melody", rate, &m);
    }
}

/// Each chord handed on by a listener of `kind` over `x`, named from its chroma and its bass as
/// the Listen dialog names it ([`name_over`]).
fn chords_heard(x: &[f32], rate: f32, kind: ListenKind) -> Vec<(u64, [u8; 12], Option<ChordName>)> {
    analyse(x, rate, kind)
        .into_iter()
        .filter_map(|d| match d {
            Detected::Chord {
                at, chroma, bass, ..
            } => Some((at, chroma, name_over(&chroma.map(f32::from), bass))),
            _ => None,
        })
        .collect()
}

fn quality_of(label: &str) -> Quality {
    Quality::ALL
        .into_iter()
        .find(|q| q.label() == label)
        .unwrap_or_else(|| panic!("no quality {label}"))
}

/// FR-159: every strum of the guitar fixture — major, minor, 7, maj7, m7, sus4, power, dim and
/// aug, down and up — named right (its root and its quality), at its first string within
/// 50 ms; one chord per strum.
#[test]
fn guitar_chords_are_named() {
    for rate in [48_000.0, 44_100.0] {
        let f = render("guitar-chords", rate);
        let heard = chords_heard(&f.samples, rate, ListenKind::Chords);
        let mut problems = Vec::new();
        let (mut right, mut worst) = (0, 0.0f32);
        let (mut weakest_tone, mut strongest_other) = (255u8, 0u8);
        let reach = (0.05 * rate) as u64;
        for t in &f.truth.chords {
            let Some((at, chroma, name)) = heard
                .iter()
                .find(|h| h.0 + reach >= t.at && h.0 <= t.at + reach)
            else {
                problems.push(format!(
                    "the {} {} at {} not heard",
                    t.root, t.quality, t.at
                ));
                continue;
            };
            let off = ms(*at as i64 - t.at as i64, rate);
            worst = worst.max(off.abs());
            let (low, high) = tones_against_others(chroma, &t.pitches);
            weakest_tone = weakest_tone.min(low);
            strongest_other = strongest_other.max(high);
            let want = (t.root, quality_of(&t.quality));
            match name {
                Some(n) if (n.root, n.quality) == want => right += 1,
                _ => problems.push(format!(
                    "the {} {} at {} ({off:.1} ms): heard {name:?} from {chroma:?}",
                    t.root, t.quality, t.at
                )),
            }
        }
        if heard.len() != f.truth.chords.len() {
            problems.push(format!(
                "{} chords heard for {} strums",
                heard.len(),
                f.truth.chords.len()
            ));
        }
        eprintln!(
            "guitar-chords at {rate}: {right}/{} named right, worst {worst:.1} ms; the weakest \
             chord tone {weakest_tone}/255, the strongest other name {strongest_other}/255",
            f.truth.chords.len()
        );
        assert!(
            problems.is_empty(),
            "guitar-chords at {rate}: {problems:#?}"
        );
    }
}

/// The weakest of `pitches`' names in `chroma` and the strongest name not among them.
fn tones_against_others(chroma: &[u8; 12], pitches: &[u8]) -> (u8, u8) {
    let ours = |pc: usize| pitches.iter().any(|&p| usize::from(p % 12) == pc);
    let low = (0..12).filter(|&pc| ours(pc)).map(|pc| chroma[pc]).min();
    let high = (0..12).filter(|&pc| !ours(pc)).map(|pc| chroma[pc]).max();
    (low.unwrap_or(0), high.unwrap_or(0))
}

/// The share of the strongest (of 255) at which a lesson counts a chord's name as heard
/// (`follow::heard`'s `NAME`, 30 %).
const NAMED: u8 = 77;

/// FR-158/FR-159: the piano melody's chords (a fifth, a third, major, minor, a major chord's
/// first inversion) — keys struck together, heard by the notes' listener — each handed on as a
/// chord whose onset chroma names every key's pitch class (at least the 30 % a lesson counts),
/// at its onset within 20 ms; no chord where a single key was struck.
#[test]
fn piano_chords_name_every_tone() {
    for rate in [48_000.0, 44_100.0] {
        let f = render("piano-melody", rate);
        let heard: Vec<(u64, [u8; 12])> = analyse(&f.samples, rate, ListenKind::Notes)
            .iter()
            .filter_map(|d| match *d {
                Detected::Chord { at, chroma, .. } => Some((at, chroma)),
                _ => None,
            })
            .collect();
        // The keys struck together, by start.
        let mut groups: Vec<(u64, Vec<u8>)> = Vec::new();
        for n in &f.truth.notes {
            match groups.last_mut() {
                Some((at, keys)) if *at == n.start => keys.push(n.midi),
                _ => groups.push((n.start, vec![n.midi])),
            }
        }
        let chords: Vec<&(u64, Vec<u8>)> = groups.iter().filter(|g| g.1.len() > 1).collect();
        let mut problems = Vec::new();
        let (mut worst, mut weakest_tone, mut strongest_other) = (0.0f32, 255u8, 0u8);
        let reach = (0.02 * rate) as u64;
        for (at, keys) in &chords {
            let Some((h, chroma)) = heard
                .iter()
                .find(|h| h.0 + reach >= *at && h.0 <= at + reach)
            else {
                problems.push(format!("the chord {keys:?} at {at} not heard"));
                continue;
            };
            worst = worst.max(ms(*h as i64 - *at as i64, rate).abs());
            let (low, high) = tones_against_others(chroma, keys);
            weakest_tone = weakest_tone.min(low);
            strongest_other = strongest_other.max(high);
            if low < NAMED {
                problems.push(format!("the chord {keys:?} at {at}: {chroma:?}"));
            }
        }
        let singles = heard
            .iter()
            .filter(|h| {
                !chords
                    .iter()
                    .any(|c| h.0 + reach >= c.0 && h.0 <= c.0 + reach)
            })
            .count();
        if singles > 0 {
            problems.push(format!(
                "{singles} chords heard where single keys were struck"
            ));
        }
        eprintln!(
            "piano-melody chords at {rate}: {}/{} with every name, worst {worst:.1} ms; the \
             weakest chord tone {weakest_tone}/255, the strongest other name {strongest_other}/255",
            chords.len() - problems.len().min(chords.len()),
            chords.len()
        );
        assert!(problems.is_empty(), "piano-melody at {rate}: {problems:#?}");
    }
}

/// FR-159: clean chords — each tone with six harmonics falling 1/h, in root position from the
/// octave below middle C — in all twelve keys and every quality, named right (the bass telling
/// a sus4 from the sus2 of the same names, and which augmented triad).
#[test]
fn clean_chords_in_every_key_and_quality() {
    let rate = 48_000.0;
    let mut wrong = Vec::new();
    for quality in Quality::ALL {
        for root in 0..12u8 {
            let bass = 48 + root;
            let mut x = vec![0.0f32; (1.6 * rate) as usize];
            let start = (0.5 * rate) as usize;
            for &i in quality.intervals() {
                let hz = 440.0 * 2f64.powf((f64::from(bass + i) - 69.0) / 12.0);
                for (n, v) in x[start..].iter_mut().enumerate() {
                    let t = n as f64 / f64::from(rate);
                    let env = (t / 0.003).min(1.0) * (-t / 0.8).exp();
                    let s: f64 = (1..=6)
                        .map(|h| {
                            (std::f64::consts::TAU * hz * f64::from(h) * t).sin() / f64::from(h)
                        })
                        .sum();
                    *v += (0.12 * env * s) as f32;
                }
            }
            let heard = chords_heard(&x, rate, ListenKind::Chords);
            match heard.as_slice() {
                [(_, _, Some(n))] if (n.root, n.quality) == (root, quality) => {}
                _ => wrong.push(format!("{root} {}: {heard:?}", quality.label())),
            }
        }
    }
    eprintln!("clean chords: {}/120 named right", 120 - wrong.len());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A stroke heard: where, and what it held — kick, snare, hat, other.
type Stroke = (u64, [bool; 4]);

fn strokes(heard: &[Detected]) -> Vec<Stroke> {
    heard
        .iter()
        .filter_map(|d| match *d {
            Detected::Stroke {
                at,
                kick,
                snare,
                hat,
                other,
                ..
            } => Some((at, [kick, snare, hat, other])),
            _ => None,
        })
        .collect()
}

/// FR-160: the kit's grooves through its overheads and room — each stroke placed within 20 ms
/// and its kick, snare and hat each heard right on at least 95 % of the strokes (a missed stroke
/// wrong for each piece it held, an extra one for each it claims); every kick with the hats
/// heard as both; the tom heard as something other.
#[test]
fn kit_strokes_groove() {
    for rate in [48_000.0, 44_100.0] {
        let f = render("kit-strokes", rate);
        let heard = strokes(&analyse(&f.samples, rate, ListenKind::Kit));
        let reach = (0.02 * rate) as u64;
        let mut used = vec![false; heard.len()];
        let (mut right, mut worst) = ([0usize; 3], 0.0f32);
        let mut problems = Vec::new();
        for t in &f.truth.strokes {
            let want = [t.kick, t.snare, t.hat, t.other];
            let found = heard
                .iter()
                .enumerate()
                .filter(|(i, h)| !used[*i] && h.0 + reach >= t.at && h.0 <= t.at + reach)
                .min_by_key(|(_, h)| h.0.abs_diff(t.at));
            let got = match found {
                Some((i, h)) => {
                    used[i] = true;
                    worst = worst.max(ms(h.0 as i64 - t.at as i64, rate).abs());
                    h.1
                }
                None => [false; 4],
            };
            for p in 0..3 {
                if got[p] == want[p] {
                    right[p] += 1;
                }
            }
            if got != want {
                problems.push(format!(
                    "{:.1} ms: {want:?} heard as {got:?}",
                    t.at as f32 / rate * 1e3
                ));
            }
            if t.kick && t.hat && !(got[0] && got[2]) {
                problems.push(format!("a kick with the hats at {} not both heard", t.at));
            }
            if t.other && !got[3] {
                problems.push(format!("the tom at {} not heard as other", t.at));
            }
        }
        let extra = used.iter().filter(|u| !**u).count();
        let n = f.truth.strokes.len() + extra;
        let pct = right.map(|r| 100.0 * r as f32 / n as f32);
        eprintln!(
            "kit-strokes at {rate}: kick {:.1} %, snare {:.1} %, hat {:.1} % right of {n}, \
             {extra} extra, worst {worst:.1} ms",
            pct[0], pct[1], pct[2]
        );
        for p in &problems {
            eprintln!("  {p}");
        }
        assert!(
            pct.iter().all(|&p| p >= 95.0),
            "kit-strokes at {rate}: {pct:?}"
        );
        assert!(
            !problems
                .iter()
                .any(|p| p.contains("not both") || p.contains("tom")),
            "kit-strokes at {rate}: {problems:#?}"
        );
    }
}

/// FR-160: every Studio kit sound, every velocity layer and round robin, alone through the
/// groove's microphone: one stroke, its family right — the kick; the snare, rimshot,
/// cross-stick and brushes as the snare; the hats (closed, open, foot, splashed) as the hat;
/// toms, cymbals and percussion as something other.
#[test]
fn every_studio_sound_is_classified() {
    use wavelyne_listensynth::{studio_hit, studio_sounds, STUDIO_LAYERS, STUDIO_ROBINS};
    let rate = 48_000.0;
    let family = |sound: &str| -> [bool; 4] {
        match sound {
            "kick" => [true, false, false, false],
            "snare" | "rimshot" | "cross_stick" | "snare_brush" | "brush_sweep" => {
                [false, true, false, false]
            }
            s if s.starts_with("hat_") => [false, false, true, false],
            _ => [false, false, false, true],
        }
    };
    let (mut right, mut all) = (0, 0);
    let mut wrong = Vec::new();
    for sound in studio_sounds() {
        let mut bad = Vec::new();
        for layer in 0..STUDIO_LAYERS {
            for robin in 0..STUDIO_ROBINS {
                let (x, at) = studio_hit(sound, layer, robin, rate).expect("a Studio hit");
                let heard = strokes(&analyse(&x, rate, ListenKind::Kit));
                all += 1;
                match heard.as_slice() {
                    [(h, got)]
                        if h.abs_diff(at) <= (0.02 * rate) as u64 && *got == family(sound) =>
                    {
                        right += 1
                    }
                    _ => bad.push(format!("{layer}{robin}: {heard:?}")),
                }
            }
        }
        if !bad.is_empty() {
            wrong.push(format!(
                "{sound} (arrives {:?}): {}",
                family(sound),
                bad.join("; ")
            ));
        }
    }
    eprintln!("every Studio sound: {right}/{all} classified right");
    for w in &wrong {
        eprintln!("  {w}");
    }
    assert!(wrong.is_empty(), "{} sounds misheard", wrong.len());
}

/// FR-160: a hat struck soon after another stroke, over what still rings — closed and open,
/// every velocity layer and round robin, 100, 150, 250, 333 and 500 ms after a snare, a kick, a
/// kick with the hats and a tom (each the grooves' plain stroke), mixed as the grooves'
/// microphone hears them — is heard as the hat alone, and the stroke before it as itself, each
/// within 20 ms. (At 100 BPM a sixteenth is 150 ms.)
#[test]
fn a_hat_soon_after_a_stroke_is_heard_as_a_hat() {
    use wavelyne_listensynth::{studio_hit, STUDIO_LAYERS, STUDIO_ROBINS};
    use std::collections::HashMap;
    const GAPS: [f64; 5] = [100.0, 150.0, 250.0, 333.0, 500.0];
    const HAT: [bool; 4] = [false, false, true, false];
    let befores: [(&str, &[&str], [bool; 4]); 4] = [
        ("a snare", &["snare"], [false, true, false, false]),
        ("a kick", &["kick"], [true, false, false, false]),
        (
            "a kick with the hats",
            &["kick", "hat_closed"],
            [true, false, true, false],
        ),
        ("a tom", &["tom3"], [false, false, false, true]),
    ];
    for rate in [48_000.0, 44_100.0] {
        // Each Studio hit at this rate, rendered once.
        let mut hits = HashMap::new();
        let sample = |ms: f64| (ms * f64::from(rate) / 1_000.0).round() as u64;
        let reach = (0.02 * rate) as u64;
        let mut wrong = Vec::new();
        for (before, pieces, struck) in befores {
            let mut right = [0usize; GAPS.len()];
            for hat in ["hat_closed", "hat_open"] {
                for layer in 0..STUDIO_LAYERS {
                    for robin in 0..STUDIO_ROBINS {
                        for (g, gap) in GAPS.into_iter().enumerate() {
                            // Each hit arriving on its time: the stroke a second in, the hat
                            // `gap` after it.
                            let mut played: Vec<(&str, usize, usize, f64)> =
                                pieces.iter().map(|&p| (p, 1, 0, 1_000.0)).collect();
                            played.push((hat, layer, robin, 1_000.0 + gap));
                            let mut x: Vec<f32> = Vec::new();
                            for (sound, layer, robin, ms) in played {
                                let (hit, arrives): &(Vec<f32>, u64) =
                                    hits.entry((sound, layer, robin)).or_insert_with(|| {
                                        studio_hit(sound, layer, robin, rate).expect("a hit")
                                    });
                                let first = usize::try_from(sample(ms) - arrives).unwrap();
                                if x.len() < first + hit.len() {
                                    x.resize(first + hit.len(), 0.0);
                                }
                                for (y, s) in x[first..].iter_mut().zip(hit) {
                                    *y += s;
                                }
                            }
                            let heard = strokes(&analyse(&x, rate, ListenKind::Kit));
                            let want = [(sample(1_000.0), struck), (sample(1_000.0 + gap), HAT)];
                            let ok = heard.len() == want.len()
                                && heard
                                    .iter()
                                    .zip(&want)
                                    .all(|(h, w)| h.0.abs_diff(w.0) <= reach && h.1 == w.1);
                            if ok {
                                right[g] += 1;
                            } else {
                                wrong.push(format!(
                                    "{hat} {layer}{robin} {gap} ms after {before}: {heard:?}"
                                ));
                            }
                        }
                    }
                }
            }
            let each = 2 * STUDIO_LAYERS * STUDIO_ROBINS;
            eprintln!(
                "hats after {before} at {rate}: {} of {each} right at {GAPS:?} ms",
                right.map(|r| r.to_string()).join(", ")
            );
        }
        for w in &wrong {
            eprintln!("  {w}");
        }
        assert!(wrong.is_empty(), "{} hats misheard at {rate}", wrong.len());
    }
}

/// FR-161: a voice rapping on sixteenths at 70, 90 and 110 BPM, each syllable a known number of
/// milliseconds early or late — each heard at its vowel's onset within 20 ms, at least 95 % of
/// them found and 95 % of what was heard a syllable (the breaths not), and the pocket (the mean
/// and the mean size of the offsets from the sixteenths) within 5 ms of the truth's.
#[test]
fn syllables_at_three_tempos() {
    for name in ["syllables-70", "syllables-90", "syllables-110"] {
        for rate in [48_000.0, 44_100.0] {
            let f = render(name, rate);
            let heard: Vec<u64> = analyse(&f.samples, rate, ListenKind::Syllables)
                .iter()
                .filter_map(|d| match *d {
                    Detected::Onset { at, .. } => Some(at),
                    _ => None,
                })
                .collect();
            let t = &f.truth;
            let reach = (0.02 * rate) as u64;
            let mut used = vec![false; heard.len()];
            let (mut found, mut worst, mut worst_offset) = (0usize, 0.0f32, 0.0f32);
            let (mut sum, mut sum_abs, mut truth_sum, mut truth_abs) = (0.0f64, 0.0, 0.0, 0.0);
            let mut missed = Vec::new();
            for (&s, &slot) in t.syllables.iter().zip(&t.slots) {
                let truth_off = f64::from(ms(s as i64 - slot as i64, rate));
                truth_sum += truth_off;
                truth_abs += truth_off.abs();
                let best = heard
                    .iter()
                    .enumerate()
                    .filter(|(i, h)| !used[*i] && h.abs_diff(s) <= reach)
                    .min_by_key(|(_, h)| h.abs_diff(s));
                let Some((i, &h)) = best else {
                    missed.push(s);
                    continue;
                };
                used[i] = true;
                found += 1;
                worst = worst.max(ms(h as i64 - s as i64, rate).abs());
                let off = f64::from(ms(h as i64 - slot as i64, rate));
                worst_offset = worst_offset.max((off - truth_off).abs() as f32);
                sum += off;
                sum_abs += off.abs();
            }
            let n = t.syllables.len() as f64;
            let extra = used.iter().filter(|u| !**u).count();
            let recall = 100.0 * found as f64 / n;
            let precision = 100.0 * found as f64 / heard.len().max(1) as f64;
            // The pocket over the syllables heard against the truth's over all.
            let pocket = (sum / found.max(1) as f64, sum_abs / found.max(1) as f64);
            let truth_pocket = (truth_sum / n, truth_abs / n);
            eprintln!(
                "{name} at {rate}: {found}/{} found ({recall:.1} %), {extra} extra ({precision:.1} % \
                 right), worst {worst:.1} ms (an offset {worst_offset:.1} ms), pocket {:.1}/{:.1} \
                 ms against {:.1}/{:.1}",
                t.syllables.len(),
                pocket.0,
                pocket.1,
                truth_pocket.0,
                truth_pocket.1
            );
            assert!(
                recall >= 95.0 && precision >= 95.0,
                "{name} at {rate}: missed {missed:?}"
            );
            assert!(
                (pocket.0 - truth_pocket.0).abs() <= 5.0
                    && (pocket.1 - truth_pocket.1).abs() <= 5.0,
                "{name} at {rate}: the pocket"
            );
        }
    }
}

/// FR-162: the calibration's clicks back through loops of 3, 12, 37.5, 120 and 300 ms (a
/// speaker's and a microphone's band, a small room, noise) — the latency measured within 5 ms
/// (aim 1).
#[test]
fn loopback_clicks_measure_the_loop() {
    use wavelyne_score::listen::latency::measure;
    for name in [
        "loopback-click-3ms",
        "loopback-click-12ms",
        "loopback-click-37.5ms",
        "loopback-click-120ms",
        "loopback-click-300ms",
    ] {
        for rate in [48_000.0, 44_100.0] {
            let f = render(name, rate);
            let found: Vec<u64> = analyse(&f.samples, rate, ListenKind::Latency)
                .iter()
                .filter_map(|d| match *d {
                    Detected::Click { at } => Some(at),
                    _ => None,
                })
                .collect();
            let truth = f.truth.latency_samples.expect("a loop's latency");
            let l = measure(&f.truth.clicks_sent, &found, rate)
                .unwrap_or_else(|| panic!("{name} at {rate}: no latency from {found:?}"));
            let err = l.ms - ms(truth as i64, rate);
            eprintln!(
                "{name} at {rate}: {:.3} ms measured ({} of 8 found, spread {:.3} ms), {err:+.3} ms off",
                l.ms, l.found, l.spread_ms
            );
            assert!(err.abs() <= 5.0, "{name} at {rate}: {l:?}");
        }
    }
}

/// FR-158: the chords, the kit's strokes and the syllables are heard the same whatever size the
/// blocks arrive in (1, 64, 511 and 2048 samples), and a reset hears it all again from 0.
#[test]
fn new_kinds_hear_the_same_at_any_block_size() {
    let rate = 48_000.0;
    for (name, kind, seconds) in [
        ("guitar-chords", ListenKind::Chords, 6.0),
        ("piano-melody", ListenKind::Notes, 14.5),
        ("kit-strokes", ListenKind::Kit, 4.0),
        ("syllables-110", ListenKind::Syllables, 4.0),
    ] {
        let f = render(name, rate);
        let x = &f.samples[..((seconds * rate) as usize).min(f.samples.len())];
        let whole = analyse(x, rate, kind);
        assert!(!whole.is_empty(), "{name}: {kind:?} hears something");
        for block in [1, 64, 511, 2048] {
            let mut listener = Listener::new(rate, kind);
            let mut heard = Vec::new();
            for chunk in x.chunks(block) {
                listener.feed(chunk, &mut |d| heard.push(d));
            }
            assert_eq!(heard, whole, "{name}: {kind:?} in blocks of {block}");
            listener.reset();
            let mut again = Vec::new();
            listener.feed(x, &mut |d| again.push(d));
            assert_eq!(again, whole, "{name}: {kind:?} after a reset");
        }
    }
}

/// PRD § 7's budget, measured (not a check: run it on purpose, `--ignored`): each kind's time
/// per 128-sample block at 48 kHz over a fixture, each block's least over five runs (the OS's
/// interruptions out) — its mean, its 99.9th percentile and its worst, against the block's
/// period (2.67 ms); and the median of the five runs' own worst blocks (each run a new listener,
/// its buffers cold).
#[test]
#[ignore]
fn audio_thread_budget() {
    use std::time::Instant;
    let rate = 48_000.0;
    let block = 128;
    let period_us = block as f64 / f64::from(rate) * 1e6;
    eprintln!(
        "| Kind | Fixture | Mean µs | p99.9 µs | Worst µs | Worst % of the period | Runs' worst µs |"
    );
    eprintln!("|---|---|---|---|---|---|---|");
    for (kind, name) in [
        (ListenKind::Notes, "piano-melody"),
        (ListenKind::Sung, "sung-scale-female"),
        (ListenKind::Chords, "guitar-chords"),
        (ListenKind::Kit, "kit-strokes"),
        (ListenKind::Syllables, "syllables-110"),
        (ListenKind::Onsets, "piano-melody"),
        (ListenKind::Tuner, "sine-sweep"),
        (ListenKind::Latency, "loopback-click-12ms"),
    ] {
        let f = render(name, rate);
        let blocks = f.samples.len() / block;
        let mut least = vec![f64::MAX; blocks];
        let mut runs = Vec::new();
        for _ in 0..5 {
            let mut run = 0.0f64;
            let mut listener = Listener::new(rate, kind);
            let mut heard = 0usize;
            for (b, chunk) in f.samples.chunks_exact(block).enumerate() {
                let t = Instant::now();
                listener.feed(chunk, &mut |_| heard += 1);
                let us = t.elapsed().as_secs_f64() * 1e6;
                least[b] = least[b].min(us);
                run = run.max(us);
            }
            runs.push(run);
            assert!(heard > 0 || kind == ListenKind::Tuner);
        }
        let mean = least.iter().sum::<f64>() / blocks as f64;
        let mut sorted = least.clone();
        sorted.sort_by(f64::total_cmp);
        let p999 = sorted[(blocks as f64 * 0.999) as usize];
        let worst = sorted[blocks - 1];
        runs.sort_by(f64::total_cmp);
        eprintln!(
            "| {kind:?} | {name} | {mean:.1} | {p999:.0} | {worst:.0} | {:.1} % | {:.0} |",
            100.0 * worst / period_us,
            runs[2]
        );
    }
}
