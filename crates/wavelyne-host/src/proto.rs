//! ⛔ **The wire between Wavelyne and a plugin sandbox** — TASK-067.
//!
//! ## Why a pipe and not shared memory
//!
//! ⚠ **`prd.md` § 2.6 says "audio and events cross by shared-memory ring", and
//! this is a pipe. That is a deliberate change and here is the whole argument.**
//!
//! A shared-memory ring needs a mapped region, which means `unsafe` in a
//! workspace whose manifest lists the *two* places unsafe is permitted and says
//! **"a third site is a conversation, not an edit."** So the question is what
//! the ring would buy, and the answer turns on where the IPC actually happens.
//!
//! ⛔ **It never happens on the audio thread.** A hosted plugin is a transform,
//! not a source, so it cannot be rendered ahead the way `player::PlayerBank`
//! renders clips ahead — its input does not exist until the block before it is
//! finished. Every out-of-process host resolves that the same way: the plugin
//! runs **one block behind**, and that block is declared to plugin-delay
//! compensation. Wavelyne does the same. What crosses the pipe therefore crosses on
//! a worker thread, with a whole block of wall-clock to do it in.
//!
//! At 48 kHz with a 512-frame block that is about 94 exchanges a second of
//! roughly 4 KB each way — under a megabyte a second, on a local pipe, with 10
//! ms of slack per exchange. ⚠ **A ring would remove a memcpy that is not the
//! cost.** It would also remove the one property that makes this design safe:
//! a pipe **closes when the child dies**, so a crashed sandbox is a read
//! returning zero bytes rather than a region that still maps and still contains
//! last block's audio. FR-042 is easier to keep with the pipe than without it.
//!
//! ⚠ **It is reversible without touching a caller.** Everything above
//! [`Transport`] speaks in whole messages; swapping the carrier is a new
//! implementation of one trait. If a measurement ever asks for the ring, that is
//! the change — and it comes with the unsafe-site conversation the manifest
//! requires.
//!
//! ## ⛔ Every length is bounded before it is allocated for
//!
//! `prd.md` § 2.7: *"the bug Freally MIDI Master found in `nih-plug` — an
//! untrusted `u64` handed to `Vec::with_capacity`, aborting the process — must
//! not be reproduced here."* A sandbox is somebody else's code in a process
//! Wavelyne started; its output is exactly as untrusted as a project file. Every
//! `decode` here checks the count against a constant **before** it reserves,
//! and `hostile_lengths_are_refused_before_they_are_allocated_for` is the gate.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

use crate::device::{
    Activation, BusLayout, DeviceDescriptor, Event, NoteExpressionKind, ParamId, ParamInfo,
    PluginFormat, TransportInfo, MAX_BLOCK_EVENTS, MAX_STATE_BYTES,
};

/// ⛔ **The largest frame this protocol will read.**
///
/// Sized by the biggest legitimate message, which is a state blob: 64 MiB plus
/// a JSON envelope. ⚠ Anything larger is refused **before** a buffer is
/// reserved, so a corrupt or hostile length is an error with a number in it
/// rather than an out-of-memory abort.
pub const MAX_FRAME_BYTES: usize = MAX_STATE_BYTES + 64 * 1024;

/// The largest audio block that may cross the wire, in frames.
///
/// ⚠ The same ceiling [`Activation::is_plausible`] enforces, restated here
/// because a decoder may not assume the encoder was well behaved.
pub const MAX_WIRE_FRAMES: u32 = 65_536;

/// The most channels one process message may carry, in one direction.
pub const MAX_WIRE_CHANNELS: u32 = 64;

/// What a frame carries.
///
/// ⚠ A `u8` on the wire rather than a serde-tagged enum: the kind has to be
/// readable before the payload is parsed, because the payload's *format*
/// depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameKind {
    /// A [`ControlRequest`], as JSON. Host to sandbox.
    ControlRequest = 1,
    /// A [`ControlResponse`], as JSON. Sandbox to host.
    ControlResponse = 2,
    /// A [`ProcessRequest`], as packed binary. Host to sandbox.
    ProcessRequest = 3,
    /// A [`ProcessResponse`], as packed binary. Sandbox to host.
    ProcessResponse = 4,
    /// ⛔⛔ **"TAKE THIS STATE" — THE RAW BYTES, AND NOTHING ELSE.** Host to
    /// sandbox; the sandbox answers it like any [`ControlRequest`].
    ///
    /// ▶ H1, review item 2. A state used to cross inside the JSON of
    /// [`ControlRequest::LoadState`] as an array of numbers — about 3.6
    /// characters a byte — so a state past ~19 MB was larger than
    /// [`MAX_FRAME_BYTES`] once encoded, and `write_frame` refused it. On the host
    /// that ended the writer thread and closed the sandbox's stdin; in the
    /// sandbox it ended the loop. ⚠ Raw, a state up to [`MAX_STATE_BYTES`] always
    /// fits, which is what the frame limit was sized for in the first place.
    StateRequest = 5,
    /// ⛔ **"HERE IS MY STATE" — THE RAW BYTES.** Sandbox to host, the answer
    /// to [`ControlRequest::SaveState`]. See [`Self::StateRequest`].
    StateResponse = 6,
}

impl FrameKind {
    /// The kind a byte stands for, or `None` for a byte no version ever used.
    #[must_use]
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::ControlRequest),
            2 => Some(Self::ControlResponse),
            3 => Some(Self::ProcessRequest),
            4 => Some(Self::ProcessResponse),
            5 => Some(Self::StateRequest),
            6 => Some(Self::StateResponse),
            _ => None,
        }
    }
}

/// What can go wrong on the wire.
#[derive(Debug, thiserror::Error)]
pub enum ProtoError {
    /// The pipe closed. ⛔ **This is what a crashed sandbox looks like.**
    #[error("the sandbox closed the connection")]
    Closed,
    /// The carrier failed for a reason that is not a closed pipe.
    #[error("pipe: {0}")]
    Io(#[from] io::Error),
    /// A length larger than this protocol will allocate for.
    #[error("a frame claimed {got} bytes and the limit is {limit}")]
    FrameTooLarge {
        /// What it claimed.
        got: usize,
        /// What is allowed.
        limit: usize,
    },
    /// A frame kind byte no version of this protocol ever wrote.
    #[error("unknown frame kind {0}")]
    UnknownKind(u8),
    /// A payload that ended before the fields it promised.
    #[error("a {what} message ended after {got} of {needed} bytes")]
    Truncated {
        /// Which message.
        what: &'static str,
        /// How many bytes there were.
        got: usize,
        /// How many were needed.
        needed: usize,
    },
    /// A count past the protocol's ceiling — channels, frames, events.
    #[error("{what} was {got} and the limit is {limit}")]
    OutOfRange {
        /// Which count.
        what: &'static str,
        /// What it claimed.
        got: u64,
        /// What is allowed.
        limit: u64,
    },
    /// A control payload that is not the JSON this protocol writes.
    #[error("malformed control message: {0}")]
    Malformed(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// Framing
// ─────────────────────────────────────────────────────────────────────────────

/// Write one frame: `[u32 payload length][u8 kind][payload]`.
///
/// # Errors
/// [`ProtoError::FrameTooLarge`] before anything is written, or the carrier's
/// own error.
pub fn write_frame(
    sink: &mut impl Write,
    kind: FrameKind,
    payload: &[u8],
) -> Result<(), ProtoError> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(ProtoError::FrameTooLarge {
            got: payload.len(),
            limit: MAX_FRAME_BYTES,
        });
    }
    let length = u32::try_from(payload.len()).map_err(|_| ProtoError::FrameTooLarge {
        got: payload.len(),
        limit: MAX_FRAME_BYTES,
    })?;
    sink.write_all(&length.to_le_bytes())?;
    sink.write_all(&[kind as u8])?;
    sink.write_all(payload)?;
    sink.flush()?;
    Ok(())
}

/// Read one frame into `buffer`, reusing its allocation.
///
/// ⛔ **The length is checked against [`MAX_FRAME_BYTES`] before `buffer` is
/// resized.** That single line is the whole of the § 2.7 defence on this path.
///
/// # Errors
/// [`ProtoError::Closed`] when the sandbox went away — which is the ordinary
/// way a crash is discovered, not an exceptional one.
pub fn read_frame(source: &mut impl Read, buffer: &mut Vec<u8>) -> Result<FrameKind, ProtoError> {
    let mut header = [0_u8; 5];
    match source.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(ProtoError::Closed)
        }
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Err(ProtoError::Closed),
        Err(error) => return Err(ProtoError::Io(error)),
    }

    let length = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    if length > MAX_FRAME_BYTES {
        return Err(ProtoError::FrameTooLarge {
            got: length,
            limit: MAX_FRAME_BYTES,
        });
    }
    let kind = FrameKind::from_byte(header[4]).ok_or(ProtoError::UnknownKind(header[4]))?;

    buffer.clear();
    buffer.resize(length, 0);
    match source.read_exact(buffer) {
        Ok(()) => Ok(kind),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Err(ProtoError::Closed),
        Err(error) => Err(ProtoError::Io(error)),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Control
// ─────────────────────────────────────────────────────────────────────────────

/// What the host asks a sandbox to do.
///
/// ⚠ JSON rather than a packed encoding, on purpose. These are gestures — a
/// load, a preset, a knob — at human rates, and a self-describing format means a
/// sandbox from a slightly different build says *"unknown field"* instead of
/// reading a `u32` at the wrong offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "op")]
pub enum ControlRequest {
    /// Open a plugin and describe it.
    Load {
        /// Which format the file is.
        format: PluginFormat,
        /// Where the file is on this machine.
        path: String,
        /// Which plugin inside it — a bundle may hold several.
        uid: String,
    },
    /// Prepare to process.
    Activate {
        /// The rate and block size.
        activation: Activation,
    },
    /// ⛔ **Whether the plugin renders offline** — an export (TASK-368). Read
    /// at the next [`Self::Activate`], so it is sent before one. ⚠ Answered
    /// `Failed` by a plugin the sandbox cannot tell, which then renders in its
    /// real-time mode.
    SetOffline {
        /// `true` for an export, `false` for the live engine.
        offline: bool,
    },
    /// Stop processing.
    Deactivate,
    /// Set one parameter, normalised.
    SetParam {
        /// Which parameter.
        id: ParamId,
        /// Its new value.
        normalized: f64,
    },
    /// Ask how the plugin would write a value.
    FormatParam {
        /// Which parameter.
        id: ParamId,
        /// The value to format.
        normalized: f64,
    },
    /// Ask for the plugin's opaque state. ⚠ Answered with a
    /// [`FrameKind::StateResponse`], never with JSON.
    SaveState,
    /// Give the plugin a state it wrote earlier.
    ///
    /// ⛔⛔ **NEVER JSON — IT CROSSES AS A [`FrameKind::StateRequest`]** of raw
    /// bytes (H1, review item 2). ⚠ `serde(skip)`, so a serialiser handed one
    /// refuses it rather than writing the 3.6-characters-a-byte array that killed
    /// a big sampler's sandbox. [`encode_request`] is the one way to send it.
    #[serde(skip)]
    LoadState {
        /// The blob.
        state: Vec<u8>,
    },
    /// Ask for a different channel layout.
    SetBusLayout {
        /// What is wanted.
        layout: BusLayout,
    },
    /// Show the plugin's own window, parented to this native handle.
    OpenEditor {
        /// The platform handle, as a pointer-sized integer. ⚠ `u64` so the
        /// message is the same shape on a 32-bit build.
        parent: u64,
    },
    /// Hide the plugin's own window.
    CloseEditor,
    /// ⛔ Answer, so a watchdog can tell a hang from a crash.
    Ping,
    /// Shut down cleanly.
    Shutdown,
}

/// What a sandbox answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "re")]
pub enum ControlResponse {
    /// The plugin opened. Everything the host needs to draw a card.
    Loaded {
        /// What it is.
        descriptor: Box<DeviceDescriptor>,
        /// Its parameters, in the plugin's own order.
        params: Vec<ParamInfo>,
        /// Its buses.
        layout: Box<BusLayout>,
        /// Its reported delay, in frames.
        latency_samples: u32,
    },
    /// The request was carried out and has nothing to return.
    Ok,
    /// A value, formatted by the plugin. `None` if it had no opinion.
    ParamText {
        /// The plugin's own text.
        text: Option<String>,
    },
    /// The plugin's opaque state.
    ///
    /// ⛔ **Never JSON — it crosses as a [`FrameKind::StateResponse`]** of raw
    /// bytes. See [`ControlRequest::LoadState`]; [`encode_response`] is the one
    /// way to send it.
    #[serde(skip)]
    State {
        /// The blob.
        state: Vec<u8>,
    },
    /// ⛔⛔ **THE PLUGIN'S STATE IS LARGER THAN [`MAX_STATE_BYTES`], AND THE
    /// SANDBOX SAYS SO RATHER THAN DYING** — H1, review item 2.
    ///
    /// ▶ An answer that could not be framed used to end the sandbox's loop, so
    /// a Save killed the producer's plugin. ⚠ A refusal with the number in it is
    /// what the host turns into [`crate::device::DeviceError::StateTooLarge`]; the
    /// plugin keeps running and the project keeps the state it already holds.
    StateTooLarge {
        /// How big the plugin's state was, in bytes.
        got: u64,
    },
    /// ⛔ Something went wrong, and it names what.
    Failed {
        /// The message a card and a log both show.
        message: String,
    },
    /// ⛔ **The plugin draws no window of its own** (Gemini's review, B-25): an answer, never a
    /// failure, which the host would read as a crash.
    NoEditor {
        /// What the plugin's host side said.
        message: String,
    },
    /// The answer to a [`ControlRequest::Ping`].
    Pong,
    /// ⛔ **The plugin's window is open, and this is how big it asked to be.**
    ///
    /// ⚠ **In the plugin's own units**, which are physical pixels on Windows
    /// and X11 and logical points on macOS — see
    /// [`crate::editor::Embedding::reports_physical_pixels`]. Converting here
    /// would be the second place the scale is applied, which is the mistake
    /// that makes every plugin window enormous on a 4K laptop.
    EditorOpened {
        /// How wide.
        width: i32,
        /// How tall.
        height: i32,
    },
}

/// Encode a control message as a frame payload.
///
/// # Errors
/// [`ProtoError::Malformed`] if the value cannot be written, which in practice
/// means a state blob larger than the serialiser can hold.
pub fn encode_control<T: Serialize>(value: &T) -> Result<Vec<u8>, ProtoError> {
    serde_json::to_vec(value).map_err(|error| ProtoError::Malformed(error.to_string()))
}

/// Decode a control message from a frame payload.
///
/// # Errors
/// [`ProtoError::Malformed`] for anything this protocol did not write.
pub fn decode_control<T: for<'de> Deserialize<'de>>(payload: &[u8]) -> Result<T, ProtoError> {
    serde_json::from_slice(payload).map_err(|error| ProtoError::Malformed(error.to_string()))
}

/// ⛔⛔ **A REQUEST, AS THE FRAME THAT CARRIES IT — THE ONE WAY ONE IS SENT.**
///
/// ⚠ A state goes as a raw [`FrameKind::StateRequest`]; everything else as
/// JSON. See [`FrameKind::StateRequest`] for the sandbox this used to kill (H1,
/// review item 2).
///
/// # Errors
/// [`ProtoError::FrameTooLarge`] for a state past [`MAX_STATE_BYTES`], before
/// anything is written; [`ProtoError::Malformed`] if the JSON cannot be written.
pub fn encode_request(request: ControlRequest) -> Result<(FrameKind, Vec<u8>), ProtoError> {
    match request {
        ControlRequest::LoadState { state } => {
            if state.len() > MAX_STATE_BYTES {
                return Err(ProtoError::FrameTooLarge {
                    got: state.len(),
                    limit: MAX_STATE_BYTES,
                });
            }
            Ok((FrameKind::StateRequest, state))
        }
        other => Ok((FrameKind::ControlRequest, encode_control(&other)?)),
    }
}

/// ⛔ **A request, from the frame that carried it.** ⚠ A state frame's bytes
/// are TAKEN from `payload`, not copied — up to 64 MiB is not worth a second
/// allocation.
///
/// # Errors
/// [`ProtoError::Malformed`] for JSON this protocol did not write, and
/// [`ProtoError::UnknownKind`] for a frame that is not a request at all.
pub fn decode_request(
    kind: FrameKind,
    payload: &mut Vec<u8>,
) -> Result<ControlRequest, ProtoError> {
    match kind {
        FrameKind::StateRequest => Ok(ControlRequest::LoadState {
            state: std::mem::take(payload),
        }),
        FrameKind::ControlRequest => decode_control(payload),
        other => Err(ProtoError::UnknownKind(other as u8)),
    }
}

/// ⛔⛔ **AN ANSWER, AS THE FRAME THAT CARRIES IT — AND IT NEVER FAILS FOR
/// SIZE.**
///
/// ⚠ A state goes as a raw [`FrameKind::StateResponse`]. ⛔ A state past
/// [`MAX_STATE_BYTES`] becomes [`ControlResponse::StateTooLarge`] HERE, so the
/// sandbox always has something it can send — an answer that could not be
/// framed used to end its loop and kill the producer's plugin on Save.
///
/// # Errors
/// [`ProtoError::Malformed`] if the JSON cannot be written.
pub fn encode_response(response: ControlResponse) -> Result<(FrameKind, Vec<u8>), ProtoError> {
    match response {
        ControlResponse::State { state } if state.len() > MAX_STATE_BYTES => Ok((
            FrameKind::ControlResponse,
            encode_control(&ControlResponse::StateTooLarge {
                got: state.len() as u64,
            })?,
        )),
        ControlResponse::State { state } => Ok((FrameKind::StateResponse, state)),
        other => Ok((FrameKind::ControlResponse, encode_control(&other)?)),
    }
}

/// ⛔ **An answer, from the frame that carried it.** ⚠ A state frame's bytes
/// are TAKEN from `payload` — see [`decode_request`].
///
/// # Errors
/// [`ProtoError::Malformed`] for JSON this protocol did not write, and
/// [`ProtoError::UnknownKind`] for a frame that is not an answer at all.
pub fn decode_response(
    kind: FrameKind,
    payload: &mut Vec<u8>,
) -> Result<ControlResponse, ProtoError> {
    match kind {
        FrameKind::StateResponse => Ok(ControlResponse::State {
            state: std::mem::take(payload),
        }),
        FrameKind::ControlResponse => decode_control(payload),
        other => Err(ProtoError::UnknownKind(other as u8)),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Process — the packed path
// ─────────────────────────────────────────────────────────────────────────────

/// How many bytes one [`Event`] takes on the wire.
///
/// `[u8 tag][u8 channel][u8 key][u8 pad][u32 offset][f64 value][u32 id]`.
///
/// ⚠ Fixed width on purpose. A variable-width event means the decoder has to
/// trust a per-event length, and that is one more untrusted number. ⛔ The
/// `debug_assert_eq!` at the end of `encode_event` is what keeps this constant
/// and that layout honest — it caught the two disagreeing the first time.
const EVENT_BYTES: usize = 20;

/// The fixed part of a process message, before its events and samples.
///
/// ⚠ frames(4) · channels(4) · events(4) · latency(4) · **key channels(4)** —
/// TASK-361H — then the transport.
const PROCESS_HEADER_BYTES: usize = 4 + 4 + 4 + 4 + 4 + TRANSPORT_BYTES;

/// How many bytes a [`TransportInfo`] takes.
///
/// ⛔⛔ **THIS NUMBER, THE ENCODER AND THE DECODER MOVE TOGETHER OR NOT AT
/// ALL.** Three places, one layout: a field added to `TransportInfo` without all
/// three is either a silent truncation or an index past the end.
///
/// ⚠ flags(1) · beats(8) · seconds(8) · tempo(8) · numerator(2) · denominator(2)
/// · loop beats(8+8) · **loop seconds(8+8)**.
const TRANSPORT_BYTES: usize = 1 + 8 + 8 + 8 + 2 + 2 + 8 + 8 + 8 + 8;

/// One block of audio and events, in either direction.
///
/// ⛔ **Reused between blocks.** [`Self::decode_into`] and [`Self::encode_into`]
/// both write into buffers the struct already owns, and the supervisor recycles
/// the struct itself — the voice hands every answer back to the reader thread
/// rather than dropping it, see `sandbox::SandboxVoice` — so a steady-state
/// exchange allocates and frees nothing. That matters because one end of it is
/// the audio thread, and a `malloc` or a `free` there is a stall it pays for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioMessage {
    /// How many frames of each channel are valid.
    pub frames: u32,
    /// How many channels [`Self::samples`] holds.
    pub channels: u32,
    /// ⛔ **Planar**: channel 0's frames, then channel 1's, and so on.
    ///
    /// ⚠ Not interleaved. Both plugin formats hand a plugin an array of
    /// per-channel pointers, so interleaving here would mean de-interleaving
    /// again on the other side, twice per block, for nothing.
    pub samples: Vec<f32>,
    /// The events for this block, sorted by sample offset.
    pub events: Vec<Event>,
    /// Where the transport is. ⚠ Meaningful on a request; zeroed on a response.
    pub transport: TransportInfo,
    /// ⛔ **The plugin's delay, re-reported every block.**
    ///
    /// ⚠ Meaningful on a *response*. A plugin may change its latency at any
    /// time — switching to linear phase, loading a preset — and a host that
    /// only reads it at load time compensates for the wrong number for the rest
    /// of the session. TASK-072 acts on it.
    pub latency_samples: u32,
    /// ⛔⛔ **How many of [`Self::channels`] are the side chain** — TASK-361H.
    ///
    /// ⚠ The LAST ones: a request carries the main input's channels and then
    /// the key's, and this says where the one ends, so a sandbox whose plugin
    /// has a mono main input cannot read the key's left channel as its
    /// signal's right. Zero on a response, and on a request with no key.
    pub key_channels: u32,
}

impl AudioMessage {
    /// How many samples a well-formed message of this shape holds.
    #[must_use]
    pub fn sample_count(&self) -> usize {
        self.frames as usize * self.channels as usize
    }

    /// ⚠ How many of the channels are the main input's — every one before the
    /// key's.
    #[must_use]
    pub fn main_channels(&self) -> usize {
        self.channels.saturating_sub(self.key_channels) as usize
    }

    /// ⚠ **How many bytes [`Self::encode_into`] writes** for this message, so
    /// a caller can size the buffer before it encodes — B-7: the voice sizes
    /// its payloads for the side chain before a key is routed, rather than
    /// inside the callback the first keyed block arrives in.
    #[must_use]
    pub fn encoded_len(&self) -> usize {
        PROCESS_HEADER_BYTES
            + self.events.len() * EVENT_BYTES
            + self.samples.len() * std::mem::size_of::<f32>()
    }

    /// Write this message into `out`, reusing its allocation.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend_from_slice(&self.frames.to_le_bytes());
        out.extend_from_slice(&self.channels.to_le_bytes());
        let event_count = u32::try_from(self.events.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&event_count.to_le_bytes());
        out.extend_from_slice(&self.latency_samples.to_le_bytes());
        out.extend_from_slice(&self.key_channels.to_le_bytes());
        encode_transport(&self.transport, out);
        for event in &self.events {
            encode_event(event, out);
        }
        for sample in &self.samples {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }

    /// Read a message from `bytes` into `self`, reusing its allocations.
    ///
    /// ⛔ **Every count is checked before anything is reserved.**
    ///
    /// # Errors
    /// [`ProtoError::OutOfRange`] for a count past the ceiling,
    /// [`ProtoError::Truncated`] for a payload that promised more than it had.
    pub fn decode_into(&mut self, bytes: &[u8]) -> Result<(), ProtoError> {
        if bytes.len() < PROCESS_HEADER_BYTES {
            return Err(ProtoError::Truncated {
                what: "process",
                got: bytes.len(),
                needed: PROCESS_HEADER_BYTES,
            });
        }
        let frames = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let channels = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let event_count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let latency = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let key_channels = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);

        if frames > MAX_WIRE_FRAMES {
            return Err(ProtoError::OutOfRange {
                what: "frames",
                got: u64::from(frames),
                limit: u64::from(MAX_WIRE_FRAMES),
            });
        }
        if channels > MAX_WIRE_CHANNELS {
            return Err(ProtoError::OutOfRange {
                what: "channels",
                got: u64::from(channels),
                limit: u64::from(MAX_WIRE_CHANNELS),
            });
        }
        if event_count as usize > MAX_BLOCK_EVENTS {
            return Err(ProtoError::OutOfRange {
                what: "events",
                got: u64::from(event_count),
                limit: MAX_BLOCK_EVENTS as u64,
            });
        }
        // ⛔ A key wider than the message is a message that lies about its
        // own shape — refused, never read as a negative count of main lanes.
        if key_channels > channels {
            return Err(ProtoError::OutOfRange {
                what: "key channels",
                got: u64::from(key_channels),
                limit: u64::from(channels),
            });
        }

        let sample_count = frames as usize * channels as usize;
        let needed = PROCESS_HEADER_BYTES + event_count as usize * EVENT_BYTES + sample_count * 4;
        if bytes.len() < needed {
            return Err(ProtoError::Truncated {
                what: "process",
                got: bytes.len(),
                needed,
            });
        }

        self.frames = frames;
        self.channels = channels;
        self.latency_samples = latency;
        self.key_channels = key_channels;
        self.transport = decode_transport(&bytes[20..20 + TRANSPORT_BYTES]);

        self.events.clear();
        let mut cursor = PROCESS_HEADER_BYTES;
        for _ in 0..event_count {
            if let Some(event) = decode_event(&bytes[cursor..cursor + EVENT_BYTES]) {
                self.events.push(event);
            }
            cursor += EVENT_BYTES;
        }

        self.samples.clear();
        self.samples.reserve(sample_count);
        for index in 0..sample_count {
            let at = cursor + index * 4;
            self.samples.push(f32::from_le_bytes([
                bytes[at],
                bytes[at + 1],
                bytes[at + 2],
                bytes[at + 3],
            ]));
        }
        Ok(())
    }

    /// One channel's samples, or `None` for a channel the message does not have.
    #[must_use]
    pub fn channel(&self, index: usize) -> Option<&[f32]> {
        let frames = self.frames as usize;
        let start = index.checked_mul(frames)?;
        let end = start.checked_add(frames)?;
        self.samples.get(start..end)
    }
}

fn encode_transport(transport: &TransportInfo, out: &mut Vec<u8>) {
    let mut flags = 0_u8;
    if transport.playing {
        flags |= 0b0000_0001;
    }
    if transport.recording {
        flags |= 0b0000_0010;
    }
    if transport.looping {
        flags |= 0b0000_0100;
    }
    out.push(flags);
    out.extend_from_slice(&transport.position_beats.to_le_bytes());
    out.extend_from_slice(&transport.position_seconds.to_le_bytes());
    out.extend_from_slice(&transport.tempo.to_le_bytes());
    out.extend_from_slice(&transport.time_sig_numerator.to_le_bytes());
    out.extend_from_slice(&transport.time_sig_denominator.to_le_bytes());
    out.extend_from_slice(&transport.loop_start_beats.to_le_bytes());
    out.extend_from_slice(&transport.loop_end_beats.to_le_bytes());
    out.extend_from_slice(&transport.loop_start_seconds.to_le_bytes());
    out.extend_from_slice(&transport.loop_end_seconds.to_le_bytes());
}

fn decode_transport(bytes: &[u8]) -> TransportInfo {
    let flags = bytes[0];
    let f64_at = |offset: usize| -> f64 {
        let mut buffer = [0_u8; 8];
        buffer.copy_from_slice(&bytes[offset..offset + 8]);
        f64::from_le_bytes(buffer)
    };
    TransportInfo {
        playing: flags & 0b0000_0001 != 0,
        recording: flags & 0b0000_0010 != 0,
        looping: flags & 0b0000_0100 != 0,
        position_beats: f64_at(1),
        position_seconds: f64_at(9),
        tempo: f64_at(17),
        time_sig_numerator: u16::from_le_bytes([bytes[25], bytes[26]]),
        time_sig_denominator: u16::from_le_bytes([bytes[27], bytes[28]]),
        loop_start_beats: f64_at(29),
        loop_end_beats: f64_at(37),
        loop_start_seconds: f64_at(45),
        loop_end_seconds: f64_at(53),
    }
}

/// `[u8 tag][u8 channel][u8 key/pad][u8 kind/pad][u32 sample_offset][f64 value][u32 id]` —
/// the fourth byte a note expression's kind (TASK-618), zero for everything else.
fn encode_event(event: &Event, out: &mut Vec<u8>) {
    let start = out.len();
    let (tag, channel, key, kind, offset, value, id) = match *event {
        Event::NoteOn {
            sample_offset,
            channel,
            key,
            velocity,
        } => (1_u8, channel, key, 0_u8, sample_offset, velocity, 0_u32),
        Event::NoteOff {
            sample_offset,
            channel,
            key,
            velocity,
        } => (2, channel, key, 0, sample_offset, velocity, 0),
        Event::NoteChoke {
            sample_offset,
            channel,
            key,
        } => (3, channel, key, 0, sample_offset, 0.0, 0),
        Event::ParamValue {
            sample_offset,
            id,
            normalized,
        } => (4, 0, 0, 0, sample_offset, normalized, id.0),
        Event::Controller {
            sample_offset,
            channel,
            controller,
            value,
        } => (5, channel, controller, 0, sample_offset, value, 0),
        Event::PitchBend {
            sample_offset,
            channel,
            value,
        } => (6, channel, 0, 0, sample_offset, value, 0),
        Event::ChannelPressure {
            sample_offset,
            channel,
            value,
        } => (7, channel, 0, 0, sample_offset, value, 0),
        Event::NoteExpression {
            sample_offset,
            channel,
            key,
            kind,
            value,
        } => (8, channel, key, kind.wire(), sample_offset, value, 0),
    };
    out.push(tag);
    out.push(channel);
    out.push(key);
    out.push(kind);
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&value.to_le_bytes());
    out.extend_from_slice(&id.to_le_bytes());
    debug_assert_eq!(out.len() - start, EVENT_BYTES);
}

/// ⚠ Returns `None` for a tag this build does not know, and the caller **drops**
/// it. A sandbox from a newer build sending an event this one has never heard of
/// must not stop the block; the alternative is a version skew that silences a
/// track.
fn decode_event(bytes: &[u8]) -> Option<Event> {
    let channel = bytes[1];
    let key = bytes[2];
    let sample_offset = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let mut value_bytes = [0_u8; 8];
    value_bytes.copy_from_slice(&bytes[8..16]);
    let value = f64::from_le_bytes(value_bytes);
    let id = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    match bytes[0] {
        1 => Some(Event::NoteOn {
            sample_offset,
            channel,
            key,
            velocity: value,
        }),
        2 => Some(Event::NoteOff {
            sample_offset,
            channel,
            key,
            velocity: value,
        }),
        3 => Some(Event::NoteChoke {
            sample_offset,
            channel,
            key,
        }),
        4 => Some(Event::ParamValue {
            sample_offset,
            id: ParamId(id),
            normalized: value,
        }),
        5 => Some(Event::Controller {
            sample_offset,
            channel,
            controller: key,
            value,
        }),
        6 => Some(Event::PitchBend {
            sample_offset,
            channel,
            value,
        }),
        7 => Some(Event::ChannelPressure {
            sample_offset,
            channel,
            value,
        }),
        // ⚠ A kind this build does not know is dropped like an unknown tag.
        8 => NoteExpressionKind::from_wire(bytes[3]).map(|kind| Event::NoteExpression {
            sample_offset,
            channel,
            key,
            kind,
            value,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{BusInfo, BusKind};

    fn transport() -> TransportInfo {
        TransportInfo {
            playing: true,
            recording: false,
            looping: true,
            position_beats: 12.5,
            position_seconds: 6.25,
            tempo: 128.0,
            time_sig_numerator: 7,
            time_sig_denominator: 8,
            loop_start_beats: 4.0,
            loop_end_beats: 20.0,
            // ⚠ **Distinct from the beats and from each other**, so the
            // round-trip proves these two cross the wire rather than being
            // zeroed at both ends and compared equal.
            loop_start_seconds: 1.875,
            loop_end_seconds: 9.375,
        }
    }

    fn message() -> AudioMessage {
        AudioMessage {
            frames: 4,
            channels: 2,
            samples: vec![0.1, 0.2, 0.3, 0.4, -0.1, -0.2, -0.3, -0.4],
            events: vec![
                Event::NoteOn {
                    sample_offset: 0,
                    channel: 3,
                    key: 64,
                    velocity: 0.75,
                },
                Event::ParamValue {
                    sample_offset: 2,
                    id: ParamId(9),
                    normalized: 0.5,
                },
                Event::PitchBend {
                    sample_offset: 3,
                    channel: 1,
                    value: -0.25,
                },
            ],
            transport: transport(),
            latency_samples: 512,
            key_channels: 0,
        }
    }

    #[test]
    fn an_audio_message_round_trips() {
        let original = message();
        let mut bytes = Vec::new();
        original.encode_into(&mut bytes);
        let mut decoded = AudioMessage::default();
        decoded.decode_into(&bytes).expect("well formed");
        assert_eq!(decoded, original);
    }

    /// ⛔⛔ **A SIDE CHAIN CROSSES AFTER THE SIGNAL, AND SAYS WHERE IT
    /// STARTS** — TASK-361H.
    ///
    /// ⚠ Two main lanes then two key lanes: the sandbox must be able to tell
    /// them apart without knowing anything about the plugin, or a key would be
    /// read as signal the first time the two widths differ.
    #[test]
    fn a_side_chain_crosses_after_the_signal_and_says_where_it_starts() {
        let original = AudioMessage {
            channels: 4,
            samples: vec![
                0.1, 0.2, 0.3, 0.4, -0.1, -0.2, -0.3, -0.4, 1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0,
                -1.0,
            ],
            key_channels: 2,
            ..message()
        };
        let mut bytes = Vec::new();
        original.encode_into(&mut bytes);
        let mut decoded = AudioMessage::default();
        decoded.decode_into(&bytes).expect("well formed");
        assert_eq!(decoded, original);
        assert_eq!(decoded.main_channels(), 2, "the signal's lanes");
        assert_eq!(
            decoded.channel(2),
            Some(&[1.0_f32; 4][..]),
            "the key's first lane"
        );
    }

    /// ⛔ **A key wider than the whole message is refused**, never read as a
    /// negative number of signal lanes.
    #[test]
    fn a_side_chain_wider_than_the_message_is_refused() {
        let original = AudioMessage {
            key_channels: 3,
            ..message()
        };
        let mut bytes = Vec::new();
        original.encode_into(&mut bytes);
        let mut decoded = AudioMessage::default();
        let error = decoded.decode_into(&bytes).expect_err("refused");
        assert!(
            matches!(
                error,
                ProtoError::OutOfRange {
                    what: "key channels",
                    ..
                }
            ),
            "{error}"
        );
    }

    #[test]
    fn every_event_shape_survives_the_crossing() {
        let events = vec![
            Event::NoteOn {
                sample_offset: 1,
                channel: 2,
                key: 60,
                velocity: 0.9,
            },
            Event::NoteOff {
                sample_offset: 2,
                channel: 2,
                key: 60,
                velocity: 0.1,
            },
            Event::NoteChoke {
                sample_offset: 3,
                channel: 2,
                key: 60,
            },
            Event::ParamValue {
                sample_offset: 4,
                id: ParamId(4_000_000_000),
                normalized: 1.0,
            },
            Event::Controller {
                sample_offset: 5,
                channel: 15,
                controller: 74,
                value: 0.25,
            },
            Event::PitchBend {
                sample_offset: 6,
                channel: 0,
                value: -1.0,
            },
            // ⛔ TASK-381.
            Event::ChannelPressure {
                sample_offset: 7,
                channel: 0,
                value: 0.75,
            },
            // ⛔ TASK-618: each kind of a note's own expression, its kind in the spare byte.
            Event::NoteExpression {
                sample_offset: 8,
                channel: 1,
                key: 61,
                kind: NoteExpressionKind::Pressure,
                value: 0.5,
            },
            Event::NoteExpression {
                sample_offset: 8,
                channel: 0,
                key: 62,
                kind: NoteExpressionKind::Brightness,
                value: 0.25,
            },
            Event::NoteExpression {
                sample_offset: 9,
                channel: 0,
                key: 63,
                kind: NoteExpressionKind::Tuning,
                value: -0.37,
            },
            Event::NoteExpression {
                sample_offset: 9,
                channel: 0,
                key: 64,
                kind: NoteExpressionKind::Pan,
                value: 0.9,
            },
        ];
        let original = AudioMessage {
            frames: 0,
            channels: 0,
            samples: Vec::new(),
            events,
            transport: TransportInfo::default(),
            latency_samples: 0,
            key_channels: 0,
        };
        let mut bytes = Vec::new();
        original.encode_into(&mut bytes);
        let mut decoded = AudioMessage::default();
        decoded.decode_into(&bytes).expect("well formed");
        assert_eq!(decoded.events, original.events);
    }

    #[test]
    fn hostile_lengths_are_refused_before_they_are_allocated_for() {
        // Four billion frames × sixty-four channels is a terabyte. The decoder
        // must answer with a number, not with an allocator abort.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        bytes.extend_from_slice(&64_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.resize(PROCESS_HEADER_BYTES, 0);
        let mut decoded = AudioMessage::default();
        let error = decoded.decode_into(&bytes).expect_err("refused");
        assert!(
            matches!(error, ProtoError::OutOfRange { what: "frames", .. }),
            "{error}"
        );
    }

    #[test]
    fn an_impossible_channel_count_is_refused() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.resize(PROCESS_HEADER_BYTES, 0);
        let mut decoded = AudioMessage::default();
        let error = decoded.decode_into(&bytes).expect_err("refused");
        assert!(
            matches!(
                error,
                ProtoError::OutOfRange {
                    what: "channels",
                    ..
                }
            ),
            "{error}"
        );
    }

    #[test]
    fn an_event_count_past_the_block_limit_is_refused() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        bytes.extend_from_slice(&(MAX_BLOCK_EVENTS as u32 + 1).to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.resize(PROCESS_HEADER_BYTES, 0);
        let mut decoded = AudioMessage::default();
        let error = decoded.decode_into(&bytes).expect_err("refused");
        assert!(
            matches!(error, ProtoError::OutOfRange { what: "events", .. }),
            "{error}"
        );
    }

    #[test]
    fn a_truncated_payload_says_how_much_was_missing() {
        let original = message();
        let mut bytes = Vec::new();
        original.encode_into(&mut bytes);
        bytes.truncate(bytes.len() - 5);
        let mut decoded = AudioMessage::default();
        let error = decoded.decode_into(&bytes).expect_err("refused");
        match error {
            ProtoError::Truncated { got, needed, .. } => assert!(got < needed),
            other => panic!("{other}"),
        }
    }

    #[test]
    fn an_unknown_event_tag_is_dropped_rather_than_stopping_the_block() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        // ⚠ No key.
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        encode_transport(&TransportInfo::default(), &mut bytes);
        // One event this build understands, one from the future.
        encode_event(
            &Event::NoteOn {
                sample_offset: 0,
                channel: 0,
                key: 60,
                velocity: 1.0,
            },
            &mut bytes,
        );
        let future = bytes.len();
        bytes.resize(future + EVENT_BYTES, 0);
        bytes[future] = 200;
        // ⚠ TASK-618: and a note expression of a kind from the future, dropped the same way.
        let kind = bytes.len();
        bytes.resize(kind + EVENT_BYTES, 0);
        bytes[kind] = 8;
        bytes[kind + 3] = 77;
        bytes[8..12].copy_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&1.0_f32.to_le_bytes());
        bytes.extend_from_slice(&2.0_f32.to_le_bytes());

        let mut decoded = AudioMessage::default();
        decoded.decode_into(&bytes).expect("well formed");
        assert_eq!(decoded.events.len(), 1, "the known event survived");
        assert_eq!(decoded.samples, vec![1.0, 2.0], "and so did the audio");
    }

    #[test]
    fn channels_are_planar_and_addressable() {
        let message = message();
        assert_eq!(message.channel(0), Some(&[0.1, 0.2, 0.3, 0.4][..]));
        assert_eq!(message.channel(1), Some(&[-0.1, -0.2, -0.3, -0.4][..]));
        assert_eq!(message.channel(2), None);
    }

    #[test]
    fn a_frame_round_trips_through_a_pipe_shaped_buffer() {
        let request = ControlRequest::Load {
            format: PluginFormat::Clap,
            path: "C:/Program Files/Common Files/CLAP/Surge XT.clap".into(),
            uid: "org.surge-synth-team.surge-xt".into(),
        };
        let payload = encode_control(&request).expect("encodes");
        let mut wire = Vec::new();
        write_frame(&mut wire, FrameKind::ControlRequest, &payload).expect("writes");

        let mut source = wire.as_slice();
        let mut buffer = Vec::new();
        let kind = read_frame(&mut source, &mut buffer).expect("reads");
        assert_eq!(kind, FrameKind::ControlRequest);
        let decoded: ControlRequest = decode_control(&buffer).expect("decodes");
        assert_eq!(decoded, request);
    }

    #[test]
    fn a_closed_pipe_reads_as_closed_and_not_as_an_io_error() {
        // ⛔ This is what a crashed sandbox looks like, and it must be
        // recognisable as one.
        let mut empty: &[u8] = &[];
        let mut buffer = Vec::new();
        let error = read_frame(&mut empty, &mut buffer).expect_err("closed");
        assert!(matches!(error, ProtoError::Closed), "{error}");
    }

    #[test]
    fn a_frame_that_stops_halfway_reads_as_closed() {
        let mut wire = Vec::new();
        write_frame(&mut wire, FrameKind::ControlResponse, b"{\"re\":\"ok\"}").expect("writes");
        wire.truncate(wire.len() - 3);
        let mut source = wire.as_slice();
        let mut buffer = Vec::new();
        let error = read_frame(&mut source, &mut buffer).expect_err("closed");
        assert!(matches!(error, ProtoError::Closed), "{error}");
    }

    #[test]
    fn a_hostile_frame_length_is_refused_before_the_buffer_grows() {
        let mut wire = Vec::new();
        wire.extend_from_slice(&u32::MAX.to_le_bytes());
        wire.push(FrameKind::ControlResponse as u8);
        let mut source = wire.as_slice();
        let mut buffer = Vec::new();
        let error = read_frame(&mut source, &mut buffer).expect_err("refused");
        assert!(matches!(error, ProtoError::FrameTooLarge { .. }), "{error}");
        assert!(buffer.capacity() < 1024, "nothing was reserved");
    }

    #[test]
    fn an_unknown_frame_kind_is_named_rather_than_guessed_at() {
        let mut wire = Vec::new();
        wire.extend_from_slice(&0_u32.to_le_bytes());
        wire.push(99);
        let mut source = wire.as_slice();
        let mut buffer = Vec::new();
        let error = read_frame(&mut source, &mut buffer).expect_err("refused");
        assert!(matches!(error, ProtoError::UnknownKind(99)), "{error}");
    }

    #[test]
    fn a_control_response_carries_everything_a_card_needs() {
        let response = ControlResponse::Loaded {
            descriptor: Box::new(DeviceDescriptor {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: "com.example.reverb".into(),
                    name: "Reverb".into(),
                    vendor: "Example".into(),
                    version: "2.1".into(),
                },
                format: PluginFormat::Vst3,
                path: "/usr/lib/vst3/Reverb.vst3".into(),
                domain: wavelyne_project::track::Domain::Audio,
                has_editor: true,
                what_it_is: String::new(),
            }),
            params: vec![],
            layout: Box::new(BusLayout {
                inputs: vec![BusInfo {
                    name: "In".into(),
                    channels: 2,
                    kind: BusKind::Main,
                    active: true,
                }],
                outputs: vec![],
                note_inputs: 0,
                note_outputs: 0,
            }),
            latency_samples: 64,
        };
        let payload = encode_control(&response).expect("encodes");
        let decoded: ControlResponse = decode_control(&payload).expect("decodes");
        assert_eq!(decoded, response);
    }

    /// ⛔⛔ **A STATE CROSSES AS ITS OWN BYTES, BOTH WAYS** — H1, review item 2.
    ///
    /// ▶ It crossed as a JSON array of numbers, ~3.6 characters a byte, so a
    /// state past ~19 MB could not be framed and the sandbox died carrying it.
    #[test]
    fn a_state_at_the_limit_crosses_as_its_own_bytes_both_ways() {
        let state = vec![0xC3_u8; MAX_STATE_BYTES];
        let (kind, payload) = encode_request(ControlRequest::LoadState {
            state: state.clone(),
        })
        .expect("a state at the limit is sendable");
        assert_eq!(kind, FrameKind::StateRequest);
        assert_eq!(payload.len(), MAX_STATE_BYTES, "the state was re-encoded");
        let mut wire = Vec::new();
        write_frame(&mut wire, kind, &payload).expect("a state at the limit fits a frame");
        let mut buffer = Vec::new();
        let read = read_frame(&mut wire.as_slice(), &mut buffer).expect("reads");
        match decode_request(read, &mut buffer).expect("decodes") {
            ControlRequest::LoadState { state: back } => assert!(back == state),
            other => panic!("{other:?}"),
        }

        let (kind, payload) = encode_response(ControlResponse::State {
            state: state.clone(),
        })
        .expect("encodes");
        assert_eq!(kind, FrameKind::StateResponse);
        assert_eq!(payload.len(), MAX_STATE_BYTES);
        let mut payload = payload;
        match decode_response(kind, &mut payload).expect("decodes") {
            ControlResponse::State { state: back } => assert!(back == state),
            other => panic!("{other:?}"),
        }
    }

    /// ⛔ **A STATE PAST THE LIMIT IS A REFUSAL THAT CAN BE SENT**, never an
    /// answer that cannot — the sandbox always has something to say.
    #[test]
    fn a_state_past_the_limit_becomes_a_refusal_that_can_be_sent() {
        let (kind, payload) = encode_response(ControlResponse::State {
            state: vec![0; MAX_STATE_BYTES + 1],
        })
        .expect("a refusal always encodes");
        assert_eq!(kind, FrameKind::ControlResponse);
        assert_eq!(
            decode_control::<ControlResponse>(&payload).expect("decodes"),
            ControlResponse::StateTooLarge {
                got: (MAX_STATE_BYTES + 1) as u64
            }
        );
        assert!(matches!(
            encode_request(ControlRequest::LoadState {
                state: vec![0; MAX_STATE_BYTES + 1]
            }),
            Err(ProtoError::FrameTooLarge { .. })
        ));
    }

    /// ⛔ **AND JSON REFUSES A STATE OUTRIGHT**, so nothing can quietly go back
    /// to the encoding that killed the sandbox.
    #[test]
    fn a_state_is_never_written_as_json() {
        assert!(encode_control(&ControlRequest::LoadState { state: vec![1] }).is_err());
        assert!(encode_control(&ControlResponse::State { state: vec![1] }).is_err());
    }

    #[test]
    fn a_failure_keeps_its_message_across_the_crossing() {
        let response = ControlResponse::Failed {
            message: "Surge XT: the bundle is for another architecture".into(),
        };
        let payload = encode_control(&response).expect("encodes");
        match decode_control::<ControlResponse>(&payload).expect("decodes") {
            ControlResponse::Failed { message } => {
                assert!(message.contains("Surge XT"), "{message}");
            }
            other => panic!("{other:?}"),
        }
    }
}
