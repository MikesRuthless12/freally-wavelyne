//! The formats a bounce can be written in (TASK-155).
//!
//! ⚠ **Moved here from `freally_library::encoder` for Freally Unloop (Unloop
//! TASK-059, tag `shared-v2`), unchanged.** `freally_library::encoder`
//! re-exports all of it, so every MIDI Master call site reads the same. What
//! stayed behind is the session chunk (FMM-W02): it is MIDI Master's own
//! container for its own document, and it needs `engine` to know the cap.
//!
//! ⛔⛔ **WHATEVER WRITES A WAV HERE MUST KEEP WRITING THE `acid` CHUNK.** It is
//! not decoration: it is the fix for a defect Mike hit in Ableton on 2026-08-06
//! — *"the bpm was set to 120 in my DAW … as soon as I drag the audio out into
//! the DAW, then it showed that each sample of audio output was only playing at
//! 96 bpm"*. A file with no `acid` chunk says how fast to play its *samples* and
//! never how fast to play its *music*, so a host warps by guess. The imported
//! encoder this task takes its shape from does not write one, because it was
//! never dragging loops anywhere. `render::to_audio` is where the two are joined
//! and `acid_survives_every_wav_depth` is the gate.
//!
//! ## AIFF has nowhere to put the tempo, and that is stated rather than hidden
//!
//! ⛔ **There is no `acid` chunk in AIFF.** The format's own tempo convention is
//! an `APPL` chunk nothing this project targets reads. So an AIFF bounce is a
//! *file*, not a *loop*: correct audio at the right rate, with no tempo for a
//! host to warp to. [`AudioFormat::carries_tempo`] answers that question, the
//! drag-out asks it, and a producer dragging a loop keeps getting a WAV.
//!
//! ## Why 32-bit float is PCM's odd one out
//!
//! A 16- or 24-bit file is integer PCM (`fmt` code 1). Float is code 3, and a
//! reader that assumes 1 reads the same bytes as enormous integers — noise at
//! full scale. Both codes are written here and
//! `crate::audio::kit::decode_wav` accepts both.

use serde::{Deserialize, Serialize};

/// The rate stems are written at.
///
/// ⚠ **44.1 kHz because that is what the shipped kit is**, so the common case
/// resamples nothing. It lived on `plugin::audio::render` until FMM-X01 and
/// moved with the encoder: a browser tab writes files too, and the default a
/// format carries cannot depend on a module the tab cannot link.
pub const RATE: u32 = 44_100;

/// What a sample is stored as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Depth {
    /// CD depth. What this project wrote before TASK-155 and still the default.
    #[default]
    Pcm16,
    /// ⚠ **What a producer expects from a bounce.** Six more dB of usable range
    /// than 16, and no dither question.
    Pcm24,
    /// Lossless past full scale, and the only depth a limiter cannot clip.
    Float32,
}

impl Depth {
    /// Bits per sample, as the header field wants it.
    pub fn bits(self) -> u16 {
        match self {
            Depth::Pcm16 => 16,
            Depth::Pcm24 => 24,
            Depth::Float32 => 32,
        }
    }

    fn bytes(self) -> usize {
        usize::from(self.bits()) / 8
    }
}

/// Which container the samples are wrapped in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Container {
    #[default]
    Wav,
    /// ⚠ Big-endian, integer only, and with no tempo chunk — see the header.
    Aiff,
}

/// A complete description of what to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioFormat {
    pub container: Container,
    pub depth: Depth,
    /// Samples per second. See [`RATES`].
    pub rate: u32,
}

/// The rates offered, from CD to the top of what the roadmap asks for.
///
/// ⚠ **A list rather than a range**, because every one of these is a rate a DAW
/// actually runs at. An arbitrary number would let a producer bounce at 43,000
/// and find out later that nothing resamples it cleanly.
pub const RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

impl Default for AudioFormat {
    fn default() -> Self {
        AudioFormat {
            container: Container::Wav,
            depth: Depth::Pcm16,
            // ⛔ **44.1 k, which is what this project wrote before this existed.**
            // A default that changed the shipped behaviour would rewrite every
            // producer's bounces on upgrade.
            rate: RATE,
        }
    }
}

impl AudioFormat {
    /// Bring the format inside what can actually be written.
    ///
    /// ⛔ **AIFF has no float form here.** Plain AIFF is integer PCM; float
    /// needs AIFF-C and a codec id, which nothing this project targets asks
    /// for. A float AIFF is written as 24-bit rather than refused, because the
    /// producer asked for AIFF and 24-bit is the nearest thing that exists.
    pub fn clamped(self) -> Self {
        let depth = match (self.container, self.depth) {
            (Container::Aiff, Depth::Float32) => Depth::Pcm24,
            (_, depth) => depth,
        };
        AudioFormat {
            container: self.container,
            depth,
            // A rate off the list is snapped to the nearest one on it, so a
            // stale project file cannot produce a bounce nothing will open.
            rate: nearest_rate(self.rate),
        }
    }

    /// Can a host read a tempo out of this?
    ///
    /// ⛔ **The drag-out asks this.** A loop dragged into a DAW as AIFF lands at
    /// the project's tempo rather than its own, which looks like the DAW's fault
    /// — the exact defect the `acid` chunk exists to prevent.
    pub fn carries_tempo(self) -> bool {
        self.container == Container::Wav
    }

    /// The format a dragged loop is written in, whatever the producer picked.
    ///
    /// ⛔⛔ **A NAME RATHER THAN `default()` REPEATED AT FOUR CALL SITES.** A
    /// dragged loop has to carry its own tempo or it lands at the project's rate
    /// instead of its own — Mike's bug from 2026-08-06 — and only a WAV can hold
    /// the `acid` chunk that does it. That was true only because `Default`
    /// happens to be `Container::Wav`, with nothing asserting it and the reason
    /// paraphrased four times. `a_dragged_loop_can_always_carry_its_tempo` turns
    /// the comment into a compiled guarantee.
    pub fn for_drag() -> Self {
        AudioFormat::default()
    }

    /// The extension a file of this format should be given.
    pub fn extension(self) -> &'static str {
        match self.container {
            Container::Wav => "wav",
            Container::Aiff => "aiff",
        }
    }
}

/// The listed rate closest to `rate`.
pub(crate) fn nearest_rate(rate: u32) -> u32 {
    RATES
        .into_iter()
        .min_by_key(|listed| listed.abs_diff(rate))
        .unwrap_or(44_100)
}

/// What 1.0 becomes at 16 bits: [`pcm16`] is `round(clamp(x) × PCM16_SCALE)`,
/// in `f32`, which is the precision it rounds in.
///
/// ⛔ **Public so a dither is sized from the same number the writer rounds
/// with** (Unloop TASK-059): one step of 16-bit PCM is `1.0 / PCM16_SCALE`.
pub const PCM16_SCALE: f32 = 32_767.0;

/// What 1.0 becomes at 24 bits — the largest magnitude 24-bit two's complement
/// holds: [`pcm24`] is `round(clamp(x) × PCM24_SCALE)`, in `f64`, which is the
/// precision it rounds in (an `f32` has only 24 bits of its own).
pub const PCM24_SCALE: f64 = 8_388_607.0;

/// One sample as 16-bit PCM — the conversion every 16-bit file here is written
/// with.
///
/// ⛔ Clamped before every cast. `as` saturates in Rust, but relying on that
/// rather than saying it is how a rounding change becomes a click.
///
/// ⚠ **Named so FLAC rounds exactly as WAV does** (`crate::flac`): a 16-bit
/// FLAC and a 16-bit WAV of the same render must decode to the same integers,
/// or "lossless" means two different things. ⛔ **And public so a caller that
/// dithers never restates it** (Unloop TASK-059): add the noise in float, sized
/// by [`PCM16_SCALE`], and let the writer — or this — round.
pub fn pcm16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * PCM16_SCALE).round() as i16
}

/// One sample as 24-bit PCM, in the low three bytes of an `i32` — the
/// conversion every 24-bit file here is written with. See [`pcm16`].
pub fn pcm24(sample: f32) -> i32 {
    (f64::from(sample.clamp(-1.0, 1.0)) * PCM24_SCALE).round() as i32
}

/// Interleaved stereo samples as this depth's bytes, little-endian (WAV).
fn write_le(out: &mut Vec<u8>, samples: &[f32], depth: Depth) {
    for sample in samples {
        match depth {
            Depth::Pcm16 => out.extend_from_slice(&pcm16(*sample).to_le_bytes()),
            // The low three bytes, which is 24-bit two's complement.
            Depth::Pcm24 => out.extend_from_slice(&pcm24(*sample).to_le_bytes()[..3]),
            // ⚠ **Not clamped**, and that is the point of float: a bounce that
            // went past full scale keeps the information a producer needs to
            // pull it back down.
            Depth::Float32 => out.extend_from_slice(&sample.to_le_bytes()),
        }
    }
}

/// The same, big-endian, for AIFF. Integer only.
fn write_be(out: &mut Vec<u8>, samples: &[f32], depth: Depth) {
    for sample in samples {
        match depth {
            Depth::Pcm16 => out.extend_from_slice(&pcm16(*sample).to_be_bytes()),
            // ⚠ Float lands here as 24 too — `clamped` has already turned it
            // into `Pcm24`, and this arm is what makes that total rather than
            // a case that could be reached and do nothing.
            //
            // Big-endian 24-bit is the TOP three bytes of the i32's big-endian
            // form, not the bottom three.
            Depth::Pcm24 | Depth::Float32 => {
                out.extend_from_slice(&pcm24(*sample).to_be_bytes()[1..]);
            }
        }
    }
}

/// A length as a RIFF or AIFF size field.
///
/// ⛔ **Held at all ones past what 32 bits can say, never wrapped** (found by
/// the RC mark, 2026-11-12). A cast wrapped a render past 4 GiB — 46 minutes of
/// 192 kHz float stereo — to a header declaring a few seconds, and a reader
/// played only those; all ones is what readers take as "read to the end".
fn size32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// Write a RIFF/WAVE file, with `extra` chunks placed between `fmt ` and `data`.
///
/// ⛔⛔ **`extra` is where the `acid` chunk goes, and it is a parameter rather
/// than something this function knows about** — the tempo comes from a
/// `Pattern`, which is `render`'s business, and pulling that dependency in here
/// would make the encoder need a pattern to write a file that has no tempo.
pub fn wav(samples: &[f32], format: AudioFormat, extra: &[u8]) -> Vec<u8> {
    const CHANNELS: u16 = 2;
    let format = format.clamped();
    let bits = format.depth.bits();
    let data_len = samples.len() * format.depth.bytes();
    // ⛔ **Chunks are word-aligned, and the pad byte is INSIDE the RIFF
    // container** — so it counts toward the size field at the head, even
    // though the `data` chunk's own size excludes it. Leaving it out makes a
    // file one byte shorter than it says it is, which strict readers reject
    // outright. Only a 24-bit file with an odd frame count reaches this
    // today; the arithmetic is written once so a new depth cannot revive it.
    let pad = usize::from(data_len % 2 == 1);

    let mut out = Vec::with_capacity(44 + extra.len() + data_len + pad);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&size32(36 + extra.len() + data_len + pad).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    // ⛔ **3 for float, 1 for integer.** A reader that assumes 1 reads float
    // bytes as enormous integers — full-scale noise, from a file that looks
    // perfectly well formed.
    let code: u16 = if format.depth == Depth::Float32 { 3 } else { 1 };
    out.extend_from_slice(&code.to_le_bytes());
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&format.rate.to_le_bytes());
    let block = u32::from(CHANNELS) * u32::from(bits) / 8;
    out.extend_from_slice(&(format.rate * block).to_le_bytes());
    out.extend_from_slice(&(block as u16).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(extra);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size32(data_len).to_le_bytes());
    write_le(&mut out, samples, format.depth);
    if pad == 1 {
        out.push(0);
    }
    out
}

/// Write an AIFF file.
///
/// ⚠ **No tempo chunk, deliberately** — see the module header. A producer who
/// needs a loop to land tempo-aware gets a WAV, and `carries_tempo` is what the
/// drag-out asks rather than assuming.
pub fn aiff(samples: &[f32], format: AudioFormat) -> Vec<u8> {
    const CHANNELS: u16 = 2;
    let format = AudioFormat {
        container: Container::Aiff,
        ..format
    }
    .clamped();
    let bits = format.depth.bits();
    let frames = size32(samples.len() / usize::from(CHANNELS));
    let data_len = samples.len() * format.depth.bytes();
    // `offset` and `blockSize` are two u32s at the head of SSND.
    let ssnd_len = 8 + data_len;
    // ⛔ Counted in FORM for the same reason it is counted in RIFF above.
    let pad = usize::from(data_len % 2 == 1);

    let mut out = Vec::with_capacity(46 + ssnd_len + pad);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&size32(4 + 8 + 18 + 8 + ssnd_len + pad).to_be_bytes());
    out.extend_from_slice(b"AIFF");

    out.extend_from_slice(b"COMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&CHANNELS.to_be_bytes());
    out.extend_from_slice(&frames.to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(&extended80(f64::from(format.rate)));

    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&size32(ssnd_len).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes()); // offset
    out.extend_from_slice(&0u32.to_be_bytes()); // blockSize
    write_be(&mut out, samples, format.depth);
    if pad == 1 {
        out.push(0);
    }
    out
}

/// A sample rate as AIFF's 80-bit IEEE 754 extended float.
///
/// ⛔⛔ **AIFF STORES ITS SAMPLE RATE IN A FORMAT NO RUST TYPE HAS**, and this is
/// the one place in the file that cannot be written by copying bytes out of a
/// primitive. Getting it wrong does not fail to open — it opens at the wrong
/// speed, which is the same class of defect as the missing `acid` chunk.
///
/// The layout is a sign bit, a 15-bit exponent biased by 16383, and a **64-bit
/// mantissa with an explicit leading 1** (unlike `f64`, where that bit is
/// implied).
fn extended80(value: f64) -> [u8; 10] {
    let mut out = [0u8; 10];
    if value <= 0.0 {
        return out;
    }
    // `exp` such that value = mantissa × 2^exp with 1 ≤ mantissa < 2.
    let exp = value.log2().floor() as i32;
    let biased = (exp + 16_383) as u16;
    out[0..2].copy_from_slice(&biased.to_be_bytes());
    // The mantissa scaled so its leading 1 lands in bit 63.
    let mantissa = (value / 2f64.powi(exp) * 2f64.powi(63)).round() as u64;
    out[2..10].copy_from_slice(&mantissa.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav_probe::decode_wav;

    /// A ramp of 32 stereo frames.
    ///
    /// ⛔ **Both channels carry the same value, and that is not laziness.**
    /// `decode_wav` decodes to **mono** — it averages the pair — so a fixture
    /// whose channels differed would be compared against a number neither of
    /// them holds, and a depth that mangled one channel would still pass.
    fn frames() -> Vec<f32> {
        (0..32).map(|at| at as f32 / 32.0 - 0.5).collect()
    }

    /// The same values interleaved, which is what the encoders take.
    fn stereo(frames: &[f32]) -> Vec<f32> {
        frames.iter().flat_map(|&v| [v, v]).collect()
    }

    fn wav_of(depth: Depth, samples: &[f32]) -> Vec<u8> {
        wav(
            samples,
            AudioFormat {
                depth,
                ..AudioFormat::default()
            },
            &[],
        )
    }

    #[test]
    fn every_wav_depth_round_trips_through_this_projects_own_reader() {
        // ⛔ The roadmap's verify clause: each format round-trips through this
        // project's own reader where it can read it.
        for depth in [Depth::Pcm16, Depth::Pcm24, Depth::Float32] {
            let wrote = frames();
            let bytes = wav_of(depth, &stereo(&wrote));
            let decoded = decode_wav(&bytes)
                .unwrap_or_else(|error| panic!("{depth:?} would not decode: {error}"));

            assert_eq!(decoded.sample_rate, 44_100, "{depth:?}");
            assert_eq!(decoded.samples.len(), wrote.len(), "{depth:?}");
            for (at, (out, back)) in wrote.iter().zip(decoded.samples.iter()).enumerate() {
                assert!(
                    (out - back).abs() < 0.001,
                    "{depth:?} frame {at}: wrote {out}, read {back}"
                );
            }
        }
    }

    #[test]
    fn twenty_four_bit_is_finer_than_sixteen() {
        // ⚠ **A depth that silently wrote 16 bits into a 24-bit file would pass
        // every structural check.** This is the one assertion that can tell them
        // apart: a value 16-bit cannot represent at all.
        let awkward = stereo(&[0.000_01, 0.5, -0.5, 0.25]);

        let coarse = decode_wav(&wav_of(Depth::Pcm16, &awkward)).unwrap();
        let fine = decode_wav(&wav_of(Depth::Pcm24, &awkward)).unwrap();

        assert_eq!(coarse.samples[0], 0.0, "16-bit cannot hold it at all");
        assert!(
            fine.samples[0] > 0.0,
            "24-bit must, or it is 16-bit wearing a bigger header"
        );
    }

    #[test]
    fn float_keeps_what_is_past_full_scale_and_integer_clamps_it() {
        // ⛔ The reason a producer picks float: a bounce that overshot is
        // recoverable rather than already clipped.
        let hot = stereo(&[1.5, -1.5, 0.25, -0.25]);

        let clipped = decode_wav(&wav_of(Depth::Pcm16, &hot)).unwrap();
        assert!((clipped.samples[0] - 1.0).abs() < 0.001, "integer clamps");

        let kept = decode_wav(&wav_of(Depth::Float32, &hot)).unwrap();
        assert!((kept.samples[0] - 1.5).abs() < 0.001, "float keeps it");
    }

    #[test]
    fn the_rate_reaches_the_header() {
        for rate in RATES {
            let bytes = wav(
                &stereo(&frames()),
                AudioFormat {
                    rate,
                    ..AudioFormat::default()
                },
                &[],
            );
            assert_eq!(decode_wav(&bytes).unwrap().sample_rate, rate);
        }
    }

    #[test]
    fn a_rate_nothing_runs_at_is_snapped_to_one_that_is() {
        // ⚠ A stale project file must not produce a bounce nothing will open.
        assert_eq!(nearest_rate(43_000), 44_100);
        assert_eq!(nearest_rate(0), 44_100);
        assert_eq!(nearest_rate(47_000), 48_000);
        assert_eq!(nearest_rate(400_000), 192_000);
    }

    #[test]
    fn an_extra_chunk_survives_between_fmt_and_data_at_every_depth() {
        // ⛔⛔ **THIS IS HOW THE `acid` CHUNK GETS INTO EVERY DEPTH.** Losing it
        // breaks the drag-out silently, in a way that looks like the DAW's
        // fault — Mike's own bug from 2026-08-06.
        let mut extra = Vec::new();
        extra.extend_from_slice(b"acid");
        extra.extend_from_slice(&24u32.to_le_bytes());
        extra.extend_from_slice(&[0u8; 24]);

        for depth in [Depth::Pcm16, Depth::Pcm24, Depth::Float32] {
            let bytes = wav(
                &stereo(&frames()),
                AudioFormat {
                    depth,
                    ..AudioFormat::default()
                },
                &extra,
            );
            assert!(
                bytes.windows(4).any(|w| w == b"acid"),
                "{depth:?} lost the acid chunk"
            );
            assert_eq!(
                decode_wav(&bytes).unwrap().samples.len(),
                32,
                "{depth:?} could not be read past it"
            );
        }
    }

    #[test]
    fn an_aiff_says_what_it_is_and_how_fast_it_runs() {
        // No reader in this project opens AIFF, so this checks the bytes the
        // format specifies rather than a round trip.
        let bytes = aiff(
            &stereo(&frames()),
            AudioFormat {
                container: Container::Aiff,
                depth: Depth::Pcm24,
                rate: 48_000,
            },
        );

        assert_eq!(&bytes[0..4], b"FORM");
        assert_eq!(&bytes[8..12], b"AIFF");
        assert_eq!(&bytes[12..16], b"COMM");
        // Channels, frames and bits, all big-endian.
        assert_eq!(u16::from_be_bytes([bytes[20], bytes[21]]), 2);
        assert_eq!(
            u32::from_be_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]),
            32,
            "64 interleaved samples is 32 stereo frames"
        );
        assert_eq!(u16::from_be_bytes([bytes[26], bytes[27]]), 24);
        assert_eq!(&bytes[38..42], b"SSND");
        // 12 for the FORM header, 26 for COMM, 8 for SSND's own header, then
        // its two leading words and the audio.
        assert_eq!(bytes.len(), 12 + 26 + 8 + 8 + 64 * 3);
        // ⚠ And the size FORM declares covers everything after it.
        assert_eq!(
            u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize,
            bytes.len() - 8
        );
    }

    #[test]
    fn an_aiff_writes_its_samples_the_other_way_round() {
        // ⛔ **AIFF is big-endian and WAV is little-endian**, and a file written
        // the wrong way round is not silent — it is full-scale noise. Full
        // positive scale is the clearest case to tell apart.
        let loud = vec![1.0f32; 2];
        let big = aiff(
            &loud,
            AudioFormat {
                container: Container::Aiff,
                depth: Depth::Pcm16,
                ..AudioFormat::default()
            },
        );
        assert_eq!(
            &big[big.len() - 4..],
            [0x7F, 0xFF, 0x7F, 0xFF],
            "big-endian full scale"
        );

        let little = wav_of(Depth::Pcm16, &loud);
        assert_eq!(&little[little.len() - 4..], [0xFF, 0x7F, 0xFF, 0x7F]);
    }

    #[test]
    fn the_eighty_bit_sample_rate_is_the_rate_it_says() {
        // ⛔⛔ **Getting this wrong opens the file at the wrong SPEED rather than
        // failing to open it**, which is the same class of defect as a missing
        // `acid` chunk. Decoded back the way a reader would.
        for rate in RATES {
            let bytes = extended80(f64::from(rate));
            let exponent = i32::from(u16::from_be_bytes([bytes[0], bytes[1]])) - 16_383;
            let mantissa = u64::from_be_bytes([
                bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
            ]);
            let read = mantissa as f64 / 2f64.powi(63) * 2f64.powi(exponent);
            assert!(
                (read - f64::from(rate)).abs() < 0.001,
                "{rate} came back as {read}"
            );
        }
    }

    #[test]
    fn an_aiff_cannot_be_float_and_says_so_by_becoming_the_nearest_thing() {
        // ⚠ Plain AIFF is integer PCM. Refusing would leave a producer who
        // picked both with nothing; 24-bit is what they asked for minus the
        // part the container cannot do.
        let asked = AudioFormat {
            container: Container::Aiff,
            depth: Depth::Float32,
            rate: 96_000,
        };
        assert_eq!(asked.clamped().depth, Depth::Pcm24);
        assert_eq!(asked.clamped().rate, 96_000, "and the rate is untouched");
    }

    #[test]
    fn only_a_wav_claims_to_carry_a_tempo() {
        // ⛔ The drag-out asks this rather than assuming. A loop dragged out as
        // AIFF lands at the project's tempo, which looks like the DAW's fault.
        assert!(AudioFormat::default().carries_tempo());
        assert!(!AudioFormat {
            container: Container::Aiff,
            ..AudioFormat::default()
        }
        .carries_tempo());

        assert_eq!(AudioFormat::default().extension(), "wav");
        assert_eq!(
            AudioFormat {
                container: Container::Aiff,
                ..AudioFormat::default()
            }
            .extension(),
            "aiff"
        );
    }

    #[test]
    fn the_default_is_exactly_what_this_project_wrote_before_this_existed() {
        // ⛔ A default that changed the shipped behaviour would rewrite every
        // producer's bounces on upgrade.
        let format = AudioFormat::default();
        assert_eq!(format.container, Container::Wav);
        assert_eq!(format.depth, Depth::Pcm16);
        assert_eq!(format.rate, RATE);
    }

    #[test]
    fn a_dragged_loop_can_always_carry_its_tempo() {
        // ⛔⛔ **THE ONE INVARIANT THE DRAG RESTS ON, AS A TEST RATHER THAN A
        // COMMENT.** A dragged loop that cannot declare its tempo lands at the
        // project's rate instead of its own — Mike's bug from 2026-08-06, and it
        // looks like the DAW's fault. Three call sites in `drag.rs` pass
        // `for_drag()`; this is what stops a change to `Default` breaking all
        // three silently.
        assert!(AudioFormat::for_drag().carries_tempo());
        assert_eq!(AudioFormat::for_drag().container, Container::Wav);
        assert_eq!(AudioFormat::for_drag().extension(), "wav");
    }

    #[test]
    fn a_size_past_what_32_bits_hold_is_held_at_the_most_they_say_never_wrapped() {
        // ⛔ Found by the RC mark, 2026-11-12: past 4 GiB (46 minutes of
        // 192 kHz float stereo) the sizes were cast and wrapped, so the header
        // declared a few seconds and a reader played only those. All ones is
        // what a reader takes to mean "read to the end".
        assert_eq!(size32(36), 36);
        assert_eq!(size32(u32::MAX as usize), u32::MAX);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(size32(u32::MAX as usize + 37), u32::MAX);
    }

    #[test]
    fn the_riff_size_counts_the_alignment_pad() {
        // ⛔ The `data` chunk excludes its pad byte; the RIFF header does not,
        // because the pad is inside the container it measures. A file one byte
        // shorter than it claims is one a strict reader refuses outright.
        //
        // An odd *sample* count is what produces an odd 24-bit body — one
        // channel of one frame, which no real file has, so this is written
        // straight against the encoder rather than through a render.
        let format = AudioFormat {
            container: Container::Wav,
            depth: Depth::Pcm24,
            rate: 48_000,
        };
        let bytes = wav(&[0.5], format, &[]);

        assert_eq!(bytes.len() % 2, 0, "the file itself must be word-aligned");
        let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(
            declared,
            bytes.len() - 8,
            "RIFF declares everything after its own size field"
        );
    }

    #[test]
    fn the_form_size_counts_the_alignment_pad_too() {
        let format = AudioFormat {
            container: Container::Aiff,
            depth: Depth::Pcm24,
            rate: 48_000,
        };
        let bytes = aiff(&[0.5], format);

        assert_eq!(bytes.len() % 2, 0, "the file itself must be word-aligned");
        let declared = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(
            declared,
            bytes.len() - 8,
            "FORM measures the same span RIFF does"
        );
    }
}
