//! The one door: resample to the rate the file will say, then write it.
//!
//! ⚠ **Moved from MIDI Master's `plugin/src/audio/encoder.rs`, unchanged
//! (Unloop TASK-059, `shared-v2`)**; `plugin::audio::encoder::encode` re-exports
//! [`encode`]. The FLAC and MP3 doors beside it are new, and go through the
//! same resample for the same reason.

use std::borrow::Cow;

use crate::format::{aiff, wav, AudioFormat, Container};

/// Interleaved stereo at `source_rate`, as a file in `format`.
///
/// ⛔⛔ **THE ONE DOOR, AND THE SECOND ONE WAS WRITING A LIE.** `pack::export`
/// used to dispatch on the container itself and hand samples straight to
/// [`wav`]/[`aiff`] — which write `format.rate` into the header **without
/// touching the audio**. Pick 96 kHz and a rack rendered at 44.1 k came out
/// labelled 96 k: a file that plays at the wrong speed rather than one that
/// fails to open, which is the same class of defect as a missing `acid` chunk.
/// Resampling lives here now, so nothing can encode without it.
///
/// ⚠ **Per channel.** `resample::to_rate` knows nothing about interleaving, so
/// handing it a stereo buffer would resample the two channels as one stream and
/// comb-filter them together.
///
/// `extra` is chunk bytes to place between `fmt ` and `data` — the `acid` chunk,
/// for a caller that has a tempo to declare. AIFF has nowhere to put it and
/// ignores it; see [`AudioFormat::carries_tempo`].
pub fn encode(samples: &[f32], source_rate: u32, format: AudioFormat, extra: &[u8]) -> Vec<u8> {
    let format = format.clamped();
    let ready = resampled(samples, source_rate, format.rate);
    match format.container {
        Container::Wav => wav(&ready, format, extra),
        Container::Aiff => aiff(&ready, format),
    }
}

/// Interleaved stereo at `source_rate`, as a FLAC in `format`.
///
/// ⛔ Through the same resample as [`encode`], for the same reason: a FLAC whose
/// `STREAMINFO` says 96 kHz over 44.1 kHz audio plays at the wrong speed.
#[cfg(feature = "flac")]
pub fn encode_flac(
    samples: &[f32],
    source_rate: u32,
    format: crate::flac::FlacFormat,
    tags: &crate::Tags,
) -> Result<Vec<u8>, String> {
    let format = format.clamped();
    crate::flac::flac(&resampled(samples, source_rate, format.rate), format, tags)
}

/// Interleaved stereo at `source_rate`, as an MP3 in `format`.
///
/// ⚠ **MP3 cannot hold what a print is often rendered at.** MPEG-1 Layer III
/// stops at 48 kHz, so [`crate::mp3::Mp3Format::clamped`] brings 88.2/96/176.4/
/// 192 kHz down to their family's base rate, and this door resamples to it.
#[cfg(feature = "mp3")]
pub fn encode_mp3(
    samples: &[f32],
    source_rate: u32,
    format: crate::mp3::Mp3Format,
    tags: &crate::Tags,
) -> Result<Vec<u8>, String> {
    let format = format.clamped();
    crate::mp3::mp3(&resampled(samples, source_rate, format.rate), format, tags)
}

/// Interleaved stereo at a new rate, or the input untouched when it already is —
/// the door's first half, [`crate::resample::output_len`] frames long.
///
/// ⛔ **Public so a caller can put a step between the resample and the write**
/// (Unloop TASK-059): Unloop dithers with its own seeded TPDF there, and before
/// this had to restate the deinterleave and the per-channel resample. The door
/// is exactly this and then the writer —
/// `wav(&resampled(samples, from, format.clamped().rate), format, extra)` is
/// byte for byte [`encode`] (`resampling_then_writing_is_exactly_the_door`) — so
/// dithering in between changes only the dither.
///
/// ⚠ **Per channel**, for the reason [`encode`] gives; `from == 0` means "no
/// rate known", and hands the samples back untouched.
pub fn resampled(samples: &[f32], from: u32, to: u32) -> Cow<'_, [f32]> {
    if from == to || from == 0 {
        return Cow::Borrowed(samples);
    }
    let left: Vec<f32> = samples.iter().step_by(2).copied().collect();
    let right: Vec<f32> = samples.iter().skip(1).step_by(2).copied().collect();
    let left = crate::resample::to_rate(&left, from, to);
    let right = crate::resample::to_rate(&right, from, to);
    Cow::Owned(
        left.into_iter()
            .zip(right)
            .flat_map(|(l, r)| [l, r])
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav_probe::decode_wav;

    /// A second of tone, so a resample has something with a length to change.
    fn frames() -> Vec<f32> {
        (0..1024)
            .map(|at| (at as f32 / 1024.0) * 2.0 - 1.0)
            .collect()
    }

    fn stereo(frames: &[f32]) -> Vec<f32> {
        frames.iter().flat_map(|&sample| [sample, sample]).collect()
    }

    #[test]
    fn a_higher_rate_resamples_the_audio_rather_than_only_relabelling_it() {
        // ⛔⛔ **THE BUG THIS FUNCTION EXISTS TO MAKE UNREPRESENTABLE.**
        // `pack::export` used to dispatch on the container itself and call
        // `wav` directly — which writes `format.rate` into the header and does
        // not touch the samples. A rack rendered at 44.1 k and exported at 96 k
        // came out labelled 96 k: a file that plays at the WRONG SPEED rather
        // than one that fails to open, which is the same class of defect as a
        // missing `acid` chunk.
        let source = 44_100;
        let one_second = stereo(&vec![0.25f32; source as usize]);

        let doubled = encode(
            &one_second,
            source,
            AudioFormat {
                rate: 88_200,
                ..AudioFormat::default()
            },
            &[],
        );
        let decoded = decode_wav(&doubled).expect("it decodes");

        assert_eq!(decoded.sample_rate, 88_200, "the header says the new rate");
        // ⛔ **And there are about twice as many frames.** A relabelled file
        // would still hold 44,100 — one second of audio claiming to be half a
        // second, which is what makes it play at double speed.
        let seconds = decoded.samples.len() as f64 / f64::from(decoded.sample_rate);
        assert!(
            (seconds - 1.0).abs() < 0.02,
            "a second of audio came out as {seconds:.3}s at 88.2 kHz — \
             the header moved and the samples did not"
        );
    }

    /// A second of a 440 Hz tone in both channels at `rate`.
    #[cfg(any(feature = "flac", feature = "mp3"))]
    fn second_of_tone(rate: u32) -> Vec<f32> {
        (0..rate)
            .flat_map(|at| {
                let v = (at as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
                [v, v]
            })
            .collect()
    }

    #[cfg(feature = "mp3")]
    #[test]
    fn a_96k_render_becomes_a_48k_mp3_that_still_lasts_a_second() {
        // ⛔⛔ **The door converts, then the writer writes.** MP3 stops at
        // 48 kHz; a 96 k render must arrive as 48 k *audio*, not as 96 k
        // samples under a 48 k label (a half-speed file).
        use crate::mp3::{Mp3Format, MAX_OFFSET_FRAMES};
        let bytes = encode_mp3(
            &second_of_tone(96_000),
            96_000,
            Mp3Format {
                kbps: 320,
                rate: 96_000,
            },
            &crate::Tags::default(),
        )
        .expect("the door resamples a rate MP3 cannot hold");
        let back = crate::test_decode::decode(&bytes, "mp3");
        assert_eq!(back.rate, 48_000);
        let frames = back.samples.len() / 2;
        assert!(
            (48_000 - 1_152..=48_000 + MAX_OFFSET_FRAMES).contains(&frames),
            "a second at 96 kHz came back as {frames} frames at 48 kHz"
        );
    }

    #[cfg(feature = "flac")]
    #[test]
    fn a_flac_door_converts_to_the_rate_it_writes() {
        use crate::flac::FlacFormat;
        use crate::Depth;
        // Up: 48 k audio asked for at 96 k is 96 k audio, a second long.
        let up = crate::test_decode::decode(
            &encode_flac(
                &second_of_tone(48_000),
                48_000,
                FlacFormat {
                    depth: Depth::Pcm24,
                    rate: 96_000,
                },
                &crate::Tags::default(),
            )
            .unwrap(),
            "flac",
        );
        assert_eq!(up.rate, 96_000);
        let seconds = up.samples.len() as f64 / 2.0 / 96_000.0;
        assert!((seconds - 1.0).abs() < 0.01, "{seconds:.3}s");

        // A stray ask is snapped to a print rate by the door, and the audio is
        // converted to it — the writer itself never snaps.
        let stray = crate::test_decode::decode(
            &encode_flac(
                &second_of_tone(48_000),
                48_000,
                FlacFormat {
                    depth: Depth::Pcm16,
                    rate: 43_000,
                },
                &crate::Tags::default(),
            )
            .unwrap(),
            "flac",
        );
        assert_eq!(stray.rate, 44_100);
        let seconds = stray.samples.len() as f64 / 2.0 / 44_100.0;
        assert!((seconds - 1.0).abs() < 0.01, "{seconds:.3}s");
    }

    #[test]
    fn encoding_at_the_source_rate_copies_nothing() {
        // ⚠ The overwhelmingly common case, and it must not pay for a resample
        // it does not need — `resampled` borrows rather than owning there.
        let same = encode(&stereo(&frames()), 44_100, AudioFormat::default(), &[]);
        assert_eq!(
            decode_wav(&same).unwrap().samples.len(),
            frames().len(),
            "the sample count must be untouched at the same rate"
        );
    }
}
