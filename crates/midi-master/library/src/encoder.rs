//! The formats a bounce can be written in (TASK-155), and the session a WAV
//! carries (FMM-W02).
//!
//! ⛔⛔ **THE WRITERS LIVE IN `freally-encode` NOW, and this module re-exports
//! them unchanged.** They were carved out for Freally Unloop (Unloop TASK-059,
//! tag `shared-v2`) as a pure move — the same move this module made out of
//! `plugin/` for FMM-X01 — so a second product writes the same WAV, the same
//! AIFF and the same `acid` chunk instead of a copy that drifts. Every path in
//! this crate and in `plugin/` still reads `freally_library::encoder::wav`.
//!
//! ⚠ **What stayed is the session chunk**, below: it is this product's own
//! container for its own document, and its cap is `engine`'s. The rules for
//! what goes in a WAV (the `acid` chunk, AIFF's missing tempo, float's format
//! code) are written where the writers are, in `freally_encode::format`.

pub use freally_encode::{aiff, wav, AudioFormat, Container, Depth, RATE, RATES};

/// The RIFF chunk a Freally session travels in (FMM-W02).
///
/// ⛔ **The same idea as the `.mid`'s `FF 7F` event, in the container WAV
/// already has for it** — and this file already proves the mechanism works: the
/// `acid` chunk beside it is read by Ableton and FL and ignored by everything
/// else, which is exactly what a reader is supposed to do with a chunk it does
/// not know.
///
/// ⛔⛔ **THE TWO CONTAINERS ARE NOT SYMMETRIC AND THE ENTRY SAYS SO.** A `.mid`
/// opens in a DAW as separate MIDI tracks; a `.wav` opens as **one stereo clip**,
/// because no standard container makes a DAW explode audio into separate tracks
/// — Ableton imports mono/stereo only. Separate audio tracks means separate
/// files, which is what the stem export already writes. What this buys is the
/// other half: a rendered file that reopens as the exact session it came from,
/// **by being read rather than by being transcribed**.
pub const SESSION_CHUNK: [u8; 4] = *b"fmms";

/// A session document as a chunk to hand [`wav`] in `extra`, or `None`.
///
/// ⚠ **Padded to an even length here**, because RIFF chunks are word-aligned and
/// [`wav`] counts `extra.len()` straight into the RIFF size field. An odd
/// document would otherwise leave the `data` chunk starting on an odd byte,
/// which strict readers reject outright — the same arithmetic [`wav`]'s own
/// `pad` comment records for the audio.
pub fn session_chunk(document: &[u8]) -> Option<Vec<u8>> {
    if document.is_empty() || document.len() > engine::midi::MAX_SESSION_BLOB {
        return None;
    }
    let body = 1 + document.len();
    let mut out = Vec::with_capacity(8 + body + 1);
    out.extend_from_slice(&SESSION_CHUNK);
    out.extend_from_slice(&(body as u32).to_le_bytes());
    out.push(engine::midi::SESSION_BLOB_VERSION);
    out.extend_from_slice(document);
    if body % 2 == 1 {
        out.push(0);
    }
    Some(out)
}

/// The document inside an `fmms` chunk body, or `None` (FMM-W02).
///
/// ⛔⛔ **ONE RULE, TWO READERS.** [`session_in_wav`] reads a wav already in
/// memory; `plugin/src/explorer.rs::session_in_audio` walks the chunk table on
/// disk without ever loading the audio, because it runs on the DAW's editor
/// thread. They find the body different ways and must agree **exactly** about
/// what a valid body is — a version byte this build knows, then a non-empty
/// document within the cap. Two spellings of that is how one road would start
/// accepting what the other refuses.
pub fn session_from_chunk(body: &[u8]) -> Option<&[u8]> {
    let (version, document) = body.split_first()?;
    if *version != engine::midi::SESSION_BLOB_VERSION
        || document.is_empty()
        || document.len() > engine::midi::MAX_SESSION_BLOB
    {
        return None;
    }
    Some(document)
}

/// The session document a WAV carries, or `None` for every way that can fail.
///
/// ⛔ **Refusals are `None`, exactly as `smf_read::session_blob`'s are.** A file
/// a producer was sent is untrusted input, and "there is no session in this
/// file" is the answer every other `.wav` in the world gives.
///
/// ⚠ **The chunk's own size field is the length check** the MIDI container had
/// to add a header for: a truncated RIFF chunk declares more than it has, and
/// this refuses rather than returning the part that arrived.
pub fn session_in_wav(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut cursor = 12usize;
    while cursor + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().ok()?) as usize;
        if bytes[cursor..cursor + 4] == SESSION_CHUNK {
            // ⛔ Declared against what arrived, before anything is allocated.
            return session_from_chunk(bytes.get(cursor + 8..cursor + 8 + size)?)
                .map(<[u8]>::to_vec);
        }
        // ⚠ The pad byte is not counted by the chunk's own size and is still in
        // the file; skipping it is what keeps the walk aligned.
        cursor = cursor
            .checked_add(8)?
            .checked_add(size)?
            .checked_add(size & 1)?;
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;

    // ── The session a rendered wav carries (FMM-W02) ───────────────────────

    /// Walk the file's chunks the way a DAW does.
    fn chunks(bytes: &[u8]) -> Vec<(String, usize)> {
        let mut found = Vec::new();
        let mut cursor = 12usize;
        while cursor + 8 <= bytes.len() {
            let size =
                u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap()) as usize;
            found.push((
                String::from_utf8_lossy(&bytes[cursor..cursor + 4]).into_owned(),
                size,
            ));
            cursor += 8 + size + (size & 1);
        }
        found
    }

    const DOC: &[u8] = b"{\"selectedId\":\"trap-2000s-140-soft-keys\",\"seed\":\"ab12\"}";

    #[test]
    fn a_wav_with_a_session_still_parses_as_an_ordinary_wav() {
        let format = AudioFormat::default();
        let chunk = session_chunk(DOC).expect("a real document is writable");
        let carrying = wav(&[0.25, -0.25, 0.5, -0.5], format, &chunk);
        let plain = wav(&[0.25, -0.25, 0.5, -0.5], format, &[]);

        // ⛔ Every chunk a reader walks past must still be intact and in order,
        // and `data` must still hold exactly the audio it did.
        let names: Vec<String> = chunks(&carrying).into_iter().map(|(id, _)| id).collect();
        assert_eq!(names, vec!["fmt ", "fmms", "data"], "{names:?}");

        let carried_data = chunks(&carrying).into_iter().find(|(id, _)| id == "data");
        let plain_data = chunks(&plain).into_iter().find(|(id, _)| id == "data");
        assert_eq!(carried_data, plain_data, "the audio must be untouched");

        // ⛔ **The RIFF size field must count the new chunk.** A file one byte
        // out of step with its own header is the failure `wav`'s pad comment
        // records, and strict readers reject it outright.
        let declared = u32::from_le_bytes(carrying[4..8].try_into().unwrap()) as usize;
        assert_eq!(declared, carrying.len() - 8);
        assert_eq!(carrying.len() % 2, 0, "the file stays word-aligned");
    }

    #[test]
    fn the_session_comes_back_out_of_the_wav() {
        let chunk = session_chunk(DOC).unwrap();
        let bytes = wav(&[0.1, 0.2], AudioFormat::default(), &chunk);
        assert_eq!(session_in_wav(&bytes).as_deref(), Some(DOC));
    }

    /// ⚠ An odd-length document is the case the pad byte exists for, and the
    /// one a reader would return a byte too many of if the chunk size were not
    /// what it reads.
    #[test]
    fn an_odd_length_document_survives_the_alignment_pad() {
        let odd = b"abcdefg".as_slice();
        assert_eq!(odd.len() % 2, 1);
        let chunk = session_chunk(odd).unwrap();
        let bytes = wav(&[0.1, 0.2], AudioFormat::default(), &chunk);
        assert_eq!(session_in_wav(&bytes).as_deref(), Some(odd));
    }

    #[test]
    fn an_ordinary_wav_carries_no_session() {
        let bytes = wav(&[0.1, 0.2], AudioFormat::default(), &[]);
        assert_eq!(session_in_wav(&bytes), None);
    }

    #[test]
    fn an_aiff_and_a_non_riff_file_are_a_none_rather_than_a_panic() {
        assert_eq!(
            session_in_wav(&aiff(&[0.1, 0.2], AudioFormat::default())),
            None
        );
        assert_eq!(session_in_wav(b""), None);
        assert_eq!(session_in_wav(b"RIFF"), None);
        assert_eq!(session_in_wav(b"not a wav at all, not even close"), None);
    }

    /// ⛔⛔ **A HALF-DOWNLOADED FILE MUST NOT YIELD HALF A SESSION**, which is
    /// the same promise the `.mid` container makes and the same failure it was
    /// caught making. Here the chunk's own size field is what refuses.
    #[test]
    fn a_file_cut_through_its_session_yields_nothing() {
        let document = vec![b'z'; 400];
        let chunk = session_chunk(&document).unwrap();
        let whole = wav(&[0.1, 0.2], AudioFormat::default(), &chunk);
        assert_eq!(session_in_wav(&whole).map(|d| d.len()), Some(400));
        for cut in (1..whole.len()).step_by(3) {
            let read = session_in_wav(&whole[..cut]);
            assert!(
                read.is_none() || read.as_deref() == Some(document.as_slice()),
                "a file cut at {cut} handed back a partial session"
            );
        }
    }

    #[test]
    fn a_document_over_the_cap_or_empty_is_never_written() {
        assert_eq!(session_chunk(b""), None);
        assert_eq!(
            session_chunk(&vec![b'x'; engine::midi::MAX_SESSION_BLOB + 1]),
            None
        );
    }

    /// ⛔ **One tempo rule, in two crates that cannot import each other.**
    /// `freally-encode` depends on nothing of `engine`'s, so its `Tags::tempo`
    /// mirrors `engine::midi::usable_tempo`; this crate sees both, so this is
    /// where they are held together. A FLAC or MP3 that tags a tempo the `.mid`
    /// beside it refused would be two halves of one drag describing different
    /// music.
    #[test]
    fn the_encoders_tempo_rule_is_the_engines() {
        for bpm in [
            f32::NEG_INFINITY,
            -120.0,
            0.0,
            0.004,
            0.5,
            0.999,
            1.0,
            1.000_1,
            1.5,
            60.0,
            120.0,
            999.0,
            f32::MAX,
            f32::INFINITY,
            f32::NAN,
        ] {
            let tags = freally_encode::Tags {
                bpm: Some(bpm),
                title: None,
            };
            assert_eq!(
                tags.tempo().is_some(),
                engine::midi::usable_tempo(bpm) == bpm,
                "{bpm}"
            );
        }
    }

    /// ⛔ An unknown version is refused rather than guessed at — the rule the
    /// `.mid` container states in full.
    #[test]
    fn a_version_this_build_does_not_know_is_refused() {
        let mut chunk = session_chunk(DOC).unwrap();
        chunk[8] = engine::midi::SESSION_BLOB_VERSION + 1;
        let bytes = wav(&[0.1, 0.2], AudioFormat::default(), &chunk);
        assert_eq!(session_in_wav(&bytes), None);
    }
}
