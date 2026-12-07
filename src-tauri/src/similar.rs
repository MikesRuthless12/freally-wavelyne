//! ⛔⛔ **FIND SIMILAR'S COMMANDS** — Phase M10, TASK-484/485. The work is
//! `wavelyne_explorer::similar`'s; this is the seam.
//!
//! ⛔ **Never on the window's thread or the audio thread.** The scan runs on a thread of its own
//! (`find-similar-scan`), whose pool prints the files (`find-similar-N`); a search and an
//! audition are `async` commands, which Tauri runs on its worker pool. The page polls
//! [`find_similar_state`] for the bar, four times a second while a scan runs.
//!
//! ⛔ **The page never names a path it was not given**: the reference and every audition are
//! checked through the explorer's `Roots::knows` first, exactly as `preview_file` checks its
//! one, and the scan walks only the explorer's own folders (`Roots::searchable`).
//!
//! ⚠ **The index is kept on disk** as `find-similar.index` in Wavelyne's data folder — what a
//! file sounds like, never the audio — and read back once, the first time the panel asks.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use wavelyne_explorer::index::Indexing;
use wavelyne_explorer::similar::audition::{self, SimilarSide};
use wavelyne_explorer::similar::scan::{self, SimilarIndexState};
use wavelyne_explorer::similar::search::{self, Reference, SimilarRefusal, SimilarResults};
use wavelyne_explorer::similar::store::Index;
use wavelyne_explorer::similar::FileKind;

use crate::{land_preview, session_rate, Audio, AUDITIONS};

/// ⛔ The index's file in Wavelyne's data folder.
const INDEX_FILE: &str = "find-similar.index";

/// ⛔ The largest index file read back (a million prints is well under this).
const MOST_INDEX_BYTES: u64 = 4 * 1_024 * 1_024 * 1_024;

/// ⛔⛔ **THE ENGINE** — the index, the bar and the scan's switches, one for the process.
struct Engine {
    index: Mutex<Index>,
    loaded: AtomicBool,
    bar: Mutex<Indexing>,
    scanning: AtomicBool,
    cancel: AtomicBool,
}

impl Engine {
    fn new() -> Self {
        Self {
            index: Mutex::new(Index::new()),
            loaded: AtomicBool::new(false),
            bar: Mutex::new(Indexing::default()),
            scanning: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }
}

/// ⚠ A `'static` reference, so the scan thread borrows it as it is: no `Arc` to count.
fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(Engine::new)
}

fn index_path() -> Option<PathBuf> {
    wavelyne_app::store::data_dir().map(|dir| dir.join(INDEX_FILE))
}

/// ⛔ **The index read back from disk, once.** ⚠ A file that is not one this build wrote (an
/// older format, a truncation) is read as empty: the next scan makes it again.
fn load(engine: &Engine) {
    match index_path() {
        Some(path) => load_from(engine, &path),
        None => engine.loaded.store(true, Ordering::SeqCst),
    }
}

/// [`load`], from `path`.
///
/// ⛔ **Read under the index's own lock** (488.2, R7-5): *loaded* is said only by the one
/// holding it, so a search, a poll or a scan asking meanwhile waits for the file instead of
/// finding the index empty — and a scan never starts cold beside a read it then throws away.
fn load_from(engine: &Engine, path: &Path) {
    if engine.loaded.load(Ordering::SeqCst) {
        return;
    }
    let Ok(mut held) = engine.index.lock() else {
        return;
    };
    if engine.loaded.swap(true, Ordering::SeqCst) {
        return;
    }
    let fits = std::fs::metadata(path).is_ok_and(|meta| meta.len() <= MOST_INDEX_BYTES);
    let read = fits
        .then(|| std::fs::read(path).ok())
        .flatten()
        .and_then(|bytes| Index::from_bytes(&bytes));
    if let Some(read) = read {
        if held.is_empty() {
            *held = read;
        }
    }
}

/// ⛔ **The index written to disk**, atomically (beside, then moved into place).
fn save(engine: &Engine) {
    let Some(path) = index_path() else {
        return;
    };
    let bytes = match engine.index.lock() {
        Ok(held) => held.to_bytes(),
        Err(_) => return,
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let partial = path.with_extension("index.partial");
    if std::fs::write(&partial, bytes).is_ok() {
        let _ = std::fs::rename(&partial, &path);
    }
}

/// What the index holds, and the bar if a scan runs.
fn state_of(engine: &Engine) -> SimilarIndexState {
    let scanning = engine
        .scanning
        .load(Ordering::SeqCst)
        .then(|| engine.bar.lock().map(|bar| bar.clone()).unwrap_or_default());
    match engine.index.lock() {
        Ok(held) => SimilarIndexState::of(&held, scanning),
        Err(_) => SimilarIndexState {
            scanning,
            ..SimilarIndexState::default()
        },
    }
}

/// ⛔⛔ **SCAN THE EXPLORER'S FOLDERS** in the background — every sound and loop under every
/// folder the explorer knows, printed on a pool, the index kept fresh (a changed file read
/// again, a gone one dropped). ⚠ Returns at once; a scan already running is left to run.
#[tauri::command(async)]
pub fn find_similar_scan(audio: tauri::State<'_, Audio>) -> SimilarIndexState {
    let engine = engine();
    let roots = audio
        .preview_roots
        .lock()
        .map(|roots| roots.searchable())
        .unwrap_or_default();
    if engine.scanning.swap(true, Ordering::SeqCst) {
        return state_of(engine);
    }
    engine.cancel.store(false, Ordering::SeqCst);
    if let Ok(mut bar) = engine.bar.lock() {
        *bar = Indexing::start(0);
    }
    let spawned = std::thread::Builder::new()
        .name("find-similar-scan".to_owned())
        .spawn(move || {
            load(engine);
            let files = scan::walk(&roots, &engine.cancel);
            let report = scan::scan(
                &engine.index,
                &files,
                // ⚠ Half the machine (the owner's rule for every heavy run), at least one.
                std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1)),
                &engine.cancel,
                &engine.bar,
                true,
            );
            if !report.cancelled {
                if let Ok(mut held) = engine.index.lock() {
                    held.prepare();
                }
            }
            save(engine);
            engine.scanning.store(false, Ordering::SeqCst);
        });
    if spawned.is_err() {
        engine.scanning.store(false, Ordering::SeqCst);
    }
    state_of(engine)
}

/// ⛔ **What the index holds and how far a scan is** — the panel's poll. ⚠ Cheap: two locks
/// and a count.
#[tauri::command(async)]
pub fn find_similar_state() -> SimilarIndexState {
    let engine = engine();
    load(engine);
    state_of(engine)
}

/// ⛔ **Stop the scan** — every worker within the file it holds. What was printed is kept.
#[tauri::command]
pub fn find_similar_cancel() {
    engine().cancel.store(true, Ordering::SeqCst);
}

/// ⛔⛔ **FIND SIMILAR** — a sound or a loop the explorer knows, against the index.
#[tauri::command(async)]
pub fn find_similar_search(audio: tauri::State<'_, Audio>, file: String) -> SimilarResults {
    let started = std::time::Instant::now();
    let engine = engine();
    load(engine);
    let refused = |why: SimilarRefusal| SimilarResults {
        rows: Vec::new(),
        refused: Some(why),
        indexed: 0,
        took_ms: 0,
    };
    // ⛔ Only a file in a folder the producer picked (`Roots::knows`), never any string.
    let known = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&file));
    let Some(path) = known else {
        return refused(SimilarRefusal::NotKnown);
    };
    let reference = match Reference::of(&path) {
        Ok(reference) => reference,
        Err(why) => return refused(why.into()),
    };
    let Ok(mut held) = engine.index.lock() else {
        return refused(SimilarRefusal::Unreadable);
    };
    held.prepare();
    let found = search::search(&held, &reference);
    SimilarResults {
        rows: search::rows_of(&held, &found),
        refused: None,
        indexed: u32::try_from(held.len()).unwrap_or(u32::MAX),
        took_ms: u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX),
    }
}

/// A file as interleaved stereo at `rate`: a sound decoded, a loop played with the explorer's
/// default sound.
fn sounded(path: &std::path::Path, rate: u32) -> Option<Vec<f32>> {
    match FileKind::of(path)? {
        FileKind::Audio => audition::stereo(path, rate).ok(),
        FileKind::Midi => {
            // ⛔ Bounded as the scan's read is (488.2, R7-4): never a file past `MAX_MIDI_BYTES`.
            let bytes = wavelyne_explorer::similar::midi::read_bounded(path)?;
            wavelyne_app::preview::render_midi(&bytes, f64::from(rate)).map(|rendered| rendered.0)
        }
    }
}

/// ⛔⛔ **A, B OR A+B** through the explorer's own preview voice — the reference, the
/// look-alike, or the two together lined up by the search's `lag_ms`.
#[tauri::command(async)]
pub fn find_similar_audition(
    audio: tauri::State<'_, Audio>,
    file: String,
    other_file: String,
    side: SimilarSide,
    lag_ms: f32,
) -> wavelyne_app::auditions::Sounded {
    let ticket = AUDITIONS.claim();
    // ⛔ Both of the pair only from folders the producer picked (`Roots::knows`).
    let (reference, candidate) = match audio.preview_roots.lock() {
        Ok(roots) => (roots.knows(&file), roots.knows(&other_file)),
        Err(_) => (None, None),
    };
    let (Some(reference), Some(candidate)) = (reference, candidate) else {
        return wavelyne_app::auditions::Sounded::Heard(false);
    };
    let rate = session_rate(&audio);
    let samples = match side {
        SimilarSide::A => sounded(&reference, rate),
        SimilarSide::B => sounded(&candidate, rate),
        SimilarSide::Both => match (sounded(&reference, rate), sounded(&candidate, rate)) {
            (Some(a), Some(b)) => {
                #[allow(clippy::cast_possible_truncation)]
                let lag = (f64::from(lag_ms.clamp(-60_000.0, 60_000.0)) / 1_000.0 * f64::from(rate))
                    .round() as i64;
                Some(audition::together(&a, &b, lag))
            }
            _ => None,
        },
    };
    match samples {
        Some(samples) if !samples.is_empty() => {
            land_preview(&audio, ticket, Arc::from(samples), f64::from(rate)).into()
        }
        _ => wavelyne_app::auditions::Sounded::Heard(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_explorer::index::SourceKey;
    use wavelyne_explorer::similar::midi::MAX_MIDI_BYTES;
    use wavelyne_explorer::similar::store::Entry;
    use wavelyne_explorer::similar::{Print, Unprintable};
    use wavelyne_explorer::smf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("wavelyne-find-similar-seam")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    #[test]
    fn a_loop_past_the_bound_is_never_read_whole_to_be_heard() {
        // ⛔ 488.2 (R7-4): the scan never reads a `.mid` past `MAX_MIDI_BYTES`, and the A / B
        // audition read whatever it was handed, whole — a gigabyte named `.mid` in a folder the
        // producer picked was a gigabyte in memory on a press of ▶.
        let dir = scratch("sounded");
        let song = smf::write(&smf::OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![(0, 4, 4)],
            tracks: vec![smf::OutTrack {
                name: "loop".to_owned(),
                notes: vec![smf::OutNote {
                    start_tick: 0,
                    length_ticks: 480,
                    pitch: 60,
                    velocity: 100,
                }],
            }],
        });
        let small = dir.join("small.mid");
        std::fs::write(&small, &song).expect("written");
        assert!(
            sounded(&small, 48_000).is_some(),
            "a small loop did not sound"
        );

        // ⚠ The same loop and a chunk no reader knows — skipped by the specification — past
        // the bound.
        let mut big = song;
        let pad = MAX_MIDI_BYTES + 1;
        big.extend_from_slice(b"XFIL");
        big.extend_from_slice(&u32::try_from(pad).expect("fits").to_be_bytes());
        big.resize(big.len() + pad, 0);
        let huge = dir.join("huge.mid");
        std::fs::write(&huge, &big).expect("written");
        assert!(
            sounded(&huge, 48_000).is_none(),
            "⛔ a .mid past the bound was read whole and played"
        );
    }

    #[test]
    fn an_index_being_read_back_is_waited_for_never_searched_empty() {
        // ⛔ 488.2 (R7-5): `load` said *loaded* before it read the file. ▶ A search pressed
        // while a large index was still being read found it empty — *nothing among 0 files* —
        // and a scan started then read the whole library cold, the read index then thrown away.
        const ENTRIES: usize = 400_000;
        let dir = scratch("load");
        let path = dir.join(INDEX_FILE);
        let mut index = Index::new();
        for at in 0..ENTRIES {
            index.insert(Entry {
                key: SourceKey {
                    path: format!("/library/sounds/{at:06}.wav"),
                    modified: 1,
                    size: 2,
                },
                print: Print::Unprinted(Unprintable::Unreadable),
            });
        }
        std::fs::write(&path, index.to_bytes()).expect("written");
        drop(index);

        let engine: &'static Engine = Box::leak(Box::new(Engine::new()));
        let reading = {
            let path = path.clone();
            std::thread::spawn(move || load_from(engine, &path))
        };
        // ⚠ Whatever says *loaded* first, and then asks as a search does.
        while !engine.loaded.load(Ordering::SeqCst) {
            std::hint::spin_loop();
        }
        load_from(engine, &path);
        let seen = engine.index.lock().map(|held| held.len()).unwrap_or(0);
        reading.join().expect("the read panicked");
        assert_eq!(
            seen, ENTRIES,
            "⛔ a search asking while the index was read found {seen} files"
        );
    }
}
