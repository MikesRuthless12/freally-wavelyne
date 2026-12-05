//! Reading a WAV file back.
//!
//! ⛔ **The counterpart to [`crate::wav`], and it moved here for the same
//! reason** (FMM-X01): it is arithmetic over bytes with nothing plugin-shaped in
//! it, and a browser tab reads WAV files a producer drops on the page. It was
//! `plugin::audio::kit::decode_wav`, which is still where the *kit* is loaded —
//! only the decoding came across. It followed the writers from
//! `freally_library` to this crate (Unloop TASK-059, `shared-v2`), and
//! `freally_library::wav_probe` re-exports it.
//!
//! ⚠ **Mono, deliberately.** Every caller wants one channel: the sampler plays
//! one-shots mono, the encoder's own round-trip tests compare one channel, and a
//! waveform outline is drawn from one. Averaging the pair here rather than at
//! four call sites is what stops two of them disagreeing about how.
//!
//! ⚠ **What a WAV says about itself — the `acid` tempo and the `LIST/INFO`
//! title — comes back from [`read_tags`]**, beside rather than inside
//! [`DecodedAudio`]: that struct is built by hand by MIDI Master's other
//! decoders, and a new field would break every one of them. Both walk the file
//! with the same `chunks`, so they can never disagree about where a chunk is.

use crate::chunks::ACID_BODY;

#[derive(Debug)]
pub struct DecodedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

/// The `acid` chunk's fields, as [`crate::chunks::acid_chunk`] writes them.
///
/// ⚠ **`beats` is the one hosts believe** — they divide it by the file's real
/// duration and ignore `bpm` (see `acid_chunk`) — so a reader that wants the
/// tempo the file *plays* at computes it from `beats`, and `bpm` is what the
/// writer declared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Acid {
    /// Bit 0 one-shot, bit 1 root note set, bit 2 stretch — this crate writes 4.
    pub flags: u32,
    /// MIDI note of the root, meaningful only when bit 1 of `flags` is set.
    pub root_note: u16,
    /// Quarter notes the file holds.
    pub beats: u32,
    /// The meter, top.
    pub numerator: u16,
    /// The meter, bottom.
    pub denominator: u16,
    /// The tempo the writer declared.
    pub bpm: f32,
}

/// What a WAV says about itself beyond its samples.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WavTags {
    /// The `acid` chunk, if there is a whole one.
    pub acid: Option<Acid>,
    /// The `LIST/INFO` `INAM` title, cleaned by the rule the writer uses
    /// (control characters dropped, trimmed, capped) — `None` when there is none
    /// or nothing printable is left.
    pub title: Option<String>,
}

/// Every chunk after the RIFF header, as `(id, body)`, the way a DAW walks
/// them: word-aligned, a body cut short by the end of the file handed back
/// short rather than refused, and the walk ending where the bytes do.
///
/// ⛔ **One walk for [`decode_wav`] and [`read_tags`]**, rather than assuming
/// fmt-then-data at fixed offsets: a WAV is allowed to carry LIST/fact chunks in
/// between, and a fixed offset reads those as audio. Saturating arithmetic, so
/// a declared size near `u32::MAX` on a 32-bit target (a browser tab) ends the
/// walk rather than wrapping it.
fn chunks(bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut cursor = 12usize;
    std::iter::from_fn(move || {
        if cursor.checked_add(8)? > bytes.len() {
            return None;
        }
        let id = &bytes[cursor..cursor + 4];
        let size = u32::from_le_bytes([
            bytes[cursor + 4],
            bytes[cursor + 5],
            bytes[cursor + 6],
            bytes[cursor + 7],
        ]) as usize;
        let body_start = cursor + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        // Chunks are word-aligned: an odd size is followed by a pad byte.
        cursor = body_start.saturating_add(size).saturating_add(size & 1);
        Some((id, &bytes[body_start..body_end]))
    })
}

fn is_wave(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

/// The tempo and the title a WAV carries (Unloop TASK-059, `shared-v2`).
///
/// Refuses only what is not a RIFF/WAVE file at all; a chunk that is cut
/// short, too small, or not the kind this reads is skipped, so a file whose
/// tags are damaged still says what it can.
pub fn read_tags(bytes: &[u8]) -> Result<WavTags, String> {
    if !is_wave(bytes) {
        return Err("not a RIFF/WAVE file".into());
    }
    let mut tags = WavTags::default();
    for (id, body) in chunks(bytes) {
        match id {
            b"acid" if tags.acid.is_none() => tags.acid = acid(body),
            b"LIST" if tags.title.is_none() => tags.title = info_title(body),
            _ => {}
        }
    }
    Ok(tags)
}

/// An `acid` body, or `None` when it is shorter than the layout.
fn acid(body: &[u8]) -> Option<Acid> {
    let body = body.get(..ACID_BODY)?;
    let u16_at = |at: usize| u16::from_le_bytes([body[at], body[at + 1]]);
    let u32_at =
        |at: usize| u32::from_le_bytes([body[at], body[at + 1], body[at + 2], body[at + 3]]);
    Some(Acid {
        flags: u32_at(0),
        root_note: u16_at(4),
        beats: u32_at(12),
        denominator: u16_at(16),
        numerator: u16_at(18),
        bpm: f32::from_bits(u32_at(20)),
    })
}

/// The `INAM` title inside a `LIST` body, if the list is `INFO` and has one.
fn info_title(body: &[u8]) -> Option<String> {
    let (kind, mut rest) = body.split_at_checked(4)?;
    if kind != b"INFO" {
        return None;
    }
    while rest.len() >= 8 {
        let size = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        let text = rest
            .get(8..8usize.saturating_add(size))
            .unwrap_or(&rest[8..]);
        if &rest[..4] == b"INAM" {
            let text = text.split(|b| *b == 0).next().unwrap_or_default();
            return crate::chunks::clean_title(&String::from_utf8_lossy(text));
        }
        rest = rest.get(8usize.saturating_add(size).saturating_add(size & 1)..)?;
    }
    None
}

/// Decode a PCM WAV into mono f32.
pub fn decode_wav(bytes: &[u8]) -> Result<DecodedAudio, String> {
    if !is_wave(bytes) {
        return Err("not a RIFF/WAVE file".into());
    }

    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut format = 0u16;
    let mut data: Option<&[u8]> = None;

    for (id, body) in chunks(bytes) {
        match id {
            b"fmt " => {
                if body.len() < 16 {
                    return Err("the fmt chunk is truncated".into());
                }
                format = u16::from_le_bytes([body[0], body[1]]);
                // ⛔ **`WAVE_FORMAT_EXTENSIBLE` (0xFFFE) names its real code in
                // the first two bytes of its sub-format GUID, at 24** (found by
                // the RC mark, 2026-11-12). Unread, a 32-bit float file a DAW
                // wrote that way was read as integers: full-scale noise. One too
                // short to name it is 0, and refused below.
                if format == 0xFFFE {
                    format = body
                        .get(24..26)
                        .map_or(0, |code| u16::from_le_bytes([code[0], code[1]]));
                }
                channels = u16::from_le_bytes([body[2], body[3]]);
                sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                bits = u16::from_le_bytes([body[14], body[15]]);
            }
            b"data" => data = Some(body),
            _ => {}
        }
    }

    // Absence first. Reading the defaults instead reports a file with no fmt
    // chunk at all as "compressed format 0", which sends the reader looking for
    // a codec problem that does not exist.
    if channels == 0 || sample_rate == 0 || bits == 0 {
        return Err("there is no fmt chunk, so nothing describes the audio".into());
    }
    // ⛔ A rate audio has (Gemini's review, S-22): one of 1 Hz was resampled to the
    // session's rate, 48,000 frames out for each one in.
    if !crate::AUDIO_RATES.contains(&sample_rate) {
        return Err(format!(
            "{sample_rate} Hz is not a rate audio is recorded at"
        ));
    }
    // 1 is integer PCM; 3 is IEEE float — and a WAVE_FORMAT_EXTENSIBLE file has
    // already been read as whichever of the two its sub-format names.
    //
    // ⛔ **Float was refused until TASK-155, and that was a real gap rather than
    // a deliberate limit.** A 32-bit float WAV is what most DAWs bounce by
    // default, so a producer dropping their own render into the sample browser
    // was told it was "compressed" — which is not true and does not tell them
    // what to do. This project writes float now too, and a writer whose output
    // its own reader refuses is a contradiction.
    if format != 1 && format != 3 {
        return Err(format!("compressed WAV (format {format}) is not supported"));
    }
    let data = data.ok_or("there is no data chunk")?;

    let frames: Vec<f32> = match (format, bits) {
        // ⚠ **Matched on the format code as well as the depth**, because 32 bits
        // means two different things: float, and integer PCM at 32-bit. Reading
        // one as the other is full-scale noise from a file that looks well
        // formed.
        (3, 32) => data
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
        (3, other) => return Err(format!("{other}-bit float samples are not supported")),
        (_, 32) => data
            .chunks_exact(4)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0)
            .collect(),
        (_, 24) => data
            .chunks_exact(3)
            .map(|b| {
                // Sign-extend 24 bits into an i32 by putting them in the top
                // three bytes and shifting back down.
                let raw = i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8;
                raw as f32 / 8_388_608.0
            })
            .collect(),
        (_, 16) => data
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0)
            .collect(),
        (_, other) => return Err(format!("{other}-bit samples are not supported")),
    };

    if frames.is_empty() {
        return Err("the data chunk is empty".into());
    }

    // Downmix by averaging. Summing would clip a correlated stereo pair.
    let samples = if channels == 1 {
        frames
    } else {
        let n = usize::from(channels);
        frames
            .chunks(n)
            .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
            .collect()
    };

    Ok(DecodedAudio {
        samples,
        sample_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::{acid_chunk, info_chunk};
    use crate::{wav, AudioFormat, Depth};

    const AUDIO: [f32; 4] = [0.1, -0.1, 0.2, -0.2];

    /// ⛔ Gemini's review (2026-12-01), S-22: only a rate of zero was refused, so a file
    /// claiming 1 Hz was resampled to the session's rate: 48,000 frames out for each one
    /// in, gigabytes from a small file. A rate no audio file has is refused.
    #[test]
    fn a_wav_that_claims_a_rate_no_file_has_is_refused() {
        let good = wav(&AUDIO, AudioFormat::default(), &[]);
        assert!(decode_wav(&good).is_ok());
        let at = good
            .windows(4)
            .position(|w| w == b"fmt ")
            .expect("a fmt chunk")
            + 12;
        for rate in [1_u32, 3_999, 1_000_000] {
            let mut bad = good.clone();
            bad[at..at + 4].copy_from_slice(&rate.to_le_bytes());
            assert!(decode_wav(&bad).is_err(), "a file at {rate} Hz was read");
        }
    }

    #[test]
    fn the_tempo_and_title_a_wav_was_written_with_are_read_back() {
        // ⛔ Read back what the writers here write, byte for byte through the
        // file — a reader that disagreed with `acid_chunk` would report a tempo
        // the file never declared.
        for (beats, num, den, bpm, title) in [
            (16, 4, 4, 128.5_f32, "Drill - Switch - 140 BPM, C Minor"),
            (12, 6, 8, 90.0, "abcd"),
            (7, 7, 8, 173.25, "Lo-fi — 夜"),
        ] {
            let mut extra = acid_chunk(beats, num, den, bpm).to_vec();
            extra.extend(info_chunk(title).unwrap());
            for depth in [Depth::Pcm16, Depth::Pcm24, Depth::Float32] {
                let format = AudioFormat {
                    depth,
                    ..AudioFormat::default()
                };
                let bytes = wav(&AUDIO, format, &extra);
                let tags = read_tags(&bytes).expect("our own WAV");
                assert_eq!(
                    tags.acid,
                    Some(Acid {
                        flags: 4,
                        root_note: 60,
                        beats,
                        numerator: num,
                        denominator: den,
                        bpm,
                    }),
                    "{title} {depth:?}"
                );
                assert_eq!(tags.title.as_deref(), Some(title), "{depth:?}");
                // …and the audio beside them still reads.
                assert_eq!(decode_wav(&bytes).unwrap().samples.len(), 2);
            }
        }
    }

    #[test]
    fn a_wav_that_says_nothing_about_itself_reads_as_nothing() {
        let bytes = wav(&AUDIO, AudioFormat::default(), &[]);
        assert_eq!(read_tags(&bytes).unwrap(), WavTags::default());
        // A tempo alone, or a title alone.
        let tempo = wav(&AUDIO, AudioFormat::default(), &acid_chunk(8, 4, 4, 120.0));
        let tags = read_tags(&tempo).unwrap();
        assert_eq!(tags.acid.map(|acid| acid.bpm), Some(120.0));
        assert_eq!(tags.title, None);
        let named = wav(&AUDIO, AudioFormat::default(), &info_chunk("x").unwrap());
        let tags = read_tags(&named).unwrap();
        assert_eq!(tags.acid, None);
        assert_eq!(tags.title.as_deref(), Some("x"));
    }

    #[test]
    fn a_short_or_foreign_chunk_is_skipped_rather_than_misread() {
        // An `acid` chunk declaring fewer than its 24 bytes, and a LIST that is
        // not INFO (`adtl`, cue labels) — neither may yield a tempo or a title.
        let mut extra = Vec::new();
        extra.extend_from_slice(b"acid");
        extra.extend_from_slice(&10u32.to_le_bytes());
        extra.extend_from_slice(&[0; 10]);
        extra.extend_from_slice(b"LIST");
        extra.extend_from_slice(&16u32.to_le_bytes());
        extra.extend_from_slice(b"adtlINAM");
        extra.extend_from_slice(&4u32.to_le_bytes());
        extra.extend_from_slice(b"no!\0");
        let bytes = wav(&AUDIO, AudioFormat::default(), &extra);
        assert_eq!(read_tags(&bytes).unwrap(), WavTags::default());
        assert!(decode_wav(&bytes).is_ok(), "the audio is still found");
    }

    /// A mono `WAVE_FORMAT_EXTENSIBLE` file whose sub-format GUID begins with
    /// `code` (1 integer PCM, 3 IEEE float), holding `body` at `bits`, its
    /// `fmt ` body cut to `fmt_len` bytes (40 is whole).
    fn extensible(code: u16, bits: u16, body: &[u8], fmt_len: usize) -> Vec<u8> {
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&0xFFFEu16.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes()); // channels
        fmt.extend_from_slice(&44_100u32.to_le_bytes());
        fmt.extend_from_slice(&(44_100 * u32::from(bits) / 8).to_le_bytes());
        fmt.extend_from_slice(&(bits / 8).to_le_bytes());
        fmt.extend_from_slice(&bits.to_le_bytes());
        fmt.extend_from_slice(&22u16.to_le_bytes()); // cbSize
        fmt.extend_from_slice(&bits.to_le_bytes()); // valid bits
        fmt.extend_from_slice(&4u32.to_le_bytes()); // channel mask
        fmt.extend_from_slice(&code.to_le_bytes());
        fmt.extend_from_slice(&[
            0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
        ]);
        fmt.truncate(fmt_len);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((4 + 8 + fmt.len() + 8 + body.len()) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        out.extend_from_slice(&fmt);
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn an_extensible_float_wav_is_read_as_float() {
        // ⛔ Found by the RC mark, 2026-11-12: `WAVE_FORMAT_EXTENSIBLE` (0xFFFE)
        // says float or integer in its sub-format GUID, which was never read, so
        // a 32-bit float file a DAW wrote that way came back as integer noise.
        let values = [0.001_f32, -0.25, 0.75];
        let body: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let read = decode_wav(&extensible(3, 32, &body, 40)).expect("an extensible float WAV");
        assert_eq!(read.samples.len(), values.len());
        for (wrote, back) in values.iter().zip(&read.samples) {
            assert!((wrote - back).abs() < 1e-6, "wrote {wrote}, read {back}");
        }

        // The integer sub-format still reads as integers.
        let body: Vec<u8> = [16_384i16, -8_192]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let read = decode_wav(&extensible(1, 16, &body, 40)).expect("an extensible PCM WAV");
        assert_eq!(read.samples, [0.5, -0.25]);

        // A sub-format that is neither (here A-law, 6) is refused, not misread,
        // and so is an extensible `fmt ` too short to name one.
        assert!(decode_wav(&extensible(6, 16, &body, 40)).is_err());
        assert!(decode_wav(&extensible(1, 16, &body, 18)).is_err());
    }

    #[test]
    fn a_file_cut_through_its_tags_is_read_without_a_panic() {
        let mut extra = acid_chunk(16, 4, 4, 120.0).to_vec();
        extra.extend(info_chunk("A title long enough to be cut in half").unwrap());
        let whole = wav(&AUDIO, AudioFormat::default(), &extra);
        for cut in 0..whole.len() {
            let _ = read_tags(&whole[..cut]);
        }
        assert!(read_tags(b"not a wav").is_err());
    }
}
