//! MP3 — the file you send (Unloop TASK-059/065).
//!
//! ⚠ **New in `shared-v2`, for Freally Unloop's print.** MIDI Master's MixSir
//! sidecar already encodes MP3 with the same crate (`link/src/mp3.rs`); this is
//! the product-side writer, behind the `mp3` feature so the plugin that does not
//! ask for it does not link it.
//!
//! ⛔⛔ **AN MP3 DOES NOT LINE UP, AND THAT IS STATED RATHER THAN HIDDEN.** Layer
//! III encodes in 1,152-sample frames behind a filterbank, so the decoded audio
//! starts late and ends padded — [`MAX_OFFSET_FRAMES`] is how far, measured
//! rather than assumed. `rusty_mp3` writes an `Info` header but no LAME gapless
//! tag, so no decoder trims it. A stem that must sit on the grid is a WAV or a
//! FLAC; an MP3 is the one that gets sent to somebody's phone.
//!
//! ⚠ **Deterministic unless the environment says otherwise.** `rusty_mp3` 0.7.0
//! reads six tuning variables of its own on the encoding path (read from its
//! source, not its docs): `MP3_RESERVOIR`, `MP3_RESV_GAIN` and
//! `MP3_RESV_LOOKAHEAD` at the first push of every encoder (the bit
//! reservoir); `MP3_STEREO` on every frame (mid/side or left/right); and
//! `MP3_SMR_DB` (the psychoacoustic offset) and `RFF_MP3_XRPOW` (the quantizer's
//! `powf` oracle) **once per process**, cached on first use. Unset — every
//! normal machine — the same samples encode to the same bytes. Set, they change
//! the bytes. Recorded because a print that is checked by its hash would
//! otherwise disagree with itself for a reason nobody could see; the rest of
//! the variables that crate names are read only by its own tests.

use rusty_mp3::{Mp3Encoder, Mp3EncoderConfig};
use serde::{Deserialize, Serialize};

use crate::Tags;

/// The constant bitrates offered, in kbps.
///
/// ⚠ **320 is the default and the reason the list exists**: an MP3 is the copy
/// that leaves, and it should leave sounding as close to the print as MP3 can.
pub const BITRATES: [u32; 4] = [128, 192, 256, 320];

/// The rates MPEG-1 Layer III can hold — the only rates [`mp3`] writes.
/// Everything a print is rendered at maps onto one of these
/// ([`Mp3Format::clamped`]), and the `encode_mp3` door resamples to it.
pub const MP3_RATES: [u32; 3] = [32_000, 44_100, 48_000];

/// How far the decoded audio can sit from where it was written, in frames:
/// the encoder's look-ahead plus the decoder's filterbank delay (a frame and
/// 529 samples between them in every Layer III encoder), and a frame of tail
/// padding. Measured by `the_audio_arrives_late_by_no_more_than_the_stated_offset`.
pub const MAX_OFFSET_FRAMES: usize = 2 * 1_152 + 529;

/// What an MP3 is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Mp3Format {
    /// Constant bitrate, from [`BITRATES`].
    pub kbps: u32,
    /// Samples per second, from [`MP3_RATES`].
    pub rate: u32,
}

impl Default for Mp3Format {
    fn default() -> Self {
        Mp3Format {
            kbps: 320,
            rate: 44_100,
        }
    }
}

impl Mp3Format {
    /// Bring the format inside what MP3 can hold.
    ///
    /// ⚠ **A high rate goes to the base of its own family** — 88.2 and 176.4
    /// to 44.1, 96 and 192 to 48 — because that is an exact 2:1 or 4:1 and the
    /// resampler's cleanest case, where "nearest" would send 88.2 to 48.
    pub fn clamped(self) -> Self {
        let rate = match self.rate {
            88_200 | 176_400 => 44_100,
            96_000 | 192_000 => 48_000,
            other => nearest(&MP3_RATES, other),
        };
        Mp3Format {
            kbps: nearest(&BITRATES, self.kbps),
            rate,
        }
    }
}

fn nearest(list: &[u32], value: u32) -> u32 {
    list.iter()
        .copied()
        .min_by_key(|listed| listed.abs_diff(value))
        .unwrap_or(list[0])
}

/// Interleaved stereo samples **at `format.rate`** as a complete MP3 file,
/// ID3v2 tag first.
///
/// ⛔⛔ **A rate MP3 cannot hold is refused, never relabelled.** This used to
/// clamp the format itself — 96 kHz to 48 — and then encode the 96 kHz samples
/// unconverted under the 48 kHz header: a file that plays at half speed rather
/// than one that fails. Converting is the `encode_mp3` door's job (feature
/// `resample`): it resamples to [`Mp3Format::clamped`]'s rate first and then
/// calls this. Only the bitrate is brought onto [`BITRATES`] here, which
/// changes how good the file sounds and never how fast it plays.
pub fn mp3(samples: &[f32], format: Mp3Format, tags: &Tags) -> Result<Vec<u8>, String> {
    const CHANNELS: u16 = 2;
    if !MP3_RATES.contains(&format.rate) {
        return Err(format!(
            "an MP3 cannot be {} Hz — resample to one of {MP3_RATES:?} first",
            format.rate
        ));
    }
    let format = Mp3Format {
        kbps: nearest(&BITRATES, format.kbps),
        rate: format.rate,
    };
    let frames = samples.len() / usize::from(CHANNELS);
    if frames == 0 {
        return Err("there is no audio to write".to_owned());
    }
    // ⚠ Clamped here because the encoder's contract is `-1.0..=1.0`, and what a
    // print hands it is float that may have overshot.
    let pcm: Vec<f32> = samples[..frames * usize::from(CHANNELS)]
        .iter()
        .map(|s| s.clamp(-1.0, 1.0))
        .collect();

    let mut encoder = Mp3Encoder::new(Mp3EncoderConfig {
        bitrate_kbps: format.kbps,
        // CBR: a known size, and the rate the dialog promised.
        vbr_quality: None,
    });
    encoder
        .push_pcm_f32(&pcm, CHANNELS, format.rate)
        .map_err(|why| format!("the MP3 encoder refused the audio: {why:?}"))?;

    let mut out = id3v2(tags).unwrap_or_default();
    // ⛔ **Drain, then finish, then drain again** — the order `link/src/mp3.rs`
    // records: `finish` pads the tail, assembles the reservoir and prepends the
    // `Info` frame, and draining once loses the body or the tail.
    pump(&mut encoder, &mut out)?;
    encoder.finish();
    pump(&mut encoder, &mut out)?;
    Ok(out)
}

/// Pull every frame the encoder has.
fn pump(encoder: &mut Mp3Encoder, out: &mut Vec<u8>) -> Result<(), String> {
    loop {
        match encoder.next_packet() {
            Ok(packet) => out.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Again | rusty_mp3::Error::Eof) => return Ok(()),
            Err(why) => return Err(format!("the MP3 encoder failed: {why:?}")),
        }
    }
}

/// An ID3v2.3 tag carrying the tempo (`TBPM`) and the title (`TIT2`), or `None`
/// when there is nothing to say.
///
/// ⚠ **v2.3, not v2.4**, because v2.3 is what every reader handles — Windows'
/// own shell among them — and it needs nothing v2.4 adds. Frame sizes are plain
/// big-endian; only the tag's own size is sync-safe.
///
/// ⚠ **`TBPM` is an integer by the standard's own words**, so a tempo is
/// rounded here; the exact figure lives in the WAV's `acid` chunk and the
/// FLAC's comment. ⛔ A rounding that lands on 0 writes no frame at all —
/// [`Tags::tempo`]'s rule already keeps it past 1, and this says so again where
/// the rounding happens.
fn id3v2(tags: &Tags) -> Option<Vec<u8>> {
    let mut frames = Vec::new();
    if let Some(bpm) = tags.tempo().map(|bpm| bpm.round() as u32) {
        if bpm > 0 {
            text_frame(&mut frames, b"TBPM", &bpm.to_string());
        }
    }
    if let Some(title) = tags.name() {
        text_frame(&mut frames, b"TIT2", &title);
    }
    if frames.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(10 + frames.len());
    out.extend_from_slice(b"ID3");
    out.extend_from_slice(&[3, 0, 0]);
    out.extend_from_slice(&syncsafe(frames.len() as u32));
    out.extend_from_slice(&frames);
    Some(out)
}

/// One text frame: Latin-1 when the text fits, UTF-16 with a byte-order mark
/// when it does not (v2.3 has no UTF-8).
fn text_frame(out: &mut Vec<u8>, id: &[u8; 4], text: &str) {
    let mut body = Vec::new();
    if text.chars().all(|c| u32::from(c) <= 0xFF) {
        body.push(0);
        body.extend(text.chars().map(|c| u32::from(c) as u8));
    } else {
        body.push(1);
        body.extend_from_slice(&[0xFF, 0xFE]);
        for unit in text.encode_utf16() {
            body.extend_from_slice(&unit.to_le_bytes());
        }
    }
    out.extend_from_slice(id);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&body);
}

/// A 28-bit size as four bytes of seven bits each.
fn syncsafe(size: u32) -> [u8; 4] {
    [
        ((size >> 21) & 0x7F) as u8,
        ((size >> 14) & 0x7F) as u8,
        ((size >> 7) & 0x7F) as u8,
        (size & 0x7F) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_decode::decode;

    /// A 440 Hz tone in both channels, `frames` long, at `rate`.
    fn tone(frames: usize, rate: u32) -> Vec<f32> {
        (0..frames)
            .flat_map(|at| {
                let v = (at as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
                [v, v]
            })
            .collect()
    }

    #[test]
    fn every_bitrate_decodes_to_the_length_it_was_written_within_the_stated_offset() {
        let frames = 44_100;
        for kbps in BITRATES {
            let bytes = mp3(
                &tone(frames, 44_100),
                Mp3Format { kbps, rate: 44_100 },
                &Tags::default(),
            )
            .unwrap();
            let back = decode(&bytes, "mp3");
            assert_eq!(back.rate, 44_100, "{kbps}");
            assert_eq!(back.channels, 2, "{kbps}");
            let decoded = back.samples.len() / 2;
            assert!(
                decoded >= frames && decoded <= frames + MAX_OFFSET_FRAMES,
                "{kbps} kbps: wrote {frames} frames, decoded {decoded}"
            );
        }
    }

    #[test]
    fn the_audio_arrives_late_by_no_more_than_the_stated_offset() {
        // ⛔ The measurement behind `MAX_OFFSET_FRAMES`: a burst after silence,
        // and where it comes back.
        let rate = 44_100;
        let mut samples = vec![0.0f32; rate as usize * 2];
        let start = 10_000;
        for at in start..start + 4_410 {
            let v = (at as f32 * 1_000.0 * std::f32::consts::TAU / rate as f32).sin() * 0.8;
            samples[at * 2] = v;
            samples[at * 2 + 1] = v;
        }
        let back = decode(
            &mp3(&samples, Mp3Format::default(), &Tags::default()).unwrap(),
            "mp3",
        );
        let first = back
            .samples
            .chunks(2)
            .position(|f| f[0].abs() > 0.2)
            .expect("the burst survives");
        assert!(first >= start, "the audio arrived early: {first} < {start}");
        assert!(
            first - start <= MAX_OFFSET_FRAMES,
            "the burst arrived {} frames late, past the stated {MAX_OFFSET_FRAMES}",
            first - start
        );
    }

    #[test]
    fn the_tempo_and_title_are_read_back_from_the_tag() {
        let tags = Tags {
            bpm: Some(139.6),
            title: Some("Drill - Switch - 140 BPM - C Minor".to_owned()),
        };
        let back = decode(
            &mp3(&tone(8_192, 44_100), Mp3Format::default(), &tags).unwrap(),
            "mp3",
        );
        assert!(
            back.tags
                .iter()
                .any(|(k, v)| k.contains("TBPM") && v == "140"),
            "{:?}",
            back.tags
        );
        assert!(
            back.tags
                .iter()
                .any(|(k, v)| k.contains("TIT2") && v == "Drill - Switch - 140 BPM - C Minor"),
            "{:?}",
            back.tags
        );
    }

    #[test]
    fn a_title_outside_latin_1_is_written_as_utf16_and_still_reads_back() {
        let tags = Tags {
            bpm: None,
            title: Some("Lo-fi — 夜".to_owned()),
        };
        let back = decode(
            &mp3(&tone(4_096, 44_100), Mp3Format::default(), &tags).unwrap(),
            "mp3",
        );
        assert!(
            back.tags.iter().any(|(_, v)| v == "Lo-fi — 夜"),
            "{:?}",
            back.tags
        );
    }

    #[test]
    fn no_tags_writes_no_tag() {
        let bytes = mp3(&tone(4_096, 44_100), Mp3Format::default(), &Tags::default()).unwrap();
        assert_ne!(&bytes[..3], b"ID3");
    }

    #[test]
    fn a_print_rate_mp3_cannot_hold_goes_to_the_base_of_its_family() {
        for (asked, got) in [
            (88_200, 44_100),
            (176_400, 44_100),
            (96_000, 48_000),
            (192_000, 48_000),
            (44_100, 44_100),
            (22_050, 32_000),
        ] {
            assert_eq!(
                Mp3Format {
                    kbps: 320,
                    rate: asked
                }
                .clamped()
                .rate,
                got,
                "{asked}"
            );
        }
        assert_eq!(
            Mp3Format {
                kbps: 200,
                rate: 44_100
            }
            .clamped()
            .kbps,
            192
        );
        assert_eq!(
            Mp3Format {
                kbps: 999,
                rate: 44_100
            }
            .clamped()
            .kbps,
            320
        );
    }

    #[test]
    fn the_same_audio_encodes_to_the_same_bytes() {
        // ⚠ With `rusty_mp3`'s tuning variables unset — see the module header.
        let samples = tone(20_000, 48_000);
        let format = Mp3Format {
            kbps: 256,
            rate: 48_000,
        };
        let tags = Tags {
            bpm: Some(120.0),
            title: None,
        };
        assert_eq!(
            mp3(&samples, format, &tags).unwrap(),
            mp3(&samples, format, &tags).unwrap()
        );
    }

    #[test]
    fn nothing_to_write_is_an_error_rather_than_an_empty_file() {
        assert!(mp3(&[], Mp3Format::default(), &Tags::default()).is_err());
    }

    #[test]
    fn a_rate_mp3_cannot_hold_is_refused_rather_than_relabelled() {
        // ⛔⛔ **The half-speed MP3.** `mp3` used to clamp the format itself —
        // 96 k to 48 k — and then encode the 96 k samples unconverted under a
        // 48 k header: a file that plays at half speed rather than one that
        // fails. Converting is the door's job (`encode_mp3`); the writer only
        // ever writes the rate its samples are at.
        for rate in [96_000, 88_200, 192_000, 176_400, 43_000, 22_050, 0] {
            let refused = mp3(
                &tone(4_096, rate.max(1)),
                Mp3Format { kbps: 320, rate },
                &Tags::default(),
            );
            assert!(refused.is_err(), "{rate} Hz was written as an MP3");
        }
    }

    #[test]
    fn a_tempo_that_fails_the_rule_writes_no_tbpm_and_never_a_zero() {
        // ⛔ `TBPM` is rounded, so 0.4 BPM used to be written as "0".
        for bpm in [0.4, 1.0, 0.0, -3.0, f32::NAN] {
            let tags = Tags {
                bpm: Some(bpm),
                title: Some("t".to_owned()),
            };
            let back = decode(
                &mp3(&tone(4_096, 44_100), Mp3Format::default(), &tags).unwrap(),
                "mp3",
            );
            assert!(
                !back.tags.iter().any(|(k, _)| k.contains("TBPM")),
                "{bpm}: {:?}",
                back.tags
            );
        }
    }

    #[test]
    fn a_control_character_in_the_title_is_dropped_rather_than_cutting_it_short() {
        // ⛔ A NUL in a Latin-1 `TIT2` ends the text for every C reader.
        let tags = Tags {
            bpm: None,
            title: Some("Drill\0 - Switch\n".to_owned()),
        };
        let back = decode(
            &mp3(&tone(4_096, 44_100), Mp3Format::default(), &tags).unwrap(),
            "mp3",
        );
        assert!(
            back.tags
                .iter()
                .any(|(k, v)| k.contains("TIT2") && v == "Drill - Switch"),
            "{:?}",
            back.tags
        );
    }

    #[test]
    fn the_tag_size_is_sync_safe() {
        assert_eq!(syncsafe(0), [0, 0, 0, 0]);
        assert_eq!(syncsafe(127), [0, 0, 0, 127]);
        assert_eq!(syncsafe(128), [0, 0, 1, 0]);
        assert_eq!(syncsafe(0x0FFF_FFFF), [0x7F, 0x7F, 0x7F, 0x7F]);
    }
}
