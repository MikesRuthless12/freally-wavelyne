//! The listening fixtures' promises (PRD FR-166): every fixture renders the
//! same bytes twice and passes its checks (its peak in range, no NaN, no DC,
//! its truth inside it); each family holds what it promises; the steady
//! pitches sound where their truth says, within a cent; the truth scales
//! exactly with the rate; and the building blocks play what they are given.

// ⚠ **`allow-expect-in-tests` is on** (see `clippy.toml`), and clippy applies it
// to `#[test]` bodies only — it cannot see that the render helpers below have
// no other caller. The policy is already "expect is fine in a test"; this says
// so where the lint can read it.
#![allow(clippy::expect_used)]

use std::f64::consts::TAU;
use std::sync::OnceLock;

use wavelyne_listensynth::{
    checks, fixture, names, piano, studio_hit, studio_sounds, voice, wav, Fixture, Truth,
    TruthNote, RATE, STUDIO_LAYERS, STUDIO_ROBINS,
};

// ⚠ The workspace denies `unused_crate_dependencies`, and a test binary links
// every dependency of its package: these are the library's and the binary's.
use libm as _;
use wavelyne_drumsynth as _;
use serde as _;
use sha2 as _;
use toml as _;

/// Every fixture at `rate`, side by side.
fn all_at(rate: f32) -> Vec<Fixture> {
    std::thread::scope(|s| {
        let handles: Vec<_> = names()
            .iter()
            .map(|n| s.spawn(move || fixture(n, rate).unwrap_or_else(|| panic!("{n}: no render"))))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a render panicked"))
            .collect()
    })
}

/// Every fixture at 48 kHz, rendered once for all the tests here.
fn rendered() -> &'static [Fixture] {
    static ALL: OnceLock<Vec<Fixture>> = OnceLock::new();
    ALL.get_or_init(|| all_at(RATE as f32))
}

fn get(name: &str) -> &'static Fixture {
    rendered()
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no fixture {name}"))
}

/// A MIDI note (fractional for cents) in hertz.
fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// The power of `x` at `hz`: Goertzel's single-bin DFT, at any frequency.
fn power(x: &[f64], hz: f64, rate: f64) -> f64 {
    let c = 2.0 * (TAU * hz / rate).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &v in x {
        let s = v + c * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    s1 * s1 + s2 * s2 - c * s1 * s2
}

/// Where the power of `x` (Hann-windowed) peaks within ±`range` cents of
/// `hz`: in cents from `hz`, to a hundredth of a cent.
fn peak_cents(x: &[f32], hz: f64, rate: f64, range: f64) -> f64 {
    let n = x.len();
    let windowed: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, s)| f64::from(*s) * (0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos()))
        .collect();
    let at = |c: f64| power(&windowed, hz * 2f64.powf(c / 1200.0), rate);
    let best = |from: f64, to: f64, step: f64| {
        let steps = ((to - from) / step).round() as i64;
        (0..=steps)
            .map(|k| from + k as f64 * step)
            .max_by(|a, b| at(*a).total_cmp(&at(*b)))
            .expect("a step")
    };
    let coarse = best(-range, range, 1.0);
    best(coarse - 1.0, coarse + 1.0, 0.01)
}

/// The power-weighted centre of `x`'s spectrum (Hann-windowed) within
/// ±`range` cents of `hz`, in cents from `hz`: a vibrato note's mean pitch
/// (its sidebands, as loud as its carrier when the vibrato is wide, balance
/// around it), where [`peak_cents`] may land on a sideband.
fn centre_cents(x: &[f32], hz: f64, rate: f64, range: f64) -> f64 {
    let n = x.len();
    let windowed: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, s)| f64::from(*s) * (0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos()))
        .collect();
    let steps = (2.0 * range) as i64;
    let powers: Vec<(f64, f64)> = (0..=steps)
        .map(|k| {
            let c = -range + k as f64;
            (c, power(&windowed, hz * 2f64.powf(c / 1200.0), rate))
        })
        .collect();
    let most = powers.iter().fold(0.0f64, |m, p| m.max(p.1));
    let (sum, weight) = powers
        .iter()
        .filter(|p| p.1 >= 0.05 * most)
        .fold((0.0, 0.0), |(s, w), (c, p)| (s + c * p, w + p));
    sum / weight
}

/// The samples of `f` from `from` to `to` seconds into note `n`'s span (a
/// negative `to` counts back from its end).
fn inside<'a>(f: &'a Fixture, n: &TruthNote, from: f64, to: f64) -> &'a [f32] {
    let rate = f64::from(f.rate);
    let a = n.start as usize + (from * rate) as usize;
    let b = (n.end as i64 + (to * rate) as i64) as usize;
    &f.samples[a..b]
}

#[test]
fn every_fixture_renders_the_same_bytes_twice() {
    let again = all_at(RATE as f32);
    for (a, b) in rendered().iter().zip(&again) {
        assert_eq!(a.truth, b.truth, "{}: the truth differs", a.name);
        assert!(
            a.samples
                .iter()
                .map(|s| s.to_bits())
                .eq(b.samples.iter().map(|s| s.to_bits())),
            "{}: the samples differ",
            a.name
        );
        assert_eq!(wav(a), wav(b), "{}: the WAV differs", a.name);
    }
}

#[test]
fn every_fixture_passes_its_checks() {
    assert_eq!(rendered().len(), 15);
    let problems: Vec<String> = rendered().iter().flat_map(checks).collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

/// ⛔ **Every fixture is the bytes `recipes/manifest.json` names** — the
/// manifest regenerated by the `listensynth` binary itself and compared whole
/// (each WAV's size, peak, length and SHA-256). The `kit-strokes` fixture is
/// the Studio kit's own strokes, so this holds `wavelyne-drumsynth` too.
///
/// ▶ Written in Phase M1 (TASK-318) when the crate came from Freally Handscore:
/// there, the `listen:check` script gate held this promise on both CI legs, and
/// the script did not come with the crate. Run through the binary rather than
/// re-formatted here, so the manifest a person regenerates and the one this
/// test reads cannot be two different texts.
#[test]
fn every_fixture_is_the_bytes_its_manifest_names() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_listensynth"))
        .args(["manifest", "--jobs", "4"])
        .output()
        .expect("the listensynth binary runs");
    assert!(
        out.status.success(),
        "listensynth manifest failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8(out.stdout).expect("the manifest is UTF-8");
    // ⚠ Line endings normalised on both sides, so a `core.autocrlf` checkout
    // does not read as a changed fixture.
    let committed = include_str!("../recipes/manifest.json").replace("\r\n", "\n");
    assert!(
        printed.replace("\r\n", "\n").trim_end() == committed.trim_end(),
        "the rendered fixtures are not recipes/manifest.json: regenerate it with \
         `listensynth manifest` and commit it with the change that moved them"
    );
}

#[test]
fn the_checks_catch_a_broken_fixture() {
    let mut f = get("bass-line").clone();
    assert!(checks(&f).is_empty());
    let len = f.samples.len() as u64;
    f.samples[10] = f32::NAN;
    f.truth.notes[0].end = len + 1;
    f.truth.syllables.push(len);
    let found = checks(&f);
    assert!(found.iter().any(|p| p.contains("not finite")), "{found:?}");
    assert!(found.iter().any(|p| p.contains("note 28")), "{found:?}");
    assert!(found.iter().any(|p| p.contains("syllable")), "{found:?}");
    // Loud, and lifted off zero.
    let mut f = get("bass-line").clone();
    for s in &mut f.samples {
        *s = 0.5 * *s + 0.01;
    }
    let found = checks(&f);
    assert!(found.iter().any(|p| p.contains("DC")), "{found:?}");
    let mut f = get("bass-line").clone();
    for s in &mut f.samples {
        *s *= 0.1;
    }
    assert!(checks(&f).iter().any(|p| p.contains("peak")));
    // A sound in the first half second, where the floor is measured.
    let mut f = get("bass-line").clone();
    f.samples[12_000] = 0.4;
    let found = checks(&f);
    assert!(
        found.iter().any(|p| p.contains("first half second")),
        "{found:?}"
    );
}

#[test]
fn an_unknown_fixture_or_rate_renders_nothing() {
    assert!(fixture("sine-sweeps", 48_000.0).is_none());
    assert!(fixture("sung-scale-alto", 48_000.0).is_none());
    assert!(fixture("loopback-click", 48_000.0).is_none());
    assert!(fixture("sine-sweep", 44_100.5).is_none());
    assert!(fixture("sine-sweep", 8_000.0).is_none());
}

/// Each note of `t` starts after the one before it ends (a single line).
fn one_line(t: &Truth) -> bool {
    t.notes.windows(2).all(|w| w[0].end <= w[1].start)
}

#[test]
fn every_family_holds_what_it_promises() {
    let ms = |x: f64| (x * 48.0).round() as u64;

    let sweep = get("sine-sweep");
    let s = sweep.truth.sweep.as_ref().expect("a sweep");
    assert_eq!((s.from_hz, s.to_hz), (40.0, 2000.0));
    assert!((s.hz_at(s.end) - 2000.0).abs() < 1e-9 && (s.hz_at(s.start) - 40.0).abs() < 1e-9);
    let tones: Vec<(u8, f32)> = sweep
        .truth
        .notes
        .iter()
        .map(|n| (n.midi, n.cents))
        .collect();
    assert_eq!(
        tones,
        [
            (45, 0.0),
            (60, -15.0),
            (76, 23.0),
            (35, -30.0),
            (54, 8.0),
            (91, 40.0),
            (39, -40.0),
            (69, 0.0)
        ]
    );

    for (name, low, high) in [("sung-scale-female", 57, 69), ("sung-scale-male", 45, 57)] {
        let t = &get(name).truth;
        assert_eq!(t.notes.len(), 15, "{name}");
        assert!(one_line(t), "{name}: the notes overlap");
        let pitches: Vec<u8> = t.notes.iter().map(|n| n.midi).collect();
        assert_eq!(
            (pitches[0], pitches[7], pitches[14]),
            (low, high, low),
            "{name}"
        );
        // Legato notes glide: the steady pitch ends before the next note starts.
        assert!(
            t.notes
                .windows(2)
                .all(|w| w[1].start - w[0].end >= ms(40.0)),
            "{name}"
        );
    }

    let bass = &get("bass-line").truth;
    assert_eq!(bass.notes.len(), 16);
    assert!(one_line(bass));
    assert!(bass.notes.iter().all(|n| (28..=43).contains(&n.midi)));
    assert!(bass.notes.iter().any(|n| n.midi == 28) && bass.notes.iter().any(|n| n.midi == 43));

    let piano = &get("piano-melody").truth;
    let mut by_start = std::collections::BTreeMap::<u64, usize>::new();
    for n in &piano.notes {
        *by_start.entry(n.start).or_default() += 1;
    }
    let sizes: Vec<usize> = by_start.values().copied().collect();
    assert_eq!(
        sizes.iter().filter(|&&k| k == 1).count(),
        16,
        "single notes"
    );
    assert_eq!(
        sizes.iter().filter(|&&k| k == 2).count(),
        2,
        "two-note chords"
    );
    assert_eq!(
        sizes.iter().filter(|&&k| k == 3).count(),
        4,
        "three-note chords"
    );
    let chords: Vec<(u8, &str)> = piano
        .chords
        .iter()
        .map(|c| (c.root, c.quality.as_str()))
        .collect();
    assert_eq!(
        chords,
        [(0, "5"), (0, "maj"), (9, "min"), (7, "maj"), (5, "maj")]
    );

    let guitar = &get("guitar-chords").truth;
    let qualities: std::collections::BTreeSet<&str> =
        guitar.chords.iter().map(|c| c.quality.as_str()).collect();
    for q in ["maj", "min", "7", "maj7", "m7", "dim", "aug", "sus4", "5"] {
        assert!(qualities.contains(q), "no {q} chord");
    }
    for c in &guitar.chords {
        // Each strum: its strings 8 to 15 ms apart, the first on the chord's `at`.
        let mut starts: Vec<u64> = guitar
            .notes
            .iter()
            .filter(|n| n.start >= c.at && n.start < c.at + ms(100.0))
            .map(|n| n.start)
            .collect();
        starts.sort_unstable();
        assert_eq!(starts.len(), c.pitches.len(), "strum at {}", c.at);
        assert_eq!(starts[0], c.at);
        assert!(
            starts
                .windows(2)
                .all(|w| (ms(8.0) - 1..=ms(15.0) + 1).contains(&(w[1] - w[0]))),
            "strum at {}: {starts:?}",
            c.at
        );
    }

    let kit = &get("kit-strokes").truth;
    let count =
        |f: fn(&&wavelyne_listensynth::TruthStroke) -> bool| kit.strokes.iter().filter(f).count();
    assert!(count(|s| s.kick && !s.hat) > 0, "a kick alone");
    assert!(count(|s| s.kick && s.hat) > 0, "kick and hat together");
    assert!(count(|s| s.snare && !s.hat) > 0, "a snare alone");
    assert!(count(|s| s.hat && !s.kick && !s.snare) > 0, "a hat alone");
    assert_eq!(count(|s| s.other), 1, "one tom stroke");
    assert!(kit
        .strokes
        .windows(2)
        .all(|w| w[1].at - w[0].at >= ms(140.0)));

    for (name, tempo) in [
        ("syllables-70", 70.0),
        ("syllables-90", 90.0),
        ("syllables-110", 110.0),
    ] {
        let t = &get(name).truth;
        assert!(
            t.syllables.len() >= 28,
            "{name}: {} syllables",
            t.syllables.len()
        );
        assert_eq!(t.syllables.len(), t.slots.len());
        let sixteenth = 60.0 / tempo / 4.0 * 48_000.0;
        let offsets: Vec<i64> = t
            .syllables
            .iter()
            .zip(&t.slots)
            .map(|(s, slot)| *s as i64 - *slot as i64)
            .collect();
        assert!(
            offsets.iter().all(|o| o.abs() <= 1_440),
            "{name}: an offset over 30 ms"
        );
        assert!(
            offsets.iter().any(|o| *o < -480) && offsets.iter().any(|o| *o > 480),
            "{name}"
        );
        // The slots are on the sixteenths.
        for w in t.slots.windows(2) {
            let steps = (w[1] - w[0]) as f64 / sixteenth;
            assert!(
                (steps - steps.round()).abs() < 1e-3,
                "{name}: a slot off the grid"
            );
        }
    }

    for (name, latency) in [
        ("loopback-click-3ms", 3.0),
        ("loopback-click-12ms", 12.0),
        ("loopback-click-37.5ms", 37.5),
        ("loopback-click-120ms", 120.0),
        ("loopback-click-300ms", 300.0),
    ] {
        let t = &get(name).truth;
        assert_eq!(t.clicks_sent.len(), 8, "{name}");
        assert_eq!(t.latency_samples, Some(ms(latency)), "{name}");
    }
}

#[test]
fn the_sweeps_tones_sound_within_a_cent_of_their_truth() {
    let f = get("sine-sweep");
    for n in &f.truth.notes {
        let x = inside(f, n, 0.05, -0.05);
        let off = peak_cents(
            x,
            hz(f64::from(n.midi) + f64::from(n.cents) / 100.0),
            48_000.0,
            50.0,
        );
        assert!(
            off.abs() <= 1.0,
            "{} {:+} cents: {off:+.2} cents off",
            n.midi,
            n.cents
        );
    }
}

#[test]
fn the_bass_lines_first_partials_sound_within_a_cent_of_their_notes() {
    let f = get("bass-line");
    for n in &f.truth.notes {
        let x = inside(f, n, 0.06, -0.005);
        let off = peak_cents(x, hz(f64::from(n.midi)), 48_000.0, 50.0);
        assert!(off.abs() <= 1.0, "{}: {off:+.2} cents off", n.midi);
    }
}

#[test]
fn the_sung_notes_centre_within_ten_cents_of_their_notes() {
    for name in ["sung-scale-female", "sung-scale-male"] {
        let f = get(name);
        for n in &f.truth.notes {
            let x = inside(f, n, 0.0, 0.0);
            let off = centre_cents(x, hz(f64::from(n.midi)), 48_000.0, 150.0);
            assert!(off.abs() <= 10.0, "{name} {}: {off:+.2} cents off", n.midi);
        }
    }
}

#[test]
fn the_truth_scales_exactly_with_the_rate() {
    for rate in [44_100u64, 96_000] {
        // Exactly: × rate / 48 000, rounded half up, in integers.
        let s = |x: u64| (x * rate + 24_000) / 48_000;
        for (a, b) in rendered().iter().zip(all_at(rate as f32)) {
            let what = format!("{} at {rate}", a.name);
            assert_eq!(b.samples.len() as u64, s(a.samples.len() as u64), "{what}");
            let (ta, tb) = (&a.truth, &b.truth);
            let notes = |t: &Truth| {
                t.notes
                    .iter()
                    .map(|n| (n.start, n.end, n.midi))
                    .collect::<Vec<_>>()
            };
            let want: Vec<_> = notes(ta).iter().map(|&(x, y, m)| (s(x), s(y), m)).collect();
            assert_eq!(notes(tb), want, "{what}: notes");
            let at = |v: &[u64]| v.iter().map(|&x| s(x)).collect::<Vec<_>>();
            let chords = |t: &Truth| t.chords.iter().map(|c| c.at).collect::<Vec<_>>();
            assert_eq!(chords(tb), at(&chords(ta)), "{what}: chords");
            let strokes = |t: &Truth| t.strokes.iter().map(|c| c.at).collect::<Vec<_>>();
            assert_eq!(strokes(tb), at(&strokes(ta)), "{what}: strokes");
            assert_eq!(tb.syllables, at(&ta.syllables), "{what}: syllables");
            assert_eq!(tb.slots, at(&ta.slots), "{what}: slots");
            assert_eq!(tb.clicks_sent, at(&ta.clicks_sent), "{what}: clicks");
            assert_eq!(
                tb.latency_samples,
                ta.latency_samples.map(s),
                "{what}: latency"
            );
            let sweep = |t: &Truth| t.sweep.as_ref().map(|w| (w.start, w.end));
            assert_eq!(
                sweep(tb),
                sweep(ta).map(|(x, y)| (s(x), s(y))),
                "{what}: sweep"
            );
            assert!(checks(&b).is_empty(), "{:?}", checks(&b));
        }
    }
}

#[test]
fn the_building_blocks_play_what_they_are_given() {
    let keys = [
        (24_000, 48_000, 69, 90),
        (96_000, 24_000, 60, 70),
        (96_000, 24_000, 64, 70),
    ];
    for mic in [false, true] {
        let x = piano(&keys, 48_000.0, mic, 7);
        assert_eq!(x, piano(&keys, 48_000.0, mic, 7), "the same twice");
        assert_eq!(x.len(), 120_000 + 48_000, "a second after the last release");
        assert!(x.iter().all(|s| s.is_finite()));
        let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.25..0.6).contains(&peak), "peak {peak}");
        // A4's first partial is 440 Hz (its unisons around it).
        let off = peak_cents(&x[28_800..62_400], 440.0, 48_000.0, 50.0);
        assert!(off.abs() <= 1.0, "mic {mic}: {off:+.2} cents off");
    }
    assert_ne!(
        piano(&keys, 48_000.0, true, 7),
        piano(&keys, 48_000.0, true, 8)
    );

    // Sung: one long note each way, and a legato pair.
    for (midi, len) in [(64u8, 48_000u64), (48, 48_000)] {
        let x = voice(&[(24_000, len, midi)], 48_000.0, 3);
        assert_eq!(x, voice(&[(24_000, len, midi)], 48_000.0, 3));
        let sung = &x[24_000 + 9_600..24_000 + len as usize];
        let off = centre_cents(sung, hz(f64::from(midi)), 48_000.0, 150.0);
        assert!(off.abs() <= 10.0, "{midi}: {off:+.2} cents off");
    }
    let x = voice(&[(24_000, 24_000, 57), (48_000, 24_000, 59)], 44_100.0, 3);
    assert!(x.len() >= 72_000 && x.iter().all(|s| s.is_finite()));
}

/// One Studio hit alone (the kit tests' every sound, layer and round robin): the same bytes
/// twice, its noise floor alone for half a second (20 dB under it, as every fixture's), its
/// arrival after that; an unknown sound, layer or robin renders nothing.
#[test]
fn a_studio_hit_is_heard_alone() {
    let sounds = studio_sounds();
    assert!(sounds.contains(&"kick") && sounds.contains(&"hat_closed") && sounds.len() > 20);
    for rate in [48_000.0, 44_100.0] {
        let (x, at) = studio_hit("snare", STUDIO_LAYERS - 1, STUDIO_ROBINS - 1, rate)
            .expect("the Studio kit's snare");
        assert_eq!(Some((x.clone(), at)), studio_hit("snare", 2, 1, rate));
        assert!(x.iter().all(|s| s.is_finite()));
        let half = (rate / 2.0) as usize;
        assert!(at as usize >= half && (at as usize) < x.len(), "{at}");
        let lead = x[..half].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(
            peak > 0.05 && peak < 1.0 && lead < peak / 10.0,
            "{peak} {lead}"
        );
    }
    assert!(studio_hit("gong", 0, 0, 48_000.0).is_none());
    assert!(studio_hit("kick", STUDIO_LAYERS, 0, 48_000.0).is_none());
    assert!(studio_hit("kick", 0, STUDIO_ROBINS, 48_000.0).is_none());
}
