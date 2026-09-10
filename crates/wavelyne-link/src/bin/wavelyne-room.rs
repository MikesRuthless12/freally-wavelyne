//! ⛔⛔ **`wavelyne-room` — the collaboration sidecar** — TASK-099.
//!
//! ▶ **Roadmap TASK-099:** *"A separate process … A crash in the media or
//! network stack must be a reconnect, not a lost session. It is also the only
//! crate permitted to link an HTTP client — `check-denylist.mjs` enforces
//! that."*
//!
//! ## ⛔ WHY THIS IS A SEPARATE PROCESS AND NOT A MODULE IN THE APPLICATION
//!
//! ⚠ **Two reasons, and neither is a preference.**
//!
//! 1. ⛔ **`src-tauri` may not depend on `wavelyne-link`.** This crate links an MP3
//!    encoder and an Opus codec for MixSir, and `build-mixsir-prompts.md` § 3.1
//!    is emphatic that *"the encoder goes in the SIDECAR"* — the application a
//!    producer runs must not carry codecs it never calls. So the room code
//!    cannot be computed in the application even though it is a pure function of
//!    a string, and that is what makes this process necessary rather than
//!    ceremonial.
//! 2. ⛔ **A pasted room code is the most untrusted input in the product.** It
//!    arrives from a stranger in a Discord server and it is *compressed*. A
//!    sidecar that dies of a decompression bomb is a reconnect; an application
//!    that dies of one is a producer's unsaved session. `code.rs` bounds it
//!    twice and this process is the third answer to the same question.
//!
//! ## ⛔ The pipe closing is the exit signal
//!
//! Exactly as `wavelyne-hostproc` and `wavelyne-mixsir` document: if Wavelyne dies, this
//! process's `stdin` reaches end-of-file and it goes away. **There is no
//! orphaned sidecar left running after the DAW has gone.**
//!
//! ⚠ **It answers frames and holds nothing.** There is no room state here yet —
//! peers, data channels and media live in the webview with PeerJS (TASK-101).
//! What this owns is the part that must not run in the application: turning an
//! offer into a code, and a code back into an offer.

use std::io::{Read, Write};

use wavelyne_link::ipc::{self, IpcError};

// ⚠ A binary in this crate links the whole crate's dependency list.
use miniz_oxide as _;
use opus_pure as _;
use wavelyne_audio as _;
use rusty_mp3 as _;
use thiserror as _;

fn main() {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    serve(&mut input, &mut output);
}

/// ⛔ **The loop, over any pair of carriers**, so a test can drive it without a
/// process — and `the_room_sidecar_answers.rs` drives the real executable as
/// well, because a loop that has never been spawned is a loop nobody has run.
fn serve(input: &mut impl Read, output: &mut impl Write) {
    let mut payload = Vec::new();
    loop {
        match ipc::read_frame(input, &mut payload) {
            Ok(kind) => {
                if ipc::answer(kind, &payload, output).is_err() {
                    // ⚠ **The other end went away mid-answer.** Nothing to
                    // report to, and nothing to clean up: exit quietly.
                    return;
                }
            }
            // ⛔ **The ordinary shutdown.** Wavelyne closed the pipe, or died.
            Err(IpcError::Closed) => return,
            Err(error) => {
                // ⛔⛔ **A BAD FRAME DOES NOT END THE SESSION IF IT CAN BE
                // ANSWERED.** A frame too large or of an unknown kind means the
                // stream is no longer aligned — the length that was read is not
                // a length — so there is nothing safe to skip to and the honest
                // move is to say why and stop. ⚠ Reported on `stderr`, which the
                // application inherits, rather than swallowed.
                eprintln!("wavelyne-room: {error}");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_link::ipc::Kind;

    /// Everything the sidecar wrote, as kinds and text.
    fn frames_in(bytes: &[u8]) -> Vec<(Kind, String)> {
        let mut source = std::io::Cursor::new(bytes);
        let mut buffer = Vec::new();
        let mut out = Vec::new();
        while let Ok(kind) = ipc::read_frame(&mut source, &mut buffer) {
            out.push((kind, String::from_utf8_lossy(&buffer).into_owned()));
        }
        out
    }

    #[test]
    fn it_answers_every_request_in_order_and_stops_when_the_pipe_closes() {
        let mut requests = Vec::new();
        ipc::write_frame(&mut requests, Kind::Ping, &[]).expect("writes");
        ipc::write_frame(&mut requests, Kind::MakeCode, b"v=0\r\n").expect("writes");

        let mut input = std::io::Cursor::new(requests);
        let mut output = Vec::new();
        serve(&mut input, &mut output);

        let answers = frames_in(&output);
        assert_eq!(answers.len(), 2, "one answer per request");
        assert_eq!(answers[0].0, Kind::Pong);
        assert_eq!(answers[1].0, Kind::Code);
    }

    /// ⛔ **A refused request does not stop the loop.** One mistyped paste must
    /// not end the session — the next request is still answered.
    #[test]
    fn a_refusal_is_followed_by_the_next_answer() {
        let mut requests = Vec::new();
        ipc::write_frame(&mut requests, Kind::ReadCode, b"rubbish").expect("writes");
        ipc::write_frame(&mut requests, Kind::Ping, &[]).expect("writes");

        let mut input = std::io::Cursor::new(requests);
        let mut output = Vec::new();
        serve(&mut input, &mut output);

        let answers = frames_in(&output);
        assert_eq!(answers.len(), 2);
        assert_eq!(answers[0].0, Kind::Refused);
        assert_eq!(answers[1].0, Kind::Pong);
    }

    /// ⚠ A stream that is no longer aligned stops, having answered what it could.
    #[test]
    fn a_frame_that_cannot_be_read_stops_the_loop_rather_than_looping_on_it() {
        let mut requests = Vec::new();
        ipc::write_frame(&mut requests, Kind::Ping, &[]).expect("writes");
        requests.extend_from_slice(&0_u32.to_le_bytes());
        requests.push(99);

        let mut input = std::io::Cursor::new(requests);
        let mut output = Vec::new();
        serve(&mut input, &mut output);

        assert_eq!(frames_in(&output).len(), 1, "the good request was answered");
    }
}
