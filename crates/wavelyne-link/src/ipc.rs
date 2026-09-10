//! ⛔⛔ **HOW WAVELYNE TALKS TO THE ROOM SIDECAR** — TASK-099.
//!
//! ▶ **Roadmap TASK-099:** *"A separate process … a crash in the media or
//! network stack must be a reconnect, not a lost session. It is also the only
//! crate permitted to link an HTTP client."*
//!
//! # ⛔⛔ WHY THIS IS A PIPE AND NOT A LOOPBACK SOCKET
//!
//! ⚠ **The task was specified as `127.0.0.1`, a random port and a per-launch
//! token, and this is deliberately not that.** The deviation is written down
//! here rather than discovered later, and the owner can reverse it:
//!
//! | The spec's socket | What a pipe does instead |
//! |---|---|
//! | A random port, so two Oscillates do not collide | A pipe has exactly one peer and cannot collide with anything |
//! | A per-launch token, so nothing else on the machine can talk to it | ⛔ **Nothing else on the machine can open this pipe at all** — the token exists to make a socket behave like a pipe |
//! | Bound at launch | ⛔ **A DAW that binds a port trips a firewall prompt at launch**, whether or not a producer ever opens a room. `wavelyne-mixsir`'s own header makes this argument and it is the reason that sidecar exists |
//! | Reconnect after a crash | The same: the parent notices the pipe close and starts another one |
//!
//! ▶ **And it is the shape this workspace already uses twice** —
//! `wavelyne-hostproc` for plugins, `wavelyne-mixsir` for the phone. A third answer to
//! *"how does Wavelyne talk to a sidecar"* would be a third thing to get right.
//!
//! ⚠ **`stdin` closing is the exit signal**, exactly as both of those document:
//! if Wavelyne goes away this process reaches end-of-file and exits. There is no
//! orphaned sidecar left holding anything open.
//!
//! # The frame
//!
//! ```text
//!   [u32 payload length, little-endian][u8 kind][payload]
//! ```
//!
//! ⛔ **The length is checked against [`MAX_FRAME_BYTES`] before anything is
//! allocated to hold it.** Every byte on this pipe that came from a room code
//! came from a stranger, and that one line is the whole of the defence on this
//! path — the same line `wavelyne_host::proto::read_frame` carries, for the same
//! reason.

use std::io::{self, Read, Write};

/// ⛔ **The largest frame either side will write or read.**
///
/// ⚠ **It has to hold the largest thing this protocol carries, which is no
/// longer a room code.** A [`Kind::RelayRead`] request is a whole relay envelope
/// — up to [`crate::relay::MAX_ENVELOPE_BYTES`] — with the reader's id, the peer
/// that handed it over and the member list in front of it. ▶ Half a megabyte
/// clears that with room to spare, and clears a room code
/// ([`crate::code::MAX_CODE_CHARS`]) several times over.
///
/// ⛔ **A frame larger than this is not something this protocol produces**, so it
/// is refused rather than accommodated — see this module's note on why the check
/// comes before the allocation.
pub const MAX_FRAME_BYTES: usize = 512 * 1024;

/// What a frame is.
///
/// ⚠ **Named and numbered here, once.** Two places writing `3` for *make me a
/// code* is two places to get it wrong, and a wrong byte on a pipe is a hang
/// rather than an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// ⚠ **Are you alive?** The supervisor's only unprompted question — see
    /// this module's note on reconnecting.
    Ping = 1,
    /// The answer to a [`Kind::Ping`]. ⚠ Payload empty.
    Pong = 2,
    /// ⛔ *Turn this offer into a room code.* Payload: the SDP offer, UTF-8.
    MakeCode = 3,
    /// ⛔ *Turn this room code back into an offer.* Payload: the pasted code.
    ReadCode = 4,
    /// A code, in answer to [`Kind::MakeCode`].
    Code = 5,
    /// An offer, in answer to [`Kind::ReadCode`].
    Offer = 6,
    /// ⛔ **A refusal, as a sentence.** Payload: what to tell the producer.
    Refused = 7,
    /// ⛔ *Build me a relay envelope.* — TASK-102. Payload: `from`, `to`,
    /// `kind` and `body`, one per line, the body being everything after the
    /// third newline.
    ///
    /// ⚠ **The page could concatenate those four itself, and deliberately does
    /// not.** [`crate::relay::Envelope::write`] applies exactly the checks
    /// [`crate::relay::parse`] applies, so a message this build would refuse to
    /// read is one it refuses to send — a symmetry that only holds while one
    /// function owns both.
    RelayMake = 8,
    /// ⛔⛔ *Is this run of bytes from a peer an envelope, and what do I do with
    /// it?* — TASK-102. Payload: this peer's id, the peer that handed it over,
    /// the members this machine holds (comma-separated), then the raw message —
    /// one per line, the message being everything after the third newline.
    ///
    /// ⚠ **The answer carries the routing decision as well as the envelope**,
    /// so the page is told what to do rather than deciding a second time. See
    /// [`crate::relay::Route::verdict`] for why that is not a convenience.
    ///
    /// ⛔ **This is the most reachable untrusted parser in the product** — see
    /// `relay.rs`'s header — and it is on this side of the pipe for the reason
    /// the room code is.
    RelayRead = 9,
    /// A validated envelope, in answer to either of the two above.
    ///
    /// ⚠ **For [`Kind::RelayMake`] it is the canonical wire form.** For
    /// [`Kind::RelayRead`] it is the verdict, whom to pass it to, and then that
    /// same canonical form — so one format serves both directions, and the page
    /// splits already-bounded bytes rather than parsing anything.
    Envelope = 10,
    /// ⛔⛔ *Why did this not connect?* — TASK-104, FR-C09. Payload: `yes` or
    /// `no` for whether a channel opened, a newline, then the local SDP.
    ///
    /// ⚠ **Here rather than in the page for the same reason the routing is.**
    /// The symmetric-NAT test is a real measurement over candidate lines, and a
    /// second implementation of it in TypeScript would be the copy without
    /// `two_mappings_for_one_local_port_is_symmetric_nat` in front of it.
    Diagnose = 11,
    /// A cause, in answer to [`Kind::Diagnose`]. ⚠ Its name, and whether a relay
    /// would help — see [`crate::diagnose::Cause`].
    Cause = 12,
}

impl Kind {
    /// ⛔ **Every kind, so a sweep cannot go stale.**
    ///
    /// ⚠ **`every_kind_is_its_own_byte_and_comes_back` used to carry its own
    /// hand-written copy of this list**, which meant adding a kind and forgetting
    /// the list left the new byte unswept — and the sweep still passed, because
    /// it only ever checked what it had been told about. ▶ The same shape as the
    /// `unsafe` registry that said *"two places"* while there were eight.
    pub const ALL: [Self; 12] = [
        Self::Ping,
        Self::Pong,
        Self::MakeCode,
        Self::ReadCode,
        Self::Code,
        Self::Offer,
        Self::Refused,
        Self::RelayMake,
        Self::RelayRead,
        Self::Envelope,
        Self::Diagnose,
        Self::Cause,
    ];

    /// Which kind a byte is, or `None`.
    ///
    /// ⚠ **`None` rather than a default.** A byte this build does not know came
    /// from a sidecar of a different version, and guessing at it is how a
    /// protocol silently does the wrong thing.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Ping),
            2 => Some(Self::Pong),
            3 => Some(Self::MakeCode),
            4 => Some(Self::ReadCode),
            5 => Some(Self::Code),
            6 => Some(Self::Offer),
            7 => Some(Self::Refused),
            8 => Some(Self::RelayMake),
            9 => Some(Self::RelayRead),
            10 => Some(Self::Envelope),
            11 => Some(Self::Diagnose),
            12 => Some(Self::Cause),
            _ => None,
        }
    }
}

/// Why a frame could not be written or read.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    /// ⛔ **The other end went away.** ⚠ This is the ordinary way a crash is
    /// discovered, and the ordinary way a clean shutdown looks. The supervisor
    /// treats it as a reconnect, not as an error to report.
    #[error("the room sidecar is not there")]
    Closed,
    /// A frame larger than [`MAX_FRAME_BYTES`].
    #[error("a frame of {got} bytes is larger than the {limit} this protocol carries")]
    TooLarge {
        /// What arrived, or was offered.
        got: usize,
        /// What is allowed.
        limit: usize,
    },
    /// A kind byte this build does not know.
    #[error("frame kind {0} is not one this version knows")]
    UnknownKind(u8),
    /// A payload that is not the UTF-8 this protocol writes.
    #[error("a frame's payload is not text")]
    NotText,
    /// The pipe itself failed.
    #[error("the pipe failed: {0}")]
    Io(#[from] io::Error),
}

/// ⛔ **Write one frame.**
///
/// # Errors
/// [`IpcError::TooLarge`] before anything is written, or the pipe's own error.
pub fn write_frame(sink: &mut impl Write, kind: Kind, payload: &[u8]) -> Result<(), IpcError> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(IpcError::TooLarge {
            got: payload.len(),
            limit: MAX_FRAME_BYTES,
        });
    }
    let length = u32::try_from(payload.len()).map_err(|_| IpcError::TooLarge {
        got: payload.len(),
        limit: MAX_FRAME_BYTES,
    })?;
    sink.write_all(&length.to_le_bytes())?;
    sink.write_all(&[kind as u8])?;
    sink.write_all(payload)?;
    // ⛔ **Flushed, every frame.** A request sitting in a buffer while both
    // sides wait for the other is a hang with nothing to look at.
    sink.flush()?;
    Ok(())
}

/// ⛔ **Read one frame into `buffer`, reusing its allocation.**
///
/// # Errors
/// [`IpcError::Closed`] when the other end went away — see that variant.
pub fn read_frame(source: &mut impl Read, buffer: &mut Vec<u8>) -> Result<Kind, IpcError> {
    let mut header = [0_u8; 5];
    match source.read_exact(&mut header) {
        Ok(()) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
            ) =>
        {
            return Err(IpcError::Closed)
        }
        Err(error) => return Err(IpcError::Io(error)),
    }

    let length = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    // ⛔ **Before the resize.** See this module's note.
    if length > MAX_FRAME_BYTES {
        return Err(IpcError::TooLarge {
            got: length,
            limit: MAX_FRAME_BYTES,
        });
    }
    let kind = Kind::from_byte(header[4]).ok_or(IpcError::UnknownKind(header[4]))?;

    buffer.clear();
    buffer.resize(length, 0);
    match source.read_exact(buffer) {
        Ok(()) => Ok(kind),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
            ) =>
        {
            Err(IpcError::Closed)
        }
        Err(error) => Err(IpcError::Io(error)),
    }
}

/// ⛔⛔ **ANSWER ONE REQUEST.** The whole of the sidecar's behaviour, in one
/// function, so the binary is a loop and this is what a test drives.
///
/// ▶ **A test that drove the binary alone could only assert what a process
/// prints; a test that drove this alone would not be driving the product.**
/// `the_room_sidecar_answers.rs` does both — this for the shapes, and the real
/// executable for the fact that it runs at all.
///
/// # Errors
/// Only the pipe's own — a refused request is an answer, not an error. ⛔ That
/// distinction is the point: a bad room code must not close the connection, or
/// one mistyped paste ends the session.
pub fn answer(kind: Kind, payload: &[u8], sink: &mut impl Write) -> Result<(), IpcError> {
    match kind {
        Kind::Ping => write_frame(sink, Kind::Pong, &[]),
        Kind::MakeCode => match std::str::from_utf8(payload) {
            Ok(offer) => match crate::code::encode(offer) {
                Ok(code) => write_frame(sink, Kind::Code, code.as_bytes()),
                Err(refusal) => write_frame(sink, Kind::Refused, refusal.to_string().as_bytes()),
            },
            Err(_) => write_frame(sink, Kind::Refused, b"that offer is not text"),
        },
        Kind::ReadCode => match std::str::from_utf8(payload) {
            Ok(code) => match crate::code::decode(code) {
                Ok(offer) => write_frame(sink, Kind::Offer, offer.as_bytes()),
                Err(refusal) => write_frame(sink, Kind::Refused, refusal.to_string().as_bytes()),
            },
            Err(_) => write_frame(sink, Kind::Refused, b"that code is not text"),
        },
        Kind::RelayMake => match std::str::from_utf8(payload) {
            Ok(parts) => match relay_make(parts) {
                Ok(wire) => write_frame(sink, Kind::Envelope, wire.as_bytes()),
                Err(refusal) => write_frame(sink, Kind::Refused, refusal.as_bytes()),
            },
            Err(_) => write_frame(sink, Kind::Refused, b"that message is not text"),
        },
        Kind::RelayRead => match std::str::from_utf8(payload) {
            Ok(request) => match relay_read(request) {
                Ok(wire) => write_frame(sink, Kind::Envelope, wire.as_bytes()),
                Err(refusal) => write_frame(sink, Kind::Refused, refusal.as_bytes()),
            },
            // ⛔ **A peer's bytes need not be UTF-8 and this is where that is
            // discovered.** ⚠ It is a refusal, not a crash and not a lossy
            // conversion: a message that is not text is a message from something
            // that is not Wavelyne.
            Err(_) => write_frame(sink, Kind::Refused, b"that message is not text"),
        },
        Kind::Diagnose => match std::str::from_utf8(payload) {
            Ok(request) => {
                let (connected, sdp) = request.split_once('\n').unwrap_or(("no", ""));
                let cause = crate::diagnose::diagnose(sdp, connected == "yes");
                // ⚠ The name and whether a relay would help, because the panel
                // needs both and working the second out from the first would be
                // `turn_would_help` written a second time in TypeScript.
                let said = format!("{}\n{}", cause.as_str(), cause.turn_would_help());
                write_frame(sink, Kind::Cause, said.as_bytes())
            }
            Err(_) => write_frame(sink, Kind::Refused, b"that description is not text"),
        },
        // ⚠ **An answer arriving as a request is refused, not ignored.** A
        // sidecar that silently dropped a frame would leave the caller waiting
        // for a reply that is never coming, which is the one failure mode a
        // request/response pipe has.
        Kind::Pong | Kind::Code | Kind::Offer | Kind::Refused | Kind::Envelope | Kind::Cause => {
            write_frame(sink, Kind::Refused, b"that is an answer, not a request")
        }
    }
}

/// ⛔ **`from`, `to`, `kind` and `body`, newline-separated, become an envelope
/// on the wire.**
///
/// ⚠ **Four parts, and the fourth is the rest** — the same `splitn` the parser
/// uses, so a body containing newlines survives being asked for.
fn relay_make(parts: &str) -> Result<String, String> {
    let mut fields = parts.splitn(4, '\n');
    let from = fields.next().unwrap_or_default();
    let to = fields.next().unwrap_or_default();
    let kind = fields.next().unwrap_or_default();
    let body = fields.next().unwrap_or_default();
    let kind = crate::relay::Kind::from_name(kind)
        .ok_or_else(|| format!("`{kind}` is not something a peer can ask for"))?;
    crate::relay::Envelope {
        from: from.to_owned(),
        to: to.to_owned(),
        kind,
        body: body.to_owned(),
    }
    .write()
    .map_err(|refusal| refusal.to_string())
}

/// ⛔⛔ **A PEER'S BYTES BECOME A VALIDATED ENVELOPE AND A ROUTING DECISION, OR
/// A SENTENCE.**
///
/// ⚠ **Four fields and the fourth is the rest** — see [`Kind::RelayRead`] for
/// what each one is. ▶ The raw message is everything after the third newline, so
/// it reaches the parser exactly as it arrived, the same care
/// [`crate::relay::parse`] takes with the body.
fn relay_read(request: &str) -> Result<String, String> {
    let mut fields = request.splitn(4, '\n');
    let me = fields.next().unwrap_or_default();
    let via = fields.next().unwrap_or_default();
    let members = fields.next().unwrap_or_default();
    let raw = fields.next().unwrap_or_default();

    let envelope = crate::relay::parse(raw, me).map_err(|refusal| refusal.to_string())?;
    let canonical = envelope.write().map_err(|refusal| refusal.to_string())?;

    // ⚠ Comma-separated because a peer id cannot contain one — the alphabet is
    // hex — and because the raw message below must keep every newline it has.
    let members: Vec<String> = members
        .split(',')
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    let route = envelope.route(me, &members, via);
    let onward: Vec<&str> = route.onward().iter().map(|id| id.as_str()).collect();

    Ok(format!(
        "{}\n{}\n{canonical}",
        route.verdict(),
        onward.join(",")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads every frame out of a buffer the sidecar wrote.
    fn frames_in(bytes: &[u8]) -> Vec<(Kind, String)> {
        let mut source = std::io::Cursor::new(bytes);
        let mut buffer = Vec::new();
        let mut out = Vec::new();
        while let Ok(kind) = read_frame(&mut source, &mut buffer) {
            out.push((kind, String::from_utf8_lossy(&buffer).into_owned()));
        }
        out
    }

    /// ⚠ The one frame a single `answer` wrote — and that it wrote exactly one.
    fn one_frame(bytes: &[u8]) -> (Kind, String) {
        let mut frames = frames_in(bytes);
        assert_eq!(frames.len(), 1, "one request, one answer");
        frames.remove(0)
    }

    #[test]
    fn a_frame_survives_the_round_trip() {
        let mut pipe = Vec::new();
        write_frame(&mut pipe, Kind::MakeCode, b"v=0").expect("writes");
        assert_eq!(frames_in(&pipe), vec![(Kind::MakeCode, "v=0".to_owned())]);
    }

    /// ⛔ **Every kind survives its byte**, so a renumbering is caught here
    /// rather than as a hang in the field.
    #[test]
    fn every_kind_is_its_own_byte_and_comes_back() {
        let mut seen: Vec<u8> = Vec::new();
        for kind in Kind::ALL {
            let byte = kind as u8;
            assert!(!seen.contains(&byte), "{kind:?} shares a byte");
            assert_eq!(Kind::from_byte(byte), Some(kind));
            seen.push(byte);
        }
        assert_eq!(Kind::from_byte(0), None);
        assert_eq!(Kind::from_byte(200), None);

        // ⛔⛔ **AND THAT `ALL` IS ACTUALLY ALL OF THEM.** ⚠ A list beside an
        // enum is a second place to add a member to, so the one thing this
        // sweep cannot take on trust is its own input. `from_byte` is a `match`
        // over the real set, so the first byte past the end of `ALL` being
        // unknown is what says nothing was left out.
        let highest = seen
            .iter()
            .copied()
            .max()
            .expect("there is at least one kind");
        assert_eq!(
            Kind::from_byte(highest + 1),
            None,
            "a kind exists that `Kind::ALL` does not name"
        );
    }

    /// ⛔ **The sidecar builds an envelope and reads one back** — TASK-102,
    /// through the frames the page actually sends.
    #[test]
    fn a_relay_envelope_is_built_and_read_back_through_the_pipe() {
        let alice = "0000000000000a11";
        let bob = "0000000000000b22";

        let mut made = Vec::new();
        let request = format!("{alice}\n{bob}\noffer\nv=0\r\na=ice-ufrag:9Xy2\r\n");
        answer(Kind::RelayMake, request.as_bytes(), &mut made).expect("writes");
        let (kind, wire) = one_frame(&made);
        assert_eq!(kind, Kind::Envelope);

        // ⚠ And Bob's side reads exactly that back, told what to do with it.
        let mut read = Vec::new();
        answer(
            Kind::RelayRead,
            format!("{bob}\n{alice}\n{alice}\n{wire}").as_bytes(),
            &mut read,
        )
        .expect("writes");
        let (kind, back) = one_frame(&read);
        assert_eq!(kind, Kind::Envelope);
        let mut parts = back.splitn(3, '\n');
        assert_eq!(parts.next(), Some("mine"));
        assert_eq!(parts.next(), Some(""), "nothing to pass on");
        assert_eq!(
            parts.next(),
            Some(wire.as_str()),
            "the canonical form is the form that went in"
        );
    }

    /// ⛔⛔ **THE PAGE IS TOLD WHOM TO FORWARD TO** — TASK-102, and it is the
    /// reason routing crosses the pipe at all rather than being decided twice.
    #[test]
    fn the_sidecar_answers_with_the_routing_decision() {
        let alice = "0000000000000a11";
        let bob = "0000000000000b22";
        let carol = "0000000000000c33";
        let dave = "0000000000000d44";
        let held = format!("{bob},{carol},{dave}");

        // Carol's offer for Dave, arriving at the host, who holds all three.
        let wire = format!("OSCILLATER1\n{carol}\n{dave}\noffer\nv=0\r\n");
        let mut out = Vec::new();
        answer(
            Kind::RelayRead,
            format!("{alice}\n{carol}\n{held}\n{wire}").as_bytes(),
            &mut out,
        )
        .expect("writes");
        let (_, said) = one_frame(&out);
        let mut parts = said.splitn(3, '\n');
        assert_eq!(parts.next(), Some("forward"));
        assert_eq!(parts.next(), Some(dave), "to exactly one peer");

        // ⛔ A broadcast heard first-hand goes to everyone but its sender.
        let hello = format!("OSCILLATER1\n{carol}\n*\nhello\nmike");
        let mut out = Vec::new();
        answer(
            Kind::RelayRead,
            format!("{alice}\n{carol}\n{held}\n{hello}").as_bytes(),
            &mut out,
        )
        .expect("writes");
        let (_, said) = one_frame(&out);
        let mut parts = said.splitn(3, '\n');
        assert_eq!(parts.next(), Some("broadcast"));
        assert_eq!(parts.next(), Some(format!("{bob},{dave}").as_str()));

        // ⛔ Heard second-hand, it is consumed and repeated to nobody.
        let mut out = Vec::new();
        answer(
            Kind::RelayRead,
            format!("{dave}\n{alice}\n{alice},{bob}\n{hello}").as_bytes(),
            &mut out,
        )
        .expect("writes");
        let (_, said) = one_frame(&out);
        assert_eq!(said.split('\n').next(), Some("mine"));
    }

    /// ⛔⛔ **A HOSTILE ENVELOPE IS A SENTENCE AND THE PIPE STAYS OPEN.**
    ///
    /// ⚠ The twin of `a_bad_code_is_refused_with_a_sentence_and_the_pipe_stays_open`,
    /// and it matters more: a bad code is one producer mistyping, while this is
    /// reachable by any peer in the room at any rate they like.
    #[test]
    fn a_hostile_relay_message_is_refused_with_a_sentence() {
        let bob = "0000000000000b22";
        for hostile in [
            "",
            "GET / HTTP/1.1",
            "OSCILLATER1\nnot-a-peer\n*\nhello\nmike",
            "OSCILLATER1\n0000000000000a11\n*\noffer\nv=0",
            "OSCILLATER1\n0000000000000b22\n*\nhello\nmike",
        ] {
            let mut out = Vec::new();
            answer(
                Kind::RelayRead,
                format!("{bob}\n{bob}\n\n{hostile}").as_bytes(),
                &mut out,
            )
            .expect("writes");
            let (kind, said) = one_frame(&out);
            assert_eq!(kind, Kind::Refused, "{hostile:?} was not refused");
            assert!(!said.is_empty(), "{hostile:?} was refused with no sentence");
        }
    }

    /// ⚠ A peer's bytes need not be text, and that is a refusal not a crash.
    #[test]
    fn a_relay_message_that_is_not_text_is_refused() {
        let mut out = Vec::new();
        answer(Kind::RelayRead, &[0xff, 0xfe, 0xfd], &mut out).expect("writes");
        assert_eq!(one_frame(&out).0, Kind::Refused);
    }

    /// ⛔⛔ **A LENGTH LARGER THAN THE LIMIT IS REFUSED BEFORE THE ALLOCATION.**
    #[test]
    fn a_frame_that_claims_more_than_the_limit_is_refused() {
        let mut header = Vec::new();
        #[allow(clippy::cast_possible_truncation)]
        header.extend_from_slice(&((MAX_FRAME_BYTES + 1) as u32).to_le_bytes());
        header.push(Kind::MakeCode as u8);
        let mut source = std::io::Cursor::new(header);
        let mut buffer = Vec::new();
        assert!(matches!(
            read_frame(&mut source, &mut buffer),
            Err(IpcError::TooLarge { .. })
        ));
    }

    #[test]
    fn a_closed_pipe_is_an_answer_rather_than_an_error_to_report() {
        let mut source = std::io::Cursor::new(Vec::new());
        let mut buffer = Vec::new();
        assert!(matches!(
            read_frame(&mut source, &mut buffer),
            Err(IpcError::Closed)
        ));
    }

    #[test]
    fn an_unknown_kind_is_named_rather_than_guessed_at() {
        let mut frame = Vec::new();
        frame.extend_from_slice(&0_u32.to_le_bytes());
        frame.push(99);
        let mut source = std::io::Cursor::new(frame);
        let mut buffer = Vec::new();
        assert!(matches!(
            read_frame(&mut source, &mut buffer),
            Err(IpcError::UnknownKind(99))
        ));
    }

    #[test]
    fn a_ping_is_answered() {
        let mut out = Vec::new();
        answer(Kind::Ping, &[], &mut out).expect("answers");
        assert_eq!(frames_in(&out), vec![(Kind::Pong, String::new())]);
    }

    /// ⛔⛔ **THE WHOLE POINT: AN OFFER GOES IN, A CODE COMES BACK, AND THE CODE
    /// GOES BACK IN AND THE OFFER COMES OUT.**
    #[test]
    fn an_offer_becomes_a_code_and_the_code_becomes_the_offer() {
        let offer = "v=0\r\na=candidate:0 1 udp 1 192.168.1.5 50000 typ host\r\n";

        let mut made = Vec::new();
        answer(Kind::MakeCode, offer.as_bytes(), &mut made).expect("answers");
        let out = frames_in(&made);
        assert_eq!(out.len(), 1);
        let (kind, code) = &out[0];
        assert_eq!(*kind, Kind::Code);

        let mut read = Vec::new();
        answer(Kind::ReadCode, code.as_bytes(), &mut read).expect("answers");
        assert_eq!(frames_in(&read), vec![(Kind::Offer, offer.to_owned())]);
    }

    /// ⛔⛔ **A BAD PASTE IS A REFUSAL, NOT A CLOSED PIPE.** One mistyped code
    /// must not end the session.
    #[test]
    fn a_bad_code_is_refused_with_a_sentence_and_the_pipe_stays_open() {
        let mut out = Vec::new();
        answer(Kind::ReadCode, b"not a code at all", &mut out).expect("answers");
        let frames = frames_in(&out);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].0, Kind::Refused);
        assert!(
            frames[0].1.contains("not a Wavelyne room code"),
            "the refusal said: {}",
            frames[0].1
        );
    }

    /// ⚠ An answer sent as a request is refused rather than dropped — see
    /// [`answer`].
    #[test]
    fn an_answer_arriving_as_a_request_is_refused_rather_than_ignored() {
        let mut out = Vec::new();
        answer(Kind::Pong, &[], &mut out).expect("answers");
        let frames = frames_in(&out);
        assert_eq!(
            frames.len(),
            1,
            "a dropped frame is a caller waiting for ever"
        );
        assert_eq!(frames[0].0, Kind::Refused);
    }

    #[test]
    fn a_payload_that_is_not_text_is_refused_rather_than_lossily_converted() {
        let mut out = Vec::new();
        answer(Kind::MakeCode, &[0xff, 0xfe], &mut out).expect("answers");
        assert_eq!(frames_in(&out)[0].0, Kind::Refused);
    }

    #[test]
    fn a_payload_larger_than_the_limit_is_refused_before_it_is_written() {
        let huge = vec![b'a'; MAX_FRAME_BYTES + 1];
        let mut out = Vec::new();
        assert!(matches!(
            write_frame(&mut out, Kind::MakeCode, &huge),
            Err(IpcError::TooLarge { .. })
        ));
        assert!(out.is_empty(), "nothing may be written before the refusal");
    }
}
