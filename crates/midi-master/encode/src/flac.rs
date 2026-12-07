//! FLAC — lossless, and it can carry the tempo (Unloop TASK-059/065).
//!
//! ⚠ **New in `shared-v2`, for Freally Unloop's print.** Not a move: MIDI Master
//! never wrote FLAC. It lives here so the second product that does gets the
//! same file, and behind the `flac` feature so nobody links it unasked.
//!
//! ⛔ **Lossless means the same integers a WAV of that depth holds.** The
//! samples go through [`crate::format`]'s own `pcm16`/`pcm24`, so a 24-bit FLAC
//! and a 24-bit WAV of one render decode to identical values — two quantizers
//! would make "lossless" mean two different things.
//!
//! ⚠ **Single-threaded and deterministic.** `flacenc`'s `par` feature is off
//! (`Cargo.toml`): a thread pool inside somebody's DAW, and a scheduler between
//! the render and its bytes. The same samples encode to the same bytes, which
//! is what lets a print be checked by its hash.

use flacenc::bitsink::ByteSink;
use flacenc::component::{BitRepr, MetadataBlockData};
use flacenc::error::Verify;
use serde::{Deserialize, Serialize};

use crate::format::{nearest_rate, pcm16, pcm24, Depth, RATE};
use crate::Tags;

/// What a FLAC is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FlacFormat {
    /// 16 or 24 bits. FLAC has no float; [`Self::clamped`] makes a float ask 24.
    pub depth: Depth,
    /// Samples per second: the rate the samples handed to [`flac`] are at,
    /// 1 to [`MAX_RATE`]. The `encode_flac` door picks it from [`crate::RATES`].
    pub rate: u32,
}

impl Default for FlacFormat {
    /// ⚠ **24-bit**, unlike [`crate::AudioFormat`]'s 16: that default is MIDI
    /// Master's shipped behaviour and cannot move, while FLAC has no history to
    /// keep and a lossless file is asked for to keep the depth.
    fn default() -> Self {
        FlacFormat {
            depth: Depth::Pcm24,
            rate: RATE,
        }
    }
}

impl FlacFormat {
    /// Bring the format onto what a print offers: a depth FLAC has, and a rate
    /// from [`crate::RATES`].
    ///
    /// ⚠ **Float becomes 24-bit rather than being refused**, the rule
    /// [`crate::AudioFormat::clamped`] already applies to AIFF: the producer
    /// asked for FLAC, and 24-bit is the nearest thing that exists.
    ///
    /// ⛔ **The rate is the door's decision, not the writer's.** `encode_flac`
    /// resamples to this rate and then calls [`flac`]; [`flac`] itself only
    /// takes the depth from here and writes the rate it is given.
    pub fn clamped(self) -> Self {
        FlacFormat {
            depth: match self.depth {
                Depth::Float32 => Depth::Pcm24,
                depth => depth,
            },
            rate: nearest_rate(self.rate),
        }
    }
}

/// The highest rate a FLAC can say, in Hz: STREAMINFO has 20 bits for it, but a
/// frame header can only spell up to 655,350 (tens of Hz in 16 bits), and a
/// stream whose frames cannot state their own rate is one no decoder agrees on.
pub const MAX_RATE: u32 = 655_350;

/// The Vorbis comment block's type, in FLAC's metadata numbering.
const VORBIS_COMMENT: u8 = 4;

/// Who wrote the file, in the Vorbis comment's vendor field.
const VENDOR: &str = "freally-encode";

/// Interleaved stereo samples **at `format.rate`** as a complete FLAC file.
///
/// Returns an error rather than an empty file when there is nothing to write,
/// or when the encoder refuses the stream. A trailing odd sample (half a stereo
/// frame, which no render produces) is dropped rather than refused.
///
/// ⛔⛔ **The rate is written as given, or refused — never snapped.** This used
/// to snap a stray rate onto [`crate::RATES`] (43 kHz to 44.1) without touching
/// the samples: a file at the wrong speed rather than one that fails. FLAC can
/// carry any rate from 1 Hz to [`MAX_RATE`], so the writer writes the truth
/// and a rate past that is an error. Converting to a print rate is the
/// `encode_flac` door's job (feature `resample`).
pub fn flac(samples: &[f32], format: FlacFormat, tags: &Tags) -> Result<Vec<u8>, String> {
    const CHANNELS: usize = 2;
    if !(1..=MAX_RATE).contains(&format.rate) {
        return Err(format!("a FLAC cannot be {} Hz", format.rate));
    }
    let format = FlacFormat {
        depth: format.clamped().depth,
        rate: format.rate,
    };
    let frames = samples.len() / CHANNELS;
    if frames == 0 {
        return Err("there is no audio to write".to_owned());
    }
    let ints: Vec<i32> = samples[..frames * CHANNELS]
        .iter()
        .map(|&sample| match format.depth {
            Depth::Pcm16 => i32::from(pcm16(sample)),
            Depth::Pcm24 | Depth::Float32 => pcm24(sample),
        })
        .collect();

    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, why)| format!("the FLAC encoder refused its settings: {why:?}"))?;
    let source = flacenc::source::MemSource::from_samples(
        &ints,
        CHANNELS,
        usize::from(format.depth.bits()),
        format.rate as usize,
    );
    let mut stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|why| format!("the FLAC encoder refused the audio: {why:?}"))?;
    // ⛔⛔ **STREAMINFO's minimum block size EXCLUDES the last block, and
    // `flacenc` 0.5.1 counts it.** A render is almost never a whole number of
    // 4,096-frame blocks, so its last frame is short — and a stream declaring
    // `min 1024, max 4096` says *variable* block size while every frame header
    // says *fixed*. Symphonia refused every such file ("unexpected end of
    // file"); only a render of exactly N blocks opened. libFLAC writes both as
    // the block size, which is what the format specifies for a fixed stream.
    stream
        .stream_info_mut()
        .set_block_sizes(config.block_size, config.block_size)
        .map_err(|why| format!("the FLAC header would not take its block size: {why:?}"))?;

    if let Some(comment) = vorbis_comment(tags) {
        stream.add_metadata_block(
            MetadataBlockData::new_unknown(VORBIS_COMMENT, &comment)
                .map_err(|why| format!("the FLAC tags would not fit: {why:?}"))?,
        );
    }

    let mut sink = ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|why| format!("the FLAC could not be written: {why:?}"))?;
    Ok(sink.into_inner())
}

/// The body of a Vorbis comment block, or `None` when there is nothing to say.
///
/// ⚠ **Little-endian lengths, unlike every other field in FLAC** — the block is
/// Vorbis's, carried as-is: vendor length, vendor, count, then each comment as
/// a length and `KEY=value`. `BPM` is the key taggers and DAWs read.
fn vorbis_comment(tags: &Tags) -> Option<Vec<u8>> {
    let mut comments: Vec<String> = Vec::new();
    // ⛔ Never a tempo that reads as 0 — `Tags::tempo`'s rule already keeps it
    // past 1, and this says so again where the text is made.
    if let Some(bpm) = tags.tempo().map(bpm_text).filter(|text| text != "0") {
        comments.push(format!("BPM={bpm}"));
    }
    if let Some(title) = tags.name() {
        comments.push(format!("TITLE={title}"));
    }
    if comments.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    out.extend_from_slice(&(VENDOR.len() as u32).to_le_bytes());
    out.extend_from_slice(VENDOR.as_bytes());
    out.extend_from_slice(&(comments.len() as u32).to_le_bytes());
    for comment in comments {
        out.extend_from_slice(&(comment.len() as u32).to_le_bytes());
        out.extend_from_slice(comment.as_bytes());
    }
    Some(out)
}

/// A tempo as text: whole numbers without a decimal point, the rest to two
/// places with the trailing zeros taken off (`140`, `87.5`, `93.33`).
pub(crate) fn bpm_text(bpm: f32) -> String {
    let text = format!("{bpm:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{wav, AudioFormat};
    use crate::test_decode::decode;
    use crate::wav_probe::decode_wav;

    /// A ramp across both channels, with the channels deliberately different so
    /// a swap or a mix would show.
    fn stereo(frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|at| {
                let x = at as f32 / frames as f32;
                [x * 1.6 - 0.8, 0.5 - x]
            })
            .collect()
    }

    /// What the WAV writer would store for each sample at `depth`.
    fn quantized(samples: &[f32], depth: Depth) -> Vec<i32> {
        samples
            .iter()
            .map(|&s| match depth {
                Depth::Pcm16 => i32::from(pcm16(s)),
                _ => pcm24(s),
            })
            .collect()
    }

    #[test]
    fn every_depth_decodes_to_exactly_the_integers_a_wav_of_that_depth_holds() {
        // ⛔⛔ Lossless is a claim about integers, so it is checked as one.
        for depth in [Depth::Pcm16, Depth::Pcm24] {
            let samples = stereo(10_000);
            let bytes = flac(
                &samples,
                FlacFormat {
                    depth,
                    rate: 48_000,
                },
                &Tags::default(),
            )
            .unwrap();
            let back = decode(&bytes, "flac");
            assert_eq!(back.rate, 48_000, "{depth:?}");
            assert_eq!(back.channels, 2, "{depth:?}");
            assert_eq!(back.bits, Some(u32::from(depth.bits())), "{depth:?}");
            let scale = f64::from(1u32 << (depth.bits() - 1));
            let decoded: Vec<i32> = back
                .samples
                .iter()
                .map(|&s| (f64::from(s) * scale).round() as i32)
                .collect();
            assert_eq!(decoded.len(), samples.len(), "{depth:?}: length");
            assert_eq!(
                decoded,
                quantized(&samples, depth),
                "{depth:?}: not lossless against the WAV quantizer"
            );
        }
    }

    #[test]
    fn a_sixteen_bit_flac_and_a_sixteen_bit_wav_hold_the_same_audio() {
        // ⚠ The pairing a producer actually relies on: export both and they
        // must null. Compared through each format's own reader.
        let samples = stereo(4_096);
        let from_wav = decode_wav(&wav(&samples, AudioFormat::default(), &[]))
            .unwrap()
            .samples; // mono average
        let from_flac = decode(
            &flac(
                &samples,
                FlacFormat {
                    depth: Depth::Pcm16,
                    rate: 44_100,
                },
                &Tags::default(),
            )
            .unwrap(),
            "flac",
        );
        assert_eq!(from_flac.samples.len(), from_wav.len() * 2);
        for (at, pair) in from_flac.samples.chunks(2).enumerate() {
            let mono = (pair[0] + pair[1]) / 2.0;
            assert!(
                (mono - from_wav[at]).abs() < 1e-6,
                "frame {at}: {mono} vs {}",
                from_wav[at]
            );
        }
    }

    #[test]
    fn the_tempo_and_title_ride_in_a_vorbis_comment() {
        let tags = Tags {
            bpm: Some(140.0),
            title: Some("Trap - Anthem - 140 BPM - F Minor".to_owned()),
        };
        let found = decode(
            &flac(&stereo(2_048), FlacFormat::default(), &tags).unwrap(),
            "flac",
        )
        .tags;
        assert!(
            found
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("bpm") && v == "140"),
            "{found:?}"
        );
        assert!(
            found.iter().any(|(k, v)| k.eq_ignore_ascii_case("title")
                && v == "Trap - Anthem - 140 BPM - F Minor"),
            "{found:?}"
        );
    }

    #[test]
    fn no_tags_writes_no_comment_block_and_a_tempo_nobody_chose_writes_none() {
        let plain = flac(&stereo(2_048), FlacFormat::default(), &Tags::default()).unwrap();
        assert!(!plain.windows(4).any(|w| w == b"BPM="));
        for bad in [f32::NAN, f32::INFINITY, 0.0, -120.0] {
            let bytes = flac(
                &stereo(2_048),
                FlacFormat::default(),
                &Tags {
                    bpm: Some(bad),
                    title: None,
                },
            )
            .unwrap();
            assert!(
                !bytes.windows(4).any(|w| w == b"BPM="),
                "{bad} was written as a tempo"
            );
        }
    }

    #[test]
    fn a_float_ask_is_written_as_twenty_four_bit_and_only_the_door_snaps_a_stray_rate() {
        let asked = FlacFormat {
            depth: Depth::Float32,
            rate: 43_000,
        };
        // The door's target: a print rate, which it resamples to.
        assert_eq!(
            asked.clamped(),
            FlacFormat {
                depth: Depth::Pcm24,
                rate: 44_100
            }
        );
        // ⛔ The writer's: the depth FLAC has, and the rate the samples are at.
        let back = decode(
            &flac(&stereo(1_024), asked, &Tags::default()).unwrap(),
            "flac",
        );
        assert_eq!(back.rate, 43_000);
        assert_eq!(back.bits, Some(24));
    }

    #[test]
    fn the_same_audio_encodes_to_the_same_bytes() {
        // ⛔ What lets a print be checked by its hash.
        let samples = stereo(20_000);
        let tags = Tags {
            bpm: Some(87.5),
            title: None,
        };
        assert_eq!(
            flac(&samples, FlacFormat::default(), &tags).unwrap(),
            flac(&samples, FlacFormat::default(), &tags).unwrap()
        );
    }

    #[test]
    fn nothing_to_write_is_an_error_rather_than_an_empty_file() {
        assert!(flac(&[], FlacFormat::default(), &Tags::default()).is_err());
        assert!(flac(&[0.5], FlacFormat::default(), &Tags::default()).is_err());
    }

    #[test]
    fn a_short_last_block_does_not_make_the_stream_claim_a_variable_block_size() {
        // ⛔ The defect the round trips above caught: `flacenc` put the short
        // last block into STREAMINFO's minimum, and a fixed-block stream that
        // says `min != max` is unreadable to Symphonia. Every length that is not
        // a whole number of blocks, which is nearly every render.
        for frames in [1_024, 4_096, 10_000] {
            let bytes = flac(&stereo(frames), FlacFormat::default(), &Tags::default()).unwrap();
            let info = &bytes[8..8 + 34];
            let min = u16::from_be_bytes([info[0], info[1]]);
            let max = u16::from_be_bytes([info[2], info[3]]);
            assert_eq!((min, max), (4_096, 4_096), "{frames} frames");
            assert_eq!(
                decode(&bytes, "flac").samples.len(),
                frames * 2,
                "{frames} frames"
            );
        }
    }

    #[test]
    fn a_rate_is_written_as_given_rather_than_snapped() {
        // ⛔⛔ **A snapped label over unconverted samples is a file at the wrong
        // speed.** `flac` used to write 43 kHz audio under a 44.1 kHz header.
        // Converting is the door's job (`encode_flac`); the writer writes the
        // rate its samples are at, whenever FLAC can carry it.
        let bytes = flac(
            &stereo(1_024),
            FlacFormat {
                depth: Depth::Pcm24,
                rate: 43_000,
            },
            &Tags::default(),
        )
        .unwrap();
        // STREAMINFO's 20-bit rate, straight from the bytes…
        let info = &bytes[8..8 + 34];
        let rate =
            (u32::from(info[10]) << 12) | (u32::from(info[11]) << 4) | (u32::from(info[12]) >> 4);
        assert_eq!(rate, 43_000, "STREAMINFO");
        // …and what a decoder nobody here wrote makes of it.
        assert_eq!(decode(&bytes, "flac").rate, 43_000);
    }

    #[test]
    fn a_rate_flac_cannot_carry_is_refused() {
        for rate in [0, MAX_RATE + 1, 1_048_576, u32::MAX] {
            assert!(
                flac(
                    &stereo(1_024),
                    FlacFormat {
                        depth: Depth::Pcm16,
                        rate
                    },
                    &Tags::default()
                )
                .is_err(),
                "{rate} Hz was written"
            );
        }
    }

    #[test]
    fn a_tempo_that_fails_the_rule_or_rounds_to_nothing_is_never_written() {
        // ⛔ `bpm_text(0.004)` is "0", and 0.4 BPM is a corrupt project, not a
        // slow one — the rule is `engine::midi::usable_tempo`'s `> 1`.
        for bpm in [0.004, 0.4, 1.0] {
            let bytes = flac(
                &stereo(1_024),
                FlacFormat::default(),
                &Tags {
                    bpm: Some(bpm),
                    title: None,
                },
            )
            .unwrap();
            assert!(!bytes.windows(4).any(|w| w == b"BPM="), "{bpm}");
        }
    }

    #[test]
    fn a_control_character_never_reaches_the_title_comment() {
        let found = decode(
            &flac(
                &stereo(1_024),
                FlacFormat::default(),
                &Tags {
                    bpm: None,
                    title: Some("Trap\0 -\tAnthem\n".to_owned()),
                },
            )
            .unwrap(),
            "flac",
        )
        .tags;
        assert!(
            found
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("title") && v == "Trap -Anthem"),
            "{found:?}"
        );
    }

    #[test]
    fn a_tempo_is_written_the_way_a_person_would_write_it() {
        assert_eq!(bpm_text(140.0), "140");
        assert_eq!(bpm_text(87.5), "87.5");
        assert_eq!(bpm_text(93.333_33), "93.33");
    }
}
