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
//! this process's `stdin`, and this process encodes and serves them.
//!
//! ⛔ **Nothing is read from disk and no path crosses the boundary.** The
//! application already refuses to open a path the page supplied; handing this
//! process a *filename* would reintroduce exactly that, one process further out.
//! Samples, not paths.
//!
//! ## ⛔ The pipe closing is the exit signal
//!
//! Exactly as `wavelyne-hostproc` documents: if Wavelyne dies, this process's `stdin`
//! reaches end-of-file and it goes away. **There is no orphaned sidecar holding
//! a port open after the DAW has gone**, and no way for a phone to keep pulling
//! a song off a laptop whose owner has closed the application.

use std::io::{Read, Write};

use wavelyne_link::mixsir::Delivery;
use wavelyne_link::pair::{Pairing, SECRET_BYTES};
use wavelyne_link::serve::{self, Route};

// ⚠ A binary in this crate links the whole crate's dependency list.
use miniz_oxide as _;
use opus_pure as _;
use wavelyne_audio as _;
use rusty_mp3 as _;
use thiserror as _;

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

    let Some(delivery) = read_stems(&mut stdin) else {
        return;
    };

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
        return;
    };

    let manifest = delivery.manifest().to_json();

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
            Route::Manifest => Some((
                "application/json; charset=utf-8".to_owned(),
                manifest.clone().into_bytes(),
            )),
            Route::Stem { index, format } => delivery
                .bytes(index, format)
                .map(|(kind, bytes)| (kind.to_owned(), bytes.to_vec())),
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
fn read_stems(stdin: &mut impl Read) -> Option<Delivery> {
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
    // ⚠ Encoded once, here, so a phone asking for the same stem twice does not
    // make a producer wait twice. See `Delivery`.
    Delivery::encode(&parts, 2, 48_000).ok()
}
