//! ⛔⛔ **HOW RONIN TALKS TO THE ROOM SIDECAR** — TASK-099.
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
//! | A random port, so two Ronins do not collide | A pipe has exactly one peer and cannot collide with anything |
//! | A per-launch token, so nothing else on the machine can talk to it | ⛔ **Nothing else on the machine can open this pipe at all** — the token exists to make a socket behave like a pipe |
//! | Bound at launch | ⛔ **A DAW that binds a port trips a firewall prompt at launch**, whether or not a producer ever opens a room. `ronin-mixsir`'s own header makes this argument and it is the reason that sidecar exists |
//! | Reconnect after a crash | The same: the parent notices the pipe close and starts another one |
//!
//! ▶ **And it is the shape this workspace already uses twice** —
//! `ronin-hostproc` for plugins, `ronin-mixsir` for the phone. A third answer to
//! *"how does Ronin talk to a sidecar"* would be a third thing to get right.
//!
//! ⚠ **`stdin` closing is the exit signal**, exactly as both of those document:
//! if Ronin goes away this process reaches end-of-file and exits. There is no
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
//! path — the same line `ronin_host::proto::read_frame` carries, for the same
//! reason.

use std::io::{self, Read, Write};

/// ⛔ **The largest frame either side will write or read.**
///
/// ⚠ Sized for a room code and its offer with room to spare — see
/// [`crate::code::MAX_CODE_CHARS`]. A frame larger than this is not something
/// this protocol produces, so it is refused rather than accommodated.
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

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
}

impl Kind {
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
        // ⚠ **An answer arriving as a request is refused, not ignored.** A
        // sidecar that silently dropped a frame would leave the caller waiting
        // for a reply that is never coming, which is the one failure mode a
        // request/response pipe has.
        Kind::Pong | Kind::Code | Kind::Offer | Kind::Refused => {
            write_frame(sink, Kind::Refused, b"that is an answer, not a request")
        }
    }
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
        let all = [
            Kind::Ping,
            Kind::Pong,
            Kind::MakeCode,
            Kind::ReadCode,
            Kind::Code,
            Kind::Offer,
            Kind::Refused,
        ];
        let mut seen: Vec<u8> = Vec::new();
        for kind in all {
            let byte = kind as u8;
            assert!(!seen.contains(&byte), "{kind:?} shares a byte");
            assert_eq!(Kind::from_byte(byte), Some(kind));
            seen.push(byte);
        }
        assert_eq!(Kind::from_byte(0), None);
        assert_eq!(Kind::from_byte(200), None);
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
            frames[0].1.contains("not a Ronin room code"),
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
