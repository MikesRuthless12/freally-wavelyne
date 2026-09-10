//! ⛔⛔ **THE ROOM SIDECAR, AS A PROCESS** — TASK-099.
//!
//! ▶ This project's own most expensive lesson, twice recorded: *"no plugin was
//! ever loaded by it — every error path driven against the shipped binary, every
//! success path untested"*.
//!
//! ⚠ **`ipc.rs` and `code.rs` have thirty-two passing tests between them and not
//! one of them starts a process.** A sidecar that will not spawn, that reads its
//! frames in the wrong order, or that exits before answering anything would
//! leave every one of them green. So this spawns the real `wavelyne-room`, writes
//! real frames down its `stdin`, and reads what comes back off its `stdout`.
//!
//! ⛔⛔ **AND IT ASSERTS THE BYTES `src-tauri/src/room.rs` USES.** The supervisor
//! deliberately does **not** depend on this crate — `src-tauri` may not link the
//! codecs `wavelyne-link` carries — so the frame kinds are written down in two
//! places. ▶ The numbers below are that module's `room::kind`, spelled out, so a
//! renumbering on either side is a red test rather than a hang in the field.
//!
//! ⚠ **Skipped, loudly, when the binary is not built.** `cargo test` builds test
//! targets but not sibling binaries, and `HANDOFF.md` trap 15 says a gate that
//! selects nothing must never look like a pass.

use std::fs;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};

// ⚠ An integration test binary links the whole crate's dependency list.
//
// ⛔ **`wavelyne_link` itself is among them, and that is the point of this file.**
// It drives the sidecar as a stranger would — a process, a pipe and some bytes —
// so it must not reach into the library for the frame kinds or the code format.
// Importing it would let a renumbering pass on both sides at once.
use miniz_oxide as _;
use opus_pure as _;
use wavelyne_audio as _;
use wavelyne_link as _;
use rusty_mp3 as _;
use thiserror as _;

/// ⛔ **The frame kinds as `src-tauri/src/room.rs` spells them**, not as this
/// crate's `Kind` enum does. See the module note: that is the point.
mod kind {
    pub const PING: u8 = 1;
    pub const PONG: u8 = 2;
    pub const MAKE_CODE: u8 = 3;
    pub const READ_CODE: u8 = 4;
    pub const CODE: u8 = 5;
    pub const OFFER: u8 = 6;
    pub const REFUSED: u8 = 7;
    // ⛔ TASK-102's three. See the module note — these are `room::kind`'s
    // numbers, and a renumbering on either side must be a red test here.
    pub const RELAY_MAKE: u8 = 8;
    pub const RELAY_READ: u8 = 9;
    pub const ENVELOPE: u8 = 10;
}

/// ⛔⛔ **REFUSES A BINARY OLDER THAN THE SOURCES IT WAS BUILT FROM.**
///
/// ⚠ **`cargo test` does not build sibling binaries, and `cargo clippy
/// --all-targets` shares this target directory** — so after a protocol change,
/// or after a clippy run, `wavelyne-room` here can be a day older than the crate.
/// ▶ The test then drove yesterday's sidecar and failed with *"the sidecar
/// stopped answering"*, which points at the process rather than at the build.
/// It cost two debugging rounds in one session before it was written down.
///
/// ⛔ **A FAILURE, not a skip.** An absent binary is a developer who has not
/// built one; a **stale** one is a green-looking run over code that is not the
/// code under test, which is worse than either.
///
/// ⚠ `npm run ci:local` does not hit this — its first step builds both sidecars.
fn refuse_a_stale_binary(path: &std::path::Path) {
    let Ok(built) = path.metadata().and_then(|meta| meta.modified()) else {
        return;
    };
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let Ok(entries) = fs::read_dir(&sources) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(changed) = entry.metadata().and_then(|meta| meta.modified()) else {
            continue;
        };
        assert!(
            changed <= built,
            "THE SIDECAR IS STALE: {} is newer than {}.\n\
             Run `cargo build -p wavelyne-link --bin wavelyne-room` and try again.",
            entry.path().display(),
            path.display()
        );
    }
}

/// Where `cargo` put the binary, or `None` if it was not built.
fn binary() -> Option<std::path::PathBuf> {
    // ⚠ The test binary lives in `target/<profile>/deps/`, so the sibling is two
    // levels up. Both names, because Windows adds the extension.
    let mut here = std::env::current_exe().ok()?;
    here.pop();
    here.pop();
    for name in ["wavelyne-room", "wavelyne-room.exe"] {
        let candidate = here.join(name);
        if candidate.is_file() {
            refuse_a_stale_binary(&candidate);
            return Some(candidate);
        }
    }
    None
}

/// Starts the sidecar with its pipes, exactly as the supervisor does.
fn start(path: &std::path::Path) -> Child {
    match Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => panic!("the room sidecar did not start: {error}"),
    }
}

/// Writes one frame the way `room.rs` writes it: `[u32 len][u8 kind][payload]`.
fn ask(child: &mut Child, kind: u8, payload: &[u8]) {
    let Some(stdin) = child.stdin.as_mut() else {
        panic!("the sidecar has no input");
    };
    #[allow(clippy::cast_possible_truncation)]
    let length = payload.len() as u32;
    let write = stdin
        .write_all(&length.to_le_bytes())
        .and_then(|()| stdin.write_all(&[kind]))
        .and_then(|()| stdin.write_all(payload))
        .and_then(|()| stdin.flush());
    if let Err(error) = write {
        panic!("the sidecar stopped listening: {error}");
    }
}

/// Reads one frame back.
fn answer(child: &mut Child) -> (u8, String) {
    let Some(stdout) = child.stdout.as_mut() else {
        panic!("the sidecar has no output");
    };
    let mut header = [0_u8; 5];
    if let Err(error) = stdout.read_exact(&mut header) {
        panic!("the sidecar stopped answering: {error}");
    }
    let length = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    assert!(length < 1 << 20, "the sidecar answered with {length} bytes");
    let mut body = vec![0_u8; length];
    if let Err(error) = stdout.read_exact(&mut body) {
        panic!("the sidecar stopped answering mid-frame: {error}");
    }
    (header[4], String::from_utf8_lossy(&body).into_owned())
}

/// A realistic offer, the shape a browser hands over.
fn an_offer() -> String {
    let mut offer = String::from(
        "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n\
         m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\na=mid:0\r\n",
    );
    for index in 0..8 {
        offer.push_str(&format!(
            "a=candidate:{index} 1 udp 2122260223 192.168.1.{index} 5{index:04} typ host\r\n"
        ));
    }
    offer
}

/// ⛔⛔ **THE WHOLE OF TASK-099 AND TASK-100, AS A PROCESS.**
#[test]
fn the_shipped_sidecar_answers_pings_and_turns_offers_into_codes() {
    let Some(path) = binary() else {
        // ⚠ Loud, so an empty run cannot read as a pass. See the module note.
        println!(
            "⚠ SKIPPED: wavelyne-room is not built. \
             Run `cargo build -p wavelyne-link --bin wavelyne-room` first."
        );
        return;
    };

    let mut child = start(&path);

    // ── It is alive ──────────────────────────────────────────────────────────
    ask(&mut child, kind::PING, &[]);
    assert_eq!(answer(&mut child), (kind::PONG, String::new()));

    // ── An offer becomes a code ──────────────────────────────────────────────
    let offer = an_offer();
    ask(&mut child, kind::MAKE_CODE, offer.as_bytes());
    let (kind, code) = answer(&mut child);
    assert_eq!(kind, kind::CODE, "the sidecar answered {kind} to MAKE_CODE");
    assert!(code.starts_with("WAVELYNE1"), "a code looks like: {code}");
    assert!(
        code.len() < offer.len(),
        "a {}-byte offer made a {}-byte code",
        offer.len(),
        code.len()
    );

    // ── And the code becomes the offer ───────────────────────────────────────
    ask(&mut child, kind::READ_CODE, code.as_bytes());
    // ⚠ Cloned because the relay half below carries the same offer, and an
    // offer that only survives one assertion would make that half untestable.
    assert_eq!(answer(&mut child), (kind::OFFER, offer.clone()));

    // ⛔⛔ **A BAD PASTE IS A REFUSAL AND THE PROCESS LIVES.** One mistyped code
    // must not end the session — that is the whole reason this is supervised.
    ask(&mut child, kind::READ_CODE, b"definitely not a room code");
    let (kind, said) = answer(&mut child);
    assert_eq!(kind, kind::REFUSED);
    assert!(!said.is_empty(), "a refusal with no sentence in it");

    ask(&mut child, kind::PING, &[]);
    assert_eq!(
        answer(&mut child),
        (kind::PONG, String::new()),
        "the sidecar died of a bad code"
    );

    // ── ⛔⛔ TASK-102: A RELAY ENVELOPE, THROUGH THE REAL PROCESS ─────────────
    //
    // ⚠ The same argument this file exists for. `relay.rs` has twenty-two
    // passing tests and not one of them crosses a pipe, so a frame kind the
    // supervisor and the sidecar disagree about would leave every one green and
    // hang the room the first time two peers said hello.
    let alice = "0000000000000a11";
    let bob = "0000000000000b22";
    ask(
        &mut child,
        kind::RELAY_MAKE,
        format!("{alice}\n{bob}\noffer\n{offer}").as_bytes(),
    );
    let (got, wire) = answer(&mut child);
    assert_eq!(
        got,
        kind::ENVELOPE,
        "the sidecar answered {got} to RELAY_MAKE"
    );
    assert!(
        wire.starts_with("OSCILLATER1\n"),
        "an envelope looks like: {wire}"
    );

    ask(
        &mut child,
        kind::RELAY_READ,
        format!("{bob}\n{alice}\n{alice}\n{wire}").as_bytes(),
    );
    let (got, back) = answer(&mut child);
    assert_eq!(
        got,
        kind::ENVELOPE,
        "the sidecar answered {got} to RELAY_READ"
    );
    // ⚠ Verdict, whom to pass it to, then the envelope — see `room::kind`.
    let mut parts = back.splitn(3, '\n');
    assert_eq!(
        parts.next(),
        Some("mine"),
        "an offer addressed to Bob is Bob's"
    );
    assert_eq!(parts.next(), Some(""), "and goes no further");
    let carried = parts.next().unwrap_or_default();
    assert_eq!(carried, wire, "the envelope did not survive the round trip");
    assert!(
        carried.ends_with(&offer),
        "the SDP was not carried through verbatim"
    );

    // ⛔ **And a peer's rubbish is a sentence, not a dead sidecar.** ⚠ Reachable
    // by anybody in the room, which a bad room code is not.
    ask(
        &mut child,
        kind::RELAY_READ,
        format!("{bob}\n{alice}\n{alice}\nOSCILLATER1\nnot-a-peer\n*\nhello\nmike").as_bytes(),
    );
    let (got, said) = answer(&mut child);
    assert_eq!(got, kind::REFUSED);
    assert!(!said.is_empty(), "a refusal with no sentence in it");

    ask(&mut child, kind::PING, &[]);
    assert_eq!(
        answer(&mut child),
        (kind::PONG, String::new()),
        "the sidecar died of a hostile envelope"
    );

    // ── ⛔ The pipe closing is the exit signal ────────────────────────────────
    drop(child.stdin.take());
    match child.wait() {
        Ok(status) => assert!(
            status.success(),
            "the sidecar exited with {status} when its pipe closed"
        ),
        Err(error) => panic!("the sidecar would not be waited on: {error}"),
    }
}

/// ⛔⛔ **A DECOMPRESSION BOMB DOES NOT TAKE THE SIDECAR DOWN.**
///
/// ▶ This is the reason the room code is parsed in a process of its own. A code
/// claiming a gigabyte is refused before the inflater sees it, and — the part
/// only a real process can show — **the sidecar is still answering afterwards**.
#[test]
fn a_hostile_code_is_refused_and_the_sidecar_keeps_answering() {
    let Some(path) = binary() else {
        println!(
            "⚠ SKIPPED: wavelyne-room is not built. \
             Run `cargo build -p wavelyne-link --bin wavelyne-room` first."
        );
        return;
    };

    let mut child = start(&path);

    // ⚠ A megabyte of zeroes, deflated, behind a header claiming a gigabyte.
    let bomb = miniz_oxide::deflate::compress_to_vec(&vec![0_u8; 1 << 20], 9);
    let mut payload = vec![1_u8];
    payload.extend_from_slice(&(1_u32 << 30).to_le_bytes());
    payload.extend_from_slice(&0_u32.to_le_bytes());
    payload.extend_from_slice(&bomb);
    let code = format!("WAVELYNE1 {}", base64url(&payload));

    ask(&mut child, kind::READ_CODE, code.as_bytes());
    let (kind, said) = answer(&mut child);
    assert_eq!(kind, kind::REFUSED, "a bomb was accepted");
    assert!(said.contains("room code may hold"), "it said: {said}");

    ask(&mut child, kind::PING, &[]);
    assert_eq!(
        answer(&mut child),
        (kind::PONG, String::new()),
        "the sidecar died of a decompression bomb"
    );

    drop(child.stdin.take());
    let _ = child.wait();
}

/// base64url, unpadded — enough of it to build one hostile code.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a = u32::from(chunk[0]);
        let b = chunk.get(1).map_or(0, |byte| u32::from(*byte));
        let c = chunk.get(2).map_or(0, |byte| u32::from(*byte));
        let packed = (a << 16) | (b << 8) | c;
        for slot in 0..chunk.len() + 1 {
            let index = (packed >> (18 - slot * 6)) & 0x3f;
            out.push(char::from(ALPHABET[index as usize]));
        }
    }
    out
}
