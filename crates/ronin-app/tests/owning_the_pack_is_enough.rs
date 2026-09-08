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

use ronin_app::relink::{self, Found};
use ronin_project::id::AuthorId;
use ronin_project::template::Template;
use ronin_project::{ops, AudioSource, AudioSourceId, Need};

// ⚠ Workspace dependencies this test binary does not use directly.
use ronin_audio as _;
use ronin_dsp as _;
use ronin_host as _;
use ronin_midiex as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("ronin-relink-tests").join(name);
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
    let Ok(peaks) = ronin_explorer::peaks::scan(path) else {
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

fn project_wanting(source: AudioSource) -> ronin_project::project::Project {
    let mut session =
        ronin_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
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

    let answers = relink::relink(&mut project, &[library]);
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
    let answers = relink::relink(&mut project, &[library]);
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
    let answers = relink::relink(&mut project, &[library]);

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
        ronin_app::session::Session::new(AuthorId::new(), &Template::factory(), 0, None)
            .project()
            .clone();
    assert!(relink::relink(&mut project, &[library]).is_empty());
}
