//! ⛔⛔ **OWN THE PACK AND YOU HEAR THE SONG. THAT IS THE WHOLE DEAL.**
//!
//! ▶ **Owner, 2026-09-07:** *"so they can hear the sample that is used by the
//! host/guest, but they have to own it"*.
//!
//! `a_room_never_sends_a_sample` holds the prohibition — no audio and no path
//! crosses the wire. ⚠ **A prohibition on its own would just be a broken
//! feature.** This file holds the other half: a producer who *does* own the same
//! pack must get the sound with no work at all, from **their own copy**, however
//! differently they have filed it.
//!
//! ⛔ The match is on the content hash and nothing else. Two producers who both
//! bought the pack hold the same bytes; a name and a folder are not evidence of
//! anything, which is why [`a_different_sample_with_the_right_name_is_refused`]
//! exists.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use wavelyne_app::relink::{self, Found};
use wavelyne_project::id::AuthorId;
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AudioSource, AudioSourceId, Need};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("wavelyne-relink-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(()) = std::fs::create_dir_all(&dir) else {
        panic!("the fixture directory could not be made: {}", dir.display());
    };
    dir
}

fn write_wav(path: &Path, samples: &[f32]) {
    if let Some(parent) = path.parent() {
        let Ok(()) = std::fs::create_dir_all(parent) else {
            panic!("the fixture directory could not be made");
        };
    }
    let data_bytes = (samples.len() * 4) as u32;
    let Ok(mut file) = File::create(path) else {
        panic!("the fixture wav could not be written: {}", path.display());
    };
    let mut header = Vec::new();
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16_u32.to_le_bytes());
    header.extend_from_slice(&3_u16.to_le_bytes());
    header.extend_from_slice(&1_u16.to_le_bytes());
    header.extend_from_slice(&44_100_u32.to_le_bytes());
    header.extend_from_slice(&(44_100_u32 * 4).to_le_bytes());
    header.extend_from_slice(&4_u16.to_le_bytes());
    header.extend_from_slice(&32_u16.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data_bytes.to_le_bytes());
    let Ok(()) = file.write_all(&header) else {
        panic!("the fixture wav header could not be written");
    };
    for sample in samples {
        let Ok(()) = file.write_all(&sample.to_le_bytes()) else {
            panic!("the fixture wav body could not be written");
        };
    }
}

/// The hash the file at `path` actually has, read the way the app reads it.
fn hash_of(path: &Path) -> [u8; 32] {
    let Ok(peaks) = wavelyne_explorer::peaks::scan(path) else {
        panic!("the fixture is readable audio: {}", path.display());
    };
    let mut hash = [0_u8; 32];
    hash.copy_from_slice(&peaks.sha256);
    hash
}

/// Builds the project a guest receives: a source with **no path**, a `Need`, and
/// the hash of the audio the host used.
fn arrived(hash: [u8; 32], pack: &str, file: &str) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: file.trim_end_matches(".wav").to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 44_100,
        frames: 3,
        peaks_chunk: None,
        sha256: hash,
        need: Some(Need {
            pack: Some(pack.to_owned()),
            file: file.to_owned(),
        }),
        recorded: false,
    }
}

/// ⛔⛔ **THE TWO-STEP SEARCH, COMPOSED** — TASK-116A.
///
/// ▶ The old one-shot `relink` function did all three things at
/// once, and both of its production callers ran it **inside the session mutex
/// the playback worker takes every 20 ms** — a remote denial of service on the
/// audio thread. The function is gone; what is left cannot be called that way.
///
/// ⚠ **This helper is the test's convenience and NOT a way back to the old
/// shape.** In the product the middle line runs with the lock given back, which
/// is the entire point; here there is no lock and the composition is honest.
fn search_and_apply(
    project: &mut wavelyne_project::project::Project,
    roots: Vec<PathBuf>,
) -> relink::Search {
    let work = relink::Relinkable::of(project, roots);
    let found = work.search();
    relink::apply(project, &found);
    found
}

fn project_wanting(source: AudioSource) -> wavelyne_project::project::Project {
    let mut session =
        wavelyne_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let Ok(Some(_)) = session.commit(ops::add_audio_source(source), 0) else {
        panic!("the fixture source did not go in");
    };
    session.project().clone()
}

/// ⛔⛔ **THE PACK IS FILED SOMEWHERE ELSE ENTIRELY, AND IT STILL RESOLVES.**
#[test]
fn a_producer_who_owns_the_pack_gets_the_sound_from_their_own_copy() {
    // The host had it here. The guest has never seen this path and never will.
    let host_copy = scratch("host/D drive/VEC3/Kicks").join("VEC3 Kick 04.wav");
    write_wav(&host_copy, &[0.5, -0.5, 0.25]);
    let hash = hash_of(&host_copy);

    // ⚠ The guest keeps the same pack under a different vendor folder, on a
    // different drive, one level deeper. This is the ordinary case, not an edge.
    let library = scratch("guest/Samples");
    let guest_copy = library.join("Vengeance/Vengeance Essential House 3/Kicks/VEC3 Kick 04.wav");
    write_wav(&guest_copy, &[0.5, -0.5, 0.25]);

    let source = arrived(hash, "Kicks", "VEC3 Kick 04.wav");
    let id = source.id;
    let mut project = project_wanting(source);
    assert_eq!(
        project.missing_audio().len(),
        1,
        "before the search it is missing"
    );

    let answers = search_and_apply(&mut project, vec![library]);
    let found = answers
        .values()
        .next()
        .expect("one source was searched for");

    assert_eq!(
        found,
        &Found::Same(guest_copy.clone()),
        "⛔⛔ a producer who OWNS the pack must get the sound with no work at \
         all. If this fails, owning the pack is not enough and the whole rule is \
         just a broken feature."
    );
    assert!(
        project.missing_audio().is_empty(),
        "⛔ and the clip must stop reading as missing"
    );

    // ⚠ By id. A factory template already holds audio sources of its own, so
    // `audio_sources().next()` is whichever one the map happens to order first.
    let linked = project.audio_source(id).expect("the source is still there");
    // ⚠ Compared as a PATH, not as a string: the walk hands back whatever
    // separator the file system used, and on Windows that is not the one the
    // fixture spelled.
    assert_eq!(
        linked.path.as_deref().map(PathBuf::from),
        Some(guest_copy),
        "⛔⛔ it must point at THEIR file, never at the host's path"
    );
}

/// ⛔⛔ **THE SAME NAME IS NOT THE SAME SOUND.**
///
/// ⚠ Every pack on earth has a `kick.wav` in it. A search that matched on the
/// name would silently put a stranger's kick in the producer's arrangement and
/// they would never know why the record sounded wrong.
#[test]
fn a_different_sample_with_the_right_name_is_refused() {
    let host_copy = scratch("wrongsound/host").join("VEC3 Kick 04.wav");
    write_wav(&host_copy, &[0.5, -0.5, 0.25]);
    let hash = hash_of(&host_copy);

    let library = scratch("wrongsound/guest");
    let impostor = library.join("Some Other Pack/VEC3 Kick 04.wav");
    // ⚠ Same name, same length, different audio.
    write_wav(&impostor, &[0.9, 0.1, -0.7]);

    let mut project = project_wanting(arrived(hash, "Kicks", "VEC3 Kick 04.wav"));
    let answers = search_and_apply(&mut project, vec![library]);
    let found = answers
        .values()
        .next()
        .expect("one source was searched for");

    assert_eq!(
        found,
        &Found::Different(impostor),
        "⛔⛔ a file with the right NAME and the wrong BYTES must be reported as \
         different, never linked. Anything else silently changes the record."
    );
    assert_eq!(
        project.missing_audio().len(),
        1,
        "⛔ and it stays missing, because they do not own this sound"
    );
}

/// ⛔ **Nothing of that name anywhere: they have to go and buy it.**
#[test]
fn a_pack_the_producer_does_not_own_stays_named_and_silent() {
    let host_copy = scratch("absent/host").join("VEC3 Kick 04.wav");
    write_wav(&host_copy, &[0.5, -0.5, 0.25]);
    let hash = hash_of(&host_copy);

    let library = scratch("absent/guest");
    write_wav(&library.join("My Own Stuff/bass loop.wav"), &[0.2, 0.2]);

    let mut project = project_wanting(arrived(hash, "Kicks", "VEC3 Kick 04.wav"));
    let answers = search_and_apply(&mut project, vec![library]);

    assert_eq!(
        answers.values().next(),
        Some(&Found::Absent),
        "⛔ a pack the producer does not own must read as absent"
    );

    let missing = project.missing_audio();
    assert_eq!(missing.len(), 1);
    let need = missing[0].need.as_ref().expect("it says what it needs");
    assert_eq!(
        need.file, "VEC3 Kick 04.wav",
        "⛔⛔ AND IT MUST SAY WHAT IT IS. A producer who is not told the name \
         cannot go and buy the pack, and a silent clip with no explanation is \
         the only way this rule can actually hurt somebody."
    );
    assert_eq!(need.pack.as_deref(), Some("Kicks"));
}

/// ⚠ A project whose sources all resolve costs no walk at all.
#[test]
fn a_project_that_needs_nothing_does_not_search() {
    let library = scratch("nothing/guest");
    let mut project =
        wavelyne_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None)
            .project()
            .clone();
    assert!(search_and_apply(&mut project, vec![library]).is_empty());
}

// ─────────────────────────────────────────────────────────────────────────────
// TASK-116A — the search left the lock, and it still finds things
// ─────────────────────────────────────────────────────────────────────────────

/// A host session holding one source whose bytes exist at `at`.
fn host_holding(at: &Path, samples: &[f32]) -> Vec<u8> {
    write_wav(at, samples);
    let source = arrived(hash_of(at), "Kicks", "VEC3 Kick 04.wav");
    let mut host =
        wavelyne_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let Ok(Some(_)) = host.commit(ops::add_audio_source(source), 0) else {
        panic!("the fixture source did not go in");
    };
    host.snapshot()
}

/// ⛔⛔ **ADOPTING A SNAPSHOT READS NO FILES** — TASK-116A, and this is the gate
/// for a **remote denial of service on the audio thread** that shipped in
/// Phase 9.
///
/// ▶ `Session::adopt_snapshot` used to walk the producer's whole library and
/// hash whole files, and its caller ran it inside `with_session` — the mutex the
/// playback worker takes every 20 ms, while each `PlayRing` holds about 680 ms
/// of audio. ⚠ The size of that walk is chosen by **whoever sent the snapshot**:
/// 200,000 directory entries, and 64 whole-file hashes per missing source.
///
/// ⛔ **What this asserts is behaviour, not structure.** The library below really
/// does contain a byte-identical copy, and the search below really does find it —
/// so if `adopt_snapshot` did any filesystem work at all, the source would be
/// resolved on the line after it and this would fail. A test that grepped
/// `session.rs` for `relink` would be the vacuous shape this repository keeps
/// recording.
#[test]
fn adopting_a_snapshot_reads_no_files() {
    let samples = [0.5, -0.5, 0.25];
    let bytes = host_holding(
        &scratch("116a/host/Kicks").join("VEC3 Kick 04.wav"),
        &samples,
    );

    // ⚠ The guest owns the same pack, filed somewhere else entirely.
    let library = scratch("116a/guest/Samples");
    write_wav(
        &library.join("Vendor/Essential House 3/Kicks/VEC3 Kick 04.wav"),
        &samples,
    );

    let mut guest =
        wavelyne_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
    guest.set_library(vec![library]);
    let work = guest.adopt_snapshot(&bytes).expect("the snapshot is read");

    // ⛔⛔ **THE ASSERTION.** The copy is right there and the guest was told
    // where to look — and the source is still missing, because adopting touched
    // no disk. That is the whole fix: the lock is given back before any of this
    // costs anything.
    assert_eq!(
        guest.project().missing_audio().len(),
        1,
        "⛔⛔ adopt_snapshot RESOLVED a source, so it walked the library under \
         the session lock — the playback worker takes that same lock every \
         20 ms and a peer chooses how long the walk is"
    );

    // ⚠ And there really was work to do, so the assertion above is not true of
    // an empty search that never had anything to find.
    assert!(
        !work.is_empty(),
        "⛔ THE GATE IS BLIND — adopt handed back nothing to look for, so the \
         assertion above would hold however the search behaved"
    );
}

/// ⛔⛔ **THE NEGATIVE CONTROL, AND IT IS NOT OPTIONAL.**
///
/// ▶ `adopting_a_snapshot_reads_no_files` above asserts that a source is **still
/// missing** after an adopt. ⚠ A search that silently stopped working — a broken
/// walk, a `Relinkable` that lost its roots, an `apply` that wrote nothing —
/// would leave that source missing too, and the gate would stay green over a
/// feature that had died. **The two must live in the same file** so that nobody
/// deletes this one without seeing what it holds up.
#[test]
fn the_search_really_does_find_it_when_it_runs() {
    let samples = [0.5, -0.5, 0.25];
    let bytes = host_holding(
        &scratch("116a-b/host/Kicks").join("VEC3 Kick 04.wav"),
        &samples,
    );

    let library = scratch("116a-b/guest/Samples");
    let guest_copy = library.join("Vendor/Essential House 3/Kicks/VEC3 Kick 04.wav");
    write_wav(&guest_copy, &samples);

    let mut guest =
        wavelyne_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
    guest.set_library(vec![library]);
    let work = guest.adopt_snapshot(&bytes).expect("the snapshot is read");

    // ▶ The three steps the product takes, in the order it takes them. In
    // `main.rs` the middle one runs with the lock given back; here there is no
    // lock, and what is under test is that it still answers.
    let found = work.search();
    // ⚠ By value since the cleanup pass: `apply_relink` moves the map into
    // `needed` rather than cloning every `PathBuf` inside the lock.
    guest.apply_relink(found.clone());

    assert!(
        guest.project().missing_audio().is_empty(),
        "⛔⛔ the producer OWNS this pack, byte for byte, and the search did not \
         find it — TASK-106B's whole promise, and the thing that makes the \
         no-samples-cross-the-wire rule livable rather than merely correct"
    );
    assert_eq!(
        found.values().next(),
        Some(&Found::Same(guest_copy)),
        "⛔ it should have resolved to the guest's own copy, by content hash"
    );
}

/// ⛔⛔ **A HOSTILE SNAPSHOT CANNOT ASK FOR UNBOUNDED WORK** — the security
/// review of 2026-09-10.
///
/// ▶ `MAX_HASHED` bounds the hashing **per source**, and nothing bounded the
/// number of sources — which the peer who sent the snapshot chooses. ⚠ Within
/// the transport's own 64 MiB ceiling a snapshot holds on the order of half a
/// million sources; give each a common file name and a distinct pack and every
/// one selects a different 64 candidates to hash.
///
/// ⛔ TASK-116A moved that off the audio thread's lock and **said in its own doc
/// that it could still spin a core forever**. This is the other half.
#[test]
fn a_search_is_bounded_by_the_number_of_sources_a_peer_can_name() {
    let mut session =
        wavelyne_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);

    // ▶ Twice the bound, every one of them missing and every one with a distinct
    // pack — which is what defeats `settle`'s ordering and makes each source a
    // fresh 64 hashes.
    let asked = relink::MAX_WANTED * 2;
    for index in 0..asked {
        let mut hash = [0_u8; 32];
        hash[0] = u8::try_from(index % 256).unwrap_or(0);
        hash[1] = u8::try_from((index / 256) % 256).unwrap_or(0);
        let source = arrived(hash, &format!("Pack {index}"), "kick.wav");
        if session.commit(ops::add_audio_source(source), 0).is_err() {
            panic!("the fixture source did not go in");
        }
    }

    let project = session.project().clone();
    assert_eq!(
        project.missing_audio().len(),
        asked,
        "⛔ THE GATE IS BLIND — the fixture did not actually produce {asked}          missing sources, so the bound below is not being tested"
    );

    let work = relink::Relinkable::of(&project, vec![scratch("bounded/library")]);
    let found = work.search();

    assert!(
        found.len() <= relink::MAX_WANTED,
        "⛔⛔ a peer named {asked} missing sources and the search looked for {},          which is more than MAX_WANTED — the work one message can ask for is          unbounded again",
        found.len()
    );
    // ⚠ And it did NOT refuse outright: an honest project with many missing
    // samples must still get as many resolved as the budget allows.
    assert_eq!(found.len(), relink::MAX_WANTED);
}
