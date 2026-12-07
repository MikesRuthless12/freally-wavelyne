//! Decoding a one-shot off the producer's disk (TASK-131B).
//!
//! ⛔ **A different problem from MIDI Master's `audio::kit::decode_wav`, which is why it is a
//! different module.** That reader decodes the *shipped* kit: bytes this repo
//! generated, in a format it controls exactly, and its narrowness is the feature
//! — a kit that shipped in the wrong format fails the build rather than sounding
//! like noise. This reads whatever a sample pack happened to use, off a disk
//! nobody here controls, and has to say *why* when it cannot.
//!
//! ## The rules that are not negotiable
//!
//! - **This is a trust boundary.** The bytes are an arbitrary file, chosen in a
//!   file dialog, parsed inside somebody else's DAW process. Symphonia is
//!   `#![forbid(unsafe_code)]` for that reason, and everything below it is
//!   bounded: the file is refused before it is read if it is absurd, and the
//!   decode stops at [`MAX_SECONDS`] rather than trusting a header.
//! - **Never on the audio thread.** Decoding allocates, seeks and parses. It
//!   runs on a loader thread (MIDI Master's `oneshot` owns one), and what reaches the
//!   audio thread is a finished buffer.
//! - **Refuse rather than approximate.** A file that decodes to silence, or to a
//!   rate no sampler should believe, is handed back as an error with the reason
//!   in it. A pad that loads "successfully" and plays nothing is the exact
//!   failure TASK-131A existed to fix, arriving through a different door.

use std::io::Cursor;

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

use freally_encode::wav_probe::DecodedAudio;

/// Anything at or under this peak is silence for our purposes.
///
/// Not zero: a lossy codec renders digital silence as very small non-zero
/// values, so an exact test would let an empty MP3 through and call it a pad.
///
/// ⛔ **One constant, because both roads need it** (TASK-218). This door
/// refuses a silent file on the way in; MIDI Master's `render::sounding`
/// refuses a silent stem on the way out. They were two constants with the same
/// value in sibling modules — two answers to *"is this silence"*, which is how
/// a producer's stem folder came to hold one road's `.wav` of zeroes and not the
/// other's. Moved here with the door (shared-v3); the plugin re-exports it.
pub const SILENCE_PEAK: f32 = 1.0e-4;

/// The largest file this will read off disk at all, before any decoding.
///
/// A one-shot is kilobytes to a few megabytes. This is set far above anything
/// real so it never binds on a legitimate sample, and exists so that picking a
/// video file, a disk image or a whole album by mistake is refused in one stat
/// call rather than by reading gigabytes into the host's memory.
pub const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;

/// The longest sample a pad will hold.
///
/// ⛔ **A bound on the decoded output, not on the file.** A compressed format is
/// a compression ratio, so "the file is small" says nothing about what it
/// decodes to — a few hundred kilobytes of FLAC can be minutes of audio, and a
/// crafted one can be far worse. This is what actually stops the decode.
///
/// Thirty seconds is well past any one-shot and long enough for a riser or a
/// long 808 tail, so it does not bind on the thing the feature is for.
pub const MAX_SECONDS: u32 = 30;

/// The longest file the note extractor will read (TASK-058F).
///
/// ⛔ **Its own number, because it bounds a different thing.** [`MAX_SECONDS`] is
/// how long a *pad* holds; extraction is handed loops, stems and sections, and a
/// four-bar loop at 70 BPM is already 13 seconds while a two-bar intro of a whole
/// stem is a minute. Refusing a stem for being longer than a one-shot would refuse
/// the case the feature is for.
///
/// ⛔⛔ **MEASURED, AND THE OLD JUSTIFICATION WAS WRONG BY ABOUT FOUR TIMES.**
/// This was 60 seconds, argued from *"the extractor filters the buffer into four
/// bands and decimates two more, so peak memory is several times the decoded
/// length"*. `plugin/tests/extract_memory.rs` measures it with a peak-tracking
/// allocator, and the ratio is **1.2×, flat at every length** — the bands are not
/// all held at once. Measured on a 48 kHz mono stem:
///
/// | seconds | decoded | peak held |
/// |---|---|---|
/// | 60 | 11.5 MB | **13.9 MB** |
/// | 180 | 34.6 MB | **41.8 MB** |
/// | 300 | 57.6 MB | **69.5 MB** |
/// | 420 | 80.6 MB | 97.4 MB |
///
/// ▶ **Five minutes, which covers a whole song.** Mike's own `EmberTestFullMix.wav`
/// is 60.4724 s and was refused by 0.47 seconds; an ordinary 61-second bounce got
/// the same refusal. 300 s costs ~70 MB held transiently, which is a fraction of
/// what a sample library already occupies in the same process.
///
/// ⛔⛔ **AND IT STILL REFUSES RATHER THAN TRUNCATES, WHICH IS THE HALF THAT IS
/// NOT ABOUT MEMORY.** Reading the first five minutes of a seven-minute file and
/// handing back notes would be a guess presented as a transcription — the thing
/// this project refuses everywhere. A producer told "this file is too long" can
/// trim it; a producer handed two thirds of their song as MIDI has no way to know
/// that is what happened.
///
/// ⚠ **Raising it again is another measurement, not another edit.** The gated
/// half of that test — that the peak grows no worse than linearly — is what makes
/// the table above extrapolate honestly.
pub const MAX_EXTRACT_SECONDS: u32 = 300;

/// Rates a sampler should believe. Below the first, resampling a pad up to the
/// device rate is inaudible mush; above the second, a header is lying.
const MIN_RATE: u32 = 4_000;
const MAX_RATE: u32 = 384_000;

/// The rate the memory table in [`MAX_EXTRACT_SECONDS`] was measured at.
///
/// ⛔⛔ **THE BOUND IS SECONDS; THE COST IS FRAMES.** A budget of
/// `max_seconds * rate` means the same five minutes holds eight times the
/// samples at 384 kHz as at 48 kHz — ~460 MB of `f32` inside somebody else's
/// DAW, against the ~70 MB the constant was chosen from. Above this rate the
/// budget therefore stops growing, so the seconds bound and the memory bound
/// are the same promise at every rate a file can declare.
const MEASURED_RATE: u32 = 48_000;

/// The most frames a decode at `rate` holds for a bound of `max_seconds`:
/// the seconds at the file's own rate, capped at [`MEASURED_RATE`]'s frames.
///
/// ⛔ **A pure addition (`shared-v3`), and the one place the rule is written.**
/// A product that renders a file it will read back through this door (Freally
/// Flipcopy prints every copy from the bytes it wrote) must refuse a render
/// the door would refuse — before allocating it — and a second copy of the
/// cap there would drift from this one.
pub fn frame_budget(max_seconds: u32, rate: u32) -> usize {
    max_seconds as usize * rate.min(MEASURED_RATE) as usize
}

/// Why a file was refused, as a value.
///
/// ⛔ **A pure addition (`shared-v3`), for the door that carries facts.** The
/// doors that existed before return these as the sentences they always did
/// (`Display` is those sentences, word for word), so no caller of theirs
/// changes. [`decode_facts`] and [`read_bounded`] return the value itself:
/// Freally Flipcopy tells a producer *which* refusal it was in their own
/// language, with the limit the file actually met — and used to recover that
/// by matching English substrings, which a rewording here would have broken
/// silently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The file could not be opened (the OS's reason).
    Unopenable(String),
    /// Larger than [`MAX_FILE_BYTES`], refused before a byte was read.
    TooBig {
        mb: u64,
        max_mb: u64,
    },
    /// The file could not be read (the OS's reason).
    Unreadable(String),
    /// No format this reader knows (the prober's reason).
    NotAudio(String),
    NoAudioTrack,
    /// An audio track in a codec this cannot decode.
    Codec(String),
    /// The stream ends early.
    Truncated(String),
    /// A packet that is not an ordinary bad frame.
    Undecodable(String),
    /// A rate no sampler should believe.
    BadRate(u32),
    NoChannels,
    FormatChanges,
    /// More audio than the bound — `seconds` at the file's own rate (above
    /// `MEASURED_RATE` the bound is fewer seconds).
    TooLong {
        seconds: usize,
        khz: u32,
    },
    Empty,
    /// NaN or infinite samples.
    NotFinite,
    Silent,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Unopenable(e) => write!(f, "could not open that file: {e}"),
            Refusal::TooBig { mb, max_mb } => {
                write!(f, "that file is {mb} MB, and a one-shot may be up to {max_mb} MB")
            }
            Refusal::Unreadable(e) => write!(f, "could not read that file: {e}"),
            Refusal::NotAudio(e) => write!(f, "that file is not audio this can read ({e})"),
            Refusal::NoAudioTrack => write!(f, "that file has no audio track this can decode"),
            Refusal::Codec(e) => write!(f, "that file uses a codec this cannot decode ({e})"),
            Refusal::Truncated(e) => write!(f, "that file stops part way through ({e})"),
            Refusal::Undecodable(e) => write!(f, "that file could not be decoded ({e})"),
            Refusal::BadRate(rate) => write!(f, "{rate} Hz is not a sample rate this can play"),
            Refusal::NoChannels => write!(f, "that file declares no channels"),
            Refusal::FormatChanges => write!(f, "that file changes format part way through"),
            Refusal::TooLong { seconds, khz } => write!(
                f,
                "that sample is longer than {seconds} seconds at {khz} kHz, which is as much audio as this reads"
            ),
            Refusal::Empty => write!(f, "that file decoded to no audio at all"),
            Refusal::NotFinite => write!(f, "that file decoded to values that are not audio"),
            Refusal::Silent => write!(f, "that file is silent"),
        }
    }
}

impl From<Refusal> for String {
    fn from(refusal: Refusal) -> Self {
        refusal.to_string()
    }
}

/// Read and decode a file into mono f32.
///
/// The extension is passed to the prober as a *hint* only — the format is
/// decided by the bytes, so a `.wav` that is really an MP3 still plays and a
/// renamed text file still fails.
pub fn decode_file(path: &std::path::Path) -> Result<DecodedAudio, String> {
    decode_file_within(path, MAX_SECONDS)
}

/// The same, for a caller whose bound is not a pad's.
///
/// ⚠ **A parameter rather than a second reader.** Everything else about reading
/// an arbitrary file off a producer's disk — the size stat before the read, the
/// format probe, the mono fold, the NaN guard, the silence check — is identical,
/// and a second copy of it is the one that would drift.
pub fn decode_file_within(
    path: &std::path::Path,
    max_seconds: u32,
) -> Result<DecodedAudio, String> {
    // ⚠ The size guard moved into [`read_file`] when that was extracted — it is
    // the same check on the same file, and having it here as well meant two
    // `stat`s and two identical error strings per file across a whole library.
    let bytes = read_file(path)?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    decode_within(bytes, extension.as_deref(), max_seconds)
}

/// The bytes of a one-shot, size-guarded exactly as [`decode_file_within`] guards
/// them.
///
/// ⛔⛔ **EXTRACTED SO A CALLER THAT NEEDS THE BYTES AS WELL AS THE AUDIO READS
/// THE FILE ONCE.** `scan::measure` decodes every file in a producer's library
/// and also fingerprints it (FMM-C13); doing that through
/// [`decode_file_within`] plus a second `fs::read` was a whole extra pass over a
/// library that can be tens of gigabytes — minutes on a spinning or network
/// drive, where the "it is warm in the page cache" assumption stops holding.
///
/// ⚠ **The size guard comes with it, deliberately.** A caller that read the
/// bytes itself would be the one place `MAX_FILE_BYTES` did not apply.
pub fn read_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    Ok(read_bounded(path)?)
}

/// [`read_file`], refusing with a [`Refusal`] rather than its sentence.
///
/// ⛔ **Bounded by what is read, not only by what `stat` said** (`shared-v3`):
/// a device (`/dev/zero` never ends) is refused before a byte is read, and a
/// file that grows after its size was checked is read to [`MAX_FILE_BYTES`]
/// and refused — never to its end, inside somebody else's DAW.
pub fn read_bounded(path: &std::path::Path) -> Result<Vec<u8>, Refusal> {
    let meta = std::fs::metadata(path).map_err(|e| Refusal::Unopenable(e.to_string()))?;
    if !meta.is_file() {
        return Err(Refusal::Unreadable("not a file".to_owned()));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(Refusal::TooBig {
            mb: meta.len() / (1024 * 1024),
            max_mb: MAX_FILE_BYTES / (1024 * 1024),
        });
    }
    let file = std::fs::File::open(path).map_err(|e| Refusal::Unopenable(e.to_string()))?;
    read_capped(file, MAX_FILE_BYTES)
}

/// Up to `max` bytes of `reader`, or [`Refusal::TooBig`] if there are more.
fn read_capped(reader: impl std::io::Read, max: u64) -> Result<Vec<u8>, Refusal> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Refusal::Unreadable(e.to_string()))?;
    if bytes.len() as u64 > max {
        return Err(Refusal::TooBig {
            mb: bytes.len() as u64 / (1024 * 1024),
            max_mb: max / (1024 * 1024),
        });
    }
    Ok(bytes)
}

/// Decode bytes already in memory. The seam the tests drive.
pub fn decode(bytes: Vec<u8>, extension: Option<&str>) -> Result<DecodedAudio, String> {
    decode_within(bytes, extension, MAX_SECONDS)
}

/// The same, bounded by the caller. See [`decode_file_within`].
pub fn decode_within(
    bytes: Vec<u8>,
    extension: Option<&str>,
    max_seconds: u32,
) -> Result<DecodedAudio, String> {
    Ok(read_audio(bytes, extension, max_seconds, None, None)?)
}

/// A file's first two channels, decoded — a mono file's one channel on both.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoAudio {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: u32,
}

/// [`decode_within`], keeping the file's own channels rather than folding them
/// to mono: what a file is re-written from, when it is saved in another
/// container (Freally Flipcopy's *Save As*, its FR-025).
///
/// ⛔ **A pure addition (`shared-v9`), and read by the same reader.** The
/// channels are collected beside the mono fold in the one decode loop, so every
/// refusal the mono door makes — too long, silent, not finite, a format that
/// changes mid-file — is made here too, for the same bytes. A file of more
/// than two channels keeps its first two (front left and right).
pub fn decode_stereo_within(
    bytes: Vec<u8>,
    extension: Option<&str>,
    max_seconds: u32,
) -> Result<StereoAudio, Refusal> {
    let mut stereo = Stereo::default();
    let audio = read_audio(bytes, extension, max_seconds, None, Some(&mut stereo))?;
    Ok(StereoAudio {
        left: stereo.left,
        right: stereo.right,
        sample_rate: audio.sample_rate,
    })
}

/// The channels [`decode_stereo_within`] asks the one reader to keep.
#[derive(Default)]
struct Stereo {
    left: Vec<f32>,
    right: Vec<f32>,
}

/// What a file holds before the fold to mono — the facts Freally Flipcopy
/// prints on a page (CHANNELS, BIT DEPTH, PEAK and RMS dBFS).
///
/// ⛔ **A pure addition (`shared-v3`), and read by the same reader.** The mono
/// buffer this door returns cannot say how many channels a file had, what depth
/// it was written at, or how loud its loudest channel was — averaging a stereo
/// pair lowers its peak — so these are tallied while the packets go by, in the
/// one decode loop, never by a second reader over the same bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceFacts {
    pub channels: u16,
    /// The depth the codec reports (PCM, FLAC, ALAC); `None` for a lossy one.
    pub bits: Option<u16>,
    /// The loudest sample on any channel, 0..1.
    pub peak: f32,
    /// The RMS over every sample of every channel.
    pub rms: f32,
}

/// [`decode_file_within`], with the file's own facts beside the mono buffer.
pub fn decode_file_facts(
    path: &std::path::Path,
    max_seconds: u32,
) -> Result<(DecodedAudio, SourceFacts), Refusal> {
    let bytes = read_bounded(path)?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    decode_facts(bytes, extension.as_deref(), max_seconds)
}

/// [`decode_within`], with the file's own facts beside the mono buffer.
pub fn decode_facts(
    bytes: Vec<u8>,
    extension: Option<&str>,
    max_seconds: u32,
) -> Result<(DecodedAudio, SourceFacts), Refusal> {
    let mut tally = Tally::default();
    let audio = read_audio(bytes, extension, max_seconds, Some(&mut tally), None)?;
    let rms = if tally.count == 0 {
        0.0
    } else {
        (tally.sum_sq / tally.count as f64).sqrt() as f32
    };
    Ok((
        audio,
        SourceFacts {
            channels: tally.channels,
            bits: tally.bits,
            peak: tally.peak,
            rms,
        },
    ))
}

/// The facts [`decode_facts`] asks the one reader to keep as it goes.
#[derive(Default)]
struct Tally {
    channels: u16,
    bits: Option<u16>,
    peak: f32,
    sum_sq: f64,
    count: u64,
}

/// The one reader behind every door here. `tally` is `None` for the doors that
/// existed before `shared-v3`, and `stereo` for every door but the one added in
/// `shared-v9`, which therefore do exactly the work they did.
fn read_audio(
    bytes: Vec<u8>,
    extension: Option<&str>,
    max_seconds: u32,
    mut tally: Option<&mut Tally>,
    mut stereo: Option<&mut Stereo>,
) -> Result<DecodedAudio, Refusal> {
    let mut hint = Hint::new();
    if let Some(extension) = extension {
        hint.with_extension(extension);
    }

    let stream = MediaSourceStream::new(
        Box::new(Cursor::new(bytes)),
        MediaSourceStreamOptions::default(),
    );

    let mut reader = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| Refusal::NotAudio(e.to_string()))?;

    // ⛔ `first_track_known_codec`, not `tracks()[0]`. An MP4 opens with a video
    // track and an M4A written by some encoders carries a cover-art track ahead
    // of the audio — taking the first would fail on a file that plays perfectly
    // everywhere else.
    let track = reader
        .first_track_known_codec(TrackType::Audio)
        .ok_or(Refusal::NoAudioTrack)?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err(Refusal::NoAudioTrack);
    };

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| Refusal::Codec(e.to_string()))?;

    let mut samples: Vec<f32> = Vec::new();
    let mut interleaved: Vec<f32> = Vec::new();
    let mut sample_rate = 0u32;
    // Held so the mono fold below cannot silently change meaning mid-file: a
    // stream that switches channel count has to be refused, not averaged
    // across two different layouts.
    let mut channels = 0usize;
    let mut budget = 0usize;

    while let Some(packet) = reader
        .next_packet()
        .map_err(|e| Refusal::Truncated(e.to_string()))?
    {
        if packet.track_id != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // ⛔ One bad packet is not a bad file. A trailing partial frame is
            // ordinary in MP3 and OGG; refusing the whole sample over it would
            // reject files every DAW plays.
            Err(Error::DecodeError(_)) | Err(Error::IoError(_)) => continue,
            Err(e) => return Err(Refusal::Undecodable(e.to_string())),
        };

        let (rate, planes) = spec_of(&decoded);
        if sample_rate == 0 {
            if !(MIN_RATE..=MAX_RATE).contains(&rate) {
                return Err(Refusal::BadRate(rate));
            }
            if planes == 0 {
                return Err(Refusal::NoChannels);
            }
            sample_rate = rate;
            channels = planes;
            if let Some(tally) = tally.as_deref_mut() {
                tally.channels = u16::try_from(planes).unwrap_or(u16::MAX);
                tally.bits = params.bits_per_sample.and_then(|b| u16::try_from(b).ok());
            }
            // Computed from the rate the file actually decoded at, so the bound
            // is a number of *seconds* rather than a frame count that means
            // something different at every rate — capped at the rate the
            // memory table was measured from. See `MEASURED_RATE`.
            budget = frame_budget(max_seconds, rate);
        } else if rate != sample_rate || planes != channels {
            return Err(Refusal::FormatChanges);
        }

        decoded.copy_to_vec_interleaved(&mut interleaved);
        if let Some(tally) = tally.as_deref_mut() {
            for &s in &interleaved {
                tally.peak = tally.peak.max(s.abs());
                tally.sum_sq += f64::from(s) * f64::from(s);
            }
            tally.count += interleaved.len() as u64;
        }
        if let Some(stereo) = stereo.as_deref_mut() {
            for frame in interleaved.chunks_exact(channels) {
                stereo.left.push(frame[0]);
                stereo.right.push(frame[frame.len().min(2) - 1]);
            }
        }
        // Downmix by averaging, the same way the shipped kit's reader does.
        // Summing would clip a correlated stereo pair.
        samples.extend(
            interleaved
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() / channels as f32),
        );

        if samples.len() > budget {
            // ⚠ **Quoted at the file's own rate.** Above `MEASURED_RATE` the
            // bound the file actually met is the frame ceiling, and naming
            // 300 seconds there would send a producer looking for a length
            // problem their file does not have.
            let seconds = budget / rate.max(1) as usize;
            return Err(Refusal::TooLong {
                seconds,
                khz: rate / 1000,
            });
        }
    }

    if samples.is_empty() {
        return Err(Refusal::Empty);
    }

    // ⛔ **Checked explicitly, because `f32::max` CANNOT see a NaN.** It is
    // documented to return the other operand when one side is NaN, so folding
    // with `max` skips every NaN and yields a finite peak — the guard below used
    // to read that peak and could never fire. A crafted float-PCM WAV (the `pcm`
    // feature decodes PCM_F32LE) mixing NaN with ordinary audio therefore loaded
    // "successfully", and the sampler mixed NaN into the host's output bus,
    // which propagates through the DAW's entire signal path.
    if samples.iter().any(|s| !s.is_finite()) {
        return Err(Refusal::NotFinite);
    }
    let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    if peak <= SILENCE_PEAK {
        // ⚠ Reported rather than loaded. A silent pad is indistinguishable from
        // a broken assignment, and the producer is the only one who can tell
        // "I picked the wrong file" from "the plugin is broken".
        return Err(Refusal::Silent);
    }

    Ok(DecodedAudio {
        samples,
        sample_rate,
    })
}

/// The rate and channel count of a decoded packet.
fn spec_of(decoded: &GenericAudioBufferRef<'_>) -> (u32, usize) {
    (decoded.spec().rate(), decoded.num_planes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16-bit PCM stereo WAV whose left channel is a square at `left` and
    /// right at `right` (full scale = 32767).
    fn stereo(rate: u32, frames: usize, left: i16, right: i16) -> Vec<u8> {
        let data_len = frames * 4;
        let mut out = Vec::with_capacity(44 + data_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for i in 0..frames {
            let sign = if (i / 50) % 2 == 0 { 1 } else { -1 };
            out.extend_from_slice(&(sign * left).to_le_bytes());
            out.extend_from_slice(&(sign * right).to_le_bytes());
        }
        out
    }

    /// ⛔ **No AAC decoder is compiled in** (the legal register's AAC flag,
    /// 2026-12-04: AAC-LC decoding sits in a patent pool, so the clean path
    /// was to leave it out). An `.m4a` still opens when it holds ALAC, the
    /// lossless codec in the same MP4 container; one that holds AAC is refused
    /// as a codec this build has not got.
    #[test]
    fn no_aac_decoder_is_compiled_in() {
        use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_ALAC};
        let codecs = symphonia::default::get_codecs();
        assert!(
            codecs.get_audio_decoder(CODEC_ID_AAC).is_none(),
            "an AAC decoder is registered: take `aac` out of symphonia's features"
        );
        assert!(
            codecs.get_audio_decoder(CODEC_ID_ALAC).is_some(),
            "ALAC must stay: it is how an .m4a still opens"
        );
    }

    /// `shared-v9`'s pure addition: the channels as they are, not the fold —
    /// the left and the right apart, at the file's own rate and length.
    #[test]
    fn the_stereo_door_keeps_the_channels_apart() {
        let audio = decode_stereo_within(stereo(48_000, 300, 16_384, -8_192), Some("wav"), 300)
            .expect("a stereo WAV decodes");
        assert_eq!(audio.sample_rate, 48_000);
        assert_eq!((audio.left.len(), audio.right.len()), (300, 300));
        assert!((audio.left[0] - 0.5).abs() < 1e-3, "{}", audio.left[0]);
        assert!((audio.right[0] + 0.25).abs() < 1e-3, "{}", audio.right[0]);
        // and the mono door still folds the same bytes as it always did
        let mono = decode(stereo(48_000, 300, 16_384, -8_192), Some("wav")).unwrap();
        assert!(
            (mono.samples[0] - 0.125).abs() < 1e-3,
            "{}",
            mono.samples[0]
        );
    }

    /// A mono file is its one channel on both sides.
    #[test]
    fn a_mono_file_is_the_same_on_both_sides() {
        let audio = decode_stereo_within(wav(44_100, 1, 128), Some("wav"), 300).unwrap();
        assert_eq!(audio.left, audio.right);
        assert_eq!(audio.left.len(), 128);
    }

    /// ⛔ The same reader, so the same refusals: silent, too long, not audio.
    #[test]
    fn the_stereo_door_refuses_what_the_mono_door_refuses() {
        assert_eq!(
            decode_stereo_within(stereo(44_100, 4_410, 0, 0), Some("wav"), 300).unwrap_err(),
            Refusal::Silent
        );
        assert!(matches!(
            decode_stereo_within(stereo(44_100, 88_200, 16_384, 16_384), Some("wav"), 1),
            Err(Refusal::TooLong { .. })
        ));
        assert!(matches!(
            decode_stereo_within(b"not audio".to_vec(), Some("wav"), 300),
            Err(Refusal::NotAudio(_))
        ));
    }

    #[test]
    fn the_facts_are_the_files_not_the_folds() {
        // shared-v3's pure addition: the loudest CHANNEL, not the mono average
        let bytes = stereo(44_100, 4_410, 16_384, 8_192);
        let (audio, facts) = decode_facts(bytes.clone(), Some("wav"), MAX_SECONDS).unwrap();
        assert_eq!(facts.channels, 2);
        assert_eq!(facts.bits, Some(16));
        assert!((facts.peak - 0.5).abs() < 1e-3, "peak {}", facts.peak);
        // a square: every sample of the left is ±0.5, of the right ±0.25
        let rms = ((0.5f64 * 0.5 + 0.25 * 0.25) / 2.0).sqrt() as f32;
        assert!((facts.rms - rms).abs() < 1e-3, "rms {}", facts.rms);
        let fold = audio.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(
            (fold - 0.375).abs() < 1e-3,
            "the mono buffer is the average, as before"
        );
        // ⛔ and the door the plugin already used hands back the same buffer
        assert_eq!(
            decode_within(bytes, Some("wav"), MAX_SECONDS)
                .unwrap()
                .samples,
            audio.samples
        );
    }

    #[test]
    fn the_facts_door_refuses_what_the_door_refuses() {
        assert_eq!(
            decode_facts(stereo(44_100, 4_410, 0, 0), Some("wav"), MAX_SECONDS).unwrap_err(),
            Refusal::Silent
        );
        assert!(matches!(
            decode_facts(b"not audio".to_vec(), Some("wav"), MAX_SECONDS).unwrap_err(),
            Refusal::NotAudio(_)
        ));
        // the bound the file met, at its own rate: two seconds against one
        assert_eq!(
            decode_facts(stereo(44_100, 88_200, 16_384, 16_384), Some("wav"), 1).unwrap_err(),
            Refusal::TooLong {
                seconds: 1,
                khz: 44
            }
        );
    }

    /// ⛔ The doors that existed before `shared-v3` say what they always said:
    /// the typed refusal's `Display` is their sentence, word for word.
    #[test]
    fn the_string_doors_still_say_their_sentences() {
        assert_eq!(
            decode(stereo(44_100, 4_410, 0, 0), Some("wav")).unwrap_err(),
            "that file is silent"
        );
        assert_eq!(
            decode_within(stereo(44_100, 88_200, 16_384, 16_384), Some("wav"), 1).unwrap_err(),
            "that sample is longer than 1 seconds at 44 kHz, which is as much audio as this reads"
        );
        assert!(decode(b"not audio".to_vec(), Some("wav"))
            .unwrap_err()
            .starts_with("that file is not audio this can read ("));
        let missing = std::path::Path::new("definitely/not/here.wav");
        assert!(read_file(missing)
            .unwrap_err()
            .starts_with("could not open that file: "));
        assert!(matches!(read_bounded(missing), Err(Refusal::Unopenable(_))));
    }

    /// A PCM WAV of `frames` frames at `rate`, `channels` wide, whose samples
    /// are a full-scale square so a decode can be checked for level as well as
    /// for length.
    fn wav(rate: u32, channels: u16, frames: usize) -> Vec<u8> {
        let data_len = frames * usize::from(channels) * 2;
        let mut out = Vec::with_capacity(44 + data_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        let block = u32::from(channels) * 2;
        out.extend_from_slice(&(rate * block).to_le_bytes());
        out.extend_from_slice(&(block as u16).to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for frame in 0..frames {
            let value = if frame % 2 == 0 { i16::MAX } else { i16::MIN };
            for _ in 0..channels {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn a_wav_decodes_to_mono_at_its_own_rate() {
        let decoded = decode(wav(44_100, 1, 128), Some("wav")).expect("a plain WAV must load");
        assert_eq!(decoded.sample_rate, 44_100);
        assert_eq!(decoded.samples.len(), 128);
        let peak = decoded
            .samples
            .iter()
            .fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(
            peak > 0.9,
            "full scale should survive the decode, got {peak}"
        );
    }

    #[test]
    fn stereo_is_downmixed_rather_than_played_at_double_speed() {
        // Interleaved frames read as mono play twice as fast and an octave up,
        // which sounds like a broken sample rather than a bug — the same
        // failure `kit::decode_wav` already guards, arriving through the other
        // reader.
        let decoded = decode(wav(48_000, 2, 64), Some("wav")).expect("stereo must load");
        assert_eq!(decoded.sample_rate, 48_000);
        assert_eq!(
            decoded.samples.len(),
            64,
            "two channels are still one frame"
        );
    }

    #[test]
    fn the_extension_is_a_hint_and_the_bytes_decide() {
        // ⛔ A producer renames files. A WAV called `.mp3` must still load, or
        // the feature fails on a file every DAW opens.
        let decoded = decode(wav(44_100, 1, 64), Some("mp3")).expect("the bytes are a WAV");
        assert_eq!(decoded.samples.len(), 64);

        // And with no hint at all, which is what a file with no extension gives.
        assert!(decode(wav(44_100, 1, 64), None).is_ok());
    }

    #[test]
    fn something_that_is_not_audio_is_refused_with_a_reason() {
        let err = decode(b"this is a text file, not a sample".to_vec(), Some("wav")).unwrap_err();
        assert!(err.contains("not audio"), "{err}");

        // Empty, which is what a zero-byte file gives.
        assert!(decode(Vec::new(), Some("wav")).is_err());
    }

    #[test]
    fn a_silent_file_is_reported_rather_than_loaded() {
        // ⛔ **The TASK-131A failure through a different door.** A pad that
        // loads "successfully" and plays nothing is indistinguishable from a
        // broken generator, and the producer is the only one who can tell
        // "I picked the wrong file" from "the plugin is broken".
        let mut silent = wav(44_100, 1, 64);
        let data_start = silent.len() - 128;
        silent[data_start..].fill(0);

        let err = decode(silent, Some("wav")).unwrap_err();
        assert!(err.contains("silent"), "{err}");
    }

    #[test]
    fn a_sample_longer_than_a_pad_holds_is_refused_rather_than_truncated() {
        // ⛔ **The bound is on the decoded audio, not on the file** — a
        // compressed format is a compression ratio, so file size says nothing
        // about how much audio comes out. Truncating instead would hand back a
        // pad that is quietly not the sample the producer picked.
        let frames = (MAX_SECONDS as usize + 1) * 8_000;
        let err = decode(wav(8_000, 1, frames), Some("wav")).unwrap_err();
        assert!(err.contains("longer than"), "{err}");

        // ...and one just inside the bound still loads, so the limit does not
        // bind on the thing the feature is for.
        let ok = decode(wav(8_000, 1, 8_000), Some("wav"));
        assert!(ok.is_ok(), "a one-second sample must load: {ok:?}");
    }

    /// ⛔ The bound is on what is read, not on what `stat` said: a device, or a
    /// file still growing after the size was checked, is read to the bound and
    /// refused — never to its end, inside somebody else's DAW.
    #[test]
    fn a_read_stops_at_the_bound_whatever_the_file_claims() {
        assert!(matches!(
            read_capped(std::io::repeat(0), 16),
            Err(Refusal::TooBig { .. })
        ));
        assert_eq!(read_capped(&[7u8; 16][..], 16).unwrap().len(), 16);
    }

    /// A device is not a file: refused, not read (`/dev/zero` never ends).
    #[cfg(unix)]
    #[test]
    fn a_device_is_refused_not_read() {
        assert!(read_bounded(std::path::Path::new("/dev/zero")).is_err());
    }

    /// The budget the door holds a decode to is the one it publishes: seconds
    /// at the file's rate, frames capped above `MEASURED_RATE`, and a file of
    /// exactly that many frames loads while one frame more is refused.
    #[test]
    fn the_published_budget_is_the_doors_own() {
        assert_eq!(frame_budget(300, 44_100), 300 * 44_100);
        assert_eq!(frame_budget(300, 96_000), 300 * 48_000);
        let budget = frame_budget(2, 8_000);
        assert!(decode(wav(8_000, 1, budget), Some("wav")).is_ok());
        let over = decode_facts(wav(8_000, 1, budget + 1), Some("wav"), 2).unwrap_err();
        assert!(
            matches!(over, Refusal::TooLong { seconds: 2, .. }),
            "{over:?}"
        );
    }

    #[test]
    fn a_rate_no_sampler_should_believe_is_refused() {
        let err = decode(wav(1_000, 1, 64), Some("wav")).unwrap_err();
        assert!(err.contains("sample rate"), "{err}");
    }

    #[test]
    fn a_missing_file_says_so_rather_than_panicking() {
        let err = decode_file(std::path::Path::new("./no-such-one-shot.wav")).unwrap_err();
        assert!(err.contains("could not open"), "{err}");
    }

    #[test]
    fn a_file_past_the_size_bound_is_refused_before_it_is_read() {
        // ⛔ The stat, not the read. Checking after reading is a check the
        // allocation has already happened for — which on a large enough file is
        // the host running out of memory rather than an error message.
        let dir = std::env::temp_dir().join("fmm-oneshot-size-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("huge.wav");
        let file = std::fs::File::create(&path).expect("the test file must be creatable");
        // Sparse where the filesystem allows it, so this costs no real disk.
        file.set_len(MAX_FILE_BYTES + 1)
            .expect("length must be set");
        drop(file);

        let err = decode_file(&path).unwrap_err();
        assert!(err.contains("MB"), "{err}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod nan_tests {
    use super::*;

    /// A float-PCM WAV whose data chunk mixes NaN with ordinary audio.
    fn float_wav_with_nan() -> Vec<u8> {
        let samples: [f32; 4] = [0.5, f32::NAN, -0.5, 0.25];
        let data_len = samples.len() * 4;
        let mut out = Vec::with_capacity(44 + data_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&44_100u32.to_le_bytes());
        out.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn a_file_carrying_nan_is_refused_rather_than_mixed_into_the_host() {
        // The guard here used to read a peak folded with `f32::max`, which is
        // documented to return the OTHER operand when one is NaN — so the fold
        // skipped every NaN, the peak came out finite, and the check could never
        // fire. The pad loaded and the sampler wrote NaN into the host's output
        // bus, which propagates through the DAW's whole signal path.
        let error = decode(float_wav_with_nan(), Some("wav"))
            .expect_err("a file carrying NaN must be refused");
        assert!(error.contains("not audio"), "{error}");
    }
}
