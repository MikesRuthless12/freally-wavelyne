//! ⛔⛔ **A TAKE YOU RECORDED TRAVELS; A SAMPLE YOU BOUGHT DOES NOT** —
//! TASK-106D.
//!
//! ▶ **Owner, 2026-09-07:** a room sends the *reference* to a sample and never
//! the sample. The one exception is a take this machine recorded itself, which
//! is the one thing a producer unambiguously owns — and the owner's question
//! about it was *"if it opens a hole, can we tell if it's a file we created
//! only?"* ⛔⛔ **The honest answer is yes on the machine that wrote the file and
//! no on the machine receiving it**, so the rule this file holds is stated
//! exactly: *two unmodified Oscillates only ever exchange takes they actually
//! recorded.* It is not cryptographic and nothing here pretends it is.
//!
//! ## ⛔ What is actually being defended, and against whom
//!
//! Two different attackers, and they need different answers:
//!
//! | who | what they try | what stops it |
//! |---|---|---|
//! | a hand-edited or emailed `.wavelyne` | mark a bought kick `recorded` so this machine broadcasts it | `takes_to_send` sends only files inside **this** machine's takes folder |
//! | a peer running their own client | push arbitrary bytes onto this disk, or substitute audio into somebody's arrangement | `take_in`: a parsed UUID names the file, `create_new` writes it, and the audio that lands must hash to what the project already records |
//!
//! ## ▶ Watch it go red
//!
//! Every test below names the one line to delete in its own doc comment, and
//! [`the_gate_can_see_a_take_that_is_ours`] is the negative control: it runs the
//! send-side assertion against a take that **is** in the takes folder and
//! requires it to be listed, so a `takes_to_send` that had quietly stopped
//! returning anything at all could not leave this file green.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use wavelyne_app::session::Session;
use wavelyne_app::takewire;
use wavelyne_project::id::AuthorId;
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AudioSource, AudioSourceId};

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
    let dir = std::env::temp_dir().join("wavelyne-take-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(()) = std::fs::create_dir_all(&dir) else {
        panic!("the fixture directory could not be made: {}", dir.display());
    };
    dir
}

/// A real mono 32-bit float WAVE, because the receiving side decodes what lands
/// and a made-up byte string would be refused for the wrong reason.
fn write_wav(path: &Path, samples: &[f32]) {
    let data_bytes = (samples.len() * 4) as u32;
    let Ok(mut file) = File::create(path) else {
        panic!("the fixture wav could not be written: {}", path.display());
    };
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&3_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&48_000_u32.to_le_bytes());
    out.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
    out.extend_from_slice(&4_u16.to_le_bytes());
    out.extend_from_slice(&32_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    let Ok(()) = file.write_all(&out) else {
        panic!("the fixture wav could not be written");
    };
}

/// The content hash the application would give this file. ⚠ Read from the file
/// rather than invented: `AudioSource::sha256` is over the sample **data**, not
/// over the container, and a fixture that guessed would test nothing.
fn hash_of(path: &Path) -> [u8; 32] {
    let Ok(Some(hash)) = wavelyne_explorer::peaks::data_sha256(path) else {
        panic!("the fixture is readable audio: {}", path.display());
    };
    hash
}

/// ⚠ Not a flat tone — a repeated value would let a transposition through.
fn tone(frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|at| ((at as f32) * 0.017).sin() * 0.8)
        .collect()
}

/// A source in the shape `place_recording` builds one: a real file, a real
/// hash, and `recorded` set because Wavelyne wrote it.
fn take_source(path: &Path, name: &str) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: name.to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 480,
        peaks_chunk: None,
        sha256: hash_of(path),
        need: None,
        recorded: true,
    }
}

fn session_holding(sources: Vec<AudioSource>) -> Session {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    for source in sources {
        let name = source.name.clone();
        let Ok(Some(_)) = session.commit(ops::add_audio_source(source), 0) else {
            panic!("the fixture source {name} did not go in");
        };
    }
    session
}

// ── The sending side: what may leave this machine ────────────────────────────

/// ⛔⛔ **THE GATE CAN SEE A TAKE THAT IS OURS.**
///
/// ⚠ The negative control for everything below. `takes_to_send` returning an
/// empty list would make three of these tests pass for the wrong reason, so this
/// one requires it to return the take that really is in the takes folder.
#[test]
fn the_gate_can_see_a_take_that_is_ours() {
    let takes = scratch("ours");
    let file = takes.join("Take 3.wav");
    write_wav(&file, &tone(480));
    let source = take_source(&file, "Vocal take 3");
    let id = source.id;
    let session = session_holding(vec![source]);

    assert_eq!(
        session.takes_to_send(&takes),
        vec![id],
        "⛔⛔ THE GATE IS BLIND. A take this machine recorded, sitting in this \
         machine's takes folder, was not offered to the room — so the refusals \
         below prove nothing."
    );
}

/// ⛔⛔ **A `recorded` MARKER ON A FILE OUTSIDE THE TAKES FOLDER IS A READ-ANY-
/// FILE PRIMITIVE, AND IT IS REFUSED.**
///
/// ⚠ **This is the shape a hand-edited or emailed `.wavelyne` produces.** The
/// marker is trustworthy only on the machine that set it; without the
/// containment check, opening somebody's project and joining a room would put
/// whatever file it named onto the wire.
///
/// ▶ **Watch it go red**: delete the `canonicalize(...).starts_with(root)`
/// filter from `Session::takes_to_send` — the bought sample comes back and this
/// test fails on the first assertion.
#[test]
fn a_recorded_marker_on_a_file_outside_the_takes_folder_is_refused() {
    let takes = scratch("outside-takes");
    let elsewhere = scratch("outside-library");

    let mine = takes.join("Take 1.wav");
    write_wav(&mine, &tone(480));
    let bought = elsewhere.join("VEC3 Kick 04.wav");
    write_wav(&bought, &tone(240));

    let ours = take_source(&mine, "Take 1");
    let ours_id = ours.id;
    // ⚠ The lie a hand-edited project tells: a bought sample marked as a
    // recording. Everything about it is true except the provenance.
    let lied_about = take_source(&bought, "VEC3 Kick 04");
    let lied_id = lied_about.id;

    let session = session_holding(vec![ours, lied_about]);

    let offered = session.takes_to_send(&takes);
    assert_eq!(
        offered,
        vec![ours_id],
        "⛔⛔ A FILE OUTSIDE THE TAKES FOLDER WAS OFFERED TO THE ROOM. \
         `recorded: true` in an opened project would then be a way to read any \
         file on this disk and broadcast it."
    );
    assert!(
        session.take_bytes(lied_id, &takes).is_err(),
        "⛔⛔ the reader handed over a file the listing had already refused — \
         the containment check must be on the READ, not only on the list"
    );
}

/// ⛔ **A path that climbs out of the takes folder is the same refusal**, and it
/// is checked separately because `starts_with` on an *uncanonicalised* path
/// would accept it.
#[test]
fn a_take_path_that_climbs_out_of_the_folder_is_refused() {
    let takes = scratch("climbing");
    let outside = takes.join("..").join("climbing-secret.wav");
    write_wav(&outside, &tone(240));

    let climbing = format!("{}", takes.join("..").join("climbing-secret.wav").display());
    let mut source = take_source(&outside, "secret");
    source.path = Some(climbing);
    let session = session_holding(vec![source]);

    assert!(
        session.takes_to_send(&takes).is_empty(),
        "⛔⛔ `Takes/../secret.wav` was offered to the room. The containment \
         check must canonicalise before it compares."
    );
}

/// ⛔ **A sample that is not marked as a recording never travels, whatever else
/// is true of it** — including sitting in the takes folder.
#[test]
fn a_sample_that_is_not_a_recording_never_travels() {
    let takes = scratch("not-a-recording");
    let file = takes.join("Someone elses loop.wav");
    write_wav(&file, &tone(480));
    let mut source = take_source(&file, "Someone elses loop");
    source.recorded = false;
    let session = session_holding(vec![source]);

    assert!(
        session.takes_to_send(&takes).is_empty(),
        "⛔⛔ a sample nobody said was a recording was offered to the room"
    );
}

// ── The receiving side: bytes from a stranger ────────────────────────────────

/// Builds the pair a transfer needs: a host session holding a real take, and a
/// guest session that has adopted its snapshot and is missing the audio.
fn host_and_guest(name: &str) -> (Session, Session, AudioSourceId, PathBuf, Vec<u8>) {
    let host_takes = scratch(&format!("{name}-host"));
    let file = host_takes.join("Take 3.wav");
    write_wav(&file, &tone(1_024));
    let source = take_source(&file, "Vocal take 3");
    let id = source.id;
    let host = session_holding(vec![source]);

    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    // ⚠ `match`, not `expect`: `allow-expect-in-tests` covers `#[test]` bodies
    // and this is a helper beside them.
    if let Err(error) = guest.adopt_snapshot(&host.snapshot()) {
        panic!("the fixture snapshot did not read back: {error}");
    }

    let bytes = match host.take_bytes(id, &host_takes) {
        Ok(bytes) => bytes,
        Err(error) => panic!("this machine should be able to send its own take: {error}"),
    };
    (host, guest, id, scratch(&format!("{name}-guest")), bytes)
}

/// ⛔⛔ **A TAKE ARRIVES, LANDS IN THIS MACHINE'S OWN TAKES FOLDER, AND THE CLIP
/// CAN PLAY.**
///
/// ⚠ **Three measured things, not a constant among them**: where the file
/// actually is, what its bytes actually are, and whether the project now points
/// at it. ▶ It drives the real `takewire::encode`/`decode` and the real
/// `Session::take_in`, because a stub would prove nothing about whether the
/// clip stops being silent.
///
/// ▶ **Watch it go red**: delete the `relink_audio` line at the end of
/// `Session::take_in` — the file still lands and the clip is still silent, which
/// is exactly the shape of a mechanism that writes and reaches nobody.
#[test]
fn a_take_arriving_writes_a_file_and_the_clip_plays() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("lands");

    assert!(
        guest
            .project()
            .audio_source(id)
            .is_some_and(|source| source.path.is_none()),
        "the guest should be missing the audio before the take arrives"
    );

    // ⛔ Through the wire encoding, not around it: this is what an envelope
    // actually carries.
    let text = takewire::encode(&bytes);
    let decoded = takewire::decode(&text).expect("what this machine wrote, it can read");
    guest
        .take_in(id, &decoded, &guest_takes)
        .expect("the take is taken");

    let landed = guest
        .project()
        .audio_source(id)
        .and_then(|source| source.path.clone())
        .expect("⛔⛔ the clip is still silent — nothing pointed it at the file");
    let landed = Path::new(&landed);
    assert_eq!(
        landed.parent(),
        Some(guest_takes.as_path()),
        "⛔⛔ an arriving take was written outside this machine's takes folder"
    );
    assert_eq!(
        std::fs::read(landed).expect("the file is there"),
        bytes,
        "⛔ the take on disk is not the take that was sent"
    );
    // ⚠ And it is no longer something the producer is told to go and buy.
    assert!(
        guest.wanted().is_empty(),
        "⛔ the panel still asks the producer to obtain a take that has arrived"
    );
}

/// ⛔⛔ **A TAKE THAT IS NOT THE TAKE THE PROJECT NAMES IS REFUSED, AND NOTHING
/// IS LEFT BEHIND.**
///
/// ⚠ **This is the substitution attack.** A peer sends bytes that decode
/// perfectly and are simply *different audio*; without the hash check this
/// machine writes them, links them, draws them and renders them into the
/// producer's own bounce.
///
/// ▶ **Watch it go red**: delete the `if landed != Some(wanted_sha)` guard in
/// `Session::take_in` — the substituted audio is written and linked, and both
/// assertions below fail.
#[test]
fn a_take_whose_audio_is_not_the_recording_is_refused_and_nothing_is_written() {
    let (_host, mut guest, id, guest_takes, _bytes) = host_and_guest("substituted");

    // ⚠ A whole other recording, valid in every way except that it is not the
    // one this project records.
    let other = scratch("substituted-other").join("theirs.wav");
    write_wav(&other, &tone(2_048));
    let substituted = std::fs::read(&other).expect("the fixture is there");

    let refusal = guest
        .take_in(id, &substituted, &guest_takes)
        .expect_err("⛔⛔ SOMEBODY ELSE'S AUDIO WAS ACCEPTED INTO THIS PROJECT");
    assert!(
        refusal.to_string().contains("does not match"),
        "⛔ the refusal does not say what was wrong: {refusal}"
    );
    assert!(
        guest
            .project()
            .audio_source(id)
            .is_some_and(|source| source.path.is_none()),
        "⛔⛔ a refused take was linked anyway"
    );
    assert_eq!(
        std::fs::read_dir(&guest_takes)
            .expect("the folder is there")
            .count(),
        0,
        "⛔ a refused take left a file behind — a peer could fill a disk with \
         files this project never points at"
    );
}

/// ⛔ **A take for a sample this project does not hold is refused**, so a peer
/// cannot write files this machine has no reason to have.
#[test]
fn a_take_for_a_sample_this_project_does_not_hold_is_refused() {
    let (_host, mut guest, _id, guest_takes, bytes) = host_and_guest("stranger");

    let stranger = AudioSourceId::new();
    assert!(
        guest.take_in(stranger, &bytes, &guest_takes).is_err(),
        "⛔⛔ a take was written for a sample this project has never heard of"
    );
    assert_eq!(
        std::fs::read_dir(&guest_takes)
            .expect("the folder is there")
            .count(),
        0,
        "⛔ a refused take left a file behind"
    );
}

/// ⛔⛔ **A SECOND TAKE FOR THE SAME SAMPLE NEVER OVERWRITES THE FIRST**, which
/// is also the flood bound: one take per source, and the source closes the
/// moment its bytes land.
///
/// ▶ **Watch it go red**: remove the `source.path.is_some()` refusal from
/// `Session::take_in` — the second attempt is accepted and the second assertion
/// fails.
#[test]
fn a_second_take_for_the_same_sample_cannot_overwrite_the_first() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("twice");

    guest
        .take_in(id, &bytes, &guest_takes)
        .expect("the first take is taken");
    let first = guest
        .project()
        .audio_source(id)
        .and_then(|source| source.path.clone())
        .expect("it landed");

    let refusal = guest
        .take_in(id, &bytes, &guest_takes)
        .expect_err(
            "⛔⛔ a peer sent the same take twice and the second was accepted — a \
             room would then be an unbounded write onto a producer's disk",
        )
        .to_string();
    // ⛔⛔ **AND IT IS REFUSED FOR THE RIGHT REASON.** ⚠ `create_new` would also
    // refuse this, by colliding on the derived filename — so an assertion that
    // only asked for *an* error stayed green with the `path.is_some()` guard
    // deleted. ▶ Found by watching this gate fail: it did not. The bound that
    // matters is *one take per sample*, and the second layer is a coincidence of
    // the naming scheme rather than the rule.
    assert!(
        refusal.contains("already has a file"),
        "⛔⛔ the second take was refused by the FILENAME rather than by the \
         rule. A peer whose second attempt landed under a different name would \
         have been accepted. Got: {refusal}"
    );
    assert_eq!(
        guest
            .project()
            .audio_source(id)
            .and_then(|source| source.path.clone()),
        Some(first),
        "⛔ a second attempt moved the clip's file"
    );
}

/// ⛔ **A take larger than the bound is refused and NAMED**, so a producer can
/// send it another way rather than watch a room stall.
///
/// ⚠ Driven through the real bound rather than asserting the constant: the test
/// hands over one byte more than [`takewire::MAX_TAKE_BYTES`] and requires the
/// sentence to carry the size.
///
/// ▶ **Watch it go red**: delete the length check at the top of
/// `Session::take_in`.
#[test]
fn a_take_larger_than_the_bound_is_refused_and_named() {
    let (_host, mut guest, id, guest_takes, _bytes) = host_and_guest("oversized");

    // ⚠ Not real audio, and it does not need to be: the bound must fire before
    // anything is written, which is the whole point of checking the length
    // first.
    let huge = vec![0_u8; takewire::MAX_TAKE_BYTES + 1];
    let refusal = guest
        .take_in(id, &huge, &guest_takes)
        .expect_err("⛔⛔ A TAKE PAST THE BOUND WAS ACCEPTED");
    let said = refusal.to_string();
    assert!(
        said.contains(&(takewire::MAX_TAKE_BYTES + 1).to_string()),
        "⛔ the refusal does not say how big the take was: {said}"
    );
    assert_eq!(
        std::fs::read_dir(&guest_takes)
            .expect("the folder is there")
            .count(),
        0,
        "⛔⛔ an oversized take was written before its length was looked at"
    );
}

/// ⛔⛔ **AN ARRIVING TAKE IS NOT OURS TO SEND ON** — the owner's rule as an
/// observable result rather than a doc comment.
///
/// ▶ **This is what was wrong in the tree.** The field's own comment claimed
/// `Session::adopt` cleared the marker and that code did not exist, so a take
/// that arrived from B would have been offered onward to C by A as though A had
/// recorded it — which is the sample-pack relay this phase exists not to be.
///
/// ▶ **Watch it go red**: delete `recorded: false,` from `AudioSource::shared`.
#[test]
fn an_arriving_take_is_not_ours_to_send_on() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("onward");
    guest
        .take_in(id, &bytes, &guest_takes)
        .expect("the take is taken");

    // ⚠ It really did land in the guest's own takes folder, so the containment
    // check is NOT what refuses this — only the cleared marker is.
    assert!(
        guest
            .project()
            .audio_source(id)
            .and_then(|source| source.path.clone())
            .is_some_and(|path| Path::new(&path).starts_with(&guest_takes)),
        "the fixture should have put the take in the guest's own folder"
    );
    assert!(
        guest.takes_to_send(&guest_takes).is_empty(),
        "⛔⛔ A TAKE THAT ARRIVED FROM A PEER WAS OFFERED ONWARD AS OURS. Each \
         machine vouches only for what it recorded itself."
    );
    // ⛔ And it does not claim to be a recording on the way out either.
    let text = String::from_utf8(guest.snapshot()).expect("a manifest is UTF-8");
    assert!(
        !text.replace(' ', "").contains("\"recorded\":true"),
        "⛔⛔ the guest re-broadcast the host's take as its own recording"
    );
}

// ── CRS1: this machine's own state is nobody's strike ────────────────────────

/// ⛔⛔ **CRS1 — A TAKE THAT IS ALREADY HERE IS NOT THE SENDER'S FAULT.**
///
/// ▶ A guest who rejoins already holds every take from last time, and the host
/// sends them again because that is what an honest host does. ⚠ Each came back
/// a *refusal* — a strike — and with three or more takes the host was struck out
/// of their own room on the guest's screen.
#[test]
fn a_take_that_is_already_here_is_nobodys_strike() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("already-here");
    guest
        .take_in(id, &bytes, &guest_takes)
        .expect("the first take is taken");
    let second = guest
        .take_in(id, &bytes, &guest_takes)
        .expect_err("the source already has its file");
    assert!(
        !second.is_hostile(),
        "⛔⛔ a take this machine already holds was counted against the host: {second}"
    );
}

/// ⛔⛔ **CRS1 — THE FILE ALREADY IN THE TAKES FOLDER IS THE RECORDING, SO IT IS
/// LINKED RATHER THAN REFUSED.**
///
/// ▶ The guest's project came fresh from the host's snapshot, so the source is
/// missing — but last session's transfer left the very file on disk under the
/// very name. `create_new` refused it, and the clip stayed silent for good.
#[test]
fn a_take_whose_file_is_already_here_is_linked_rather_than_refused() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("left-behind");
    let name = guest
        .project()
        .audio_source(id)
        .map(|source| takewire::file_name(&source.name, id))
        .expect("the guest holds the source");
    let left_behind = guest_takes.join(name);
    if let Err(error) = std::fs::write(&left_behind, &bytes) {
        panic!("the fixture file could not be written: {error}");
    }

    guest
        .take_in(id, &bytes, &guest_takes)
        .expect("⛔⛔ the recording already on this disk was refused");
    assert_eq!(
        guest
            .project()
            .audio_source(id)
            .and_then(|source| source.path.clone()),
        Some(left_behind.to_string_lossy().into_owned()),
        "⛔ the clip does not point at the take that was already here"
    );
}

// ── #14: a take cut short by a crash ─────────────────────────────────────────

/// The name the guest's takes folder gives this take.
fn take_file_name(guest: &Session, id: AudioSourceId) -> String {
    match guest.project().audio_source(id) {
        Some(source) => takewire::file_name(&source.name, id),
        None => panic!("the guest holds the source"),
    }
}

/// ⛔⛔ **#14 — A TAKE CUT SHORT BY A CRASH LANDS ON THE NEXT TRY.**
///
/// ▶ The take was written straight to its final name, so a crash half way
/// left half a file there — and every later attempt found "a different file"
/// under the take's name and refused, for good. ⚠ The half file is exactly
/// what the old writer leaves: the first bytes of this very recording.
#[test]
fn a_take_cut_short_by_a_crash_lands_on_the_next_try() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("cut-short");
    let final_path = guest_takes.join(take_file_name(&guest, id));
    if let Err(error) = std::fs::write(&final_path, &bytes[..bytes.len() / 2]) {
        panic!("the fixture half-take could not be written: {error}");
    }

    if let Err(error) = guest.take_in(id, &bytes, &guest_takes) {
        panic!("⛔⛔ a take cut short by a crash can never land: {error}");
    }
    assert_eq!(
        std::fs::read(&final_path).ok(),
        Some(bytes.clone()),
        "⛔ the take on disk is not the recording"
    );
    assert_eq!(
        guest
            .project()
            .audio_source(id)
            .and_then(|source| source.path.clone()),
        Some(final_path.to_string_lossy().into_owned())
    );
    assert_eq!(
        std::fs::read_dir(&guest_takes)
            .expect("the folder is there")
            .count(),
        1,
        "⛔ the write left something besides the take behind"
    );
}

/// ⛔⛔ **#14 — BUT A DIFFERENT RECORDING UNDER THE TAKE'S NAME IS NEVER
/// REPLACED.** ⚠ Only this recording's own unfinished beginning may be: a
/// saved project from an earlier room can still point at a file of that name,
/// and replacing it would put somebody else's audio in that song.
#[test]
fn a_different_recording_under_the_takes_name_is_never_replaced() {
    let (_host, mut guest, id, guest_takes, bytes) = host_and_guest("not-a-prefix");
    let final_path = guest_takes.join(take_file_name(&guest, id));
    write_wav(&final_path, &tone(2_048));
    let before = std::fs::read(&final_path).expect("the fixture is there");

    let refusal = guest
        .take_in(id, &bytes, &guest_takes)
        .expect_err("⛔⛔ a different recording under the take's name was replaced");
    assert!(
        !refusal.is_hostile(),
        "⛔ this machine's own disk was counted against the host: {refusal}"
    );
    assert_eq!(
        std::fs::read(&final_path).ok(),
        Some(before),
        "⛔⛔ the file already under the take's name was overwritten"
    );
    assert_eq!(
        std::fs::read_dir(&guest_takes)
            .expect("the folder is there")
            .count(),
        1,
        "⛔ the refused write left something behind"
    );
}
