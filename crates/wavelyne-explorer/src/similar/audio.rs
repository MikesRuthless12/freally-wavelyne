//! ⛔⛔ **WHAT A SOUND IS, TO FIND SIMILAR** — the audio half of the print (TASK-484).
//!
//! A file is read **once per index version** into an [`AudioPrint`]: its hashes, its length
//! and format, and three small descriptions of its sound. A search compares prints, and never
//! decodes the library again — only the handful of survivors the waveform check confirms.
//!
//! - **The hashes (tier 1).** BLAKE3 of the file's bytes (*byte-identical*) and BLAKE3 of its
//!   **decoded audio** at its own rate (*the same audio, another file*: a 16-bit file saved
//!   again as 24-bit or float decodes to the very same numbers, so it hashes the same).
//! - **The envelope (tier 2).** The broadband loudness every [`HOP`] samples at [`RATE`], in
//!   [`ENVELOPE_STEP_DB`] steps: gain moves it up or down and nothing else, a trim moves it
//!   sideways, so a correlation at the right lag sees through both.
//! - **The landmarks (tier 3).** Pairs of spectral peaks, each hashed as *(its frequency, the
//!   other's, the time between)* and kept with the time it sits at: a copy of the sound,
//!   however loud, trimmed or padded, has the same pairs at a constant offset.
//! - **The ratio hashes (tier 3b).** Triplets of peaks hashed by the **intervals** between
//!   them (in quarter-tones) and the **ratio** of their gaps in time: a pitch shift slides
//!   every peak by the same interval and a time stretch scales every gap by the same factor,
//!   so neither changes the hash. The anchor's own pitch is kept, and the shift is read off
//!   where the votes pile up.
//! - **The profile.** The sound's average spectrum in quarter-tone bands (a log-frequency
//!   bank, so a pitch shift slides it along): what finds a pitched candidate among every sound
//!   of its length, and says by how far.
//! - **The shape.** The spectrogram itself in semitone bands, 23 ms a frame: what every
//!   candidate short of an identical file is confirmed on — the same sound pitched is this
//!   picture slid, stretched is it widened, varispeed is both; two sounds sharing only a pitch
//!   and a decay differ in it band by band.
//!
//! ⛔ **Bounded everywhere** ([`LONGEST_SECONDS`], [`MAX_ENVELOPE`], [`MAX_PEAKS`]): the file
//! is untrusted and the library is a hundred thousand of them.

use std::path::Path;

use super::fft::Spectrogram;

/// ⛔ **The rate every sound is analysed at.** A 48 kHz copy and a 44.1 kHz original are the
/// same sound; resampling both here is what makes their prints agree. ⚠ 22.05 kHz keeps the
/// band a hi-hat lives in and halves the work of 44.1.
pub const RATE: u32 = 22_050;

/// ⛔ **How much of a file is analysed.** A sample library is one-shots and loops; a two-hour
/// stem dropped in a folder is read for its first half-minute, never held whole.
pub const LONGEST_SECONDS: f64 = 30.0;

/// ⛔ **The envelope's and the landmarks' hop**, in samples at [`RATE`] — 5.8 ms. ⚠ The same
/// hop for both, so the landmarks' offset IS the envelope's lag.
pub const HOP: usize = 128;

/// The envelope's step, in dB: 256 steps cover 96 dB.
pub const ENVELOPE_STEP_DB: f32 = 0.375;

/// ⛔ The envelope frames kept — about 11.9 s. A longer file is compared on its opening.
pub const MAX_ENVELOPE: usize = 2_048;

/// ⛔ The most peaks a print keeps, for either kind of hash.
pub const MAX_PEAKS: usize = 600;

/// The landmarks' transform: 1024 points at [`RATE`], 21.5 Hz a bin.
const LANDMARK_SIZE: usize = 1_024;

/// ⚠ The highest landmark bin: 9 bits, so 511 (11 kHz at [`RATE`]).
const LANDMARK_TOP_BIN: usize = 511;

/// How far ahead a landmark's partner may sit, in hops (about 0.14 s).
const LANDMARK_ZONE: usize = 24;

/// How many partners each anchor is paired with.
const LANDMARK_FANOUT: usize = 3;

/// The pitch view's transform: 4096 points at [`RATE`], 5.4 Hz a bin — fine enough to tell a
/// semitone apart at 90 Hz, and a bass note's harmonics apart at its lowest.
const PITCH_SIZE: usize = 4_096;

/// The pitch view's hop, in samples (11.6 ms).
pub const PITCH_HOP: usize = 256;

/// ⛔ **The log-frequency axis** the profile, the shape and the ratio hashes are all on: from
/// 30 Hz — the lowest bass note a library holds, three semitones further down — upwards.
pub const LOWEST_HZ: f64 = 30.0;
/// The profile's steps an octave: quarter-tones.
pub const STEPS_PER_OCTAVE: f64 = 24.0;
/// How many quarter-tone steps the profile has: 30 Hz to 10.4 kHz.
pub const PROFILE_STEPS: usize = 203;

/// ⛔ **The shape's bands**: semitones, 30 Hz to 10.1 kHz.
pub const SHAPE_BANDS: usize = 102;
/// The shape's bands an octave.
pub const SHAPE_PER_OCTAVE: f64 = 12.0;
/// ⛔ The shape's hop, in samples at [`RATE`]: two pitch hops, 23.2 ms.
pub const SHAPE_HOP: usize = 2 * PITCH_HOP;
/// ⛔ The most frames a shape keeps: its first 1.49 s (a groove's first bar and a half).
pub const SHAPE_FRAMES: usize = 64;
/// ⛔ The profile's and the shape's step, in dB: 255 is the loudest band or cell, 0 is
/// 63.75 dB below it or quieter.
pub const LEVEL_STEP_DB: f32 = 0.25;

/// How far ahead a triplet's two targets may sit, in pitch hops (about 0.19 s).
const TRIPLET_ZONE: usize = 16;

/// The widest interval a triplet hashes: ±63 quarter-tones (two and a half octaves).
const TRIPLET_SPAN: i32 = 63;

/// How many triplets each anchor makes.
const TRIPLET_FANOUT: usize = 2;

/// ⛔ The quietest a sound may be and still be matched: −90 dBFS at its loudest.
const SILENT_DB: f32 = -90.0;

/// ⛔ **One landmark**: a hash of a pair of peaks, and the hop its first peak sits on.
///
/// ⚠ **Six bytes, not eight**: kept as bytes (big-endian, so they order as the numbers do) —
/// a library's index holds half a thousand of these a sound, and a `u32` beside a `u16` is
/// padded to eight (NFR-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Landmark {
    hash: [u8; 4],
    at: [u8; 2],
}

impl Landmark {
    /// A landmark of `hash` — `f_anchor (9 bits) · f_target (9 bits) · Δt (6 bits)` — at the
    /// anchor's hop.
    #[must_use]
    pub fn new(hash: u32, at: u16) -> Self {
        Self {
            hash: hash.to_be_bytes(),
            at: at.to_be_bytes(),
        }
    }

    /// Its hash.
    #[must_use]
    pub fn hash(self) -> u32 {
        u32::from_be_bytes(self.hash)
    }

    /// The anchor's hop.
    #[must_use]
    pub fn at(self) -> u16 {
        u16::from_be_bytes(self.at)
    }
}

/// ⛔ **One ratio hash**: a triplet's intervals and gap ratio, and its anchor's pitch and hop.
/// ⚠ Seven bytes, not eight, as a [`Landmark`] is six.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Triplet {
    hash: [u8; 4],
    pitch: u8,
    at: [u8; 2],
}

impl Triplet {
    /// A ratio hash — `Δf₁ (7 bits) · Δf₂ (7 bits) · gap ratio (3 bits)` — its anchor's place
    /// on the quarter-tone axis, and its anchor's pitch hop.
    #[must_use]
    pub fn new(hash: u32, pitch: u8, at: u16) -> Self {
        Self {
            hash: hash.to_be_bytes(),
            pitch,
            at: at.to_be_bytes(),
        }
    }

    /// Its hash.
    #[must_use]
    pub fn hash(self) -> u32 {
        u32::from_be_bytes(self.hash)
    }

    /// The anchor's place on the quarter-tone axis.
    #[must_use]
    pub fn pitch(self) -> u8 {
        self.pitch
    }

    /// The anchor's pitch hop.
    #[must_use]
    pub fn at(self) -> u16 {
        u16::from_be_bytes(self.at)
    }
}

/// ⛔⛔ **WHAT A SOUND IS**, to Find Similar — the descriptions [`analyse`] makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    /// The loudness every [`HOP`], in [`ENVELOPE_STEP_DB`] steps above −96 dBFS.
    pub envelope: Vec<u8>,
    /// The average spectrum on the quarter-tone axis ([`PROFILE_STEPS`]), in
    /// [`LEVEL_STEP_DB`] steps below its loudest step (255 is the loudest).
    pub profile: Vec<u8>,
    /// ⛔ **The shape**: the spectrogram on the semitone axis, [`SHAPE_BANDS`] a frame every
    /// [`SHAPE_HOP`] (at most [`SHAPE_FRAMES`]), in [`LEVEL_STEP_DB`] steps below its loudest
    /// cell — ⚠ **kept compact** ([`shape_cells`] reads it whole): each frame its first band
    /// above the floor, how many follow, and their levels, the floor either side left out.
    pub shape: Vec<u8>,
    /// The landmarks, in the order they were found.
    pub landmarks: Vec<Landmark>,
    /// The ratio hashes, in the order they were found.
    pub triplets: Vec<Triplet>,
}

/// ⛔ **Why a sound has no print.** ⚠ Each one is said in the panel, never swallowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unprinted {
    /// It could not be opened or decoded (not a WAVE, a format this build does not read,
    /// not a file on this machine).
    Unreadable,
    /// It holds no sound: −90 dBFS or quieter all the way through.
    Silent,
}

/// ⛔⛔ **A FILE'S PRINT** — everything a search needs to know about one sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioPrint {
    /// BLAKE3 of the file's bytes.
    pub file_hash: [u8; 32],
    /// BLAKE3 of its decoded audio, at its own rate, with the rate and the channel count.
    pub audio_hash: [u8; 32],
    /// How long it is, in seconds.
    pub seconds: f32,
    /// How many channels it has.
    pub channels: u16,
    /// The rate it was recorded at.
    pub rate: u32,
    /// The bits each sample is stored in, and whether they are floats.
    pub bits: u16,
    /// ⚠ Float samples.
    pub float: bool,
    /// The descriptions of its sound.
    pub analysis: Analysis,
}

/// ⛔ **A file is hashed whole only below this size**; a bigger one is hashed on its first
/// part, which still tells two copies apart from two different files almost always and
/// never reads a gigabyte to say so. ⚠ The print says which ([`AudioPrint::file_hash`] is
/// then the hash of the part).
pub const HASHED_BYTES: u64 = 256 * 1_024 * 1_024;

/// ⛔⛔ **READ A FILE'S PRINT**, and the signal it was analysed from (one channel at [`RATE`],
/// as [`decode_mono`] gives it) — kept, so a search's reference is not decoded a second time;
/// a scan drops it.
///
/// ⚠ Two reads of the same file, both streamed: one at its own rate for the decoded-audio
/// hash, one at [`RATE`] (bounded to [`LONGEST_SECONDS`]) for the descriptions. Nothing is
/// held but the analysed half-minute.
///
/// # Errors
/// [`Unprinted`] — why there is no print.
pub fn print_and_signal(path: &Path) -> Result<(AudioPrint, Vec<f32>), Unprinted> {
    // ⛔ The guard before anything touches the path (SEC-F1): a UNC path is never opened.
    if !crate::peaks::is_local_file(path) {
        return Err(Unprinted::Unreadable);
    }
    let file_hash = hash_file(path).ok_or(Unprinted::Unreadable)?;
    let (audio_hash, seconds, channels, rate, bits, float) = hash_audio(path)?;
    let mono = decode_mono(path, RATE, LONGEST_SECONDS)?;
    let analysis = analyse(&mono).ok_or(Unprinted::Silent)?;
    let print = AudioPrint {
        file_hash,
        audio_hash,
        seconds,
        channels,
        rate,
        bits,
        float,
        analysis,
    };
    Ok((print, mono))
}

/// BLAKE3 of a file's bytes, streamed (up to [`HASHED_BYTES`]).
fn hash_file(path: &Path) -> Option<[u8; 32]> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut limited = file.take(HASHED_BYTES);
    let mut buffer = vec![0_u8; 64 * 1_024];
    loop {
        let read = limited.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Some(*hasher.finalize().as_bytes())
}

/// The decoded audio's hash, length and format.
type Hashed = ([u8; 32], f32, u16, u32, u16, bool);

/// ⛔ **BLAKE3 of the decoded audio**: every sample as the `f32` the decoder gives, at the
/// file's own rate, interleaved, after the rate and the channel count.
fn hash_audio(path: &Path) -> Result<Hashed, Unprinted> {
    let mut source = crate::stream::Source::open(path).map_err(|_| Unprinted::Unreadable)?;
    let channels = source.channels();
    let rate = source.sample_rate();
    let (bits, float) = source.bits();
    let frames = source.frames();
    let mut hasher = blake3::Hasher::new();
    hasher.update(&rate.to_le_bytes());
    hasher.update(&channels.to_le_bytes());
    let per = usize::from(channels.max(1));
    let mut chunk = vec![0.0_f32; 8_192 * per];
    let mut bytes = Vec::with_capacity(chunk.len() * 4);
    let mut at = 0_u64;
    // ⚠ Bounded like the file hash: the same number of bytes of audio at most.
    let most = HASHED_BYTES / 4 / per as u64;
    while at < frames.min(most) {
        let read = source
            .read_at(at, &mut chunk)
            .map_err(|_| Unprinted::Unreadable)?;
        if read == 0 {
            break;
        }
        bytes.clear();
        for sample in &chunk[..read * per] {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        hasher.update(&bytes);
        at += read as u64;
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let seconds = if rate == 0 {
        0.0
    } else {
        (frames as f64 / f64::from(rate)) as f32
    };
    Ok((
        *hasher.finalize().as_bytes(),
        seconds,
        channels,
        rate,
        bits,
        float,
    ))
}

/// ⛔ **A file as one channel at `rate`**, at most `longest` seconds of it.
///
/// # Errors
/// [`Unprinted::Unreadable`] when it cannot be opened or read.
pub fn decode_mono(path: &Path, rate: u32, longest: f64) -> Result<Vec<f32>, Unprinted> {
    let mut source =
        crate::stream::Source::open_at(path, rate).map_err(|_| Unprinted::Unreadable)?;
    let channels = usize::from(source.channels().max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bound = (longest * f64::from(rate)) as u64;
    let frames = usize::try_from(source.frames_out().min(bound)).unwrap_or(0);
    let mut mono = Vec::with_capacity(frames);
    let mut chunk = vec![0.0_f32; 8_192 * channels];
    #[allow(clippy::cast_precision_loss)]
    let scale = 1.0 / channels as f32;
    while mono.len() < frames {
        let read = source
            .read_at(mono.len() as u64, &mut chunk)
            .map_err(|_| Unprinted::Unreadable)?;
        if read == 0 {
            break;
        }
        let take = read.min(frames - mono.len());
        for frame in chunk[..take * channels].chunks_exact(channels) {
            mono.push(frame.iter().sum::<f32>() * scale);
        }
    }
    Ok(mono)
}

/// ⛔⛔ **DESCRIBE A SOUND** — `mono` at [`RATE`]. `None` for silence.
#[must_use]
pub fn analyse(mono: &[f32]) -> Option<Analysis> {
    let signal = centred(mono);
    let loudest = signal.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
    if loudest <= 0.0 || 20.0 * loudest.log10() < SILENT_DB {
        return None;
    }
    let (profile, shape, triplets) = pitch_view(&signal);
    Some(Analysis {
        envelope: envelope_of(&signal),
        profile,
        shape,
        landmarks: landmarks_of(&signal),
        triplets,
    })
}

/// ⚠ **The DC removed**: a sound sitting on an offset is the same sound.
fn centred(mono: &[f32]) -> Vec<f32> {
    if mono.is_empty() {
        return Vec::new();
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = (mono.iter().map(|s| f64::from(*s)).sum::<f64>() / mono.len() as f64) as f32;
    mono.iter().map(|s| s - mean).collect()
}

/// ⛔ **The broadband envelope**: the RMS of each [`HOP`] in [`ENVELOPE_STEP_DB`] steps.
#[must_use]
pub fn envelope_of(signal: &[f32]) -> Vec<u8> {
    signal
        .chunks(HOP)
        .take(MAX_ENVELOPE)
        .map(|hop| {
            #[allow(clippy::cast_precision_loss)]
            let power = hop.iter().map(|s| s * s).sum::<f32>() / hop.len() as f32;
            let db = if power > 0.0 {
                10.0 * power.log10()
            } else {
                -96.0
            };
            step_of(db)
        })
        .collect()
}

/// A level in dBFS as an envelope step.
fn step_of(db: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = ((db + 96.0) / ENVELOPE_STEP_DB).round().clamp(0.0, 255.0) as u8;
    step
}

/// An envelope step back as dBFS.
#[must_use]
pub fn db_of(step: u8) -> f32 {
    f32::from(step) * ENVELOPE_STEP_DB - 96.0
}

/// ⛔ **The landmarks**: peaks of the 1024-point spectrum, paired forward and hashed.
///
/// ⚠ A peak is a bin louder than the two on each side of it, within 30 dB of its frame's
/// loudest and 60 dB of the file's, and only the three loudest of a frame are kept — so a
/// sustained partial is a peak on every hop and a decaying one-shot still has dozens.
#[must_use]
pub fn landmarks_of(signal: &[f32]) -> Vec<Landmark> {
    let spectrum = Spectrogram::of(signal, LANDMARK_SIZE, HOP);
    let peaks = pick_peaks(&spectrum, 1, LANDMARK_TOP_BIN, 3);
    let mut landmarks = Vec::new();
    // ⚠ How often each hash has been kept: three of one is enough to line a copy up.
    let mut kept: std::collections::HashMap<u32, u8> = std::collections::HashMap::new();
    for (index, anchor) in peaks.iter().enumerate() {
        let mut paired = 0;
        for target in &peaks[index + 1..] {
            if target.frame <= anchor.frame + 1 {
                continue;
            }
            if target.frame > anchor.frame + LANDMARK_ZONE {
                break;
            }
            // ⛔ **A partial's own continuation is not a landmark.** `(f, f, Δt)` is every sound
            // with energy in bin `f` — the first measurement found a gain copy of a kick matching
            // 1 of its 606 landmarks, because those were all such pairs and all too common to vote.
            if target.bin.abs_diff(anchor.bin) < 2 {
                continue;
            }
            let dt = target.frame - anchor.frame;
            let hash =
                (u32::from(anchor.bin) << 15) | (u32::from(target.bin) << 6) | (dt as u32 & 63);
            let count = kept.entry(hash).or_insert(0);
            if *count >= 3 {
                continue;
            }
            *count += 1;
            landmarks.push(Landmark::new(
                hash,
                u16::try_from(anchor.frame).unwrap_or(u16::MAX),
            ));
            paired += 1;
            if paired == LANDMARK_FANOUT {
                break;
            }
        }
    }
    landmarks
}

/// A spectral peak: its frame, its bin and how loud it is.
#[derive(Clone, Copy, Debug)]
struct Peak {
    frame: usize,
    bin: u16,
    db: f32,
}

/// ⛔ **The peaks of a spectrogram**, at most `per_frame` a frame and [`MAX_PEAKS`] in all
/// (the loudest kept), in time order.
fn pick_peaks(spectrum: &Spectrogram, low: usize, high: usize, per_frame: usize) -> Vec<Peak> {
    let loudest = spectrum.db.iter().copied().fold(f32::MIN, f32::max);
    let floor = loudest - 60.0;
    let mut peaks = Vec::new();
    let mut frame_peaks: Vec<Peak> = Vec::with_capacity(16);
    let high = high.min(spectrum.bins.saturating_sub(3));
    for frame in 0..spectrum.frames {
        let bins = spectrum.frame(frame);
        let frame_top = bins[low..=high.max(low)]
            .iter()
            .copied()
            .fold(f32::MIN, f32::max);
        let gate = floor.max(frame_top - 30.0);
        frame_peaks.clear();
        for bin in low.max(2)..=high {
            let value = bins[bin];
            if value < gate {
                continue;
            }
            if value > bins[bin - 1]
                && value >= bins[bin + 1]
                && value > bins[bin - 2]
                && value >= bins[bin + 2]
            {
                frame_peaks.push(Peak {
                    frame,
                    bin: u16::try_from(bin).unwrap_or(u16::MAX),
                    db: value,
                });
            }
        }
        frame_peaks.sort_by(|a, b| b.db.total_cmp(&a.db));
        frame_peaks.truncate(per_frame);
        frame_peaks.sort_by_key(|peak| peak.bin);
        peaks.extend_from_slice(&frame_peaks);
    }
    thin(peaks, spectrum.frames)
}

/// ⚠ **The loudest [`MAX_PEAKS`]**, put back in time order. A sound's budget grows with its
/// length (two a frame), so a long loop is not judged on its first second alone.
fn thin(mut peaks: Vec<Peak>, frames: usize) -> Vec<Peak> {
    let budget = (frames * 2).clamp(24, MAX_PEAKS);
    if peaks.len() > budget {
        peaks.sort_by(|a, b| b.db.total_cmp(&a.db));
        peaks.truncate(budget);
        peaks.sort_by(|a, b| a.frame.cmp(&b.frame).then(a.bin.cmp(&b.bin)));
    }
    peaks
}

/// ⛔⛔ **THE PITCH VIEW**: the profile, the shape and the ratio hashes, from one 4096-point
/// spectrogram.
fn pitch_view(signal: &[f32]) -> (Vec<u8>, Vec<u8>, Vec<Triplet>) {
    let (spectrum, power) = Spectrogram::with_power(signal, PITCH_SIZE, PITCH_HOP);
    #[allow(clippy::cast_precision_loss)]
    let bin_hz = f64::from(RATE) / PITCH_SIZE as f64;
    (
        profile_of(&power, spectrum.bins),
        shape_of(&power, spectrum.bins),
        triplets_of(&spectrum, bin_hz),
    )
}

/// ⛔⛔ **A LOG-FREQUENCY BANK** — the constant-Q-like view (Doppel § 8.1, T3b): bands spaced
/// evenly on a log axis from [`LOWEST_HZ`], so **a pitch shift is a translation** along them.
///
/// ▶ Each bin's power is spread evenly over the stretch of the log axis the bin covers, and
/// gathered into the bands with a Gaussian [`SMOOTH`] bands wide. ⚠ **Smooth, never sharp**: a
/// band that only reads the bins under it encodes where a narrow partial sits only in how two
/// bands share it, and no reading between bands slides that faithfully — a test tone at 330 Hz
/// 1.6 semitones up fitted best at 2 (and 3.6 dB off) on narrow triangles. A Gaussian partial
/// is a parabola in dB, which a cubic read between bands follows exactly. ⚠ Where bins are wider
/// than bands (below ~90 Hz) the spreading is what keeps a band between two bins from reading
/// nothing.
struct Bank {
    /// Per band: the first bin it reads, and its weights from there.
    rows: Vec<(usize, Vec<f32>)>,
}

/// ⛔ The bank's Gaussian, in bands.
const SMOOTH: f64 = 0.85;

impl Bank {
    fn new(bins: usize, bin_hz: f64, per_octave: f64, bands: usize) -> Self {
        // ⚠ Each bin's stretch of the axis, sampled this finely (points a band) to weigh it.
        const POINTS: f64 = 8.0;
        let place = |hz: f64| per_octave * (hz.max(1e-3) / LOWEST_HZ).log2();
        let reach = 3.0 * SMOOTH;
        #[allow(clippy::cast_precision_loss)]
        let stretches: Vec<(f64, f64)> = (0..bins)
            .map(|bin| {
                let hz = bin as f64 * bin_hz;
                (place(hz - 0.5 * bin_hz), place(hz + 0.5 * bin_hz))
            })
            .collect();
        let norm = 1.0 / (SMOOTH * (2.0 * std::f64::consts::PI).sqrt());
        let rows = (0..bands)
            .map(|band| {
                #[allow(clippy::cast_precision_loss)]
                let centre = band as f64;
                let mut first = usize::MAX;
                let mut weights = Vec::new();
                for (bin, &(low, high)) in stretches.iter().enumerate().skip(1) {
                    if high < centre - reach || low > centre + reach {
                        if first != usize::MAX && low > centre + reach {
                            break;
                        }
                        continue;
                    }
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let points = (((high - low) * POINTS).ceil() as usize).max(1);
                    #[allow(clippy::cast_precision_loss)]
                    let weight = (0..points)
                        .map(|k| {
                            let x = low + (high - low) * (k as f64 + 0.5) / points as f64;
                            let d = (x - centre) / SMOOTH;
                            (-0.5 * d * d).exp()
                        })
                        .sum::<f64>()
                        / points as f64;
                    if first == usize::MAX {
                        first = bin;
                    }
                    // ⚠ Kept in order from `first`: a bin between is a zero.
                    weights.resize(bin - first, 0.0);
                    #[allow(clippy::cast_possible_truncation)]
                    weights.push((weight * norm) as f32);
                }
                (first.min(bins), weights)
            })
            .collect();
        Self { rows }
    }

    /// One frame's power (`bins` values) summed into `bands`, added to what is there.
    fn add(&self, power: &[f32], bands: &mut [f64]) {
        for (slot, (first, weights)) in bands.iter_mut().zip(&self.rows) {
            let read = power.get(*first..).unwrap_or(&[]);
            *slot += weights
                .iter()
                .zip(read)
                .map(|(w, p)| f64::from(w * p))
                .sum::<f64>();
        }
    }
}

/// The profile's bank: quarter-tones.
fn profile_bank() -> &'static Bank {
    static BANK: std::sync::OnceLock<Bank> = std::sync::OnceLock::new();
    #[allow(clippy::cast_precision_loss)]
    BANK.get_or_init(|| {
        Bank::new(
            PITCH_SIZE / 2 + 1,
            f64::from(RATE) / PITCH_SIZE as f64,
            STEPS_PER_OCTAVE,
            PROFILE_STEPS,
        )
    })
}

/// The shape's bank: semitones.
fn shape_bank() -> &'static Bank {
    static BANK: std::sync::OnceLock<Bank> = std::sync::OnceLock::new();
    #[allow(clippy::cast_precision_loss)]
    BANK.get_or_init(|| {
        Bank::new(
            PITCH_SIZE / 2 + 1,
            f64::from(RATE) / PITCH_SIZE as f64,
            SHAPE_PER_OCTAVE,
            SHAPE_BANDS,
        )
    })
}

/// A frequency on the quarter-tone axis.
#[must_use]
pub fn step_of_hz(hz: f64) -> f64 {
    STEPS_PER_OCTAVE * (hz / LOWEST_HZ).log2()
}

/// ⛔ **The profile**: the power summed over every frame, in the quarter-tone bands.
fn profile_of(power: &[f32], bins: usize) -> Vec<u8> {
    let bank = profile_bank();
    let mut sum = vec![0.0_f64; PROFILE_STEPS];
    for frame in power.chunks_exact(bins.max(1)) {
        bank.add(frame, &mut sum);
    }
    levels(&sum)
}

/// ⛔⛔ **THE SHAPE** — the spectrogram in the semitone bands, two pitch hops a frame (their
/// power averaged), its first [`SHAPE_FRAMES`]. ▶ What a candidate is confirmed on: the same
/// sound moved in pitch is this picture slid up or down, stretched is it widened, and two
/// sounds that only share a pitch and a decay (two bass notes, two toms) differ in it cell by
/// cell, where a waveform correlation hears only their common fundamental.
fn shape_of(power: &[f32], bins: usize) -> Vec<u8> {
    let bank = shape_bank();
    let frames = power.len() / bins.max(1);
    let kept = frames.div_ceil(2).min(SHAPE_FRAMES);
    let mut cells = vec![0.0_f64; kept * SHAPE_BANDS];
    for (at, row) in cells.chunks_exact_mut(SHAPE_BANDS).enumerate() {
        let mut read = 0.0;
        for frame in [2 * at, 2 * at + 1] {
            if frame < frames {
                bank.add(&power[frame * bins..(frame + 1) * bins], row);
                read += 1.0;
            }
        }
        if read > 1.0 {
            for cell in row.iter_mut() {
                *cell /= read;
            }
        }
    }
    compact(&levels(&cells))
}

/// ⛔ **A shape kept compact**: each frame as `(first band, count, levels…)` — only the bands
/// above the floor. ▶ A decaying sound's late frames and a bass's empty top octaves are most of
/// a dense shape, and the index holds a hundred thousand of them (NFR-003).
fn compact(dense: &[u8]) -> Vec<u8> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let floor = 255 - (SHAPE_FLOOR_DB / LEVEL_STEP_DB) as u8;
    let mut out = Vec::with_capacity(dense.len() / 2);
    for row in dense.chunks_exact(SHAPE_BANDS) {
        let first = row.iter().position(|v| *v >= floor).unwrap_or(0);
        let end = row
            .iter()
            .rposition(|v| *v >= floor)
            .map_or(first, |at| at + 1);
        out.push(u8::try_from(first).unwrap_or(0));
        out.push(u8::try_from(end - first).unwrap_or(0));
        out.extend(
            row[first..end]
                .iter()
                .map(|v| if *v >= floor { *v } else { 0 }),
        );
    }
    out
}

/// ⛔ **The quietest a stored shape's cell is kept**, in dB below its loudest: 48. Quieter is
/// the floor. ⚠ Never compared as loud (those are within [`GATE_DB`]), and against a loud cell
/// of the other shape any level this low is equally far off.
pub const SHAPE_FLOOR_DB: f32 = 48.0;

/// ⛔ A shape's cell is compared when it is within this many dB of the shape's loudest.
pub const GATE_DB: f32 = 30.0;

/// ⛔⛔ **A SHAPE READ WHOLE** — `frames × SHAPE_BANDS` levels, row-major, from its compact form;
/// `None` for one that is not a shape this build wrote (a frame past its bands, too many frames).
#[must_use]
pub fn shape_cells(shape: &[u8]) -> Option<Vec<u8>> {
    let mut cells = Vec::with_capacity(SHAPE_BANDS * 32);
    let mut at = 0;
    while at < shape.len() {
        let first = usize::from(*shape.get(at)?);
        let count = usize::from(*shape.get(at + 1)?);
        let levels = shape.get(at + 2..at + 2 + count)?;
        if first + count > SHAPE_BANDS || cells.len() >= SHAPE_FRAMES * SHAPE_BANDS {
            return None;
        }
        let row = cells.len();
        cells.resize(row + SHAPE_BANDS, 0);
        cells[row + first..row + first + count].copy_from_slice(levels);
        at += 2 + count;
    }
    Some(cells)
}

/// ⛔ Powers as levels below the loudest, in [`LEVEL_STEP_DB`] steps (255 the loudest, 0 for
/// 63.75 dB below it or quieter).
fn levels(power: &[f64]) -> Vec<u8> {
    let top = power.iter().copied().fold(0.0_f64, f64::max);
    power
        .iter()
        .map(|p| {
            if top <= 0.0 || *p <= 0.0 {
                return 0;
            }
            let below = 10.0 * (p / top).log10();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let step = (255.0 + below / f64::from(LEVEL_STEP_DB))
                .round()
                .clamp(0.0, 255.0) as u8;
            step
        })
        .collect()
}

/// ⛔ **The ratio hashes**: per frame the four loudest peaks, each placed precisely on the
/// quarter-tone axis (a parabola through the peak bin and its neighbours), and each anchor's
/// next peaks made into triplets.
fn triplets_of(spectrum: &Spectrogram, bin_hz: f64) -> Vec<Triplet> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let top_bin =
        ((LOWEST_HZ * 2_f64.powf(PROFILE_STEPS as f64 / STEPS_PER_OCTAVE)) / bin_hz) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let low_bin = (LOWEST_HZ / bin_hz).ceil() as usize;
    let peaks = pick_peaks(spectrum, low_bin.max(2), top_bin, 4);
    // ⛔ Each peak on the quarter-tone axis, from its interpolated frequency.
    let placed: Vec<(usize, i32)> = peaks
        .iter()
        .filter_map(|peak| {
            let bins = spectrum.frame(peak.frame);
            let at = usize::from(peak.bin);
            let (left, mid, right) = (bins[at - 1], bins[at], bins[at + 1]);
            let bend = left - 2.0 * mid + right;
            let shift = if bend.abs() > f32::EPSILON {
                (0.5 * (left - right) / bend).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            #[allow(clippy::cast_precision_loss)]
            let hz = (at as f64 + f64::from(shift)) * bin_hz;
            let step = step_of_hz(hz);
            #[allow(clippy::cast_possible_truncation)]
            let rounded = step.round() as i32;
            (0..i32::try_from(PROFILE_STEPS).unwrap_or(i32::MAX))
                .contains(&rounded)
                .then_some((peak.frame, rounded))
        })
        .collect();
    let mut triplets = Vec::new();
    for (index, &(t_a, f_a)) in placed.iter().enumerate() {
        let mut made = 0;
        let ahead: Vec<(usize, i32)> = placed[index + 1..]
            .iter()
            .copied()
            .take_while(|(t, _)| *t <= t_a + TRIPLET_ZONE)
            .filter(|(_, f)| (f - f_a).abs() <= TRIPLET_SPAN && *f != f_a)
            .take(4)
            .collect();
        'pairs: for (b_at, &(t_b, f_b)) in ahead.iter().enumerate() {
            for &(t_c, f_c) in &ahead[b_at + 1..] {
                if f_c == f_b {
                    continue;
                }
                let span = t_c - t_a;
                let code = if span < 3 {
                    0
                } else {
                    #[allow(
                        clippy::cast_precision_loss,
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss
                    )]
                    let ratio = (6.0 * (t_b - t_a) as f64 / span as f64).round() as u32;
                    1 + ratio.min(6)
                };
                #[allow(clippy::cast_sign_loss)]
                let hash = (((f_b - f_a + TRIPLET_SPAN) as u32) << 10)
                    | (((f_c - f_a + TRIPLET_SPAN) as u32) << 3)
                    | code;
                triplets.push(Triplet::new(
                    hash,
                    u8::try_from(f_a).unwrap_or(u8::MAX),
                    u16::try_from(t_a).unwrap_or(u16::MAX),
                ));
                made += 1;
                if made == TRIPLET_FANOUT {
                    break 'pairs;
                }
            }
        }
    }
    triplets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, seconds: f64, decay: f64) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * f64::from(RATE)) as usize;
        (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / f64::from(RATE);
                let mut s = 0.0;
                for (k, amp) in [(1.0, 1.0), (2.0, 0.5), (3.0, 0.3)] {
                    s += amp * (std::f64::consts::TAU * hz * k * t).sin();
                }
                #[allow(clippy::cast_possible_truncation)]
                let out = (0.3 * s * (-t / decay).exp()) as f32;
                out
            })
            .collect()
    }

    #[test]
    fn silence_has_no_print() {
        assert!(analyse(&vec![0.0; 22_050]).is_none());
        assert!(
            analyse(&vec![1e-6; 22_050]).is_none(),
            "−120 dBFS is silence"
        );
    }

    #[test]
    fn a_louder_copy_has_the_same_landmarks_and_a_lifted_envelope() {
        let quiet = tone(220.0, 0.6, 0.2);
        let loud: Vec<f32> = quiet.iter().map(|s| s * 2.0).collect();
        let (a, b) = (analyse(&quiet).unwrap(), analyse(&loud).unwrap());
        assert_eq!(a.landmarks, b.landmarks, "gain moved the landmarks");
        let lift: Vec<f32> = a
            .envelope
            .iter()
            .zip(&b.envelope)
            .filter(|(x, _)| **x > 40)
            .map(|(x, y)| db_of(*y) - db_of(*x))
            .collect();
        assert!(!lift.is_empty());
        assert!(lift.iter().all(|d| (d - 6.02).abs() < 0.5), "{lift:?}");
    }

    #[test]
    fn a_pitched_copy_keeps_its_ratio_hashes() {
        // ⛔ +2 semitones is +4 quarter-tones: the same intervals, every anchor 4 steps up.
        let low = analyse(&tone(220.0, 0.6, 0.25)).unwrap();
        let high = analyse(&tone(220.0 * 2_f64.powf(2.0 / 12.0), 0.6, 0.25)).unwrap();
        let shared = low
            .triplets
            .iter()
            .filter(|a| {
                high.triplets.iter().any(|b| {
                    b.hash() == a.hash() && i32::from(b.pitch()) - i32::from(a.pitch()) == 4
                })
            })
            .count();
        assert!(!low.triplets.is_empty());
        assert!(
            shared * 2 >= low.triplets.len(),
            "{shared} of {} ratio hashes survived +2 semitones",
            low.triplets.len()
        );
    }

    #[test]
    fn a_pitch_shift_slides_the_shape_and_gain_leaves_it_alone() {
        // ⛔ +2 semitones is two bands up, every frame; twice as loud is the very same shape.
        let low = analyse(&tone(330.0, 0.6, 0.25)).unwrap();
        let high = analyse(&tone(330.0 * 2_f64.powf(2.0 / 12.0), 0.6, 0.25)).unwrap();
        let louder: Vec<f32> = tone(330.0, 0.6, 0.25).iter().map(|s| s * 2.0).collect();
        assert_eq!(
            analyse(&louder).unwrap().shape,
            low.shape,
            "gain moved the shape"
        );
        let (low, high) = (
            shape_cells(&low.shape).unwrap(),
            shape_cells(&high.shape).unwrap(),
        );
        assert_eq!(low.len() % SHAPE_BANDS, 0);
        let frames = low.len() / SHAPE_BANDS;
        assert!(frames >= 20, "{frames} frames for 0.6 s");
        let loudest = |shape: &[u8], frame: usize| {
            let row = &shape[frame * SHAPE_BANDS..(frame + 1) * SHAPE_BANDS];
            (0..SHAPE_BANDS).max_by_key(|&band| row[band]).unwrap()
        };
        for frame in [2, 8, 14] {
            assert_eq!(
                loudest(&high, frame),
                loudest(&low, frame) + 2,
                "frame {frame}"
            );
        }
    }

    #[test]
    fn a_compact_shape_reads_back_whole_and_a_bad_one_is_refused() {
        let mut dense = vec![0_u8; 3 * SHAPE_BANDS];
        dense[5] = 200;
        dense[9] = 170;
        dense[7] = 40; // ⚠ under the floor: kept as the floor
        dense[SHAPE_BANDS + SHAPE_BANDS - 1] = 255;
        let kept = compact(&dense);
        assert!(kept.len() < dense.len() / 4, "{} bytes kept", kept.len());
        dense[7] = 0;
        assert_eq!(shape_cells(&kept), Some(dense));
        assert_eq!(
            shape_cells(&[100, 10, 1, 2, 3]),
            None,
            "a frame past its bands"
        );
        assert_eq!(shape_cells(&[0, 4, 1]), None, "a frame cut short");
    }

    #[test]
    fn the_profile_peaks_where_the_sound_is() {
        let analysis = analyse(&tone(440.0, 0.5, 0.3)).unwrap();
        let loudest = analysis
            .profile
            .iter()
            .enumerate()
            .max_by_key(|(_, v)| **v)
            .map(|(at, _)| at)
            .unwrap();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let expected = step_of_hz(440.0).round() as usize;
        assert!(loudest.abs_diff(expected) <= 1, "{loudest} vs {expected}");
    }
}
