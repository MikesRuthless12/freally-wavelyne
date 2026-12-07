//! The corpus gates (roadmap TASK-045, TASK-046, TASK-049): Tune held to the
//! sung corpus — the synthetic phrases (`wavelyne_tune::corpus`) and every
//! recording of the owner's own in `tests/corpus/tune/` (its README says how
//! one is added).
//!
//! - **No octave errors** (FR-040): every voiced reading inside a note is
//!   within six semitones of what was sung — and most of each note is read
//!   voiced, so a detector that hears nothing cannot pass.
//! - **±5 cents** (FR-041): a steady note, tuned at retune 0, is read back on
//!   its note.
//! - ⛔ **Auto Key** (FR-043) was taken out on 2026-12-05: no key named from audio.

use std::path::PathBuf;

use serde::Deserialize;
use wavelyne_tune::corpus::{self, Sung};
use wavelyne_tune::correct::Settings;
use wavelyne_tune::detect::{hz_to_midi, Detector};
use wavelyne_tune::{KeyMode, Mode, Tuner};

const RATE: f32 = 48_000.0;

/// A recording of the owner's, and what is sung in it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sidecar {
    /// Each note: its MIDI number and its span, in seconds.
    notes: Vec<SungNote>,
    /// The song's key, if it has one. ⚠ Read by nothing since Auto Key was taken out (2026-12-05: no
    /// key named from audio); kept so the recordings' sidecars still parse.
    #[serde(default)]
    #[allow(dead_code)]
    key: Option<SungKey>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SungNote {
    midi: f32,
    from: f32,
    to: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct SungKey {
    tonic: u8,
    minor: bool,
}

/// One phrase to hold Tune to: its audio, its rate, and its notes — each a
/// span in samples, the note meant, and (for the synthetic ones) the pitch
/// sung at every sample.
struct Take {
    name: String,
    audio: Vec<f32>,
    rate: f32,
    notes: Vec<(usize, usize, f32)>,
    hz: Option<Vec<f32>>,
}

/// The owner's recordings: every `.wav` in `tests/corpus/tune/` with its
/// `.json` beside it.
fn recordings() -> Vec<Take> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/corpus/tune");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut wavs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")))
        .collect();
    wavs.sort();
    wavs.into_iter()
        .map(|wav| {
            let side = wav.with_extension("json");
            let text = std::fs::read_to_string(&side)
                .unwrap_or_else(|e| panic!("{}: its sidecar: {e}", wav.display()));
            let sidecar: Sidecar =
                serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", side.display()));
            let audio = freally_extract::decode::decode_file(&wav)
                .unwrap_or_else(|e| panic!("{}: {e}", wav.display()));
            let rate = audio.sample_rate as f32;
            Take {
                name: wav.display().to_string(),
                notes: sidecar
                    .notes
                    .iter()
                    .map(|n| ((n.from * rate) as usize, (n.to * rate) as usize, n.midi))
                    .collect(),
                audio: audio.samples,
                rate,
                hz: None,
            }
        })
        .collect()
}

fn synthetic(i: usize, phrase: &corpus::Phrase) -> Take {
    let Sung { audio, hz, notes } = corpus::sing(phrase, RATE);
    Take {
        name: format!("synthetic phrase {i}"),
        audio,
        rate: RATE,
        notes,
        hz: Some(hz),
    }
}

/// Every phrase: the twenty synthetic ones and the owner's.
fn takes() -> Vec<Take> {
    let mut all: Vec<Take> = corpus::phrases()
        .iter()
        .enumerate()
        .map(|(i, p)| synthetic(i, p))
        .collect();
    all.extend(recordings());
    all
}

/// ⛔ FR-040: no octave errors on the corpus — and most of each note heard.
#[test]
fn no_octave_errors_on_the_corpus() {
    for take in takes() {
        let mut d = Detector::new(take.rate, Mode::Mix.hop(take.rate));
        let (mut inside, mut voiced) = (0, 0);
        for f in take.audio.iter().filter_map(|&x| d.push(x)) {
            let at = f.at as usize;
            // inside a note, past its first 100 ms (the onset, the scoop)
            let Some(&(_, _, meant)) = take.notes.iter().find(|(from, to, _)| {
                at >= from + (0.1 * take.rate) as usize && at + (0.03 * take.rate) as usize <= *to
            }) else {
                continue;
            };
            inside += 1;
            let Some(read) = f.voiced_midi(take.rate) else {
                continue;
            };
            voiced += 1;
            let sung = take
                .hz
                .as_ref()
                .map_or(meant, |hz| hz_to_midi(hz[at.min(hz.len() - 1)]));
            assert!(
                (read - sung).abs() < 6.0,
                "{}: at {:.3} s read MIDI {read:.2}, sung {sung:.2}",
                take.name,
                at as f32 / take.rate
            );
            if take.hz.is_some() {
                assert!(
                    (read - sung).abs() < 0.25,
                    "{}: at {:.3} s read {read:.2}, sung {sung:.2}",
                    take.name,
                    at as f32 / take.rate
                );
            }
        }
        assert!(
            voiced as f32 >= 0.9 * inside as f32,
            "{}: only {voiced} of {inside} readings inside notes were voiced",
            take.name
        );
    }
}

/// ⛔ FR-041: a steady note tuned at retune 0 lands within ±5 cents of its
/// note. The phrases without vibrato, each note sung up to 25 cents off, tuned
/// chromatic; the output read back in each note's steady middle.
#[test]
fn steady_notes_land_within_five_cents() {
    let phrases: Vec<corpus::Phrase> = corpus::phrases()
        .into_iter()
        .filter(|p| p.vibrato == 0.0 && !p.slide)
        .collect();
    assert!(phrases.len() >= 4);
    let mut checked = 0;
    for (i, phrase) in phrases.iter().enumerate() {
        let sung = corpus::sing(phrase, RATE);
        let mut t = Tuner::new(RATE, Mode::Mix);
        t.set_key(KeyMode::Chromatic);
        t.set_settings(Settings {
            retune_ms: 0.0,
            humanize: 0.0,
            flex: 0.0,
        });
        let mut out = sung.audio.clone();
        for chunk in out.chunks_mut(256) {
            t.process(&mut [chunk]);
        }
        let latency = t.latency();
        let mut d = Detector::new(RATE, Mode::Mix.hop(RATE));
        for f in out.iter().filter_map(|&x| d.push(x)) {
            let at = f.at as usize;
            let Some(at) = at.checked_sub(latency) else {
                continue;
            };
            // the steady middle: past the scoop and the reading's window,
            // clear of the release
            let Some(&(_, _, meant)) = sung.notes.iter().find(|(from, to, _)| {
                at >= from + (0.15 * RATE) as usize && at + (0.08 * RATE) as usize <= *to
            }) else {
                continue;
            };
            let Some(read) = f.voiced_midi(RATE) else {
                panic!("phrase {i}: unvoiced at {:.3} s", at as f32 / RATE);
            };
            let cents = 100.0 * (read - meant);
            assert!(
                cents.abs() <= 5.0,
                "phrase {i}: at {:.3} s {cents:.2} cents off MIDI {meant}",
                at as f32 / RATE
            );
            checked += 1;
        }
    }
    assert!(checked > 200, "only {checked} readings checked");
}

// ⛔ `auto_key_settles_on_the_right_notes_within_four_seconds` was here: Auto Key was taken out
// on 2026-12-05 (no key named from audio, US 10,283,101 B2; `wavelyne_tune::key` says why).
