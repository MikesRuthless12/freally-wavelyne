//! ⛔⛔ **THE ROOM SIDECAR, SUPERVISED** — TASK-099.
//!
//! ▶ **Roadmap TASK-099:** *"A crash in the media or network stack must be a
//! **reconnect**, not a lost session."* That sentence is this module: it starts
//! `wavelyne-room`, notices when it is not there any more, and starts another one.
//!
//! # ⛔⛔ WHY THE APPLICATION CANNOT JUST CALL `wavelyne_link::code`
//!
//! ⚠ **Because `src-tauri` may not depend on `wavelyne-link` at all.** That crate
//! links an MP3 encoder and an Opus codec for MixSir, and
//! `build-mixsir-prompts.md` § 3.1 is explicit: *"the encoder goes in the
//! SIDECAR. This is not a preference."* A dependency here would put two codecs
//! the application never calls inside the binary a producer runs, and would
//! also make `scripts/check-denylist.mjs`'s *"no HTTP client outside
//! `wavelyne-link`"* argument weaker by making that crate reachable from the app.
//!
//! ▶ **So the room code crosses a process boundary**, which is also where it
//! wants to be: a pasted code is compressed input from a stranger, and a sidecar
//! that dies of a decompression bomb is a reconnect rather than a lost session.
//!
//! # ⚠ Started on demand, not at launch
//!
//! ⛔ **No room, no process.** A DAW that spawns a network sidecar at startup is
//! a DAW that trips a firewall prompt on a machine where nobody has ever opened
//! a room. The first request starts it; the application closing takes it with
//! it, because the pipe closing is the sidecar's exit signal.
//!
//! # ⚠ WHAT THIS DOES NOT DO, SAID OUT LOUD
//!
//! ⚠ **There is no timeout on a request.** The lock is held across the write and
//! the read, so a sidecar that accepted a frame and then wedged would block every
//! later room command for the life of the session. ▶ It cannot wedge on anything
//! this protocol carries — `answer` is a match with no loops in it and no waits —
//! and the commands are `async`, so the window keeps drawing. **A watchdog is the
//! right thing to add the day the sidecar does something that can block**:
//! capture, encode, or a network read. It is not needed for deflate on 64 KiB,
//! and a timeout thread written before there is anything to time out is a second
//! synchronisation problem for no gain.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

/// ⛔ The binary this supervises, without a platform's extension.
pub const ROOM_BINARY: &str = "wavelyne-room";

/// ⚠ **An override, for a conformance run and for a packaged layout that moved
/// the binary** — the same escape hatch `wavelyne_host::sandbox::HOSTPROC_ENV` is,
/// and named the same way so there is one convention.
pub const ROOM_ENV: &str = "WAVELYNE_ROOM";

/// The largest answer this will read back.
///
/// ⚠ **The sidecar's own frame limit, mirrored** — `wavelyne_link::ipc::
/// MAX_FRAME_BYTES`. ⛔ Reading back less than the sidecar will write is a hang
/// rather than an error, so this number is not free to drift below it.
const MAX_ANSWER_BYTES: usize = 512 * 1024;

/// ⛔⛔ **WHY AN ASK DID NOT PRODUCE AN ANSWER — AND THE TWO ARE NOT ALIKE.**
///
/// ▶ **Found by `/code-review`.** Both used to come back as `Err(String)`, so
/// [`Room::ask`] could not tell a dead pipe from a mistyped room code — and its
/// one retry therefore **killed and respawned the sidecar every time a producer
/// pasted a bad code**, showed them the same refusal twice concatenated, and did
/// it while this module's own doc comment said that must not happen.
#[derive(Debug)]
enum Asked {
    /// ⛔ **The sidecar answered, and the answer was no.** A sentence for the
    /// producer, and **not** a reason to restart anything.
    Refused(String),
    /// ⚠ The pipe, the process or the protocol failed. This one is worth one
    /// retry, because a sidecar that died between two requests is a reconnect.
    Broken(String),
}

impl Asked {
    /// The sentence, whichever it is.
    fn message(self) -> String {
        match self {
            Self::Refused(said) | Self::Broken(said) => said,
        }
    }
}

/// ⛔ **The sidecar, or nothing yet.**
///
/// ⚠ **A `Mutex` over an `Option<Child>` and not a thread.** Every request is
/// one frame out and one frame back; a reader thread with a channel would be a
/// second synchronisation problem for a protocol that has no unsolicited
/// messages in it. ▶ If the room ever pushes events, that is when this grows a
/// thread, and not before.
#[derive(Default)]
pub struct Room {
    child: Mutex<Option<Child>>,
}

impl std::fmt::Debug for Room {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Room").finish_non_exhaustive()
    }
}

/// Where `wavelyne-room` could be, given a directory to start from.
///
/// ⚠ **Two places, and the second is not a fallback for a broken install** —
/// beside the application is where the bundler puts it, one level up is where
/// `cargo` puts it relative to a test binary. The same two
/// `wavelyne_host::sandbox::hostproc_candidates` looks in, for the same reason.
#[must_use]
pub fn room_candidates(directory: &std::path::Path) -> Vec<PathBuf> {
    // ⚠ **Named from [`ROOM_BINARY`]**, so the crate, the bundle entry and the
    // lookup cannot drift apart — the drift that made `wavelyne-hostproc` missing
    // from every installer for a whole phase.
    let name = if cfg!(windows) {
        format!("{ROOM_BINARY}.exe")
    } else {
        ROOM_BINARY.to_owned()
    };
    let mut candidates = vec![directory.join(&name)];
    if let Some(parent) = directory.parent() {
        candidates.push(parent.join(&name));
    }
    candidates
}

/// ⛔ **Where the sidecar is.**
///
/// # Errors
/// A sentence, when this process cannot say where it is — a broken
/// installation rather than anything a producer did.
pub fn room_binary() -> Result<PathBuf, String> {
    if let Some(over) = std::env::var_os(ROOM_ENV) {
        return Ok(PathBuf::from(over));
    }
    let exe = std::env::current_exe().map_err(|error| format!("current executable: {error}"))?;
    let directory = exe
        .parent()
        .ok_or_else(|| "the executable has no directory".to_owned())?;
    let candidates = room_candidates(directory);
    Ok(candidates
        .iter()
        .find(|candidate| candidate.exists())
        .cloned()
        // ⚠ The first candidate, so an error names where a shipped application
        // would have looked rather than where a test would.
        .unwrap_or_else(|| candidates[0].clone()))
}

impl Room {
    /// ⛔⛔ **ASK THE SIDECAR SOMETHING, STARTING IT IF IT IS NOT THERE.**
    ///
    /// `kind` is what to ask and `expect` is the only answer that is not a
    /// surprise — both are `wavelyne_link::ipc::Kind` byte values, see
    /// [`self::kind`]. The payload and the answer are both text.
    ///
    /// ⛔ **An answer of the wrong kind is a refusal.** A sidecar that replied
    /// to *make me a code* with an offer is one whose protocol has drifted from
    /// this build's, and taking its word for it would put the wrong string in
    /// front of a producer with nothing to say it was wrong.
    ///
    /// ⛔ **One retry, and exactly one, and ONLY for a broken pipe.** A sidecar
    /// that died between two requests is a reconnect; a sidecar that dies on
    /// every request is a broken installation, and retrying that for ever is a
    /// frozen application. ▶ The second failure is reported with its reason.
    ///
    /// ⛔⛔ **A REFUSAL IS NOT RETRIED.** It is the sidecar's *answer* — one
    /// mistyped room code must not kill the process and start another. See
    /// [`Asked`], and the review that found this doing exactly that.
    ///
    /// # Errors
    /// A sentence for the producer.
    pub fn ask(&self, kind: u8, expect: u8, payload: &str) -> Result<String, String> {
        match self.ask_once(kind, expect, payload) {
            Ok(answer) => Ok(answer),
            Err(Asked::Refused(said)) => Err(said),
            Err(Asked::Broken(first)) => {
                // ⚠ **The dead child is dropped before the second attempt**, so
                // the retry starts a process rather than writing into a pipe
                // whose far end has gone.
                self.forget();
                self.ask_once(kind, expect, payload).map_err(|second| {
                    format!(
                        "{} (and again after restarting it: {first})",
                        second.message()
                    )
                })
            }
        }
    }

    /// ⛔ **Stops the sidecar, if one is running.**
    ///
    /// ⚠ **Closing the pipe is enough** — that is the sidecar's exit signal, and
    /// dropping the `Child`'s `stdin` closes it. `kill` is the backstop for a
    /// process that is wedged rather than the ordinary path.
    pub fn stop(&self) {
        self.forget();
    }

    /// ⚠ **Which process is running**, so a gate can prove a refusal did not
    /// replace it. ⛔ Test-only: nothing in the product may care which PID it is.
    #[cfg(test)]
    fn child_id(&self) -> Option<u32> {
        self.child
            .lock()
            .ok()
            .and_then(|held| held.as_ref().map(std::process::Child::id))
    }

    fn forget(&self) {
        if let Ok(mut held) = self.child.lock() {
            if let Some(mut child) = held.take() {
                // ⚠ Both halves: the pipe first, which is the polite exit, then
                // the kill for a process that did not take it.
                drop(child.stdin.take());
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn ask_once(&self, kind: u8, expect: u8, payload: &str) -> Result<String, Asked> {
        let mut held = self
            .child
            .lock()
            .map_err(|_| Asked::Broken("the room sidecar is in an unknown state".to_owned()))?;
        if held.is_none() {
            *held = Some(spawn().map_err(Asked::Broken)?);
        }
        let child = held
            .as_mut()
            .ok_or_else(|| Asked::Broken("the room sidecar did not start".to_owned()))?;

        let stdin = child
            .stdin
            .as_mut()
            .ok_or_else(|| Asked::Broken("the room sidecar has no input".to_owned()))?;
        write_frame(stdin, kind, payload.as_bytes()).map_err(Asked::Broken)?;

        let stdout = child
            .stdout
            .as_mut()
            .ok_or_else(|| Asked::Broken("the room sidecar has no output".to_owned()))?;
        let (answer_kind, body) = read_frame(stdout).map_err(Asked::Broken)?;

        // ⛔ **A refusal is the sidecar's answer, not a failure of the pipe.**
        // It carries the sentence a producer reads, and it must not trigger the
        // retry — a mistyped code would otherwise restart the process.
        if answer_kind == kind::REFUSED {
            return Err(Asked::Refused(body));
        }
        // ⚠ **A wrong KIND is broken, not refused.** The protocol has drifted,
        // and a restart is exactly the right thing to try once.
        if answer_kind != expect {
            return Err(Asked::Broken(format!(
                "the room sidecar answered with a {answer_kind} where a {expect} was expected"
            )));
        }
        Ok(body)
    }
}

/// ⛔ **The frame kinds, mirrored from `wavelyne_link::ipc::Kind`.**
///
/// ⚠ **Mirrored rather than imported, because the dependency is the thing being
/// avoided** — see this module's header. ▶ `the_room_sidecar_answers` drives the
/// real binary with these numbers, so a renumbering on either side is a red test
/// rather than a hang.
pub mod kind {
    /// Are you alive?
    pub const PING: u8 = 1;
    /// The answer to a ping.
    pub const PONG: u8 = 2;
    /// Turn this offer into a room code.
    pub const MAKE_CODE: u8 = 3;
    /// Turn this room code back into an offer.
    pub const READ_CODE: u8 = 4;
    /// A code, in answer to [`MAKE_CODE`].
    pub const CODE: u8 = 5;
    /// An offer, in answer to [`READ_CODE`].
    pub const OFFER: u8 = 6;
    /// A refusal, as a sentence.
    pub const REFUSED: u8 = 7;
    /// ⛔ Build a relay envelope — TASK-102. Payload: `from`, `to`, `kind` and
    /// `body`, newline-separated.
    pub const RELAY_MAKE: u8 = 8;
    /// ⛔⛔ Validate a peer's message and route it — TASK-102. Payload: this
    /// peer's id, the peer that handed it over, the members this machine holds
    /// (comma-separated), then the raw bytes — one per line, the message being
    /// everything after the third newline.
    pub const RELAY_READ: u8 = 9;
    /// A validated envelope, in answer to either of the two above.
    pub const ENVELOPE: u8 = 10;
    /// ⛔ Why a connection did not form — TASK-104. Payload: `yes`/`no` for
    /// whether a channel opened, a newline, then the local SDP.
    pub const DIAGNOSE: u8 = 11;
    /// A cause and whether a relay would help, in answer to [`DIAGNOSE`].
    pub const CAUSE: u8 = 12;
}

/// Starts the sidecar with its pipes.
fn spawn() -> Result<Child, String> {
    let binary = room_binary()?;
    let mut command = Command::new(&binary);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // ⚠ **`stderr` is inherited**, so a sidecar that cannot start says why
        // in the terminal a developer already has open. Piping it would need a
        // reader nobody wrote, and an unread pipe eventually blocks the writer.
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        // ⛔ **No console window.** A spawned console application flashes one on
        // Windows, and a DAW that blinks a black box when a producer opens a
        // room looks broken. ⚠ `CREATE_NO_WINDOW`.
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.spawn().map_err(|error| {
        // ⛔⛔ **THE PATH IS NOT IN THE SENTENCE, AND THAT IS DELIBERATE.**
        //
        // ⚠ **It used to be**, and this string reaches the room panel through
        // `Room::ask`'s refusal — so a producer whose sidecar was missing was
        // shown their own install path, which on Windows contains their user
        // name. ▶ It also bypassed `crash::redact`, whose whole job is stripping
        // absolute paths. Found by the Phase 9 security review.
        //
        // ⚠ **The path is still printed to `stderr`**, which a developer
        // running from a terminal has and a producer does not. The file name is
        // enough for anybody diagnosing an installation.
        eprintln!(
            "wavelyne: the room sidecar could not start ({}): {error}",
            binary.display()
        );
        format!("the room sidecar ({ROOM_BINARY}) could not start: {error}")
    })
}

/// `[u32 length][u8 kind][payload]`, the shape `wavelyne_link::ipc` reads.
///
/// ⚠ **Written twice on purpose, like [`self::kind`] and for the same
/// reason** — this module may not import that crate. ▶
/// `the_room_sidecar_answers` drives the real binary with this exact byte
/// layout, so the two copies cannot drift without a red test.
fn write_frame(sink: &mut impl Write, kind: u8, payload: &[u8]) -> Result<(), String> {
    if payload.len() > MAX_ANSWER_BYTES {
        return Err("that is too large to send to the room sidecar".to_owned());
    }
    let length = u32::try_from(payload.len())
        .map_err(|_| "that is too large to send to the room sidecar".to_owned())?;
    sink.write_all(&length.to_le_bytes())
        .and_then(|()| sink.write_all(&[kind]))
        .and_then(|()| sink.write_all(payload))
        .and_then(|()| sink.flush())
        .map_err(|error| format!("the room sidecar stopped listening: {error}"))
}

/// One frame back. ⛔ The length is bounded before the buffer is sized.
fn read_frame(source: &mut impl Read) -> Result<(u8, String), String> {
    let mut header = [0_u8; 5];
    source
        .read_exact(&mut header)
        .map_err(|error| format!("the room sidecar stopped answering: {error}"))?;
    let length = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    if length > MAX_ANSWER_BYTES {
        return Err("the room sidecar answered with more than it should".to_owned());
    }
    let mut body = vec![0_u8; length];
    source
        .read_exact(&mut body)
        .map_err(|error| format!("the room sidecar stopped answering: {error}"))?;
    let text = String::from_utf8(body)
        .map_err(|_| "the room sidecar answered with nonsense".to_owned())?;
    Ok((header[4], text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `cargo` put the sidecar, or `None` if it was not built.
    ///
    /// ⚠ The test binary lives in `target/<profile>/deps/`, which is exactly
    /// what [`room_candidates`] looks two places for — so this needs no
    /// environment variable, and a test that needed one would be a test that
    /// quietly stopped testing.
    fn sidecar() -> Option<std::path::PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let directory = exe.parent()?;
        room_candidates(directory)
            .into_iter()
            .find(|candidate| candidate.is_file())
    }

    /// ⛔⛔ **A REFUSAL DOES NOT RESTART THE SIDECAR.**
    ///
    /// ▶ **Found by `/code-review`.** `ask_once` returned `Err(String)` for a
    /// refusal and for a broken pipe alike, so `ask` could not tell them apart
    /// and its one retry **killed and respawned the process every time a producer
    /// pasted a bad room code** — then showed them the same refusal twice, joined
    /// by *"and again after restarting it"*. This module's own doc comment said
    /// that must not happen while it was happening.
    ///
    /// ⚠ **Driven against the real binary**, because the bug is entirely in what
    /// happens to the *process*, and a mocked pipe has none.
    #[test]
    fn a_refused_code_does_not_kill_and_respawn_the_sidecar() {
        if sidecar().is_none() {
            // ⚠ Loud, so an empty run cannot read as a pass — HANDOFF trap 15.
            println!(
                "⚠ SKIPPED: wavelyne-room is not built. \
                 Run `cargo build -p wavelyne-link --bin wavelyne-room` first."
            );
            return;
        }
        // ⚠ **No environment override.** This crate denies `unsafe`, `set_var`
        // is unsafe from the 2024 edition, and none of it is needed: the test
        // binary lives in `target/<profile>/deps/`, which is exactly the second
        // place [`room_candidates`] looks — so `room_binary` finds the same file
        // `sidecar()` just did.
        let room = Room::default();

        // A good ask, to get a process running.
        let code = room
            .ask(kind::MAKE_CODE, kind::CODE, "v=0\r\n")
            .expect("an offer encodes");
        assert!(code.starts_with("WAVELYNE1"));
        let first = room.child_id().expect("a sidecar is running");

        // ⛔ **The bad paste.**
        let refusal = room
            .ask(kind::READ_CODE, kind::OFFER, "definitely not a room code")
            .expect_err("a bad code is refused");
        assert!(
            !refusal.contains("restarting it"),
            "a refusal was retried: {refusal}"
        );

        assert_eq!(
            room.child_id(),
            Some(first),
            "the sidecar was killed and respawned over a mistyped code"
        );

        // ⚠ And it is still answering, which is the point of not restarting it.
        assert!(room.ask(kind::PING, kind::PONG, "").is_ok());
        room.stop();
    }

    #[test]
    fn a_frame_is_the_shape_the_sidecar_reads() {
        let mut out = Vec::new();
        write_frame(&mut out, kind::MAKE_CODE, b"v=0").expect("writes");
        assert_eq!(&out[..4], &3_u32.to_le_bytes());
        assert_eq!(out[4], kind::MAKE_CODE);
        assert_eq!(&out[5..], b"v=0");
    }

    #[test]
    fn a_frame_comes_back_out() {
        let mut framed = Vec::new();
        write_frame(&mut framed, kind::PONG, b"").expect("writes");
        let mut source = std::io::Cursor::new(framed);
        assert_eq!(
            read_frame(&mut source).expect("reads"),
            (kind::PONG, String::new())
        );
    }

    /// ⛔ **An answer claiming more than the limit is refused before the
    /// allocation.** The sidecar is trusted less than the application, not more.
    #[test]
    fn an_answer_larger_than_the_limit_is_refused_before_it_is_held() {
        let mut framed = Vec::new();
        #[allow(clippy::cast_possible_truncation)]
        framed.extend_from_slice(&((MAX_ANSWER_BYTES + 1) as u32).to_le_bytes());
        framed.push(kind::PONG);
        let mut source = std::io::Cursor::new(framed);
        assert!(read_frame(&mut source).is_err());
    }

    /// ⚠ Both places the binary can be, in the order they are looked in.
    #[test]
    fn the_sidecar_is_looked_for_beside_the_application_first() {
        let candidates = room_candidates(std::path::Path::new("/somewhere/deps"));
        assert_eq!(candidates.len(), 2);
        assert!(candidates[0].starts_with("/somewhere/deps"));
        assert!(candidates[1].starts_with("/somewhere"));
    }

    /// ⚠ Stopping one that never started is not an error — which matters,
    /// because the application stops it on every exit whether a producer opened
    /// a room or not.
    #[test]
    fn stopping_a_sidecar_that_never_started_is_not_an_error() {
        let room = Room::default();
        room.stop();
    }
}
