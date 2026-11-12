//! ⛔⛔ **`wavelyne-mixsir` — the sidecar that serves the phone.**
//!
//! ▶ MixSir prompt 4: *"A minimal HTTP server **in the sidecar**, bound to the
//! LAN."* This binary is that sidecar, and its existence is the architecture
//! rather than a packaging choice.
//!
//! ## ⛔ WHY THIS IS A SEPARATE PROCESS AND NOT A MODULE IN THE APP
//!
//! ⚠ **The obvious version — `src-tauri` depends on `wavelyne-link` — would break
//! two of the spec's rules at once**, and both are load-bearing:
//!
//! 1. § 3.1: *"the encoder goes in the SIDECAR. This is not a preference."* The
//!    application a producer runs would otherwise link an MP3 encoder and an
//!    Opus codec it never calls.
//! 2. § 4: *"the plugin never opens the socket … a plugin that binds a port is a
//!    plugin that trips a firewall prompt inside someone's DAW on first load."*
//!    Wavelyne is the host rather than a plugin, but the same reasoning holds for
//!    the same reason: **a DAW that binds a port in-process trips a firewall
//!    prompt at launch**, whether or not a producer ever pairs a phone.
//!
//! ▶ **So the port is bound here, by a process that only exists while a producer
//! is actually sending something to their phone.** No pairing, no process, no
//! firewall prompt. ⚠ It is the same shape `wavelyne-hostproc` already has, for a
//! neighbouring reason — that one exists so a plugin crash cannot take the DAW
//! down, this one so a socket cannot.
//!
//! ## ⚠ How the stems get here
//!
//! **Standard input, once, then the socket.** The application renders the song
//! (`wavelyne_app::bounce`), writes a tiny framed manifest and the raw samples to
//! this process's `stdin`, and this process encodes and serves them. ⚠ It binds
//! the port before it reads a sample, and says `ready` on `stdout` once it is
//! serving (`mixsir::READY`) — the application shows the QR only then — and an
//! early end says why by its exit code (`mixsir::exit`).
//!
//! ⛔ **Nothing is read from disk and no path crosses the boundary.** The
//! application already refuses to open a path the page supplied; handing this
//! process a *filename* would reintroduce exactly that, one process further out.
//! Samples, not paths.
//!
//! ## ⛔ After the stems: the phone's *Generate* (TASK-617)
//!
//! `stdin` goes on carrying one kind of line: whether the desk's MIDI Master
//! has the command door (`mixsir::DOOR_OPEN` / `DOOR_SHUT`), which `/door`
//! answers the page. A press on `/generate` while it is open is one line back
//! on `stdout` (`mixsir::PRESSED`), and the application, which hosts the
//! plugin, presses it. ⚠ This process hosts nothing and learns nothing of the
//! project: two words each way.
//!
//! ## ⛔ The pipe closing is the exit signal
//!
//! Exactly as `wavelyne-hostproc` documents: if Wavelyne dies, this process's `stdin`
//! reaches end-of-file and it goes away — ⚠ while it encodes and while it
//! serves, through a thread that does nothing but wait for that end (TASK-437). **There is no orphaned sidecar holding
//! a port open after the DAW has gone**, and no way for a phone to keep pulling
//! a song off a laptop whose owner has closed the application.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use wavelyne_link::mixsir::{self, Delivery};
use wavelyne_link::pair::{Pairing, SECRET_BYTES};
use wavelyne_link::serve::{self, Route};
use wavelyne_link::stream;

// ⚠ A binary in this crate links the whole crate's dependency list.
use miniz_oxide as _;
use opus_pure as _;
use wavelyne_audio as _;
use rusty_mp3 as _;
use thiserror as _;

/// What the session's JSON routes answer as.
const JSON: &str = "application/json; charset=utf-8";

fn main() {
    let mut stdin = std::io::stdin().lock();

    // ⛔ **The secret arrives from the application**, which owns the platform's
    // random source. ⚠ This process does not choose it: `pair::Pairing::open`
    // takes the bytes for exactly that reason — one place decides what "random"
    // means, and it is the one that already had to.
    let mut secret = [0_u8; SECRET_BYTES];
    if stdin.read_exact(&mut secret).is_err() {
        // ⚠ No stems, no secret, nothing to serve. Exit quietly: a sidecar that
        // printed a stack trace into a producer's terminal on an ordinary
        // shutdown would be noise they learn to ignore.
        return;
    }
    let mut pairing = Pairing::open(secret);

    // ⛔ **The port first, before a sample is read** (TASK-437): a port another
    // program holds is said at once — by the exit code the application turns
    // into a sentence — rather than after the whole song has crossed the pipe
    // and been encoded twice for nothing.
    let Ok(listener) = serve::bind() else {
        // ⛔ **The port is taken, or the platform refused.** ⚠ Reported on
        // `stderr`, which the application inherits — § 10 already records that
        // Windows Firewall prompts on first bind and macOS notarization needs
        // `com.apple.security.network.server`, so a refusal here is a thing the
        // producer needs told rather than a crash.
        let _ = writeln!(
            std::io::stderr(),
            "⛔ MixSir could not bind port {} — another program may be using it.",
            serve::PORT
        );
        std::process::exit(mixsir::exit::PORT_TAKEN);
    };

    let Some(parts) = read_stems(&mut stdin) else {
        std::process::exit(mixsir::exit::BAD_PAYLOAD);
    };

    // ⛔⛔ **AND FROM HERE ON, THE PIPE CLOSING ENDS THE PROCESS** — TASK-437.
    // ▶ The header always promised it; nothing read `stdin` after the stems,
    // so a sidecar went on serving the song after the application closed its
    // end — on *Stop*, on a quit, after a crash. ⚠ A thread of its own, so the
    // encode and the serving loop never have to look; the lock is let go first.
    drop(stdin);
    // ⛔⛔ **AND WHAT IT SAYS AFTER THEM: THE DOOR** — TASK-617. ⚠ Shut until the
    // application says the desk's MIDI Master has it (`mixsir::DOOR_OPEN`).
    let door = std::sync::Arc::new(AtomicBool::new(false));
    let told = std::sync::Arc::clone(&door);
    std::thread::spawn(move || {
        let mut input = std::io::stdin();
        let mut read = [0_u8; 256];
        let mut lines = mixsir::Lines::default();
        loop {
            match input.read(&mut read) {
                Ok(0) | Err(_) => std::process::exit(0),
                Ok(count) => lines.feed(&read[..count], |line| {
                    if let Some(open) = mixsir::door_word(line) {
                        told.store(open, Ordering::Relaxed);
                    }
                }),
            }
        }
    });

    // ⚠ Encoded once, here, so a phone asking for the same stem twice does not
    // make a producer wait twice. See `Delivery`.
    let Ok(delivery) = Delivery::encode(&parts, 2, 48_000) else {
        std::process::exit(mixsir::exit::ENCODE_FAILED);
    };
    // ⚠ Only the mix is kept past the encode — the one part the stream plays.
    let mut mix = parts
        .into_iter()
        .find(|(_, mix, _)| *mix)
        .map(|(_, _, samples)| samples);

    let manifest = delivery.manifest().to_json();

    // ⛔⛔ **THE ONE LINE ON `stdout`: SERVING.** The application shows the QR
    // only after it, so a phone is never sent to a port that is not answering
    // (or that answers as somebody else). See `mixsir::READY`.
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{}", mixsir::READY).and_then(|()| out.flush());

    // ⛔ **The stream, encoded once, on the first ask** — TASK-437. ⚠ Lazily,
    // because § 0 makes it the bonus: a producer who only downloads never pays
    // for an Opus encode. The mix's samples are let go the moment it is done.
    let mut ogg: Option<Vec<u8>> = None;

    for incoming in listener.incoming() {
        let Ok(mut stream) = incoming else { continue };

        // ⛔ **Every request goes through `serve_one`, which checks the token
        // BEFORE this closure is called.** A handler cannot serve audio to a
        // request that presented nothing, because it is never asked. ⚠ And
        // which gives the connection its read and write deadlines (CRR-5 /
        // SEC-4): this loop serves one connection at a time, so a socket that
        // says nothing is let go after `serve::READ_TIMEOUT` rather than
        // holding every phone's request behind it.
        let served = serve::serve_one(&mut stream, &mut pairing, |route| match route {
            // ⚠ The page and the files it is drawn with are compiled in, and
            // `serve::compiled_in` is the one place that says so.
            Route::Page | Route::Asset(_) => {
                serve::compiled_in(route).map(|(kind, bytes)| (kind.to_owned(), bytes.to_vec()))
            }
            Route::Manifest => Some((JSON.to_owned(), manifest.clone().into_bytes())),
            Route::Stem { index, format } => delivery
                .bytes(index, format)
                .map(|(kind, bytes)| (kind.to_owned(), bytes.to_vec())),
            Route::Stream => {
                if ogg.is_none() {
                    ogg = mix
                        .take()
                        .and_then(|samples| stream::whole(&samples, 2).ok());
                }
                ogg.as_ref()
                    .map(|bytes| (stream::CONTENT_TYPE.to_owned(), bytes.clone()))
            }
            Route::Door => Some((
                JSON.to_owned(),
                mixsir::door_json(door.load(Ordering::Relaxed)).into_bytes(),
            )),
            // ⛔ **Passed on only while the door is open**, and refused like an
            // unknown route otherwise. ⚠ The line is the whole of what this
            // process does: the press reaches the plugin through the
            // application, which hosts it.
            Route::Generate => {
                if !door.load(Ordering::Relaxed) {
                    return None;
                }
                let mut out = std::io::stdout();
                writeln!(out, "{}", mixsir::PRESSED)
                    .and_then(|()| out.flush())
                    .ok()
                    .map(|()| (JSON.to_owned(), mixsir::PRESS_JSON.as_bytes().to_vec()))
            }
        });
        if served.is_err() {
            // ⚠ One bad connection is not a reason to stop serving the others.
            continue;
        }

        // ⛔ **A pairing that closed itself takes the process with it.** Five bad
        // tokens and the session is dead — leaving the port open after that
        // would be a listener nobody can use and an attacker can keep probing.
        if !pairing.is_open() {
            break;
        }
    }
}

/// ⛔ **Read the stems from `stdin`, framed.**
///
/// The application writes, for each part: a `u32` name length, the name, a `u32`
/// sample count, then that many `f32`s — and finally a zero-length name to say
/// there are no more.
///
/// ⚠ **Every length is bounded before it reaches an allocator**, which is this
/// project's rule for anything arriving over a boundary. The application is
/// trusted, but a framing bug on either side must be a refusal rather than a
/// multi-gigabyte `Vec`.
///
/// ⚠ **Written twice on purpose**: the application's writer is
/// `wavelyne_app::phone::write_payload`, which may not import this crate, and
/// its tests decode with a copy of this reader — bounds and all — while
/// `the_sidecar_actually_serves` drives this one with an independent writer.
///
/// `None` for a malformed payload; otherwise each part as `(name, is_mix,
/// interleaved samples)`.
fn read_stems(stdin: &mut impl Read) -> Option<Vec<(String, bool, Vec<f32>)>> {
    /// ⚠ A track name. Anything longer is a framing error.
    const MAX_NAME: u32 = 1024;
    /// ⚠ Ten minutes of stereo at 48 kHz, which is `bounce::MAX_SONG_FRAMES`.
    const MAX_SAMPLES: u32 = 48_000 * 60 * 10 * 2;
    /// ⚠ The mix plus a track each. A project with more parts than this is not
    /// one a phone can draw a strip for anyway.
    const MAX_PARTS: usize = 128;

    let mut parts: Vec<(String, bool, Vec<f32>)> = Vec::new();
    loop {
        let mut length = [0_u8; 4];
        if stdin.read_exact(&mut length).is_err() {
            break;
        }
        let length = u32::from_le_bytes(length);
        // ⛔ Zero says "no more parts", which is how the application ends the
        // stream without this process guessing from a closed pipe.
        if length == 0 {
            break;
        }
        if length > MAX_NAME || parts.len() >= MAX_PARTS {
            return None;
        }

        let mut name = vec![0_u8; length as usize];
        stdin.read_exact(&mut name).ok()?;
        let name = String::from_utf8(name).ok()?;

        let mut flag = [0_u8; 1];
        stdin.read_exact(&mut flag).ok()?;
        let mix = flag[0] != 0;

        let mut count = [0_u8; 4];
        stdin.read_exact(&mut count).ok()?;
        let count = u32::from_le_bytes(count);
        if count == 0 || count > MAX_SAMPLES {
            return None;
        }

        let mut raw = vec![0_u8; count as usize * 4];
        stdin.read_exact(&mut raw).ok()?;
        let samples: Vec<f32> = raw
            .chunks_exact(4)
            .map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]]))
            .collect();

        parts.push((name, mix, samples));
    }

    if parts.is_empty() {
        return None;
    }
    Some(parts)
}
