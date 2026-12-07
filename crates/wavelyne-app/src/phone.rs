//! ⛔⛔ **MIXSIR'S APPLICATION HALF: THE PAIRING** — TASK-437, FR-131.
//!
//! ▶ The owner, 2026-11-04: MixSir is *the mix on your phone from a QR code*.
//! `src-tauri` renders the song (`bounce::stems_hosted`), starts the
//! `wavelyne-mixsir` sidecar, hands it a one-session secret and the stems on
//! its `stdin`, waits for it to say it is serving, and shows this module's QR.
//! The phone's browser opens the URL inside it; nothing is installed.
//!
//! ## ⛔ Why this is not `wavelyne_link`
//!
//! ⚠ **The application may not depend on `wavelyne-link`**: that crate links
//! an MP3 encoder and an Opus codec, and `build-mixsir-prompts.md` § 3.1 puts
//! the encoder in the sidecar, *"not a preference"*. So the four things both
//! halves must agree on — [`PORT`], [`SECRET_BYTES`], [`READY`] and the exit
//! codes in [`exit`] — are **written twice on purpose**, and
//! `wavelyne-link`'s `serve.rs` tests read this file as text to hold the two
//! copies to one value. ⚠ So is the framing ([`write_payload`]): its tests
//! decode it with a copy of the sidecar's own reader, bounds and all.
//!
//! ## ⚠ What crosses, and what does not
//!
//! - ⛔ **Samples and names, never a path** (`SECURITY.md`): the sidecar reads
//!   nothing from disk.
//! - ⛔ **The secret goes to the sidecar and into the QR, nowhere else**: no
//!   `Debug` here prints it, nothing writes it to disk, and it dies with the
//!   pairing (§ 5).
//! - ⚠ **The QR is drawn by the page from [`Qr`]'s modules** — a picture, not
//!   a file, so there is no image encoder and no temporary PNG.

use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};

use serde::Serialize;
use ts_rs::TS;

use crate::bounce::Stem;

/// ⛔ **The port the sidecar listens on, which the QR carries.** ⚠ Written
/// twice on purpose — `wavelyne_link::serve::PORT` is the other copy, and its
/// test reads this line.
pub const PORT: u16 = 7434;

/// ⛔ **How many bytes of secret** — `wavelyne_link::pair::SECRET_BYTES`,
/// written twice on purpose. 256 bits, because nobody types it: it rides in a
/// QR (§ 5).
pub const SECRET_BYTES: usize = 32;

/// ⛔ **The line the sidecar writes on `stdout` once it is serving** —
/// `wavelyne_link::mixsir::READY`, written twice on purpose. ⚠ The QR is shown
/// only after it: a port that merely answers might be another program's.
pub const READY: &str = "ready";

/// ⛔ **The line the sidecar writes for each press of the phone's *Generate*** —
/// `wavelyne_link::mixsir::PRESSED`, written twice on purpose (TASK-617).
pub const PRESSED: &str = "generate";

/// ⛔ **The line that tells the sidecar the door is open** — `wavelyne_link::
/// mixsir::DOOR_OPEN`, written twice on purpose: the desk's MIDI Master has the
/// command door ([`crate::door`]), so the phone may show *Generate*.
pub const DOOR_OPEN: &str = "door 1";

/// ⛔ **The line that tells it the door has gone** — `wavelyne_link::mixsir::
/// DOOR_SHUT`, written twice on purpose.
pub const DOOR_SHUT: &str = "door 0";

/// ⛔ **How the sidecar ends, by its exit code** — `wavelyne_link::mixsir::
/// exit`, written twice on purpose. ⚠ Zero is an ordinary end.
pub mod exit {
    /// Port 7434 is taken, or the platform refused the bind.
    pub const PORT_TAKEN: i32 = 2;
    /// ⚠ The framed stems were refused — a framing bug, never the producer's.
    pub const BAD_PAYLOAD: i32 = 3;
    /// The stems would not encode.
    pub const ENCODE_FAILED: i32 = 4;
}

/// ⛔ **The one rate the sidecar takes**: it encodes every part at 48 kHz
/// stereo, and Opus — the stream — is defined at 48 kHz. ⚠ So the phone's
/// render is always at this rate, whatever the session runs at.
pub const RATE: u32 = 48_000;

/// ⚠ The longest part name the sidecar reads; a longer one is cut (at a
/// character's edge) rather than refused.
pub const MAX_NAME_BYTES: usize = 1024;

/// ⚠ The most parts the sidecar reads: the mix and 127 tracks.
pub const MAX_PARTS: usize = 128;

/// ⚠ The most samples one part may carry: ten minutes of stereo at 48 kHz —
/// `bounce::MAX_SONG_SECONDS`, the longest render held in memory.
pub const MAX_SAMPLES: usize = 48_000 * 60 * 10 * 2;

/// ⛔⛔ **WHAT THE PAGE IS TOLD WHEN A PHONE CAN BE PAIRED.**
///
/// ⚠ **No `Debug` derive**: the URL carries the session's secret, and a type
/// that prints it reaches a log (`pair.rs`'s rule, one process out). Its
/// `Debug` names the parts and nothing else.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PhonePairing {
    /// ⛔ `http://<this machine's LAN address>:7434/?t=<the secret, hex>` — what
    /// the QR says, and what the page shows as text to copy.
    pub url: String,
    /// The QR, module by module.
    pub qr: Qr,
    /// ⚠ What the phone will see, in its order: the mix first, then a part per
    /// track with something on it.
    pub parts: Vec<String>,
}

impl std::fmt::Debug for PhonePairing {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("PhonePairing")
            .field("parts", &self.parts)
            .finish_non_exhaustive()
    }
}

/// ⛔⛔ **A QR CODE, MODULE BY MODULE** — drawn by the page as an inline SVG.
///
/// ⚠ **`dark` is row-major, `width × width`, `true` for a dark module.** The
/// quiet zone is NOT in it: the page draws four light modules round it, in both
/// themes, on white — a scanner needs dark on light, whatever the app's theme.
///
/// ⚠ **No `Debug` derive either**: its modules spell the URL, secret and all.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Qr {
    /// How many modules a side.
    pub width: u32,
    /// The modules, row by row.
    pub dark: Vec<bool>,
}

impl std::fmt::Debug for Qr {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Qr")
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

/// ⛔ **The URL a phone opens**: this machine's LAN address, [`PORT`], and the
/// secret as lowercase hex in `?t=` — the query parameter `serve::token_of`
/// reads, because a browser opening a URL sends no custom header.
#[must_use]
pub fn pairing_url(address: Ipv4Addr, secret: &[u8; SECRET_BYTES]) -> String {
    let hex: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("http://{address}:{PORT}/?t={hex}")
}

/// ⛔⛔ **THIS MACHINE'S ADDRESS ON ITS NETWORK**, or `None` when it has none
/// a phone could reach.
///
/// ⚠ **A UDP socket "connected" to an address, and its own end read back.**
/// Connecting a datagram socket sends nothing — it only asks the operating
/// system which interface would carry a packet there, which is the interface of
/// the default route: the Wi-Fi or the cable a phone on the same network shares.
/// ⛔ The address asked about is `192.0.2.1`, TEST-NET-1 (RFC 5737), reserved
/// for documentation: nothing would answer it even if a packet were sent.
///
/// ⚠ A machine whose default route is a VPN answers the VPN's address, which a
/// phone on the Wi-Fi cannot reach. That is a `Live-To-Do.md` question for a
/// real phone; the page shows the URL as text, so the producer can see it.
#[must_use]
pub fn lan_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(own) => usable(*own.ip()),
        SocketAddr::V6(_) => None,
    }
}

/// ⚠ **Whether a phone could reach this address**: not loopback, not
/// unspecified, and not link-local (`169.254.x.x` is what a machine gives
/// itself when no network gave it an address).
#[must_use]
pub fn usable(address: Ipv4Addr) -> Option<Ipv4Addr> {
    let unreachable = address.is_unspecified()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_multicast();
    (!unreachable).then_some(address)
}

/// ⛔ **The QR for `text`**, at error correction level M (15 % of the code can
/// be lost and it still reads — a laptop screen's glare, a thumb).
///
/// # Errors
/// A sentence when the text is too long for any QR — which a pairing URL
/// (about a hundred characters) never is.
pub fn qr(text: &str) -> Result<Qr, String> {
    let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M)
        .map_err(|why| format!("the pairing address would not fit in a QR code: {why}"))?;
    let width =
        u32::try_from(code.width()).map_err(|_| "the QR code is too wide to draw".to_owned())?;
    Ok(Qr {
        width,
        dark: code
            .to_colors()
            .into_iter()
            .map(|module| module == qrcode::Color::Dark)
            .collect(),
    })
}

/// ⛔ **The catalogue keys a pairing is refused with** (through
/// [`crate::refusal::keyed`]) — said in the producer's language by the page
/// (`src/lib/refusal.ts`), each a plain sentence with no path in it.
pub mod refused {
    /// The arrangement is empty.
    pub const EMPTY: &str = "phone.refused.empty";
    /// This machine is on no network a phone could share.
    pub const NO_NETWORK: &str = "phone.refused.noNetwork";
    /// Another program holds port 7434.
    pub const PORT_TAKEN: &str = "phone.refused.portTaken";
    /// More tracks with something on them than the phone's mixer takes.
    pub const TOO_MANY_PARTS: &str = "phone.refused.tooManyParts";
    /// The sidecar could not be started: a broken installation.
    pub const NOT_STARTED: &str = "phone.refused.notStarted";
    /// The sidecar ended without serving.
    pub const FAILED: &str = "phone.refused.failed";
    /// It was stopped, or replaced by a newer pairing, while it started.
    pub const STOPPED: &str = "phone.refused.stopped";
    /// The operating system gave no random bytes for the secret.
    pub const NO_RANDOM: &str = "phone.refused.noRandom";
}

/// ⛔ **Why a sidecar that never said [`READY`] ended**, from its exit code,
/// as a refusal key.
#[must_use]
pub fn ended_why(code: Option<i32>) -> &'static str {
    match code {
        Some(exit::PORT_TAKEN) => refused::PORT_TAKEN,
        _ => refused::FAILED,
    }
}

/// What the framing refused, before a byte was written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PayloadError {
    /// ⚠ A part not at [`RATE`].
    #[error("the phone takes {RATE} Hz and a part was rendered at {rate} Hz")]
    Rate {
        /// What it was rendered at.
        rate: u32,
    },
    /// More than [`MAX_PARTS`].
    #[error("the phone takes {MAX_PARTS} parts at most and there are {parts}")]
    TooManyParts {
        /// How many there are.
        parts: usize,
    },
    /// A part with no samples, more than [`MAX_SAMPLES`], or not stereo.
    #[error("a part is {samples} samples long, which the phone cannot take")]
    Length {
        /// How many it has.
        samples: usize,
    },
    /// Nothing to send at all.
    #[error("there is nothing to send to the phone")]
    Nothing,
    /// ⚠ The pipe closed under the write — the sidecar ended; its exit code
    /// says why.
    #[error("the phone's server stopped listening")]
    Closed,
}

/// ⛔⛔ **THE SECRET AND THE STEMS, FRAMED FOR THE SIDECAR'S `stdin`.**
///
/// The secret's [`SECRET_BYTES`], then for each part: a `u32` name length, the
/// name, a `u8` mix flag, a `u32` sample count, the samples as `f32` little
/// endian (interleaved stereo) — and a zero-length name to end.
///
/// ⚠ **Written twice on purpose** (the sidecar's `read_stems` is the other
/// copy), like `room.rs`'s `write_frame` and for the same reason: this crate
/// may not import `wavelyne-link`. The tests decode it with a copy of that
/// reader, bounds included.
///
/// ⛔ **Every bound is checked before a byte is written**, so a refusal is a
/// sentence and never half a payload: 48 kHz, at most [`MAX_PARTS`], each part
/// stereo and 1 to [`MAX_SAMPLES`] samples. ⚠ A name past [`MAX_NAME_BYTES`]
/// is cut at a character's edge; an empty one is named (*Mix*, *Track 2*),
/// because a zero length is the end marker and would end the payload early.
///
/// # Errors
/// [`PayloadError`].
pub fn write_payload(
    sink: &mut impl Write,
    secret: &[u8; SECRET_BYTES],
    stems: &[Stem],
) -> Result<(), PayloadError> {
    if stems.is_empty() {
        return Err(PayloadError::Nothing);
    }
    if stems.len() > MAX_PARTS {
        return Err(PayloadError::TooManyParts { parts: stems.len() });
    }
    for stem in stems {
        if stem.sample_rate != RATE {
            return Err(PayloadError::Rate {
                rate: stem.sample_rate,
            });
        }
        let samples = stem.samples.len();
        if samples == 0 || samples > MAX_SAMPLES || !samples.is_multiple_of(2) {
            return Err(PayloadError::Length { samples });
        }
    }

    let closed = |_| PayloadError::Closed;
    sink.write_all(secret).map_err(closed)?;
    // ⚠ The samples go a chunk at a time: a pipe is unbuffered, and one write
    // per sample is millions of system calls for one song.
    let mut chunk = Vec::with_capacity(64 * 1024);
    for (at, stem) in stems.iter().enumerate() {
        let name = part_name(stem, at);
        // ⚠ Both bounded above: the name to MAX_NAME_BYTES, the count to MAX_SAMPLES.
        let length = u32::try_from(name.len()).map_err(|_| PayloadError::Nothing)?;
        let count = u32::try_from(stem.samples.len()).map_err(|_| PayloadError::Length {
            samples: stem.samples.len(),
        })?;
        sink.write_all(&length.to_le_bytes()).map_err(closed)?;
        sink.write_all(name.as_bytes()).map_err(closed)?;
        sink.write_all(&[u8::from(stem.track.is_none())])
            .map_err(closed)?;
        sink.write_all(&count.to_le_bytes()).map_err(closed)?;
        for samples in stem.samples.chunks(16 * 1024) {
            chunk.clear();
            for sample in samples {
                chunk.extend_from_slice(&sample.to_le_bytes());
            }
            sink.write_all(&chunk).map_err(closed)?;
        }
    }
    // ⛔ The end: a zero-length name, so the sidecar never guesses from a
    // closed pipe — which, from here on, is its exit signal instead.
    sink.write_all(&0_u32.to_le_bytes()).map_err(closed)?;
    sink.flush().map_err(closed)
}

/// ⚠ **What a part is called on the phone**: its own name, cut to
/// [`MAX_NAME_BYTES`] at a character's edge, or *Mix* / *Track N* when it has
/// none (the page is English, as the phone page is).
#[must_use]
pub fn part_name(stem: &Stem, at: usize) -> String {
    let name = stem.name.trim();
    if name.is_empty() {
        return if stem.track.is_none() {
            "Mix".to_owned()
        } else {
            format!("Track {at}")
        };
    }
    let mut end = name.len().min(MAX_NAME_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusal::keyed;
    use std::io::Read;
    use wavelyne_project::id::TrackId;

    const SECRET: [u8; SECRET_BYTES] = [0x5a; SECRET_BYTES];

    fn stem(name: &str, mix: bool, samples: usize) -> Stem {
        Stem {
            track: if mix { None } else { Some(TrackId::new()) },
            name: name.to_owned(),
            #[allow(clippy::cast_precision_loss)]
            samples: (0..samples)
                .map(|at| (at as f32 * 0.01).sin() * 0.5)
                .collect(),
            sample_rate: RATE,
        }
    }

    /// One part as the sidecar reads it: its name, whether it is the mix, its samples.
    type ReadPart = (String, bool, Vec<f32>);

    /// ⛔ **A copy of `wavelyne-mixsir`'s `read_stems`**, bounds and all —
    /// what the sidecar does with the bytes, so the writer is held to the
    /// reader rather than to itself. `None` where the sidecar refuses.
    fn read_as_the_sidecar_does(payload: &[u8]) -> Option<([u8; SECRET_BYTES], Vec<ReadPart>)> {
        const MAX_NAME: u32 = 1024;
        const MAX_SAMPLES: u32 = 48_000 * 60 * 10 * 2;
        const MAX_PARTS: usize = 128;
        let mut stdin = payload;
        let mut secret = [0_u8; SECRET_BYTES];
        stdin.read_exact(&mut secret).ok()?;

        let mut parts: Vec<ReadPart> = Vec::new();
        loop {
            let mut length = [0_u8; 4];
            if stdin.read_exact(&mut length).is_err() {
                break;
            }
            let length = u32::from_le_bytes(length);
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
            let mut count = [0_u8; 4];
            stdin.read_exact(&mut count).ok()?;
            let count = u32::from_le_bytes(count);
            if count == 0 || count > MAX_SAMPLES {
                return None;
            }
            let mut raw = vec![0_u8; count as usize * 4];
            stdin.read_exact(&mut raw).ok()?;
            let samples = raw
                .chunks_exact(4)
                .map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]]))
                .collect();
            parts.push((name, flag[0] != 0, samples));
        }
        if parts.is_empty() {
            return None;
        }
        // ⚠ And nothing after the end marker: a payload with more in it was
        // misframed.
        if !stdin.is_empty() {
            return None;
        }
        Some((secret, parts))
    }

    fn framed(stems: &[Stem]) -> Result<Vec<u8>, PayloadError> {
        let mut out = Vec::new();
        write_payload(&mut out, &SECRET, stems).map(|()| out)
    }

    #[test]
    fn the_payload_is_what_the_sidecar_reads_back() {
        // ⛔⛔ The two copies of the framing, held to each other.
        let stems = [
            stem("Song", true, 4_800),
            stem("Drums", false, 4_800),
            stem("Lead \"Hook\" — ü", false, 4_800),
        ];
        let bytes = framed(&stems).expect("the stems did not frame");
        let (secret, parts) =
            read_as_the_sidecar_does(&bytes).expect("⛔ the sidecar refuses the payload");
        assert_eq!(secret, SECRET);
        assert_eq!(parts.len(), 3);
        for ((name, mix, samples), stem) in parts.iter().zip(&stems) {
            assert_eq!(name, &stem.name);
            assert_eq!(*mix, stem.track.is_none(), "{name}'s mix flag");
            assert!(samples == &stem.samples, "{name}'s samples changed");
        }
    }

    #[test]
    fn a_song_longer_than_a_chunk_crosses_whole() {
        // ⚠ The samples go a chunk at a time; a seam between chunks must not
        // drop or double one.
        let stems = [stem("Song", true, 16 * 1024 * 3 + 2)];
        let (_, parts) = read_as_the_sidecar_does(&framed(&stems).expect("framed"))
            .expect("the sidecar refused it");
        assert!(parts[0].2 == stems[0].samples);
    }

    #[test]
    fn every_bound_the_sidecar_keeps_is_refused_here_first() {
        // ⛔ 48 kHz only — the sidecar encodes at 48 kHz and Opus is defined there.
        let mut slow = stem("Song", true, 4_800);
        slow.sample_rate = 44_100;
        assert_eq!(framed(&[slow]), Err(PayloadError::Rate { rate: 44_100 }));

        // ⛔ 128 parts at most, and 128 exactly is read.
        let many: Vec<Stem> = (0..=MAX_PARTS)
            .map(|at| stem(&format!("T{at}"), at == 0, 2))
            .collect();
        assert_eq!(
            framed(&many),
            Err(PayloadError::TooManyParts {
                parts: MAX_PARTS + 1
            })
        );
        let (_, read) = read_as_the_sidecar_does(&framed(&many[..MAX_PARTS]).expect("128 framed"))
            .expect("⛔ the sidecar refused 128 parts");
        assert_eq!(read.len(), MAX_PARTS);

        // ⛔ The samples: none, odd (not stereo), and one past ten minutes.
        for samples in [0, 3, MAX_SAMPLES + 2] {
            assert!(
                matches!(
                    framed(&[stem("Song", true, samples)]),
                    Err(PayloadError::Length { .. })
                ),
                "{samples} samples were framed"
            );
        }
        assert_eq!(framed(&[]), Err(PayloadError::Nothing));
    }

    #[test]
    fn ten_minutes_exactly_crosses() {
        // ⚠ The top of the bound is inside it, on both sides.
        let longest = [stem("Song", true, MAX_SAMPLES)];
        let bytes = framed(&longest).expect("ten minutes did not frame");
        let (_, parts) =
            read_as_the_sidecar_does(&bytes).expect("⛔ the sidecar refused ten minutes");
        assert_eq!(parts[0].2.len(), MAX_SAMPLES);
    }

    #[test]
    fn a_name_past_the_bound_is_cut_at_a_character_and_an_empty_one_is_named() {
        // ⚠ A name of 2 000 bytes in three-byte characters: cut at 1 023, the
        // last whole character, and still read.
        let long = "—".repeat(700);
        let stems = [
            stem("", true, 2),
            stem(&long, false, 2),
            stem("   ", false, 2),
        ];
        let (_, parts) = read_as_the_sidecar_does(&framed(&stems).expect("framed"))
            .expect("⛔ the sidecar refused a long name");
        assert_eq!(parts[0].0, "Mix");
        assert!(parts[1].0.len() <= MAX_NAME_BYTES && parts[1].0.len() > MAX_NAME_BYTES - 3);
        assert!(parts[1].0.chars().all(|c| c == '—'));
        // ⛔ An empty name would be the end marker and end the payload early.
        assert_eq!(parts[2].0, "Track 2");
        assert_eq!(parts.len(), 3);
    }

    #[test]
    fn a_closed_pipe_is_said_rather_than_ignored() {
        struct Shut;
        impl Write for Shut {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert_eq!(
            write_payload(&mut Shut, &SECRET, &[stem("Song", true, 2)]),
            Err(PayloadError::Closed)
        );
    }

    #[test]
    fn the_url_carries_the_address_the_port_and_the_secret_as_lowercase_hex() {
        let mut secret = [0_u8; SECRET_BYTES];
        for (at, byte) in secret.iter_mut().enumerate() {
            *byte = u8::try_from(at * 8).unwrap_or(0);
        }
        let url = pairing_url(Ipv4Addr::new(192, 168, 1, 23), &secret);
        let hex: String = secret.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(url, format!("http://192.168.1.23:7434/?t={hex}"));
        assert_eq!(hex.len(), SECRET_BYTES * 2);
        assert!(url.contains("f8"), "{url}");
        assert!(!url.chars().any(|c| c.is_ascii_uppercase()), "{url}");
    }

    #[test]
    fn the_qr_reads_back_as_the_exact_url() {
        // ⛔⛔ **THE QR SCANS.** Drawn as the page draws it — a four-module
        // quiet zone, dark on light — and read by a QR decoder that is not the
        // one that drew it.
        let url = pairing_url(Ipv4Addr::new(192, 168, 100, 200), &[0xc3; SECRET_BYTES]);
        let code = qr(&url).expect("the URL did not fit a QR");
        let width = code.width as usize;
        assert_eq!(code.dark.len(), width * width);
        let quiet = 4;
        let scale = 4;
        let side = (width + quiet * 2) * scale;
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(side, side, |x, y| {
            let (column, row) = (x / scale, y / scale);
            let inside =
                (quiet..quiet + width).contains(&column) && (quiet..quiet + width).contains(&row);
            if inside && code.dark[(row - quiet) * width + (column - quiet)] {
                0
            } else {
                255
            }
        });
        let grids = image.detect_grids();
        assert_eq!(grids.len(), 1, "⛔ no QR was found in the drawing");
        let (_, read) = grids[0].decode().expect("⛔ the QR did not decode");
        assert_eq!(read, url);
    }

    #[test]
    fn a_secret_never_prints() {
        // ⛔ § 5, one process out: a pairing that reached a log would hand the
        // song to whoever reads it.
        let url = pairing_url(Ipv4Addr::new(10, 0, 0, 2), &[0xee; SECRET_BYTES]);
        let pairing = PhonePairing {
            qr: qr(&url).expect("a QR"),
            url,
            parts: vec!["Song".to_owned()],
        };
        let printed = format!("{pairing:?} {:?}", pairing.qr);
        assert!(!printed.contains("eeee"), "{printed}");
        assert!(!printed.contains("true"), "{printed}");
        assert!(printed.contains("Song"), "{printed}");
    }

    #[test]
    fn only_an_address_a_phone_could_reach_is_used() {
        assert_eq!(
            usable(Ipv4Addr::new(192, 168, 1, 5)),
            Some(Ipv4Addr::new(192, 168, 1, 5))
        );
        assert_eq!(
            usable(Ipv4Addr::new(10, 1, 2, 3)),
            Some(Ipv4Addr::new(10, 1, 2, 3))
        );
        for none in [
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::new(169, 254, 7, 7),
            Ipv4Addr::BROADCAST,
            Ipv4Addr::new(224, 0, 0, 1),
        ] {
            assert_eq!(usable(none), None, "{none} was taken for a network");
        }
        // ⚠ And the live lookup answers one of those two ways, never a panic:
        // this machine has a network or it does not.
        assert!(lan_ipv4().is_none_or(|address| usable(address).is_some()));
    }

    #[test]
    fn a_refusal_is_a_key_the_page_says_in_its_language() {
        let said: serde_json::Value =
            serde_json::from_str(&keyed(refused::PORT_TAKEN, &[])).expect("not JSON");
        assert_eq!(said["key"], "phone.refused.portTaken");
        assert!(
            said["args"].is_object(),
            "⛔ no args object: the page shows it raw"
        );
        let said: serde_json::Value = serde_json::from_str(&keyed(
            refused::TOO_MANY_PARTS,
            &[("most", "127".to_owned())],
        ))
        .expect("not JSON");
        assert_eq!(said["args"]["most"], "127");
        // ⚠ The exit code decides which.
        assert_eq!(ended_why(Some(exit::PORT_TAKEN)), refused::PORT_TAKEN);
        assert_eq!(ended_why(Some(exit::BAD_PAYLOAD)), refused::FAILED);
        assert_eq!(ended_why(None), refused::FAILED);
    }

    #[test]
    fn every_refusal_is_a_sentence_the_page_has() {
        // ⛔ A key the catalogues do not hold is shown raw — `phone.refused.x`
        // on a producer's screen. ⚠ English is the reference; `locales.test.ts`
        // holds the other seventeen to its keys.
        let file =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/i18n/locales/en.json");
        let text = std::fs::read_to_string(&file).expect("the English catalogue reads");
        let english: serde_json::Value = serde_json::from_str(&text).expect("it is JSON");
        for key in [
            refused::EMPTY,
            refused::NO_NETWORK,
            refused::PORT_TAKEN,
            refused::TOO_MANY_PARTS,
            refused::NOT_STARTED,
            refused::FAILED,
            refused::STOPPED,
            refused::NO_RANDOM,
        ] {
            let said = key
                .split('.')
                .fold(&english, |at, step| &at[step])
                .as_str()
                .unwrap_or_default();
            assert!(!said.is_empty(), "⛔ en.json has no `{key}`");
            assert!(
                !said.contains(":\\") && !said.contains("/Users"),
                "{key} names a path"
            );
        }
        // ⚠ The one with a placeholder says it.
        let most = english["phone"]["refused"]["tooManyParts"]
            .as_str()
            .unwrap_or_default();
        assert!(most.contains("{{most}}"), "{most}");
    }
}
