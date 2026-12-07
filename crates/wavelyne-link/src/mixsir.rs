//! ⛔⛔ **WHAT THE PHONE IS SENT — MIXSIR PROMPTS 7 AND 9.**
//!
//! Prompt 7: *"Deliver the stems. The phone receives the arranged parts."*
//! Prompt 9: *"Download. The balanced mix rendered locally, plus each generator,
//! WAV and MP3, named per § 9."*
//!
//! ## ⛔ THE STEMS GO, NOT THE MIX — AND THAT IS THE WHOLE ARCHITECTURE
//!
//! § 7: *"send the phone the STEMS, not the mix. Then the phone holds five files
//! it can balance locally, and three things fall out at once"* — the knobs are
//! instant, the export is local, and ⛔ **it still works after you leave.**
//!
//! ⚠ *"Send stems even when the producer only wants the mix. The mix is then just
//! the stems at unity, and the difference costs one download instead of two."*
//! So [`Manifest`] always carries both, and the mix is simply the part with no
//! track id — the same shape `bounce::Stem` already uses, for the same reason.
//!
//! ## ⚠ Encoded once, held, and served many times
//!
//! A phone asks for the manifest, then each stem, then possibly an MP3 of one it
//! has already balanced. Re-encoding on every request would make a producer wait
//! twice for the same bytes. ⛔ **But the buffers are a producer's unreleased
//! song**, so [`Delivery::close`] drops them the moment the pairing ends — the
//! same lifetime rule the secret has, for the same reason.

use crate::encode::{self, EncodeError};
use crate::serve::Format;

/// ⛔⛔ **WHAT THE SIDECAR SAYS ON `stdout` ONCE IT IS SERVING** — TASK-437.
///
/// ▶ The application shows the QR only after this line. ⚠ Polling the port
/// instead would answer *something is listening*, which is also true of
/// another program holding 7434 while this sidecar exited — a QR that leads a
/// phone to a stranger's server. One line, written after the bind and the
/// encode; after it, only [`PRESSED`] is ever written there.
///
/// ⚠ **Mirrored in `wavelyne-app/src/phone.rs`** (the application may not
/// depend on this crate), and `serve.rs`'s tests read that file to hold the two
/// to one value.
pub const READY: &str = "ready";

/// ⛔⛔ **THE PHONE PRESSED *GENERATE*** — TASK-617 (TASK-437N): one line on
/// `stdout`, after [`READY`], for each press the phone made with the secret
/// while the door was open. ⚠ The application does the pressing — the sidecar
/// links no plugin host and never will (this binary's header) — so all it can
/// do is say so.
pub const PRESSED: &str = "generate";

/// ⛔⛔ **THE DOOR IS OPEN** — TASK-617: one line on `stdin`, after the stems,
/// from the application, while the bundled MIDI Master it hosts answers that it
/// has the command door. [`DOOR_SHUT`] says it has gone. ⚠ Shut until the
/// application says otherwise, so a phone never sees *Generate* for a plugin
/// nobody asked.
pub const DOOR_OPEN: &str = "door 1";

/// ⛔ **The door has gone** — the plugin was removed, faulted, or is not a
/// build that has it. See [`DOOR_OPEN`].
pub const DOOR_SHUT: &str = "door 0";

/// ⚠ **The longest line either side of the pipe means anything by.** A line
/// past it is not the application speaking, and is let go rather than grown.
pub const MAX_LINE: usize = 64;

/// ⛔ **Lines out of a byte stream, bounded** — what the sidecar's `stdin`
/// thread reads the application's words with after the stems.
///
/// ⚠ A line longer than [`MAX_LINE`] is dropped whole, to its newline, rather
/// than buffered: the pipe is the application's, but a framing bug must cost
/// nothing.
#[derive(Debug, Default)]
pub struct Lines {
    pending: Vec<u8>,
    overlong: bool,
}

impl Lines {
    /// Feeds `bytes`, calling `line` with each whole line (its `\r` and `\n`
    /// trimmed) as it completes.
    pub fn feed(&mut self, bytes: &[u8], mut line: impl FnMut(&str)) {
        for &byte in bytes {
            if byte == b'\n' {
                if !self.overlong {
                    if let Ok(text) = std::str::from_utf8(&self.pending) {
                        line(text.trim_end_matches('\r'));
                    }
                }
                self.pending.clear();
                self.overlong = false;
            } else if self.pending.len() < MAX_LINE {
                self.pending.push(byte);
            } else {
                self.overlong = true;
            }
        }
    }
}

/// ⛔ **What a line from the application says of the door** — `Some(true)` for
/// [`DOOR_OPEN`], `Some(false)` for [`DOOR_SHUT`], `None` for anything else.
#[must_use]
pub fn door_word(line: &str) -> Option<bool> {
    match line.trim() {
        DOOR_OPEN => Some(true),
        DOOR_SHUT => Some(false),
        _ => None,
    }
}

/// ⛔ **What `/door` answers**: whether the phone may show *Generate*. ⚠ The
/// page reads `generate` and nothing else (`the_door_is_what_the_page_reads`).
#[must_use]
pub fn door_json(open: bool) -> String {
    format!("{{\"generate\":{open}}}")
}

/// ⛔ **What `/generate` answers when the press was passed on.** The take
/// itself is MIDI Master's to make, so this says only that it was asked.
pub const PRESS_JSON: &str = "{\"asked\":true}";

/// ⛔ **How the sidecar ends, by its exit code**, so the application can say
/// *why* in a sentence without reading `stderr` (which it inherits and never
/// parses). ⚠ Zero is an ordinary end: `stdin` closed, or a pairing that
/// closed itself after five bad tokens.
pub mod exit {
    /// ⛔ Port 7434 is taken, or the platform refused the bind.
    pub const PORT_TAKEN: i32 = 2;
    /// ⚠ The framed stems were malformed or out of bounds — a framing bug on
    /// one side, never anything a producer did.
    pub const BAD_PAYLOAD: i32 = 3;
    /// The stems would not encode.
    pub const ENCODE_FAILED: i32 = 4;
}

/// ⛔ **One part, as the phone is told about it.**
///
/// ⚠ **Sizes are in the manifest**, because § 6 requires the page to say
/// *"Drums — WAV — 4.2 MB"* **before** a tap. A page that had to start the
/// download to learn its size could not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// What a producer sees, and what the saved file is called (§ 9).
    pub name: String,
    /// ⛔ Whether this is the summed mix. ⚠ The page opens on it — § 6: *"the mix
    /// is the default object"*.
    pub mix: bool,
    /// How many bytes its WAV is.
    pub wav_bytes: usize,
    /// How many bytes its MP3 is.
    pub mp3_bytes: usize,
}

/// ⛔ **Everything the phone needs to draw its mixer before any audio arrives.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The mix first, then one per track. ⚠ § 1: *"the strip count is
    /// discovered, not fixed"* — five or fifty, the gesture is identical.
    pub parts: Vec<Part>,
}

impl Manifest {
    /// ⛔ **As JSON, hand-written and tiny.**
    ///
    /// ⚠ **Not `serde`, and that is a deliberate exception to how everything
    /// else in this workspace crosses a seam.** Every other boundary generates a
    /// TypeScript binding from the Rust struct, because both sides are ours and
    /// drift is the enemy. Here the other side is a string literal in
    /// [`crate::page`] — there is no binding to generate and nothing to keep in
    /// step but this one function, which `the_manifest_is_what_the_page_reads`
    /// pins against the page itself.
    ///
    /// ⚠ **Names are escaped**, because a track called `Lead "Hook"` is ordinary
    /// and would otherwise produce JSON a phone cannot parse.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"parts\":[");
        for (at, part) in self.parts.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"name\":\"{}\",\"mix\":{},\"bytes\":{{\"wav\":{},\"mp3\":{}}}}}",
                escape(&part.name),
                part.mix,
                part.wav_bytes,
                part.mp3_bytes
            ));
        }
        out.push_str("]}");
        out
    }
}

/// ⚠ The five characters JSON cannot carry raw. A control character becomes a
/// space rather than an escape, because a track name with a newline in it is a
/// name somebody pasted and not one they meant.
pub(crate) fn escape(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' | '\r' | '\t' => out.push(' '),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// ⛔ **The encoded parts, ready to serve.**
///
/// ⚠ **No `Debug`, no `Clone`.** These are a producer's unreleased song; a type
/// that could be printed reaches a log, and one that could be cloned outlives
/// the pairing it belongs to.
pub struct Delivery {
    parts: Vec<Encoded>,
}

struct Encoded {
    name: String,
    mix: bool,
    wav: Vec<u8>,
    mp3: Vec<u8>,
}

impl Delivery {
    /// ⛔ **Encode every part once, both ways.**
    ///
    /// ⚠ **Both, always** — § 9: *"WAV is the reference and MP3 is the one that
    /// gets sent. Offering only one of them fails half of the owner's
    /// sentence."* And the sizes are needed for the manifest before a phone can
    /// choose, so there is no version of this that encodes lazily.
    ///
    /// `parts` is `(name, is_mix, interleaved samples)`.
    ///
    /// # Errors
    /// [`EncodeError`] naming the part that failed.
    pub fn encode(
        parts: &[(String, bool, Vec<f32>)],
        channels: u16,
        sample_rate: u32,
    ) -> Result<Self, EncodeError> {
        let mut out = Vec::with_capacity(parts.len());
        for (name, mix, samples) in parts {
            out.push(Encoded {
                name: name.clone(),
                mix: *mix,
                wav: encode::to_wav(samples, channels, sample_rate)?,
                mp3: encode::to_mp3(samples, channels, sample_rate)?,
            });
        }
        Ok(Self { parts: out })
    }

    /// What the phone is told before any audio moves.
    #[must_use]
    pub fn manifest(&self) -> Manifest {
        Manifest {
            parts: self
                .parts
                .iter()
                .map(|part| Part {
                    name: part.name.clone(),
                    mix: part.mix,
                    wav_bytes: part.wav.len(),
                    mp3_bytes: part.mp3.len(),
                })
                .collect(),
        }
    }

    /// ⛔ **One part's bytes, by index.**
    ///
    /// ⚠ **`None` for an index past the end**, which the server turns into the
    /// same refusal an unknown route gets — so a phone probing indices learns
    /// nothing about how many parts there are.
    #[must_use]
    pub fn bytes(&self, index: usize, format: Format) -> Option<(&'static str, &[u8])> {
        let part = self.parts.get(index)?;
        Some(match format {
            Format::Wav => ("audio/wav", part.wav.as_slice()),
            Format::Mp3 => ("audio/mpeg", part.mp3.as_slice()),
        })
    }

    /// How many parts there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    /// Whether there is nothing to send.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// ⛔ **Drop the audio.**
    ///
    /// ⚠ **The same lifetime rule the secret has, for the same reason.** A
    /// pairing that ended must not leave a producer's unreleased song sitting in
    /// the sidecar's memory waiting for the next phone.
    pub fn close(&mut self) {
        self.parts.clear();
        self.parts.shrink_to_fit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * 48_000.0) as usize;
        (0..frames * 2)
            .map(|at| {
                #[allow(clippy::cast_precision_loss)]
                let t = at as f32 / 96_000.0;
                (t * 220.0 * std::f32::consts::TAU).sin() * 0.4
            })
            .collect()
    }

    fn delivery() -> Delivery {
        Delivery::encode(
            &[
                ("Song".to_owned(), true, tone(0.4)),
                ("Drums".to_owned(), false, tone(0.4)),
                ("Bass".to_owned(), false, tone(0.4)),
            ],
            2,
            48_000,
        )
        .expect("the parts did not encode")
    }

    #[test]
    fn the_mix_and_the_stems_both_go() {
        // ⛔ § 7: *"send stems even when the producer only wants the mix. The mix
        // is then just the stems at unity, and the difference costs one download
        // instead of two."*
        let delivery = delivery();
        let manifest = delivery.manifest();
        assert_eq!(manifest.parts.len(), 3);
        assert!(manifest.parts[0].mix, "the mix is not first");
        assert!(manifest.parts[1..].iter().all(|part| !part.mix));
    }

    #[test]
    fn the_manifest_carries_a_size_for_every_part_before_anything_downloads() {
        // ⚠ § 6: the page must say *"Drums — WAV — 4.2 MB"* **before** a tap, and
        // a page that had to start the download to learn the size could not.
        for part in delivery().manifest().parts {
            assert!(part.wav_bytes > 44, "{} has no WAV audio", part.name);
            assert!(part.mp3_bytes > 0, "{} has no MP3", part.name);
        }
    }

    #[test]
    fn both_formats_come_back_with_the_right_content_type() {
        // ⚠ A phone that is handed `audio/wav` for an MP3 plays static, and the
        // failure looks like a bad encode rather than a bad header.
        let delivery = delivery();
        let (wav_type, wav) = delivery.bytes(0, Format::Wav).expect("no wav");
        let (mp3_type, mp3) = delivery.bytes(0, Format::Mp3).expect("no mp3");
        assert_eq!(wav_type, "audio/wav");
        assert_eq!(mp3_type, "audio/mpeg");
        assert_eq!(&wav[0..4], b"RIFF");
        assert_ne!(wav, mp3, "both formats returned the same bytes");
    }

    #[test]
    fn an_index_past_the_end_says_nothing_about_how_many_there_are() {
        // ⚠ The server turns this into the same refusal an unknown route gets,
        // so a phone probing indices learns nothing.
        let delivery = delivery();
        assert!(delivery.bytes(3, Format::Wav).is_none());
        assert!(delivery.bytes(usize::MAX, Format::Mp3).is_none());
    }

    #[test]
    fn a_track_name_with_a_quote_in_it_still_makes_valid_json() {
        // ⚠ `Lead "Hook"` is an ordinary track name and would otherwise produce
        // JSON the phone cannot parse — a mixer that draws nothing, for a reason
        // no message would explain.
        let manifest = Manifest {
            parts: vec![Part {
                name: r#"Lead "Hook" \ 2"#.to_owned(),
                mix: false,
                wav_bytes: 100,
                mp3_bytes: 50,
            }],
        };
        let json = manifest.to_json();
        assert!(json.contains(r#"Lead \"Hook\" \\ 2"#), "{json}");
        // ⚠ Balanced, which is the cheap proof it did not truncate.
        assert_eq!(
            json.matches('{').count(),
            json.matches('}').count(),
            "{json}"
        );
    }

    #[test]
    fn a_newline_in_a_name_becomes_a_space_rather_than_an_escape() {
        // ⚠ A name with a newline is one somebody pasted, not one they meant.
        let manifest = Manifest {
            parts: vec![Part {
                name: "Vocals\nTake 3".to_owned(),
                mix: false,
                wav_bytes: 1,
                mp3_bytes: 1,
            }],
        };
        assert!(manifest.to_json().contains("Vocals Take 3"));
    }

    #[test]
    fn the_manifest_is_what_the_page_reads() {
        // ⛔⛔ **THE ONE THAT KEEPS THE TWO SIDES IN STEP.** This seam has no
        // generated binding — the other side is a string literal in `page.rs` —
        // so the field names are pinned here against the page itself. A rename
        // on one side is a failure rather than a mixer that draws nothing.
        let json = delivery().manifest().to_json();
        let page = crate::page::html();
        for field in ["parts", "name", "mix", "bytes", "wav", "mp3"] {
            assert!(json.contains(field), "the manifest lost {field}");
        }
        assert!(
            page.contains("manifest.parts"),
            "the page stopped reading parts"
        );
        assert!(
            page.contains("part.bytes[format]"),
            "the page stopped reading sizes"
        );
        assert!(
            page.contains("part.mix"),
            "the page stopped reading the mix flag"
        );
    }

    #[test]
    fn the_door_is_what_the_page_reads() {
        // ⛔ TASK-617: no binding crosses this seam either, so the page is held
        // to the field and the two routes here.
        let page = crate::page::html();
        assert_eq!(door_json(true), "{\"generate\":true}");
        assert_eq!(door_json(false), "{\"generate\":false}");
        assert!(
            page.contains(".generate !== true"),
            "the page stopped reading generate"
        );
        assert!(
            page.contains("ask('/door')"),
            "the page stopped asking /door"
        );
        assert!(
            page.contains("ask('/generate')"),
            "the page stopped asking /generate"
        );
    }

    #[test]
    fn the_door_words_are_read_and_nothing_else() {
        assert_eq!(door_word(DOOR_OPEN), Some(true));
        assert_eq!(door_word(DOOR_SHUT), Some(false));
        assert_eq!(door_word(" door 1 "), Some(true));
        for other in [
            "",
            "door",
            "door 2",
            "DOOR 1",
            PRESSED,
            READY,
            "door 1 please",
        ] {
            assert_eq!(door_word(other), None, "{other:?} was read as a door word");
        }
    }

    #[test]
    fn lines_come_out_whole_however_the_pipe_splits_them() {
        let mut lines = Lines::default();
        let mut heard = Vec::new();
        for piece in [&b"door"[..], b" 1\r\ndoor 0\n", b"do", b"or 1\n"] {
            lines.feed(piece, |line| heard.push(line.to_owned()));
        }
        assert_eq!(heard, ["door 1", "door 0", "door 1"]);
    }

    #[test]
    fn an_overlong_line_is_dropped_whole_not_grown() {
        // ⚠ The pipe is the application's, but a framing bug must cost nothing:
        // the long line is let go to its newline, and the next is read.
        let mut lines = Lines::default();
        let mut heard = Vec::new();
        let long = vec![b'x'; MAX_LINE * 100];
        lines.feed(&long, |line| heard.push(line.to_owned()));
        assert!(
            lines.pending.len() <= MAX_LINE,
            "the line grew to {}",
            lines.pending.len()
        );
        lines.feed(b"door 1\ndoor 0\n", |line| heard.push(line.to_owned()));
        // ⚠ The overlong line's own end swallows the first `door 1` with it.
        assert_eq!(heard, ["door 0"]);
    }

    #[test]
    fn closing_a_delivery_drops_the_audio() {
        // ⛔ The same lifetime rule the secret has. A pairing that ended must not
        // leave an unreleased song in memory waiting for the next phone.
        let mut delivery = delivery();
        assert!(!delivery.is_empty());
        delivery.close();
        assert!(delivery.is_empty());
        assert!(delivery.bytes(0, Format::Wav).is_none());
    }

    #[test]
    fn an_empty_part_is_refused_rather_than_sent_as_nothing() {
        // ⚠ A zero-byte stem is a strip on the phone's mixer that does nothing,
        // and no message would say why.
        let empty = Delivery::encode(&[("Silence".to_owned(), false, Vec::new())], 2, 48_000);
        assert!(matches!(empty, Err(EncodeError::Empty)));
    }
}
