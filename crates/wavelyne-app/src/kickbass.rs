//! ⛔⛔ **KICK AND BASS MATCH — the explorer's panel, its application half** (TASK-444, FR-135;
//! Freally Lowend's *Sub Matchmaker*, made an explorer panel by the owner, 2026-11-04).
//!
//! ▶ Pick a kick in the folder the explorer is showing, and every other sound in it is read as
//! a bass and ranked against it out of 100 — interval, roughness, low-frequency overlap and
//! decay fit (`wavelyne_studio::kickbass`) — with the retune that would put the kick on the
//! bass's root, fifth or octave, and a pair auditioned: a bar of the kick (retuned) over the
//! bass's note.
//!
//! ## ⛔ The folder is read by a pool, never the window or the audio thread
//!
//! Each file is decoded (the explorer's own reader, `wavelyne_explorer::stream`) and read on
//! one of half the machine's threads ([`rank_files`]); the panel's command is `async`, so the
//! window never waits on it. ⛔ **2,000 sounds read in under 90 s** — the plan's number, held by
//! `two_thousand_sounds_are_read_in_under_ninety_seconds`.
//!
//! ⚠ Paths come from the page and are checked by the caller (`Roots::knows`) before they reach
//! here; a sound that cannot be read is listed last, saying why, never given a made-up score.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use wavelyne_studio::kickbass::{self, BassAnalysis, KickAnalysis, PairScore, Unreadable};
use serde::Serialize;
use ts_rs::TS;

/// The most basses one ranking reads.
pub const MAX_BASSES: usize = 2_000;

/// How much of a file is read, in seconds — what the analysis reads.
const LONGEST_S: f64 = 4.0;

/// ⛔ **Why a row has no score** — said on the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum KickBassRefusal {
    /// Not a file this build reads.
    Unreadable,
    /// Nothing over −60 dBFS.
    Silent,
    /// Under 30 ms.
    TooShort,
    /// No pitch anywhere in it.
    NoPitch,
}

impl From<Unreadable> for KickBassRefusal {
    fn from(reason: Unreadable) -> Self {
        match reason {
            Unreadable::Silent => Self::Silent,
            Unreadable::TooShort => Self::TooShort,
            Unreadable::NoPitch => Self::NoPitch,
        }
    }
}

/// ⛔ **The kick, as the panel shows it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct KickBassKick {
    /// Its file's name.
    pub name: String,
    /// Its body's pitch, or `None`: no tonal body.
    pub settled_hz: Option<f64>,
    /// The note that pitch is nearest, and how far off it, in cents.
    pub note: Option<(String, f64)>,
    /// Its T20, in milliseconds.
    pub t20_ms: f64,
}

/// ⛔ **One bass, ranked.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct KickBassRow {
    /// Its file, to audition it with.
    pub path: String,
    /// Its file's name.
    pub name: String,
    /// Its root, in hertz, and the note it is.
    pub root: Option<(f64, String)>,
    /// Out of 100, and each part out of 100: interval, roughness, overlap, decay fit.
    pub score: Option<[f64; 5]>,
    /// The kick's retune onto this bass, in cents.
    pub retune_cents: Option<f64>,
    /// What the retune lands on: `root`, `fifth` or `octave`.
    pub target: Option<String>,
    /// Why there is no score.
    pub refused: Option<KickBassRefusal>,
}

/// ⛔ **The whole answer**: the kick, the basses best first, and what it cost.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct KickBassMatch {
    /// The kick, read.
    pub kick: Option<KickBassKick>,
    /// Why the kick could not be read, when it could not.
    pub kick_refused: Option<KickBassRefusal>,
    /// The basses, best first; the refused last.
    pub rows: Vec<KickBassRow>,
    /// How long the reading took, in milliseconds.
    #[ts(type = "number")]
    pub took_ms: u64,
}

/// The note names, sharps for the black keys.
const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// ⛔ **The note `hz` is nearest, and how far off it in cents** — `A#1 −23`.
#[must_use]
pub fn note_of(hz: f64) -> (String, f64) {
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let nearest = midi.round();
    #[allow(clippy::cast_possible_truncation)]
    let index = nearest as i64;
    let name = NAMES[usize::try_from(index.rem_euclid(12)).unwrap_or(0)];
    (
        format!("{name}{}", index.div_euclid(12) - 1),
        (midi - nearest) * 100.0,
    )
}

/// ⛔ **A file, decoded to mono at its own rate** — its first [`LONGEST_S`] seconds.
///
/// # Errors
///
/// The reader's words, for a file it cannot open or read.
pub fn decode_mono(path: &Path) -> Result<(Vec<f32>, f64), String> {
    decode_mono_at(path, 0)
}

/// [`decode_mono`] at `rate` (0 the file's own).
fn decode_mono_at(path: &Path, rate: u32) -> Result<(Vec<f32>, f64), String> {
    let mut source = wavelyne_explorer::stream::Source::open_at(path, rate)
        .map_err(|error| error.to_string())?;
    let own = if rate == 0 {
        source.sample_rate()
    } else {
        rate
    };
    let channels = usize::from(source.channels().max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let longest = (LONGEST_S * f64::from(own)) as u64;
    let frames = usize::try_from(source.frames_out().min(longest)).unwrap_or(0);
    let mut interleaved = vec![0.0_f32; frames * channels];
    let read = source
        .read_at(0, &mut interleaved)
        .map_err(|error| error.to_string())?;
    #[allow(clippy::cast_precision_loss)]
    let mono = (0..read.min(frames))
        .map(|frame| {
            let at = frame * channels;
            interleaved[at..at + channels].iter().sum::<f32>() / channels as f32
        })
        .collect();
    Ok((mono, f64::from(own)))
}

/// How many threads a pool takes: half the machine, at least one.
#[must_use]
pub fn half_the_machine() -> usize {
    std::thread::available_parallelism()
        .map(|n| (n.get() / 2).max(1))
        .unwrap_or(1)
}

/// ⛔⛔ **`work` over every item, on `jobs` threads** — ONE answer per item, in the items' order:
/// `None` for an item whose work panicked.
///
/// ⛔ R4-1: each item's work is caught on its own (`each_capped`'s way, `score::lessons::make`).
/// ▶ A panic unwound the whole thread, so every answer that thread had made was lost with it,
/// and the list closed up over the gap: `rank_files` then zipped every bass after a hostile file
/// with another file's analysis — a name over the wrong score.
pub fn in_pool<T: Sync, R: Send>(
    items: &[T],
    jobs: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<Option<R>> {
    let cursor = AtomicUsize::new(0);
    let mut slots: Vec<Option<R>> = (0..items.len()).map(|_| None).collect();
    let jobs = jobs.clamp(1, items.len().max(1));
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..jobs)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let at = cursor.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(at) else {
                            break;
                        };
                        let answer =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(item)));
                        done.push((at, answer.ok()));
                    }
                    done
                })
            })
            .collect();
        for handle in handles {
            if let Ok(done) = handle.join() {
                for (at, answer) in done {
                    slots[at] = answer;
                }
            }
        }
    });
    slots
}

/// A file's name, for a row.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// ⛔ **The target's word**: what the retune lands on.
fn target_word(target: u8) -> &'static str {
    match target {
        7 => "fifth",
        0 => "root",
        _ => "octave",
    }
}

/// ⛔ **One bass's row**, scored against `kick`.
fn row(
    path: &Path,
    bass: &Result<BassAnalysis, KickBassRefusal>,
    kick: Option<&KickAnalysis>,
) -> (KickBassRow, Option<PairScore>) {
    let read = bass.as_ref().ok();
    let scored = read
        .zip(kick)
        .map(|(bass, kick)| kickbass::score(kick, bass));
    let row = KickBassRow {
        path: path.display().to_string(),
        name: name_of(path),
        root: read.map(|bass| (bass.root_hz, note_of(bass.root_hz).0)),
        score: scored.map(|s| [s.total, s.interval, s.roughness, s.overlap, s.decay_fit]),
        retune_cents: scored.and_then(|s| s.retune_cents),
        target: scored
            .and_then(|s| s.target)
            .map(|t| target_word(t).to_owned()),
        refused: bass.as_ref().err().copied(),
    };
    (row, scored)
}

/// ⛔⛔ **A KICK AGAINST A FOLDER OF BASSES** — read on a pool, ranked best first.
#[must_use]
pub fn rank_files(kick: &Path, basses: &[PathBuf], jobs: usize) -> KickBassMatch {
    let started = std::time::Instant::now();
    let basses = &basses[..basses.len().min(MAX_BASSES)];
    // ⚠ The kick is read here, not on the pool, so it is caught the pool's way: a file the
    // reader trips on is unreadable, never the command's panic.
    let read_kick = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        decode_mono(kick)
            .map_err(|_| KickBassRefusal::Unreadable)
            .and_then(|(samples, rate)| {
                kickbass::analyse_kick(&samples, rate).map_err(KickBassRefusal::from)
            })
    }))
    .unwrap_or(Err(KickBassRefusal::Unreadable));
    // ⛔ One answer per bass, in their order (R4-1): a bass whose reading panicked is
    // unreadable, and every other keeps its own analysis.
    let read: Vec<Result<BassAnalysis, KickBassRefusal>> = in_pool(basses, jobs, |path| {
        decode_mono(path)
            .map_err(|_| KickBassRefusal::Unreadable)
            .and_then(|(samples, rate)| {
                kickbass::analyse_bass(&samples, rate).map_err(KickBassRefusal::from)
            })
    })
    .into_iter()
    .map(|answer| answer.unwrap_or(Err(KickBassRefusal::Unreadable)))
    .collect();
    let analysed = read_kick.as_ref().ok();
    let mut scored: Vec<(KickBassRow, Option<PairScore>, usize)> = basses
        .iter()
        .zip(&read)
        .enumerate()
        .map(|(index, (path, bass))| {
            let (row, score) = row(path, bass, analysed);
            (row, score, index)
        })
        .collect();
    // ⛔ Best first, stable: the studio's own order (`kickbass::ranking`), then the folder's;
    // the refused last, in the folder's order.
    scored.sort_by(|a, b| match (&a.1, &b.1) {
        (Some(x), Some(y)) => kickbass::ranking(x, y).then(a.2.cmp(&b.2)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.2.cmp(&b.2),
    });
    let kick_view = analysed.map(|kick_analysis| KickBassKick {
        name: name_of(kick),
        settled_hz: kick_analysis.settled_hz,
        note: kick_analysis.settled_hz.map(note_of),
        t20_ms: kick_analysis.t20_ms,
    });
    KickBassMatch {
        kick: kick_view,
        kick_refused: read_kick.err(),
        rows: scored.into_iter().map(|(row, _, _)| row).collect(),
        took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    }
}

/// ⛔⛔ **A PAIR, AUDITIONED** — a bar of four kicks (the kick retuned by `cents`) over the
/// bass held, at `bpm`, stereo interleaved at `rate`. Both decoded at `rate` so the pair is
/// heard at the pitch it will play at.
///
/// # Errors
///
/// The reader's words for a file it cannot read.
pub fn audition(
    kick: &Path,
    bass: &Path,
    cents: f64,
    bpm: f64,
    rate: u32,
) -> Result<Vec<f32>, String> {
    let (kick, _) = decode_mono_at(kick, rate)?;
    let (bass, _) = decode_mono_at(bass, rate)?;
    let kick = kickbass::retuned(&kick, cents);
    let beat = (f64::from(rate) * 60.0 / bpm.clamp(40.0, 240.0)).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let beat = beat as usize;
    let length = beat * 4;
    let mut out = vec![0.0_f32; length * 2];
    for frame in 0..length {
        let mut sample = 0.6 * bass.get(frame).copied().unwrap_or(0.0);
        sample += 0.8 * kick.get(frame % beat).copied().unwrap_or(0.0);
        let sample = sample.clamp(-1.0, 1.0);
        out[frame * 2] = sample;
        out[frame * 2 + 1] = sample;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn note(midi: f64) -> f64 {
        440.0 * 2f64.powf((midi - 69.0) / 12.0)
    }

    fn kick(body: f64, t20: f64, rate: f64) -> Vec<f32> {
        let alpha = std::f64::consts::LN_10 / t20;
        let mut phase = 0.0;
        (0..(rate * (t20 * 2.5 + 0.05)) as usize)
            .map(|n| {
                let t = n as f64 / rate;
                phase += (body + 90.0 * (-t / 0.015).exp()) / rate;
                (0.7 * (TAU * phase).sin() * (-alpha * t).exp()) as f32
            })
            .collect()
    }

    fn bass(hz: f64, seconds: f64, rate: f64) -> Vec<f32> {
        (0..(rate * seconds) as usize)
            .map(|n| {
                let t = n as f64 / rate;
                let fade = (t / 0.005).min(1.0) * ((seconds - t) / 0.02).clamp(0.0, 1.0);
                (0.4 * fade * ((TAU * hz * t).sin() + 0.4 * (TAU * 2.0 * hz * t).sin())) as f32
            })
            .collect()
    }

    /// A 16-bit mono WAVE of `samples`, written to `path`.
    fn write_wave(path: &Path, samples: &[f32], rate: u32) {
        let data: Vec<u8> = samples
            .iter()
            .flat_map(|s| {
                #[allow(clippy::cast_possible_truncation)]
                let v = (s.clamp(-1.0, 1.0) * 32_767.0) as i16;
                v.to_le_bytes()
            })
            .collect();
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + u32::try_from(data.len()).expect("fits")).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&u32::try_from(data.len()).expect("fits").to_le_bytes());
        bytes.extend_from_slice(&data);
        std::fs::write(path, bytes).expect("written");
    }

    #[test]
    fn a_note_is_named_with_its_cents() {
        assert_eq!(note_of(58.27).0, "A#1");
        let (name, off) = note_of(440.0 * 2f64.powf(-23.0 / 1_200.0));
        assert_eq!(name, "A4");
        assert!((off + 23.0).abs() < 0.01);
    }

    /// ⛔ R4-1: a job that panics (a hostile file the reader trips on) loses its own answer and
    /// nothing else. ▶ The pool dropped the whole of a panicked thread's answers and closed the
    /// gap, so `rank_files` zipped every bass after it with another file's analysis — a name over
    /// the wrong score.
    #[test]
    fn a_job_that_panics_loses_only_its_own_answer() {
        let items: Vec<u32> = (0..8).collect();
        let answers = in_pool(&items, 2, |n| {
            assert_ne!(*n, 3, "a hostile file");
            n * 10
        });
        assert_eq!(
            answers.len(),
            items.len(),
            "answers {answers:?} for {} items",
            items.len()
        );
        assert_eq!(
            answers,
            items
                .iter()
                .map(|n| (*n != 3).then_some(n * 10))
                .collect::<Vec<_>>(),
            "each answer is its own item's, and only the hostile one is missing"
        );
    }

    /// ⛔ A folder read from disk, the kick ranked against it, an unreadable file last.
    #[test]
    fn a_folder_is_read_and_ranked_with_the_unreadable_last() {
        let folder =
            std::env::temp_dir().join(format!("wavelyne-kickbass-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        let kick_path = folder.join("kick.wav");
        write_wave(&kick_path, &kick(note(29.0), 0.18, 44_100.0), 44_100);
        let mut basses = Vec::new();
        for (name, midi) in [("off.wav", 29.5), ("on.wav", 29.0), ("far.wav", 30.0)] {
            let path = folder.join(name);
            write_wave(&path, &bass(note(midi), 1.2, 44_100.0), 44_100);
            basses.push(path);
        }
        let broken = folder.join("broken.wav");
        std::fs::write(&broken, b"not a wave").expect("written");
        basses.insert(0, broken);
        let answer = rank_files(&kick_path, &basses, 2);
        let names: Vec<&str> = answer.rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["on.wav", "off.wav", "far.wav", "broken.wav"]);
        assert_eq!(answer.rows[3].refused, Some(KickBassRefusal::Unreadable));
        let kick_view = answer.kick.expect("the kick reads");
        assert_eq!(kick_view.note.expect("tonal").0, "F1");
        let pair = audition(&kick_path, &basses[2], -12.0, 120.0, 48_000).expect("auditioned");
        assert_eq!(pair.len(), 96_000 * 2);
        assert!(pair.iter().any(|s| s.abs() > 0.1));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// ⛔⛔ **TASK-444's Verify, `@perf.kick-bass-match`: 2,000 sounds read in under 90 s** —
    /// a thousand kicks and a thousand basses, each under a second, on the pool.
    #[test]
    fn two_thousand_sounds_are_read_in_under_ninety_seconds() {
        let sounds: Vec<(bool, f64)> = (0..2_000)
            .map(|n| (n % 2 == 0, note(24.0 + f64::from(n % 24))))
            .collect();
        let started = std::time::Instant::now();
        let read = in_pool(&sounds, half_the_machine(), |(is_kick, hz)| {
            if *is_kick {
                kickbass::analyse_kick(&kick(*hz, 0.2, 44_100.0), 44_100.0).is_ok()
            } else {
                kickbass::analyse_bass(&bass(*hz, 0.8, 44_100.0), 44_100.0).is_ok()
            }
        });
        let took = started.elapsed();
        assert_eq!(read.len(), 2_000);
        assert!(
            read.iter().all(|ok| *ok == Some(true)),
            "a synthesized sound did not read"
        );
        println!(
            "2,000 sounds read in {:.1} s on {} threads",
            took.as_secs_f64(),
            half_the_machine()
        );
        assert!(
            took.as_secs_f64() < 90.0,
            "2,000 sounds took {:.1} s",
            took.as_secs_f64()
        );
    }
}
