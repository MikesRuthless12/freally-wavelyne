//! The RIFF chunks that say what a WAV *is*, beyond its samples — built as
//! bytes for [`crate::wav`]'s `extra`.
//!
//! ⛔ **Bytes, not parameters of `wav`, for the reason `wav` gives**: the tempo
//! comes from whatever the caller renders (a MIDI Master `Pattern`, an Unloop
//! tiling), and the writer must not need either to write a file that has none.

/// The `acid` chunk's body, in bytes. The layout below is fixed at 24.
pub const ACID_BODY: usize = 24;

/// Say how fast this is meant to play, in the chunk loop libraries use.
///
/// ⛔ **`acid` rather than anything tidier, because the requirement is that
/// *Ableton and FL already read it*.** It is the de-facto tempo chunk — every
/// commercial loop pack ships it — which is the only property that matters here:
/// a format both hosts ignore leaves the guess in place, and the guess is the
/// defect. `bext` carries no tempo and `smpl` carries loop points but no tempo,
/// so neither is a substitute.
///
/// ⛔⛔ **`beats` must be exactly the audio the file holds.** Ableton, Acid and
/// FL take the *beat count* and divide it by the file's real duration — the
/// tempo field is not what they read. A file holding four bars and a ringing
/// tail, declared as four bars, reads as a slower tempo (MIDI Master's 96-BPM
/// bug, 2026-08-11). Count the beats in quarter notes, from the same number
/// the audio was cut to.
///
/// The layout is fixed and undocumented by any standard; these are the fields as
/// every reader expects them, in order:
///
/// | bytes | field |
/// |---|---|
/// | 4 | flags |
/// | 2 | root note |
/// | 2 | always `0x8000` |
/// | 4 | always `0.0` |
/// | 4 | beats |
/// | 2 | meter denominator |
/// | 2 | meter numerator |
/// | 4 | tempo |
///
/// Moved from MIDI Master's `render::write_acid`, which now calls this with a
/// pattern's numbers; the bytes are unchanged (`acid_survives_every_wav_depth`).
pub fn acid_chunk(beats: u32, numerator: u16, denominator: u16, bpm: f32) -> [u8; 8 + ACID_BODY] {
    // ⛔ A tempo a DAW would believe, or nothing a caller should have asked for:
    // `inf` or `0` in this field is the file declaring a tempo its samples were
    // not made at. Callers guard it (MIDI Master's `engine::midi::usable_tempo`).
    debug_assert!(crate::is_usable_tempo(bpm), "acid tempo {bpm}");
    let mut out = [0u8; 8 + ACID_BODY];
    let fields: [&[u8]; 10] = [
        b"acid",
        &(ACID_BODY as u32).to_le_bytes(),
        // ⛔ **`0x04` — "stretch" — and NOT `0x01`.** Bit 0 is *one shot*, and a
        // one shot is exactly the thing a host must never warp: setting it would
        // tell Ableton to ignore the tempo written four fields further down,
        // which is the guess this chunk exists to replace. Bit 1 (root note is
        // set) stays clear because no root is written; the field below is the
        // conventional filler.
        &0x0000_0004u32.to_le_bytes(),
        &60u16.to_le_bytes(),
        &0x8000u16.to_le_bytes(),
        &0.0f32.to_le_bytes(),
        &beats.to_le_bytes(),
        &denominator.to_le_bytes(),
        &numerator.to_le_bytes(),
        &bpm.to_le_bytes(),
    ];
    let mut at = 0;
    for field in fields {
        out[at..at + field.len()].copy_from_slice(field);
        at += field.len();
    }
    out
}

/// The longest title written, in bytes. Far past any name a file is given.
pub const MAX_TITLE: usize = 1024;

/// A `LIST/INFO` chunk carrying the file's title (`INAM`), or `None` when there
/// is no title to write.
///
/// ⚠ **The chunk DAWs and file browsers show as a WAV's name.** It is ignored by
/// every reader that does not know it, exactly as `acid` is — so it can sit in
/// `extra` beside it. Added for Freally Flipcopy, which names its clips inside
/// the file; it lives here so the second product that wants it does not write a
/// second one.
///
/// ⚠ **UTF-8, NUL-terminated, control characters dropped, capped at
/// [`MAX_TITLE`] bytes on a character boundary.** RIFF `INFO` strings predate
/// Unicode and most readers now take UTF-8; a NUL inside the text would end it
/// early for every C reader, and a newline in a title is never intended.
///
/// ⛔ **Word-aligned, and both sizes count what they should.** `INAM`'s size
/// counts its text and the NUL but not the pad byte; `LIST`'s counts `INFO`,
/// the subchunk header, its body *and* the pad — the same rule [`crate::wav`]'s
/// own `pad` comment records for RIFF.
pub fn info_chunk(title: &str) -> Option<Vec<u8>> {
    let text = clean_title(title)?;
    let body = text.len() + 1; // the text and its NUL
    let pad = body & 1;
    let list = 4 + 8 + body + pad;

    let mut out = Vec::with_capacity(8 + list);
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&(list as u32).to_le_bytes());
    out.extend_from_slice(b"INFO");
    out.extend_from_slice(b"INAM");
    out.extend_from_slice(&(body as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    if pad == 1 {
        out.push(0);
    }
    Some(out)
}

/// A title as every writer here stores it: control characters dropped, trimmed,
/// capped at [`MAX_TITLE`] bytes on a character boundary — or `None` when
/// nothing printable is left.
///
/// ⛔ **One rule for the WAV's `INAM`, the FLAC's `TITLE=` and the MP3's
/// `TIT2`.** Only the first had it, so a NUL in a title cut the MP3's Latin-1
/// frame short where the WAV beside it read in full.
pub(crate) fn clean_title(title: &str) -> Option<String> {
    let text: String = title.chars().filter(|c| !c.is_control()).collect();
    let mut text = text.trim().to_owned();
    if text.is_empty() {
        return None;
    }
    if text.len() > MAX_TITLE {
        let mut cut = MAX_TITLE;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav_probe::decode_wav;
    use crate::{wav, AudioFormat};

    /// Every chunk in a RIFF file, the way a DAW walks them.
    fn chunks(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut found = Vec::new();
        let mut cursor = 12usize;
        while cursor + 8 <= bytes.len() {
            let size =
                u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap()) as usize;
            found.push((
                String::from_utf8_lossy(&bytes[cursor..cursor + 4]).into_owned(),
                bytes[cursor + 8..cursor + 8 + size].to_vec(),
            ));
            cursor += 8 + size + (size & 1);
        }
        found
    }

    #[test]
    fn the_acid_chunk_is_the_layout_every_reader_expects() {
        // ⛔ Field by field, at the offsets Ableton and FL read — the bytes MIDI
        // Master's `write_acid` wrote before it called this.
        let chunk = acid_chunk(16, 4, 4, 120.0);
        assert_eq!(&chunk[0..4], b"acid");
        assert_eq!(u32::from_le_bytes(chunk[4..8].try_into().unwrap()), 24);
        let body = &chunk[8..];
        assert_eq!(
            u32::from_le_bytes(body[0..4].try_into().unwrap()),
            4,
            "stretch, never one-shot"
        );
        assert_eq!(u16::from_le_bytes(body[4..6].try_into().unwrap()), 60);
        assert_eq!(u16::from_le_bytes(body[6..8].try_into().unwrap()), 0x8000);
        assert_eq!(f32::from_le_bytes(body[8..12].try_into().unwrap()), 0.0);
        assert_eq!(u32::from_le_bytes(body[12..16].try_into().unwrap()), 16);
        assert_eq!(
            u16::from_le_bytes(body[16..18].try_into().unwrap()),
            4,
            "denominator first"
        );
        assert_eq!(u16::from_le_bytes(body[18..20].try_into().unwrap()), 4);
        assert_eq!(f32::from_le_bytes(body[20..24].try_into().unwrap()), 120.0);
    }

    #[test]
    fn the_meter_is_written_denominator_then_numerator() {
        // ⚠ 6/8 is the case that tells the two fields apart.
        let body = &acid_chunk(12, 6, 8, 90.0)[8..];
        assert_eq!(u16::from_le_bytes(body[16..18].try_into().unwrap()), 8);
        assert_eq!(u16::from_le_bytes(body[18..20].try_into().unwrap()), 6);
    }

    #[test]
    fn a_title_rides_beside_the_tempo_and_the_audio_is_untouched() {
        let info = info_chunk("Stargazer - Melody - 120 BPM, C# Minor").unwrap();
        let mut extra = acid_chunk(16, 4, 4, 120.0).to_vec();
        extra.extend_from_slice(&info);
        let with = wav(&[0.25, -0.25, 0.5, -0.5], AudioFormat::default(), &extra);
        let plain = wav(&[0.25, -0.25, 0.5, -0.5], AudioFormat::default(), &[]);

        let found = chunks(&with);
        let names: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(names, ["fmt ", "acid", "LIST", "data"]);
        assert_eq!(
            decode_wav(&with).unwrap().samples,
            decode_wav(&plain).unwrap().samples,
            "a reader walked into the title"
        );
        // RIFF declares everything after its own size field.
        let declared = u32::from_le_bytes(with[4..8].try_into().unwrap()) as usize;
        assert_eq!(declared, with.len() - 8);

        let (_, list) = found.iter().find(|(id, _)| id == "LIST").unwrap();
        assert_eq!(&list[0..4], b"INFO");
        assert_eq!(&list[4..8], b"INAM");
        let size = u32::from_le_bytes(list[8..12].try_into().unwrap()) as usize;
        assert_eq!(
            &list[12..12 + size],
            b"Stargazer - Melody - 120 BPM, C# Minor\0"
        );
    }

    #[test]
    fn an_odd_title_is_padded_and_the_sizes_still_agree() {
        // "abc" + NUL is 4 (even); "abcd" + NUL is 5 (odd) and needs the pad.
        for title in ["abc", "abcd"] {
            let chunk = info_chunk(title).unwrap();
            assert_eq!(chunk.len() % 2, 0, "{title}: word-aligned");
            let list = u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as usize;
            assert_eq!(list, chunk.len() - 8, "{title}: LIST counts the pad");
            let inam = u32::from_le_bytes(chunk[16..20].try_into().unwrap()) as usize;
            assert_eq!(
                inam,
                title.len() + 1,
                "{title}: INAM counts text and NUL only"
            );
        }
    }

    #[test]
    fn an_empty_or_invisible_title_writes_nothing() {
        assert_eq!(info_chunk(""), None);
        assert_eq!(info_chunk("   "), None);
        assert_eq!(info_chunk("\n\t\0"), None);
    }

    #[test]
    fn control_characters_never_reach_the_file_and_a_long_title_is_cut_whole() {
        let chunk = info_chunk("a\0b\nc").unwrap();
        assert_eq!(&chunk[20..24], b"abc\0");

        // A title of multi-byte characters longer than the cap is cut on a
        // character boundary, never through one.
        let long = "é".repeat(MAX_TITLE);
        let chunk = info_chunk(&long).unwrap();
        let size = u32::from_le_bytes(chunk[16..20].try_into().unwrap()) as usize;
        let text = &chunk[20..20 + size - 1];
        assert!(text.len() <= MAX_TITLE);
        assert!(std::str::from_utf8(text).is_ok(), "cut through a character");
    }
}
