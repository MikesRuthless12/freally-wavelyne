//! Live listening's detectors on signals made here (PRD FR-158, FR-162, FR-163): struck tones
//! rich in harmonics, a legato line, steady tones, calibration clicks through a coloured loop,
//! and seeded noise — each with its truth. The synthesized fixtures (`tools/listensynth`,
//! FR-166) are `listen_fixtures.rs`'s.
//!
//! Each test prints what it measured (the worst onset in ms, the worst latency in ms, the
//! tuner's cents), so a change of thresholds shows its effect.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::listen::latency::{self, measure};
use wavelyne_score::listen::tuner::Strings;
use wavelyne_score::listen::{analyse, Detected, ListenKind, Listener};

const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];
const TAU: f64 = std::f64::consts::TAU;

/// A seeded generator (SplitMix64): the same noise every run.
struct Rng(u64);

impl Rng {
    /// Uniform in −1 … 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0
    }
}

fn hz_of(midi: u8) -> f64 {
    440.0 * 2f64.powf((f64::from(midi) - 69.0) / 12.0)
}

/// White noise at `rms` into `x`.
fn noise(x: &mut [f32], rms: f32, seed: u64) {
    let mut rng = Rng(seed);
    // A uniform's RMS is 1/√3.
    let scale = rms * 3f32.sqrt();
    for v in x.iter_mut() {
        *v += rng.next() * scale;
    }
}

/// A struck tone into `x` from sample `at`: six harmonics falling as 1/h (those under 0.45 of
/// the rate), a 2 ms rise, then a decay of `tau` seconds; `amp` its first peak, about.
fn strike(x: &mut [f32], rate: f32, at: usize, midi: u8, amp: f32, tau: f64) {
    let hz = hz_of(midi);
    let rate = f64::from(rate);
    for (i, v) in x[at..].iter_mut().enumerate() {
        let t = i as f64 / rate;
        let env = f64::from(amp) * (t / 0.002).min(1.0) * (-t / tau).exp();
        if t > 0.01 && env < 1e-6 {
            break;
        }
        let s: f64 = (1..=6)
            .map(|h| f64::from(h) * hz)
            .filter(|f| *f < rate * 0.45)
            .enumerate()
            .map(|(k, f)| (TAU * f * t).sin() / (k + 1) as f64)
            .sum();
        *v += (env * s * 0.5) as f32;
    }
}

/// A melody of struck notes: (start in seconds, MIDI note, amplitude). Different registers and
/// levels; one note soft after a loud one.
const MELODY: [(f32, u8, f32); 10] = [
    (0.20, 45, 0.50),
    (0.55, 52, 0.30),
    (0.90, 57, 0.40),
    (1.22, 64, 0.20),
    (1.55, 69, 0.35),
    (1.87, 76, 0.25),
    (2.22, 72, 0.08),
    (2.55, 60, 0.40),
    (2.90, 48, 0.45),
    (3.30, 81, 0.15),
];

fn melody(rate: f32) -> (Vec<f32>, Vec<(u64, u8)>) {
    let mut x = vec![0.0f32; (4.0 * rate) as usize];
    let mut truth = Vec::new();
    for &(s, midi, amp) in &MELODY {
        let at = (s * rate).round() as usize;
        strike(&mut x, rate, at, midi, amp, 0.12);
        truth.push((at as u64, midi));
    }
    noise(&mut x, 0.0005, 7);
    (x, truth)
}

fn ms(samples: i64, rate: f32) -> f32 {
    samples as f32 / rate * 1_000.0
}

/// Each truth's nearest detection, as (error in ms, index of the detection).
fn nearest(found: &[u64], truth: u64, rate: f32) -> (f32, usize) {
    found
        .iter()
        .enumerate()
        .map(|(i, &at)| (ms(at as i64 - truth as i64, rate), i))
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
        .expect("something was found")
}

/// FR-158: every struck note's onset within 5 ms (the PRD asks 20), none missed, none extra —
/// at 44.1, 48 and 96 kHz.
#[test]
fn onsets_of_struck_notes_land_within_five_ms_at_every_rate() {
    for rate in RATES {
        let (x, truth) = melody(rate);
        let found: Vec<u64> = analyse(&x, rate, ListenKind::Onsets)
            .iter()
            .map(|d| match *d {
                Detected::Onset { at, level_db } => {
                    assert!((-40..=0).contains(&level_db), "a level in dBFS: {level_db}");
                    at
                }
                other => panic!("only onsets: {other:?}"),
            })
            .collect();
        assert_eq!(found.len(), truth.len(), "{rate}: {found:?}");
        let mut worst = 0.0f32;
        for &(at, _) in &truth {
            let (err, _) = nearest(&found, at, rate);
            worst = worst.max(err.abs());
            assert!(err.abs() < 5.0, "{rate}: the onset at {at} is {err} ms off");
        }
        eprintln!("onsets at {rate}: worst {worst:.2} ms");
    }
}

/// A note struck the moment listening starts is heard, and placed at its first sample.
#[test]
fn an_onset_at_the_very_start() {
    let rate = 48_000.0;
    let mut x = vec![0.0f32; (1.0 * rate) as usize];
    strike(&mut x, rate, 0, 64, 0.4, 0.12);
    let heard = analyse(&x, rate, ListenKind::Onsets);
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].at() < 48, "{heard:?}");
    let notes = analyse(&x, rate, ListenKind::Notes);
    assert!(
        matches!(notes.first(), Some(Detected::Note { midi: 64, at, .. }) if *at < 48),
        "{notes:?}"
    );
}

/// FR-158: the melody's notes, each named right (within the PRD's 10 cents) and placed within
/// 5 ms, each ended before the next begins; nothing extra.
#[test]
fn notes_of_a_melody_are_named_and_placed() {
    for rate in RATES {
        let (x, truth) = melody(rate);
        let heard = analyse(&x, rate, ListenKind::Notes);
        let notes: Vec<(u64, u8, i8)> = heard
            .iter()
            .filter_map(|d| match *d {
                Detected::Note {
                    at, midi, cents, ..
                } => Some((at, midi, cents)),
                _ => None,
            })
            .collect();
        assert_eq!(
            notes.iter().map(|n| n.1).collect::<Vec<_>>(),
            truth.iter().map(|t| t.1).collect::<Vec<_>>(),
            "{rate}: {heard:?}"
        );
        let (mut worst, mut worst_cents) = (0.0f32, 0i8);
        for (&(at, midi, cents), &(truth_at, _)) in notes.iter().zip(&truth) {
            let err = ms(at as i64 - truth_at as i64, rate);
            worst = worst.max(err.abs());
            worst_cents = worst_cents.max(cents.abs());
            assert!(err.abs() < 5.0, "{rate}: note {midi} is {err} ms off");
            assert!(
                cents.abs() <= 10,
                "{rate}: note {midi} is {cents} cents off"
            );
        }
        // Detections come in order of time; every note ends, and before the next begins.
        assert!(
            heard.windows(2).all(|w| w[0].at() <= w[1].at()),
            "{heard:?}"
        );
        let offs = heard
            .iter()
            .filter(|d| matches!(d, Detected::NoteOff { .. }))
            .count();
        assert_eq!(offs, truth.len(), "{rate}: {heard:?}");
        eprintln!("notes at {rate}: worst {worst:.2} ms, {worst_cents} cents");
    }
}

/// A legato line: one tone, never stopping, its pitch up two semitones every 300 ms (its phase
/// continuous). One note per step, named right.
#[test]
fn a_stepped_legato_tone_gives_a_note_per_step() {
    for rate in RATES {
        let steps: [u8; 6] = [57, 59, 61, 63, 65, 67];
        let step = (0.3 * rate) as usize;
        let lead = (0.1 * rate) as usize;
        let mut x = vec![0.0f32; lead + steps.len() * step + (0.5 * rate) as usize];
        let mut phase = 0.0f64;
        let fade = (0.005 * rate) as usize;
        for (k, &midi) in steps.iter().enumerate() {
            let hz = hz_of(midi);
            for i in 0..step {
                let n = lead + k * step + i;
                let mut env = 0.3;
                if k == 0 && i < fade {
                    env *= i as f64 / fade as f64;
                }
                if k == steps.len() - 1 && i >= step - fade {
                    env *= (step - i) as f64 / fade as f64;
                }
                let s: f64 = (1..=4).map(|h| (phase * h as f64).sin() / h as f64).sum();
                x[n] = (env * s * 0.6) as f32;
                phase = (phase + TAU * hz / f64::from(rate)) % (TAU * 1_000.0);
            }
        }
        noise(&mut x, 0.0003, 11);
        let heard = analyse(&x, rate, ListenKind::Notes);
        let notes: Vec<(u64, u8)> = heard
            .iter()
            .filter_map(|d| match *d {
                Detected::Note { at, midi, .. } => Some((at, midi)),
                _ => None,
            })
            .collect();
        assert_eq!(
            notes.iter().map(|n| n.1).collect::<Vec<_>>(),
            steps.to_vec(),
            "{rate}: {heard:?}"
        );
        let mut worst = 0.0f32;
        for (k, &(at, _)) in notes.iter().enumerate() {
            let err = ms(at as i64 - (lead + k * step) as i64, rate);
            worst = worst.max(err.abs());
            assert!(err.abs() < 20.0, "{rate}: step {k} is {err} ms off");
        }
        let last = heard.last().copied();
        assert!(
            matches!(last, Some(Detected::NoteOff { midi: 67, .. })),
            "the last step ends: {last:?}"
        );
        eprintln!("legato steps at {rate}: worst {worst:.2} ms");
    }
}

/// A held note, then silence: the note, and its end where the sound stops.
#[test]
fn a_note_then_silence_ends_it() {
    let rate = 48_000.0;
    let (from, to) = ((0.2 * rate) as usize, (0.9 * rate) as usize);
    let mut x = vec![0.0f32; (1.5 * rate) as usize];
    for (i, v) in x[from..to].iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        *v = (0.25 * (TAU * 440.0 * t).sin() + 0.1 * (TAU * 880.0 * t).sin()) as f32;
    }
    let heard = analyse(&x, rate, ListenKind::Notes);
    assert_eq!(heard.len(), 2, "{heard:?}");
    let Detected::Note { at, midi, .. } = heard[0] else {
        panic!("a note first: {heard:?}");
    };
    assert_eq!(midi, 69);
    assert!(ms(at as i64 - from as i64, rate).abs() < 2.0);
    let Detected::NoteOff { at, midi } = heard[1] else {
        panic!("then its end: {heard:?}");
    };
    assert_eq!(midi, 69);
    let err = ms(at as i64 - to as i64, rate);
    assert!(err.abs() < 20.0, "the end is {err} ms off");
    eprintln!("note off {err:.2} ms from the sound's end");
}

/// A calibration's eight clicks, half a second apart from 0.3 s.
fn clicks_sent(rate: f32) -> Vec<u64> {
    (0..8)
        .map(|k| ((0.3 + 0.5 * k as f32) * rate) as u64)
        .collect()
}

/// The click train through a loop: `delay` samples late, coloured (a 150 Hz high-pass, a 6 kHz
/// low-pass), two reflections and noise.
fn loop_back(rate: f32, sent: &[u64], delay: u64, skip: &[usize]) -> Vec<f32> {
    let len = sent.last().copied().unwrap_or(0) as usize + delay as usize + rate as usize;
    let mut dry = vec![0.0f32; len];
    let click_len = (latency::CLICK_MS / 1_000.0 * rate) as usize;
    for (k, &s) in sent.iter().enumerate() {
        if skip.contains(&k) {
            continue;
        }
        let start = (s + delay) as usize;
        for i in 0..click_len {
            dry[start + i] += 0.2 * latency::click(rate, i);
        }
    }
    let mut wet = dry.clone();
    for (ms_late, gain) in [(4.0, -0.45f32), (9.0, 0.25)] {
        let d = (ms_late / 1_000.0 * rate) as usize;
        for i in d..len {
            wet[i] += gain * dry[i - d];
        }
    }
    let one_pole = |hz: f32| (-std::f32::consts::TAU * hz / rate).exp();
    let (hp, lp) = (one_pole(150.0), one_pole(6_000.0));
    let (mut hx, mut hy, mut ly) = (0.0f32, 0.0f32, 0.0f32);
    for v in wet.iter_mut() {
        // y = a(y + x − x₋₁): the high-pass; then the low-pass.
        hy = hp * (hy + *v - hx);
        hx = *v;
        ly = (1.0 - lp) * hy + lp * ly;
        *v = ly;
    }
    noise(&mut wet, 0.0018, 23);
    wet
}

fn clicks_found(x: &[f32], rate: f32) -> Vec<u64> {
    analyse(x, rate, ListenKind::Latency)
        .iter()
        .map(|d| match *d {
            Detected::Click { at } => at,
            other => panic!("only clicks: {other:?}"),
        })
        .collect()
}

/// FR-162: loops of 3, 12, 37.5, 120 and 300 ms measured within a millisecond (the PRD asks 5),
/// at 44.1 and 48 kHz.
#[test]
fn latency_loops_measure_within_a_millisecond() {
    for rate in [44_100.0f32, 48_000.0] {
        let sent = clicks_sent(rate);
        let mut worst = 0.0f32;
        for loop_ms in [3.0f32, 12.0, 37.5, 120.0, 300.0] {
            let delay = (loop_ms / 1_000.0 * rate).round() as u64;
            let x = loop_back(rate, &sent, delay, &[]);
            let found = clicks_found(&x, rate);
            assert_eq!(found.len(), 8, "{rate} {loop_ms}: {found:?}");
            let l = measure(&sent, &found, rate).expect("eight clicks found");
            let err = l.ms - ms(delay as i64, rate);
            worst = worst.max(err.abs());
            assert!(err.abs() < 1.0, "{rate} {loop_ms} ms: measured {l:?}");
            assert_eq!(l.found, 8);
            assert!(l.spread_ms < 1.0, "{l:?}");
        }
        eprintln!("latency at {rate}: worst {worst:.3} ms");
    }
}

/// FR-162: with fewer than six of the eight clicks come back, no latency.
#[test]
fn latency_is_refused_below_six_of_eight() {
    let rate = 48_000.0;
    let sent = clicks_sent(rate);
    let delay = (0.012 * rate) as u64;
    let six = clicks_found(&loop_back(rate, &sent, delay, &[2, 5]), rate);
    assert_eq!(six.len(), 6);
    assert!(measure(&sent, &six, rate).is_some());
    let five = clicks_found(&loop_back(rate, &sent, delay, &[1, 4, 6]), rate);
    assert_eq!(five.len(), 5);
    assert_eq!(measure(&sent, &five, rate), None);
}

/// A steady tone (four harmonics) at `hz` for `secs`, then the tuner's reading.
fn tune(listener: &mut Listener, hz: f64, secs: f32) -> wavelyne_score::listen::tuner::Tuning {
    let rate = listener.rate();
    let n = (secs * rate) as usize;
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (1..=4)
                .map(|h| 0.3 / h as f64 * (TAU * hz * h as f64 * t).sin())
                .sum::<f64>() as f32
        })
        .collect();
    listener.reset();
    listener.feed(&x, &mut |d| panic!("the tuner hands on nothing: {d:?}"));
    listener.tuning().expect("a steady tone has a reading")
}

/// FR-163: steady detuned tones read their note and cents within 2 cents once settled; A4 at
/// 432 shifts the reading; the nearest guitar string.
#[test]
fn the_tuner_settles_within_two_cents() {
    let mut listener = Listener::new(48_000.0, ListenKind::Tuner);
    let mut worst = 0.0f32;
    for (midi, detune) in [
        (69u8, 13.0f32),
        (40, -20.0),
        (28, 7.0),
        (83, -31.0),
        (60, 0.0),
    ] {
        let hz = hz_of(midi) * 2f64.powf(f64::from(detune) / 1_200.0);
        let t = tune(&mut listener, hz, 1.0);
        assert_eq!(t.midi, midi, "{hz} Hz: {t:?}");
        worst = worst.max((t.cents - detune).abs());
        assert!((t.cents - detune).abs() < 2.0, "{hz} Hz: {t:?}");
        assert!(t.clarity > 200);
        assert_eq!(t.string, None);
    }
    eprintln!("tuner: worst {worst:.3} cents");
    // A4 at 432: 440 Hz is an A, 31.8 cents sharp.
    listener.set_a4(432.0);
    let t = tune(&mut listener, 440.0, 1.0);
    assert_eq!(t.midi, 69);
    assert!((t.cents - 31.77).abs() < 2.0, "{t:?}");
    listener.set_a4(440.0);
    // A guitar's A string 30 cents flat; a bass's E string in tune.
    listener.set_strings(Some(Strings::Guitar));
    let t = tune(&mut listener, 110.0 * 2f64.powf(-30.0 / 1_200.0), 1.0);
    let s = t.string.expect("a string is named");
    assert_eq!((s.index, s.midi), (1, 45));
    assert!((s.cents + 30.0).abs() < 2.0, "{s:?}");
    listener.set_strings(Some(Strings::Bass));
    let s = tune(&mut listener, 41.203, 1.0).string.unwrap();
    assert_eq!((s.index, s.midi), (0, 28));
    assert!(s.cents.abs() < 2.0, "{s:?}");
}

/// FR-158: the same input in blocks of 1, 64, 511 and 2048 samples is heard the same, for every
/// kind that hands detections on.
#[test]
fn any_block_size_hears_the_same() {
    let rate = 48_000.0;
    let (notes, _) = melody(rate);
    let sent = clicks_sent(rate);
    let clicks = loop_back(rate, &sent, 1_800, &[]);
    for (kind, x) in [
        (ListenKind::Notes, &notes),
        (ListenKind::Sung, &notes),
        (ListenKind::Onsets, &notes),
        (ListenKind::Latency, &clicks),
    ] {
        let whole = analyse(x, rate, kind);
        assert!(!whole.is_empty(), "{kind:?} hears something");
        for block in [1, 64, 511, 2048] {
            let mut listener = Listener::new(rate, kind);
            let mut heard = Vec::new();
            for chunk in x.chunks(block) {
                listener.feed(chunk, &mut |d| heard.push(d));
            }
            assert_eq!(heard, whole, "{kind:?} in blocks of {block}");
            assert_eq!(listener.seen(), x.len() as u64);
        }
    }
}

/// A reset forgets what was heard: the same input again is heard the same, from 0.
#[test]
fn a_reset_starts_again() {
    let rate = 48_000.0;
    let (x, _) = melody(rate);
    let mut listener = Listener::new(rate, ListenKind::Notes);
    let mut first = Vec::new();
    listener.feed(&x, &mut |d| first.push(d));
    listener.reset();
    assert_eq!(listener.seen(), 0);
    let mut again = Vec::new();
    listener.feed(&x, &mut |d| again.push(d));
    assert_eq!(first, again);
    // A change of kind lets go too.
    listener.set_kind(ListenKind::Onsets);
    let mut onsets = Vec::new();
    listener.feed(&x, &mut |d| onsets.push(d));
    assert_eq!(onsets, analyse(&x, rate, ListenKind::Onsets));
}
