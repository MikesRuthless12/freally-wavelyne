//! ⛔ **The waveform peak cache** — TASK-047, *clips drawn from their own
//! content*.
//!
//! # Why a cache and not "read the file while drawing"
//!
//! A three-minute stereo take at 48 kHz is about 17 million frames. Drawing a
//! clip two hundred pixels wide means finding the loudest and quietest sample in
//! each of two hundred buckets — 17 million reads. At 60 fps, with forty clips
//! on screen, that is not a slow frame, it is a frozen application.
//!
//! ⚠ **And it must not happen on the audio thread or on the UI thread.** Build
//! Philosophy § 3: the audio thread allocates nothing, locks nothing and blocks
//! nothing, and a file read is all three. The UI thread is not allowed to block
//! either — a producer dragging a fader while a peak file is computed would feel
//! the disk.
//!
//! So the peaks are computed **once per source**, at a fixed resolution, and
//! cached beside the project. Drawing then means reading a few hundred bytes and
//! scaling them, which is what fits in a frame.
//!
//! # ⛔ The resolution is fixed, and the drawing scales
//!
//! ⚠ **One cache per source, not one per zoom level.** A cache keyed by zoom is
//! a cache that is recomputed every time somebody scrolls the wheel, which is
//! the opposite of what it is for. [`PEAK_FRAMES`] is small enough that a
//! fully zoomed-in clip still has more peaks than pixels, and combining
//! adjacent buckets to draw a zoomed-out clip is a max and a min over a handful
//! of bytes.
//!
//! # ⛔ A `.wav` is untrusted input
//!
//! `prd.md` § 2.7. Every length in the header is somebody else's number, and
//! nothing here allocates from one: the reader walks the file in a fixed
//! buffer, refuses a chunk that claims more bytes than the file holds, and
//! errors rather than panicking on every shape a corrupt file can take. That is
//! the bug Freally MIDI Master found in `nih-plug`, where an untrusted `u64`
//! reached `Vec::with_capacity` and turned a corrupt file into a process
//! **abort** that no host and no error handler can catch.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::ops::ControlFlow;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// ⛔ **How many frames one peak covers.**
///
/// ⚠ 512 frames is about 10.7 ms at 48 kHz, so a three-minute take becomes
/// roughly 34 000 peaks — 68 kB as a pair of bytes each. Small enough to hold
/// every source in a session in memory, fine enough that a clip zoomed in to one
/// bar across the whole window still has more peaks than it has pixels.
pub const PEAK_FRAMES: u32 = 512;

/// ⛔ **The most peaks one source may produce.**
///
/// ⚠ At [`PEAK_FRAMES`] this is about eleven hours of audio, which is well past
/// the two-hour project ceiling — so it is a bound against a hostile header
/// rather than a limit anybody reaches. Without it, a `.wav` declaring a
/// four-terabyte data chunk allocates until the process dies (HANDOFF trap 3).
pub const MAX_PEAKS: usize = 4_000_000;

/// How large a read buffer the scan uses, in frames.
///
/// ⚠ Fixed, and allocated once. Nothing here sizes an allocation from the file.
const SCAN_FRAMES: usize = 4_096;

/// ⛔ The widest frame the scan buffer will be sized for, in bytes.
///
/// ⚠ `channels` is a `u16` out of the file's `fmt ` chunk, so an untrusted file
/// can ask for a frame of a quarter of a megabyte and multiply the buffer by
/// it. This bounds the **allocation**, not what the file may contain: a wider
/// frame is still read, in more passes. 32 channels of 32-bit audio is 128
/// bytes, so nothing real comes near this.
pub(crate) const MAX_FRAME_BYTES: usize = 4_096;

/// ⛔ **The most channels a file may declare.**
///
/// ⛔ **A `fmt ` chunk's channel count is untrusted, and it sizes buffers.** A
/// header claiming 65 535 channels asked `Source::open_at` for a two-gigabyte
/// scratch — from a hundred-byte file with an empty `data` chunk, before a
/// single sample was read, and an allocation failure aborts the process however
/// the panic strategy is set. Found by the Phase Gate 5 security review.
///
/// ⚠ Sixty-four is far above anything real — a Dolby Atmos bed is sixteen — and
/// far below the number at which a count becomes a payload.
pub const MAX_CHANNELS: u16 = 64;

/// ⛔ **The drawn shape of one set of samples.**
///
/// Two bytes per bucket: the quietest and the loudest sample in it, mapped from
/// −1.0…1.0 onto 0…255. ⚠ **Bytes rather than floats** because this crosses the
/// seam as JSON: a thirty-four-thousand-peak source is 68 kB of small integers
/// rather than 800 kB of `-0.7071067811865476`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Peaks {
    /// How many frames each pair covers.
    pub frames_per_peak: u32,
    /// How many frames the source has.
    #[ts(type = "number")]
    pub frames: u64,
    /// How many channels it has. ⚠ The peaks are of the **mix** of them — a
    /// clip drawn in an arrangement two centimetres high has no room for two
    /// waveforms, and every DAW draws the sum.
    pub channels: u16,
    /// The rate the file is at.
    pub sample_rate: u32,
    /// The quietest sample in each bucket, as 0…255 over −1.0…1.0.
    #[ts(type = "number[]")]
    pub low: Vec<u8>,
    /// The loudest sample in each bucket.
    #[ts(type = "number[]")]
    pub high: Vec<u8>,
    /// ⛔ **Each bucket's loudness: the RMS of its samples**, as 0…255 over
    /// 0.0…1.0 — TASK-679I (the owner, 2026-11-16: *"the waveforms need to look
    /// ultra-realistic too though not just filled in lines"*). What the eye reads
    /// as a sound's weight, drawn inside the band between [`Self::low`] and
    /// [`Self::high`] (the fleet kit's waveform in depth). ⚠ Empty from a sender
    /// that never measured it (an older peer in a room): then no loudness is
    /// drawn, never one guessed from the extremes.
    #[serde(default)]
    #[ts(type = "number[]")]
    pub rms: Vec<u8>,
    /// ⚠ Whether the scan stopped at [`MAX_PEAKS`]. Said out loud rather than
    /// drawing a shorter waveform as if that were the whole file.
    pub truncated: bool,
    /// ⛔ **The content hash of the SAMPLE DATA**, not of the file.
    ///
    /// ⚠ **The data chunk rather than the whole file, deliberately.** Two files
    /// holding identical audio with different metadata — a different `LIST`
    /// chunk, a different `bext` — are the same take, and a room asking "does
    /// the other end already have this?" wants them to answer the same. Hashing
    /// the container would say no.
    ///
    /// ⚠ Empty when the scan stopped early: a hash of part of a file is a hash
    /// of a different file, and a wrong content address is worse than none.
    #[ts(type = "number[]")]
    pub sha256: Vec<u8>,
}

impl Peaks {
    /// How many buckets there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.low.len().min(self.high.len())
    }

    /// Whether there is nothing to draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Why a `.wav` could not be read.
///
/// ⛔ **Errors, never panics, never aborts** — whatever the bytes are.
#[derive(Debug)]
pub enum PeakError {
    /// The file could not be opened or read.
    Io(io::Error),
    /// It is not a RIFF/WAVE file at all.
    NotWave,
    /// It is a WAVE this build cannot decode — see [`Format`].
    Unsupported(String),
    /// A chunk claims more bytes than the file holds.
    ///
    /// ⚠ Its own variant rather than an `Io` error, because it is the shape a
    /// **hostile** file takes and it is worth being able to see that in a log.
    Truncated,
    /// ⛔ The path does not name a file on this machine.
    ///
    /// ⚠ A network path, a device path, or a relative one. See [`local_file`].
    NotLocal,
}

impl std::fmt::Display for PeakError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "that file could not be read: {error}"),
            Self::NotWave => write!(f, "that is not a WAVE file"),
            Self::Unsupported(what) => {
                write!(
                    f,
                    "that WAVE file is {what}, which Wavelyne does not read yet"
                )
            }
            Self::Truncated => write!(f, "that file ends before its own header says it should"),
            Self::NotLocal => write!(
                f,
                "that recording is not on this machine — open it from the file picker"
            ),
        }
    }
}

impl std::error::Error for PeakError {}

impl From<io::Error> for PeakError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// What the samples in a `.wav` actually are.
///
/// ⚠ The three shapes a producer's files are actually in. ⛔ Anything else is
/// named in the error rather than guessed at — a wrong guess draws a waveform
/// that is not the audio, which is worse than saying "not yet".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// 16-bit signed integers.
    Pcm16,
    /// 24-bit signed integers.
    Pcm24,
    /// ⛔ **32-bit signed integers** — CRAPP7. ⚠ Also the container a 24-bit
    /// recording from many interfaces arrives in: WAVE_FORMAT_EXTENSIBLE puts
    /// the valid bits at the TOP of the word, so the same `/ 2³¹` reads both.
    Pcm32,
    /// 32-bit floats — what Wavelyne's own takes are.
    Float32,
}

impl Format {
    /// How many bytes one sample of this shape takes on disk.
    pub(crate) const fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Pcm32 | Self::Float32 => 4,
        }
    }
}

/// What the `fmt ` chunk said.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec {
    pub(crate) format: Format,
    pub(crate) channels: u16,
    pub(crate) sample_rate: u32,
    /// Where the sample data begins, and how many bytes of it there are.
    pub(crate) data_at: u64,
    pub(crate) data_bytes: u64,
}

/// ⛔ **Refuses a path that is not a plain file on this machine.**
///
/// ⛔ **`AudioSource.path` is a bare string out of an untrusted `.wavelyne`.** The
/// manifest is hand-editable JSON with no signature, `Staged::check` validates
/// the source's id and name and never looks at its path, and SECURITY.md says a
/// `.wavelyne` "arrives by download, by message, from a collaborator". Opening one
/// draws its clips, and drawing an audio clip asks for its peaks — so until
/// this guard, **a hostile project file could name `\\attacker.example.com\share\a.wav`
/// and have Wavelyne open it the moment the file was opened, with no further
/// interaction.** On Windows the SMB redirector authenticates on its own, which
/// hands the attacker the producer's NetNTLMv2 challenge/response to crack
/// offline or relay. `\\host@SSL@443\DavWWWRoot\` does the same over WebDAV
/// where port 445 is closed.
///
/// ⚠ That is a **credential leak from opening a document**, and it also breaks
/// the product's plain promise that Wavelyne makes no network request.
///
/// ⛔ So: an absolute path, on a real drive, and nothing else. UNC
/// (`\\server\share`), the device namespace (`\\.\`, `\\?\`) and verbatim UNC
/// are all refused. ⚠ A relative path is refused too — it would resolve against
/// whatever the process's working directory happens to be, which is not a place
/// anybody chose.
///
/// ⚠ **This deliberately does not confine the path to the project's folder.** A
/// producer's sample library lives wherever they keep it, and a rule that broke
/// that would be worked around rather than obeyed. The property being defended
/// is "the bytes come from this machine", which is what makes the difference
/// between reading a file and making a request.
///
/// # Errors
/// [`PeakError::NotLocal`] for anything that is not a local absolute path.
pub(crate) fn local_file(path: &Path) -> Result<(), PeakError> {
    use std::path::{Component, Prefix};

    if !path.is_absolute() {
        return Err(PeakError::NotLocal);
    }
    // ⚠ `Component::Prefix` is only ever produced on Windows, so on every other
    // platform this loop finds nothing and the `is_absolute` check above is the
    // whole rule — which is correct there.
    for component in path.components() {
        if let Component::Prefix(prefix) = component {
            return match prefix.kind() {
                // A lettered drive, with or without the verbatim `\?\` form.
                Prefix::Disk(_) | Prefix::VerbatimDisk(_) => Ok(()),
                // ⛔ Everything else names something that is not a local file:
                // a share on another host, or a device.
                Prefix::UNC(_, _)
                | Prefix::VerbatimUNC(_, _)
                | Prefix::DeviceNS(_)
                | Prefix::Verbatim(_) => Err(PeakError::NotLocal),
            };
        }
    }
    Ok(())
}

/// ⛔⛔ **[`local_file`] as a yes or no, for callers outside this crate** — SEC-F1.
///
/// ⚠ **Ask this BEFORE any `canonicalize`, `metadata`, `exists` or open.** On
/// Windows each of those on `\\attacker\share\x.wav` is a network request the
/// SMB redirector authenticates on its own, so a check made afterwards is a
/// check made after the producer's NetNTLMv2 exchange has already left.
///
/// ⛔ It is the guard itself and not a copy of it: one rule for "is this a file
/// on this machine", in one place.
#[must_use]
pub fn is_local_file(path: &Path) -> bool {
    local_file(path).is_ok()
}

/// ⛔ **The extensions [`scan`] can actually decode.**
///
/// ⚠ **What the decoder handles, not what a producer owns**, and it lives here
/// because this is the one module that knows. ▶ `pack.rs`'s first draft listed
/// six formats a producer might have; `scan` refuses everything that is not
/// RIFF/WAVE, so a single `.mp3` in a pack made the whole fingerprint fail and
/// the badge stick on *"checking…"* for ever.
pub const DECODES: [&str; 2] = ["wav", "wave"];

/// ⛔⛔ **THE CONTENT HASH ALONE, WITHOUT DECODING A SINGLE SAMPLE.**
///
/// ⚠ **Byte-for-byte identical to [`Peaks::sha256`]**, and gated to stay that
/// way — it is the same SHA over the same frame-aligned reads of the same data
/// chunk. What it skips is everything [`scan`] does *around* that: the per-sample
/// float decode, the channel mix, the `is_finite` checks and two peak arrays of
/// up to four megabytes each, all of which a caller that only wants the hash
/// throws away.
///
/// ▶ It exists for TASK-106B/106C, where hashing is the whole job: a pack's
/// fingerprint reads every file in a folder, and `relink` hashes up to
/// `MAX_HASHED` candidates per missing sample. Decoding all of that to discard it
/// was roughly an order of magnitude more work than the question needed.
///
/// # Errors
/// The same refusals [`scan`] makes — it is not a WAVE, or not one this build
/// reads.
pub fn data_sha256(path: impl AsRef<Path>) -> Result<Option<[u8; 32]>, PeakError> {
    // ⛔ The same gate `scan` opens with, for the same reason: one of the callers
    // is handed a path out of a `.wavelyne` file. It is `open_wave`'s first line.
    let (mut reader, spec) = open_wave(path.as_ref())?;
    // ⛔ A truncated file has no hash, the same answer `scan` gives — hashing a
    // fragment would say two different files are the same.
    read_data(&mut reader, &spec, |_| ControlFlow::Continue(()))
}

/// ⛔ **Opens a `.wav` and reads its header** — the one door [`scan`],
/// [`data_sha256`] and `stream::Source` all come in by.
///
/// ⛔ [`local_file`] is the first thing it does, so no caller can open a file
/// the guard has not looked at.
///
/// # Errors
/// [`PeakError::NotLocal`] for a path that is not a local file, and every
/// refusal [`read_header`] makes.
pub(crate) fn open_wave(path: &Path) -> Result<(BufReader<File>, Spec), PeakError> {
    local_file(path)?;
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut reader = BufReader::new(file);
    let spec = read_header(&mut reader, length)?;
    Ok((reader, spec))
}

/// ⛔ **Reads the whole data chunk in frame-aligned pieces, hashing every
/// byte**, and hands each piece to `each`.
///
/// ⚠ **The one loop both [`scan`] and [`data_sha256`] hash through**, which is
/// what keeps the two byte-for-byte identical.
///
/// Returns the hash of the data chunk, or `None` when the file ended early or
/// `each` stopped the read — a hash of part of a file is a hash of a different
/// file, and a wrong content address is worse than none.
///
/// # Errors
/// [`PeakError::Io`] if the seek or a read fails for any reason but the file
/// ending.
fn read_data(
    reader: &mut BufReader<File>,
    spec: &Spec,
    mut each: impl FnMut(&[u8]) -> ControlFlow<()>,
) -> Result<Option<[u8; 32]>, PeakError> {
    reader.seek(SeekFrom::Start(spec.data_at))?;
    let bytes_per_frame = spec.format.bytes_per_sample() * u64::from(spec.channels.max(1));
    // ⚠ Allocated once, and **bounded** rather than merely "from a constant" —
    // which the comment here used to claim while `bytes_per_frame` came
    // straight out of the file's `fmt ` chunk. A `channels` of 65 535 and a
    // 32-bit format made this `4096 × 65535 × 4` ≈ **1.07 GB from a header
    // field**, in a file the producer only opened. ⛔ SECURITY.md's promise is
    // that no length in an untrusted file reaches an allocator, and this was
    // the one place it did. Found by the Phase Gate 4 security review.
    //
    // ⚠ The clamp costs nothing real: a frame wider than this is not audio
    // anybody records, and the loop simply reads more, smaller chunks.
    let frame_bytes = (bytes_per_frame as usize).clamp(1, MAX_FRAME_BYTES);
    let mut buffer = vec![0_u8; SCAN_FRAMES * frame_bytes];

    let mut remaining = spec.data_bytes;
    let mut hasher = Sha256::new();
    while remaining > 0 {
        let wanted = remaining.min(buffer.len() as u64) as usize;
        // ⚠ Aligned to whole frames, so a chunk that ends mid-frame does not
        // slide every later sample by a byte and draw noise — and so both
        // callers hash the same byte count on a data chunk that ends mid-frame.
        let wanted = wanted - (wanted % bytes_per_frame as usize);
        if wanted == 0 {
            break;
        }
        let slice = &mut buffer[..wanted];
        match reader.read_exact(slice) {
            Ok(()) => {}
            // ⛔ A file that ends early is not a panic and not a refusal. What
            // was read so far has been handed on; there is no hash.
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        remaining -= wanted as u64;
        // ⚠ Over the bytes as they came off the disk, so the hash does not
        // depend on how this build happens to decode them.
        hasher.update(&*slice);
        if each(slice).is_break() {
            return Ok(None);
        }
    }

    Ok(Some(hasher.finalize().into()))
}

/// ⛔⛔ **THE ONE RULE SAMPLES ARE FOLDED INTO PEAKS BY** — TASK-900 (the owner,
/// 2026-11-16: *"ensure that when you record a vocal take, that it shows the
/// waveform as it is recording it, not waiting until after the vocal take is
/// done"*).
///
/// ▶ [`scan`] folded a finished file, and a take still being written had no
/// shape at all until it was one: the arrangement drew a level borrowed from
/// the track's meter, which is silence unless the track monitors its input. So
/// the fold is a thing of its own: `scan` pushes a file's frames through it,
/// and the take's writer pushes each frame as it is written — the same buckets
/// ([`PEAK_FRAMES`]), the same bytes, so the finished clip's waveform is the
/// one that was drawn while it was sung.
///
/// ⚠ One frame at a time, already mixed to one value (the mean of its
/// channels). Never more than [`MAX_PEAKS`] pairs.
#[derive(Clone, Debug)]
pub struct Fold {
    low: Vec<u8>,
    high: Vec<u8>,
    rms: Vec<u8>,
    /// The bucket still filling: how many frames it holds, their extremes, and
    /// the sum of their squares (its loudness).
    bucket_frames: u32,
    bucket_low: f32,
    bucket_high: f32,
    bucket_squares: f64,
    /// Every frame taken.
    frames: u64,
}

/// ⛔ **What a fold answers**: each bucket's quietest and loudest sample and its
/// loudness, from where it was asked, the bucket still filling as the last of each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slices {
    /// The quietest sample in each bucket, as 0…255 over −1.0…1.0.
    pub low: Vec<u8>,
    /// The loudest sample in each bucket.
    pub high: Vec<u8>,
    /// Each bucket's RMS, as 0…255 over 0.0…1.0.
    pub rms: Vec<u8>,
}

impl Default for Fold {
    fn default() -> Self {
        Self::new()
    }
}

impl Fold {
    /// A fold that has taken nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            low: Vec::new(),
            high: Vec::new(),
            rms: Vec::new(),
            bucket_frames: 0,
            bucket_low: f32::MAX,
            bucket_high: f32::MIN,
            bucket_squares: 0.0,
            frames: 0,
        }
    }

    /// ⛔ **One frame's mix.** Answers `false` once it holds [`MAX_PEAKS`]
    /// pairs: nothing more is taken, and a caller reading a file stops there.
    pub fn push(&mut self, mixed: f32) -> bool {
        if self.low.len() >= MAX_PEAKS {
            return false;
        }
        // ⛔ **A non-finite sample is not a peak.** `f32::min` and `f32::max`
        // both *ignore* a `NaN` operand, so an all-`NaN` file would leave the
        // accumulators at their sentinels and draw as a full-height block — the
        // loudest thing in the session, from a corrupt file. Reading it as
        // silence is the honest answer.
        let mixed = if mixed.is_finite() { mixed } else { 0.0 };
        self.bucket_low = self.bucket_low.min(mixed);
        self.bucket_high = self.bucket_high.max(mixed);
        // ⚠ The square of the sample as it is drawn: past full scale it is held
        // there, as the extremes are.
        let held = f64::from(mixed.clamp(-1.0, 1.0));
        self.bucket_squares += held * held;
        self.bucket_frames += 1;
        self.frames += 1;
        if self.bucket_frames >= PEAK_FRAMES {
            self.low.push(encode(self.bucket_low));
            self.high.push(encode(self.bucket_high));
            self.rms.push(self.bucket_loudness());
            self.bucket_frames = 0;
            self.bucket_low = f32::MAX;
            self.bucket_high = f32::MIN;
            self.bucket_squares = 0.0;
        }
        self.low.len() < MAX_PEAKS
    }

    /// How many frames it has taken.
    #[must_use]
    pub const fn frames(&self) -> u64 {
        self.frames
    }

    /// ⛔ **How many pairs are finished** — whole buckets, which will never
    /// change again. ⚠ The bucket still filling is not one of them: see
    /// [`Self::since`].
    #[must_use]
    pub fn closed(&self) -> usize {
        self.low.len()
    }

    /// ⛔ **The buckets from `from` on, the one still filling as the last** —
    /// the tail [`scan`] draws for a file that ends inside a bucket, so a take
    /// shorter than one bucket is still a shape. ⚠ That last one is provisional:
    /// a reader keeps the [`Self::closed`] ones and asks again from there.
    #[must_use]
    pub fn since(&self, from: usize) -> Slices {
        let from = from.min(self.low.len());
        let mut slices = Slices {
            low: self.low[from..].to_vec(),
            high: self.high[from..].to_vec(),
            rms: self.rms[from..].to_vec(),
        };
        if self.bucket_frames > 0 && self.low.len() < MAX_PEAKS {
            slices.low.push(encode(self.bucket_low));
            slices.high.push(encode(self.bucket_high));
            slices.rms.push(self.bucket_loudness());
        }
        slices
    }

    /// The bucket still filling's loudness: the root of its squares' mean.
    fn bucket_loudness(&self) -> u8 {
        if self.bucket_frames == 0 {
            return 0;
        }
        encode_loudness((self.bucket_squares / f64::from(self.bucket_frames)).sqrt())
    }
}

/// ⛔ **Reads a `.wav` and computes its drawn shape.**
///
/// ⚠ **Never call this on the UI thread or on the audio thread.** It reads a
/// whole file. The seam runs it on a worker and hands back the result.
///
/// # Errors
/// See [`PeakError`]. Every shape a corrupt or hostile file can take is one of
/// them, and none of them is a panic.
pub fn scan(path: impl AsRef<Path>) -> Result<Peaks, PeakError> {
    // ⛔ **The gate is here, not in the caller.** Both callers reach this
    // function and one of them is handed a path out of a `.wavelyne` file —
    // `open_wave` runs `local_file` before anything is opened.
    let (mut reader, spec) = open_wave(path.as_ref())?;

    let bytes_per_sample = spec.format.bytes_per_sample();
    let channels = u64::from(spec.channels.max(1));
    let bytes_per_frame = bytes_per_sample * channels;
    let frames = spec.data_bytes / bytes_per_frame;

    // ⛔ TASK-900: folded by the one rule a take being written is folded by.
    let mut fold = Fold::new();

    // ⛔ A file that ends early is not a panic and not a refusal: the peaks
    // computed so far are the shape of the audio that is there, and the read
    // hands back no hash.
    let hash = read_data(&mut reader, &spec, |slice| {
        for frame in slice.chunks_exact(bytes_per_frame as usize) {
            let mut sum = 0.0_f32;
            for sample in frame.chunks_exact(bytes_per_sample as usize) {
                sum += decode(spec.format, sample);
            }
            // ⚠ The mix, scaled by the channel count so a stereo file does not
            // draw at twice the height of the same audio in mono.
            if !fold.push(sum / channels as f32) {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    })?;
    // ⚠ No hash is exactly "the read stopped early": the file ended, or the
    // scan reached [`MAX_PEAKS`].
    let truncated = hash.is_none();

    // ⚠ With the tail. Without it the last fraction of a bucket is dropped, and
    // a clip shorter than one bucket draws as nothing at all.
    let Slices { low, high, rms } = fold.since(0);

    Ok(Peaks {
        frames_per_peak: PEAK_FRAMES,
        frames,
        channels: spec.channels,
        sample_rate: spec.sample_rate,
        low,
        high,
        rms,
        truncated,
        // ⛔ Only when the whole of the data was read. See the field.
        sha256: hash.map(|hash| hash.to_vec()).unwrap_or_default(),
    })
}

/// Maps −1.0…1.0 onto 0…255, clamping whatever the file held.
///
/// ⚠ **Clamped rather than wrapped.** A `.wav` can hold samples past full scale
/// — a normalised master often does — and wrapping would draw the loudest part
/// of somebody's track as silence.
///
/// ⚠ The sentinels a bucket starts at are non-finite in effect (`f32::MAX` and
/// `f32::MIN`), so a bucket that saw no frame at all draws as the middle rather
/// than as a full-height block.
fn encode(value: f32) -> u8 {
    if !value.is_finite() || value == f32::MAX || value == f32::MIN {
        return 128;
    }
    let clamped = value.clamp(-1.0, 1.0);
    ((clamped + 1.0) * 127.5).round().clamp(0.0, 255.0) as u8
}

/// The other direction, for a caller that wants the value back.
#[must_use]
pub fn decode_peak(byte: u8) -> f32 {
    f32::from(byte) / 127.5 - 1.0
}

/// A loudness (an RMS, 0.0…1.0) as 0…255. ⚠ Silence is 0 here, not the middle:
/// a loudness has no sign.
fn encode_loudness(value: f64) -> u8 {
    if !value.is_finite() {
        return 0;
    }
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The other direction: a bucket's loudness, 0.0…1.0.
#[must_use]
pub fn decode_loudness(byte: u8) -> f32 {
    f32::from(byte) / 255.0
}

/// One sample, whatever shape it was stored in.
pub(crate) fn decode(format: Format, bytes: &[u8]) -> f32 {
    match format {
        Format::Pcm16 => {
            let raw = i16::from_le_bytes([bytes[0], bytes[1]]);
            f32::from(raw) / 32_768.0
        }
        Format::Pcm24 => {
            // ⚠ Sign-extended by hand: there is no `i24`.
            let raw =
                i32::from(bytes[2]) << 24 | i32::from(bytes[1]) << 16 | i32::from(bytes[0]) << 8;
            (raw >> 8) as f32 / 8_388_608.0
        }
        Format::Pcm32 => {
            let raw = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            // ⚠ Through `f64`: an `f32` cannot hold every 32-bit integer, and
            // the rounding is the division's rather than the conversion's.
            #[allow(clippy::cast_possible_truncation)]
            {
                (f64::from(raw) / 2_147_483_648.0) as f32
            }
        }
        Format::Float32 => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
    }
}

/// Walks the RIFF chunks and finds the format and the data.
///
/// ⛔ Every length is checked against the file's real size before it is used.
pub(crate) fn read_header(reader: &mut BufReader<File>, length: u64) -> Result<Spec, PeakError> {
    let mut riff = [0_u8; 12];
    reader
        .read_exact(&mut riff)
        .map_err(|_| PeakError::NotWave)?;
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return Err(PeakError::NotWave);
    }

    let mut format: Option<(Format, u16, u32)> = None;
    let mut at = 12_u64;

    // ⚠ Bounded by the file's own size rather than by "until the data chunk".
    // A file whose chunk headers loop would otherwise spin here for ever.
    while at + 8 <= length {
        reader.seek(SeekFrom::Start(at))?;
        let mut header = [0_u8; 8];
        if reader.read_exact(&mut header).is_err() {
            break;
        }
        let id = [header[0], header[1], header[2], header[3]];
        let size = u64::from(u32::from_le_bytes([
            header[4], header[5], header[6], header[7],
        ]));
        let body = at + 8;
        // ⛔ The chunk claims more than the file holds.
        if body + size > length {
            // ⚠ A `data` chunk whose length runs past the end is the common
            // shape of a take that was interrupted, and the audio that IS there
            // is still worth drawing — so it is clamped rather than refused.
            if &id == b"data" {
                if let Some((format, channels, rate)) = format {
                    return Ok(Spec {
                        format,
                        channels,
                        sample_rate: rate,
                        data_at: body,
                        data_bytes: length.saturating_sub(body),
                    });
                }
            }
            return Err(PeakError::Truncated);
        }

        if &id == b"fmt " {
            format = Some(read_fmt(reader, size)?);
        } else if &id == b"data" {
            let Some((format, channels, rate)) = format else {
                // ⛔ Data before format. Refused rather than guessed at.
                return Err(PeakError::Unsupported(
                    "missing its format chunk".to_owned(),
                ));
            };
            return Ok(Spec {
                format,
                channels,
                sample_rate: rate,
                data_at: body,
                data_bytes: size,
            });
        }

        // ⚠ RIFF chunks are word-aligned, so an odd-sized body carries a pad
        // byte the next header does not start until after.
        //
        // ⛔ **The loop cannot fail to advance, and the guard that used to say
        // so was skipping two bytes.** `body` is already `at + 8` — every
        // iteration moves the cursor past a whole chunk header whatever `size`
        // is — so a zero-size chunk advances by eight, not by nothing. The old
        // `at.max(body + 2)` therefore landed **two bytes inside** the following
        // header, and any legal `.wav` carrying an empty `LIST`, `fact` or
        // `PAD ` chunk before `fmt ` was rejected as truncated: no waveform
        // drawn, and `stream::Source` refusing the same file so the clip played
        // silence. Found by the Phase Gate review.
        at = body + size + (size % 2);
    }
    Err(PeakError::NotWave)
}

/// ⛔ **The fixed tail every `KSDATAFORMAT_SUBTYPE_*` GUID for a WAVE format
/// code shares** — `{XXXXXXXX-0000-0010-8000-00AA00389B71}`, bytes 4..16 as
/// they sit in the file.
const SUBTYPE_TAIL: [u8; 12] = [
    0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

/// The WAVE format code a SubFormat GUID names — 1 for
/// `KSDATAFORMAT_SUBTYPE_PCM`, 3 for `_IEEE_FLOAT` — or `None` for any GUID
/// that is not one of those two, byte for byte.
fn sub_format_code(guid: &[u8]) -> Option<u16> {
    if guid.len() != 16 || guid[4..] != SUBTYPE_TAIL {
        return None;
    }
    match u32::from_le_bytes([guid[0], guid[1], guid[2], guid[3]]) {
        1 => Some(1),
        3 => Some(3),
        _ => None,
    }
}

/// Reads the `fmt ` chunk.
fn read_fmt(reader: &mut BufReader<File>, size: u64) -> Result<(Format, u16, u32), PeakError> {
    if size < 16 {
        return Err(PeakError::Unsupported("missing its format".to_owned()));
    }
    let mut fmt = [0_u8; 16];
    reader.read_exact(&mut fmt)?;
    let tag = u16::from_le_bytes([fmt[0], fmt[1]]);
    let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
    let sample_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
    let bits = u16::from_le_bytes([fmt[14], fmt[15]]);

    // ⛔⛔ CRAPP7 — **`0xFFFE` IS WAVE_FORMAT_EXTENSIBLE, AND ITS REAL FORMAT IS
    // IN THE SUBFORMAT GUID.** ▶ The old note said the depth was enough and a
    // wrong guess "would only ever be a float file read as integers". ⛔ The
    // guess went the other way: every 32-bit extensible file was read as FLOAT,
    // so an int32 export — and the 24-in-32 container many interfaces record
    // into — decoded its integers' bit patterns as floats and drew, and PLAYED
    // (`stream::Source` shares this reader), full-scale noise.
    //
    // ⛔⛔ Review of 2026-09-25 (item 8) — **THE WHOLE SUBFORMAT GUID, AND AN
    // EXTENSION THAT SAYS IT HOLDS ONE.** The code was read from the GUID's
    // first two bytes alone, so any GUID beginning `01 00` decoded as PCM — the
    // Ambisonic B-format one does, and so does a header whose other fourteen
    // bytes are garbage — and a `cbSize` of zero, which says there is no
    // extension at all, was read as though there were. ⚠ Only
    // KSDATAFORMAT_SUBTYPE_PCM and _IEEE_FLOAT, byte for byte; anything else is
    // refused by name rather than guessed at.
    let tag = if tag == 0xFFFE {
        if size < 40 {
            return Err(PeakError::Unsupported(
                "an extensible format with no sub-format".to_owned(),
            ));
        }
        let mut extension = [0_u8; 24];
        reader.read_exact(&mut extension)?;
        // cbSize(2) validBits(2) channelMask(4) SubFormat GUID(16).
        let extension_size = u16::from_le_bytes([extension[0], extension[1]]);
        if extension_size < 22 {
            return Err(PeakError::Unsupported(format!(
                "an extensible format whose extension is {extension_size} bytes, not 22"
            )));
        }
        let valid = u16::from_le_bytes([extension[2], extension[3]]);
        // ⚠ Valid bits above the container are a header that is lying; valid
        // bits below it are left-justified in the word, which the container's
        // own decode already reads at the right level.
        if valid > bits {
            return Err(PeakError::Unsupported(format!(
                "{valid} valid bits in a {bits}-bit container"
            )));
        }
        sub_format_code(&extension[8..24]).ok_or_else(|| {
            PeakError::Unsupported("an extensible sub-format other than PCM or float".to_owned())
        })?
    } else {
        tag
    };
    let format = match (tag, bits) {
        (1, 16) => Format::Pcm16,
        (1, 24) => Format::Pcm24,
        (1, 32) => Format::Pcm32,
        (3, 32) => Format::Float32,
        (tag, bits) => {
            return Err(PeakError::Unsupported(format!(
                "format {tag} at {bits} bits"
            )))
        }
    };
    if channels == 0 || sample_rate == 0 {
        return Err(PeakError::Unsupported(
            "declaring no channels or no sample rate".to_owned(),
        ));
    }
    // ⛔ **And a count that is not a real file** — see `MAX_CHANNELS`. This is
    // the one place a channel count enters the product, so it is the one place
    // that has to bound it.
    if channels > MAX_CHANNELS {
        return Err(PeakError::Unsupported(format!(
            "declaring {channels} channels; {MAX_CHANNELS} is the most Wavelyne reads"
        )));
    }
    Ok((format, channels, sample_rate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Writes a float `.wav` the way `wavelyne_audio::wav` does.
    fn write_wav(path: &Path, channels: u16, rate: u32, samples: &[f32]) {
        let data_bytes = (samples.len() * 4) as u32;
        let mut file = File::create(path).unwrap();
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16_u32.to_le_bytes());
        header.extend_from_slice(&3_u16.to_le_bytes());
        header.extend_from_slice(&channels.to_le_bytes());
        header.extend_from_slice(&rate.to_le_bytes());
        header.extend_from_slice(&(rate * u32::from(channels) * 4).to_le_bytes());
        header.extend_from_slice(&(channels * 4).to_le_bytes());
        header.extend_from_slice(&32_u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&data_bytes.to_le_bytes());
        file.write_all(&header).unwrap();
        for sample in samples {
            file.write_all(&sample.to_le_bytes()).unwrap();
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("wavelyne-peaks-tests");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    /// ⛔⛔ TASK-900: **a take folded as it is written is the file's own scan** — the same
    /// pairs, byte for byte, so the finished clip's waveform is the one drawn while it was
    /// sung. A ramp with a burst in it, a bucket and a half long, so the tail counts.
    #[test]
    fn frames_folded_one_at_a_time_are_the_scan_of_their_file() {
        let path = temp("fold-is-scan");
        let frames = PEAK_FRAMES as usize * 3 + PEAK_FRAMES as usize / 2;
        let samples: Vec<f32> = (0..frames)
            .map(|at| {
                let ramp = at as f32 / frames as f32 - 0.5;
                if at % 700 < 40 {
                    0.9
                } else {
                    ramp
                }
            })
            .collect();
        write_wav(&path, 1, 48_000, &samples);
        let scanned = scan(&path).expect("scans");
        let mut fold = Fold::new();
        for sample in &samples {
            assert!(fold.push(*sample));
        }
        assert_eq!(fold.frames(), frames as u64);
        assert_eq!(fold.closed(), 3, "three whole buckets are finished");
        let slices = fold.since(0);
        assert_eq!(
            slices.low, scanned.low,
            "⛔ the live fold and the scan part"
        );
        assert_eq!(slices.high, scanned.high);
        assert_eq!(slices.rms, scanned.rms, "⛔ and so does the loudness");
        assert_eq!(slices.low.len(), 4, "and the half bucket is its tail");
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ The bucket still filling is the last pair, and it is provisional: asked again from
    /// the finished ones, a reader gets it as it now stands and whatever closed since.
    #[test]
    fn a_fold_answers_from_where_it_is_asked_with_the_open_bucket_last() {
        let mut fold = Fold::new();
        let pairs = |slices: Slices| (slices.low, slices.high);
        assert_eq!(
            fold.since(0),
            Slices::default(),
            "nothing taken, nothing drawn"
        );
        for _ in 0..10 {
            fold.push(0.25);
        }
        // ⚠ Ten frames: no bucket is finished, and the take is already a shape.
        assert_eq!(fold.closed(), 0);
        assert_eq!(
            pairs(fold.since(0)),
            (vec![encode(0.25)], vec![encode(0.25)])
        );
        assert_eq!(fold.since(0).rms, vec![encode_loudness(0.25)]);
        for _ in 0..PEAK_FRAMES {
            fold.push(-0.5);
        }
        assert_eq!(fold.closed(), 1);
        // The first bucket closed with both levels in it; ten frames of the second are open.
        assert_eq!(
            pairs(fold.since(0)),
            (
                vec![encode(-0.5), encode(-0.5)],
                vec![encode(0.25), encode(-0.5)]
            )
        );
        assert_eq!(
            pairs(fold.since(1)),
            (vec![encode(-0.5)], vec![encode(-0.5)])
        );
        // ⚠ Asked from past the end, it answers the open bucket alone.
        assert_eq!(
            pairs(fold.since(99)),
            (vec![encode(-0.5)], vec![encode(-0.5)])
        );
        assert_eq!(fold.since(99).rms, vec![encode_loudness(0.5)]);
    }

    /// ⛔⛔ TASK-679I: **each bucket carries its loudness beside its extremes** — the root of
    /// its samples' mean square, not a guess from the peaks. A sine and a square of one peak
    /// have the same extremes and different weights, and the picture must tell them apart.
    #[test]
    fn a_bucket_carries_its_loudness_beside_its_extremes() {
        let path = temp("loudness.wav");
        let bucket = PEAK_FRAMES as usize;
        let mut samples = Vec::with_capacity(bucket * 3);
        // A sine of peak 0.5 over a whole number of cycles: RMS 0.5 / √2.
        for at in 0..bucket {
            let phase = std::f32::consts::TAU * 8.0 * at as f32 / bucket as f32;
            samples.push(0.5 * phase.sin());
        }
        // A square of the same peak: RMS 0.5.
        for at in 0..bucket {
            samples.push(if at % 2 == 0 { 0.5 } else { -0.5 });
        }
        // Silence: no loudness at all (not the middle: a loudness has no sign).
        samples.extend(std::iter::repeat_n(0.0, bucket));
        write_wav(&path, 1, 48_000, &samples);
        let peaks = scan(&path).expect("scans");
        assert_eq!(peaks.rms.len(), peaks.len(), "one loudness for each pair");
        let loud = |at: usize| decode_loudness(peaks.rms[at]);
        assert!(
            (loud(0) - 0.5 / 2_f32.sqrt()).abs() < 0.01,
            "the sine: {}",
            loud(0)
        );
        assert!((loud(1) - 0.5).abs() < 0.01, "the square: {}", loud(1));
        assert_eq!(peaks.rms[2], 0, "silence weighs nothing");
        // ⚠ The same extremes, told apart by their weight.
        assert_eq!(peaks.high[0], peaks.high[1]);
        assert!(peaks.rms[1] > peaks.rms[0]);
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ A loudness never reaches past the band it is drawn inside: a bucket's RMS is at most
    /// its largest magnitude, past full scale and with a non-finite sample in it.
    #[test]
    fn a_loudness_is_never_more_than_its_bucket_s_extremes() {
        let mut fold = Fold::new();
        for at in 0..PEAK_FRAMES * 3 {
            let sample = match at % 5 {
                0 => 4.0,
                1 => f32::NAN,
                2 => -0.3,
                3 => 0.7,
                _ => f32::NEG_INFINITY,
            };
            fold.push(sample);
        }
        let slices = fold.since(0);
        for (at, &loudness) in slices.rms.iter().enumerate() {
            let most = decode_peak(slices.high[at])
                .abs()
                .max(decode_peak(slices.low[at]).abs());
            assert!(
                decode_loudness(loudness) <= most + 0.01,
                "bucket {at}: loudness {} past {most}",
                decode_loudness(loudness)
            );
        }
    }

    #[test]
    fn a_full_scale_square_reads_as_the_full_range() {
        let path = temp("square.wav");
        let samples: Vec<f32> = (0..PEAK_FRAMES * 4)
            .map(|n| if n % 2 == 0 { 1.0 } else { -1.0 })
            .collect();
        write_wav(&path, 1, 48_000, &samples);

        let peaks = scan(&path).unwrap();
        assert_eq!(peaks.len(), 4);
        assert_eq!(peaks.channels, 1);
        assert_eq!(peaks.sample_rate, 48_000);
        for bucket in 0..peaks.len() {
            assert_eq!(peaks.high[bucket], 255);
            assert_eq!(peaks.low[bucket], 0);
            assert_eq!(peaks.rms[bucket], 255, "a full-scale square is all weight");
        }
        assert!(!peaks.truncated);
        assert_eq!(peaks.sha256.len(), 32);
    }

    #[test]
    fn the_content_hash_is_of_the_audio_and_not_of_the_container() {
        // ⛔ Two files with identical audio and different metadata are the same
        // take, and a room asking "do you already have this?" has to say so.
        let plain = temp("hash-plain.wav");
        let tagged = temp("hash-tagged.wav");
        let samples: Vec<f32> = (0..PEAK_FRAMES)
            .map(|n| f32::from(n as i16) / 4096.0)
            .collect();
        write_wav(&plain, 1, 48_000, &samples);
        write_wav(&tagged, 1, 48_000, &samples);

        // A `LIST` chunk spliced in before the data, as a tagging tool writes.
        let mut bytes = std::fs::read(&tagged).unwrap();
        let mut extra = Vec::new();
        extra.extend_from_slice(b"LIST");
        extra.extend_from_slice(&4_u32.to_le_bytes());
        extra.extend_from_slice(b"INFO");
        bytes.splice(36..36, extra);
        let riff = (bytes.len() as u32 - 8).to_le_bytes();
        bytes[4..8].copy_from_slice(&riff);
        std::fs::write(&tagged, &bytes).unwrap();

        let a = scan(&plain).unwrap();
        let b = scan(&tagged).unwrap();
        assert_eq!(a.sha256, b.sha256);
        assert_eq!(a.len(), b.len());

        // ⚠ And different audio hashes differently, or the check above is
        // passing because everything hashes the same.
        let other = temp("hash-other.wav");
        write_wav(&other, 1, 48_000, &vec![0.25; PEAK_FRAMES as usize]);
        assert_ne!(scan(&other).unwrap().sha256, a.sha256);
    }

    #[test]
    fn silence_reads_as_the_middle_rather_than_as_the_bottom() {
        // ⚠ A waveform drawn from a peak file that mapped silence to zero would
        // draw a full-height rectangle for a silent take.
        let path = temp("silence.wav");
        write_wav(&path, 1, 48_000, &vec![0.0; PEAK_FRAMES as usize * 2]);
        let peaks = scan(&path).unwrap();
        for bucket in 0..peaks.len() {
            assert_eq!(peaks.low[bucket], 128);
            assert_eq!(peaks.high[bucket], 128);
        }
    }

    #[test]
    fn the_tail_of_a_file_shorter_than_one_bucket_is_still_drawn() {
        // ⛔ Without the tail, a clip shorter than 512 frames draws as nothing.
        let path = temp("short.wav");
        write_wav(&path, 1, 48_000, &[0.5; 100]);
        let peaks = scan(&path).unwrap();
        assert_eq!(peaks.len(), 1);
        assert!(peaks.high[0] > 128);
    }

    #[test]
    fn a_stereo_file_draws_the_mix_rather_than_twice_the_height() {
        let path = temp("stereo.wav");
        let samples: Vec<f32> = (0..PEAK_FRAMES * 2).map(|_| 0.5).collect();
        write_wav(&path, 2, 48_000, &samples);
        let peaks = scan(&path).unwrap();
        assert_eq!(peaks.channels, 2);
        // ⚠ 0.5 in both channels is 0.5, not 1.0.
        assert!((decode_peak(peaks.high[0]) - 0.5).abs() < 0.01);
    }

    #[test]
    fn a_sample_past_full_scale_is_clamped_rather_than_wrapped() {
        // ⛔ A normalised master often holds these, and wrapping would draw the
        // loudest part of somebody's track as silence.
        let path = temp("hot.wav");
        write_wav(&path, 1, 48_000, &vec![4.0; PEAK_FRAMES as usize]);
        let peaks = scan(&path).unwrap();
        assert_eq!(peaks.high[0], 255);
    }

    #[test]
    fn a_nan_in_a_file_draws_as_the_middle_and_never_as_a_peak() {
        let path = temp("nan.wav");
        write_wav(&path, 1, 48_000, &vec![f32::NAN; PEAK_FRAMES as usize]);
        let peaks = scan(&path).unwrap();
        assert_eq!(peaks.high[0], 128);
        assert_eq!(peaks.low[0], 128);
    }

    #[test]
    fn an_empty_chunk_before_the_format_does_not_stop_the_read() {
        // ⛔ **A legal file, rejected.** The zero-size guard advanced the cursor
        // two bytes past the next chunk's header, so any `.wav` carrying an
        // empty `LIST`, `fact` or `PAD ` chunk — which plenty of encoders write
        // — failed as truncated. Found by the Phase Gate review.
        let path = std::env::temp_dir().join("wavelyne-empty-chunk.wav");
        let _ = std::fs::remove_file(&path);

        let frames = 8_u32;
        let data = frames * 4;
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(b"WAVE");
        // ⚠ An empty `LIST`, before the format chunk.
        body.extend_from_slice(b"LIST");
        body.extend_from_slice(&0_u32.to_le_bytes());
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16_u32.to_le_bytes());
        body.extend_from_slice(&3_u16.to_le_bytes());
        body.extend_from_slice(&1_u16.to_le_bytes());
        body.extend_from_slice(&48_000_u32.to_le_bytes());
        body.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
        body.extend_from_slice(&4_u16.to_le_bytes());
        body.extend_from_slice(&32_u16.to_le_bytes());
        body.extend_from_slice(b"data");
        body.extend_from_slice(&data.to_le_bytes());
        for _ in 0..frames {
            body.extend_from_slice(&0.5_f32.to_le_bytes());
        }

        let mut file: Vec<u8> = Vec::new();
        file.extend_from_slice(b"RIFF");
        #[allow(clippy::cast_possible_truncation)]
        file.extend_from_slice(&(body.len() as u32).to_le_bytes());
        file.extend_from_slice(&body);
        std::fs::write(&path, &file).expect("writes");

        let peaks = scan(&path).expect("a file with an empty chunk still reads");
        assert_eq!(peaks.channels, 1);
        assert_eq!(peaks.frames, u64::from(frames));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_hostile_or_damaged_file_errors_and_never_panics() {
        // ⛔ `prd.md` § 12. Every one of these is a real shape somebody could
        // hand Wavelyne, and not one of them may take the process down.
        for (name, bytes) in [
            ("empty.wav", Vec::new()),
            ("nonsense.wav", b"PK\x03\x04".to_vec()),
            ("riff-only.wav", b"RIFF\x00\x00\x00\x00WAVE".to_vec()),
            ("zeros.wav", vec![0_u8; 4096]),
            ("ones.wav", vec![0xFF_u8; 4096]),
        ] {
            let path = temp(name);
            File::create(&path).unwrap().write_all(&bytes).unwrap();
            let _ = scan(&path);
        }
    }

    #[test]
    fn a_data_chunk_claiming_more_than_the_file_holds_draws_what_is_there() {
        // ⚠ The shape a take interrupted by a power cut takes. The audio that
        // IS there is worth drawing — refusing it would lose the recovery.
        let path = temp("interrupted.wav");
        write_wav(&path, 1, 48_000, &vec![0.75; PEAK_FRAMES as usize * 2]);
        // Rewrite the data length as four times what was actually written.
        let mut bytes = std::fs::read(&path).unwrap();
        let claimed = (PEAK_FRAMES * 4 * 4).to_le_bytes();
        bytes[40..44].copy_from_slice(&claimed);
        std::fs::write(&path, &bytes).unwrap();

        let peaks = scan(&path).unwrap();
        assert!(peaks.len() >= 2, "the audio that is there is still drawn");
        assert!(peaks.high[0] > 200);
    }

    #[test]
    fn a_sixteen_bit_file_reads_at_the_right_level() {
        let path = temp("pcm16.wav");
        let frames = PEAK_FRAMES as usize;
        let data_bytes = (frames * 2) as u32;
        let mut file = File::create(&path).unwrap();
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16_u32.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&48_000_u32.to_le_bytes());
        header.extend_from_slice(&96_000_u32.to_le_bytes());
        header.extend_from_slice(&2_u16.to_le_bytes());
        header.extend_from_slice(&16_u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&data_bytes.to_le_bytes());
        file.write_all(&header).unwrap();
        for _ in 0..frames {
            file.write_all(&16_384_i16.to_le_bytes()).unwrap();
        }
        drop(file);

        let peaks = scan(&path).unwrap();
        assert!((decode_peak(peaks.high[0]) - 0.5).abs() < 0.01);
    }

    /// Writes a WAVE_FORMAT_EXTENSIBLE mono file: a 40-byte `fmt ` whose
    /// SubFormat GUID names `sub_format`, holding `sample` in every frame.
    fn write_extensible(
        path: &Path,
        sub_format: u16,
        container_bits: u16,
        valid_bits: u16,
        sample: &[u8],
    ) {
        // ⚠ The KSDATAFORMAT_SUBTYPE GUID: the format code, then the fixed tail.
        let mut guid = [0_u8; 16];
        guid[..4].copy_from_slice(&u32::from(sub_format).to_le_bytes());
        guid[4..].copy_from_slice(&[
            0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
        ]);
        write_extensible_with(path, 22, guid, container_bits, valid_bits, sample);
    }

    /// The same, with the extension's `cbSize` and the whole SubFormat GUID
    /// the caller's — for the headers a hostile or broken writer produces.
    fn write_extensible_with(
        path: &Path,
        cb_size: u16,
        guid: [u8; 16],
        container_bits: u16,
        valid_bits: u16,
        sample: &[u8],
    ) {
        let frames = PEAK_FRAMES as usize;
        let block = container_bits / 8;
        let data_bytes = (frames * usize::from(block)) as u32;
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&(60 + data_bytes).to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&40_u32.to_le_bytes());
        header.extend_from_slice(&0xFFFE_u16.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&48_000_u32.to_le_bytes());
        header.extend_from_slice(&(48_000 * u32::from(block)).to_le_bytes());
        header.extend_from_slice(&block.to_le_bytes());
        header.extend_from_slice(&container_bits.to_le_bytes());
        header.extend_from_slice(&cb_size.to_le_bytes());
        header.extend_from_slice(&valid_bits.to_le_bytes());
        header.extend_from_slice(&4_u32.to_le_bytes()); // front centre
        header.extend_from_slice(&guid);
        header.extend_from_slice(b"data");
        header.extend_from_slice(&data_bytes.to_le_bytes());
        let mut file = File::create(path).unwrap();
        file.write_all(&header).unwrap();
        for _ in 0..frames {
            file.write_all(sample).unwrap();
        }
    }

    /// ⛔⛔ **CRAPP7 — A 32-BIT EXTENSIBLE FILE IS WHAT ITS SUBFORMAT SAYS.**
    ///
    /// ▶ Every `0xFFFE` file at 32 bits was read as float, so an int32 export —
    /// and the 24-in-32 container many interfaces record into — decoded its
    /// integers' bit patterns as floats: full-scale noise, drawn and PLAYED
    /// (`stream::Source` shares this reader).
    #[test]
    fn a_32_bit_extensible_file_is_decoded_by_its_subformat() {
        // Half scale in each shape. ⚠ 24-in-32 is left-justified: the 24 valid
        // bits sit at the top of the container, so it is the same word.
        let half_int = 0x4000_0000_i32.to_le_bytes();
        for (name, sub_format, valid_bits, sample) in [
            ("ext-int32.wav", 1_u16, 32_u16, half_int),
            ("ext-24in32.wav", 1, 24, half_int),
            ("ext-float32.wav", 3, 32, 0.5_f32.to_le_bytes()),
        ] {
            let path = temp(name);
            write_extensible(&path, sub_format, 32, valid_bits, &sample);
            let peaks = scan(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
            let level = decode_peak(peaks.high[0]);
            assert!(
                (level - 0.5).abs() < 0.01,
                "{name} read at {level}, not 0.5 — decoded as the wrong sample format"
            );
            // ⚠ And the streaming reader — the one that PLAYS it — agrees.
            let mut source = crate::stream::Source::open(&path).expect("streams");
            let mut out = [0.0_f32; 4];
            assert_eq!(source.read_at(0, &mut out).expect("reads"), 4);
            assert!((out[0] - 0.5).abs() < 1e-6, "{name} streamed {}", out[0]);
        }
    }

    /// ⚠ An extensible file whose SubFormat is neither PCM nor float — A-law,
    /// say — is refused by name rather than guessed at.
    #[test]
    fn an_extensible_file_of_another_subformat_is_refused() {
        let path = temp("ext-alaw.wav");
        write_extensible(&path, 6, 32, 32, &[0, 0, 0, 0]);
        assert!(matches!(scan(&path), Err(PeakError::Unsupported(_))));
    }

    /// ⛔ Review of 2026-09-25 (CRAPP7's test): half scale in 24-in-32 is the
    /// same word as half scale in int32, so it could not tell which END of the
    /// container the 24 bits were read from. ⚠ A quarter below zero, placed at
    /// the TOP of the word, reads as a quarter; the same 24 bits at the BOTTOM
    /// — a right-justified writer's word — must not.
    #[test]
    fn a_24_in_32_file_is_read_from_the_top_of_its_container() {
        let quarter = -0x20_0000_i32; // −0.25 in 24 bits.
        for (name, word, level) in [
            ("ext-24in32-left.wav", quarter << 8, -0.25),
            ("ext-24in32-right.wav", quarter, -0.25 / 256.0),
        ] {
            let path = temp(name);
            write_extensible(&path, 1, 32, 24, &word.to_le_bytes());
            let peaks = scan(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
            let read = decode_peak(peaks.low[0]);
            assert!(
                (read - level).abs() < 0.01,
                "{name} read at {read}, not {level}"
            );
            let mut source = crate::stream::Source::open(&path).expect("streams");
            let mut out = [0.0_f32; 4];
            assert_eq!(source.read_at(0, &mut out).expect("reads"), 4);
            assert!((out[0] - level).abs() < 1e-6, "{name} streamed {}", out[0]);
        }
    }

    /// The PCM SubFormat GUID with one of its bytes changed.
    fn pcm_guid_with(at: usize, byte: u8) -> [u8; 16] {
        let mut guid = [
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38,
            0x9B, 0x71,
        ];
        guid[at] = byte;
        guid
    }

    /// ⛔⛔ **A SUBFORMAT IS ITS WHOLE GUID** — review of 2026-09-25 (item 8).
    ///
    /// ▶ Only the GUID's first two bytes were read, so any GUID that began
    /// `01 00` decoded as PCM — the Ambisonic B-format one does, and so does a
    /// code of `0x0001_0001`, and so does a header whose tail is garbage.
    #[test]
    fn a_subformat_is_its_whole_guid_not_its_first_two_bytes() {
        let ambisonic = [
            0x01, 0x00, 0x00, 0x00, 0x21, 0x07, 0xD3, 0x11, 0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00,
            0x00, 0x00,
        ];
        for (name, guid) in [
            ("ext-ambisonic.wav", ambisonic),
            ("ext-wide-code.wav", pcm_guid_with(2, 0x01)),
            ("ext-bad-tail.wav", pcm_guid_with(15, 0x00)),
        ] {
            let path = temp(name);
            write_extensible_with(&path, 22, guid, 32, 32, &0x4000_0000_i32.to_le_bytes());
            let read = scan(&path);
            assert!(
                matches!(read, Err(PeakError::Unsupported(_))),
                "⛔ {name} was decoded as PCM from two bytes of its SubFormat: {read:?}"
            );
            assert!(
                crate::stream::Source::open(&path).is_err(),
                "⛔ {name} streams"
            );
        }
    }

    /// ⛔ **An extension that says it is too short to hold a SubFormat is
    /// refused**, not read past — review of 2026-09-25 (item 8).
    #[test]
    fn an_extensible_header_whose_extension_is_too_short_is_refused() {
        for cb_size in [0_u16, 2, 21] {
            let path = temp(&format!("ext-cb{cb_size}.wav"));
            write_extensible_with(
                &path,
                cb_size,
                pcm_guid_with(0, 0x01),
                32,
                32,
                &0x4000_0000_i32.to_le_bytes(),
            );
            let read = scan(&path);
            assert!(
                matches!(read, Err(PeakError::Unsupported(_))),
                "⛔ a cbSize of {cb_size} was read as a whole extension: {read:?}"
            );
        }
    }

    /// ⚠ And a `fmt ` too short to carry the extension at all is refused by
    /// name — never a panic, never a read into the `data` chunk.
    #[test]
    fn an_extensible_format_chunk_cut_short_is_refused() {
        let path = temp("ext-short-fmt.wav");
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&(38_u32 + 8).to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&18_u32.to_le_bytes());
        header.extend_from_slice(&0xFFFE_u16.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&48_000_u32.to_le_bytes());
        header.extend_from_slice(&192_000_u32.to_le_bytes());
        header.extend_from_slice(&4_u16.to_le_bytes());
        header.extend_from_slice(&32_u16.to_le_bytes());
        header.extend_from_slice(&22_u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&8_u32.to_le_bytes());
        header.extend_from_slice(&[0; 8]);
        std::fs::write(&path, &header).unwrap();
        assert!(matches!(scan(&path), Err(PeakError::Unsupported(_))));
    }

    /// ⚠ Plain (non-extensible) 32-bit integer PCM is the same word, and reads.
    #[test]
    fn a_plain_32_bit_integer_file_reads_at_the_right_level() {
        let path = temp("pcm32.wav");
        let frames = PEAK_FRAMES as usize;
        let data_bytes = (frames * 4) as u32;
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16_u32.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&48_000_u32.to_le_bytes());
        header.extend_from_slice(&192_000_u32.to_le_bytes());
        header.extend_from_slice(&4_u16.to_le_bytes());
        header.extend_from_slice(&32_u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&data_bytes.to_le_bytes());
        let mut file = File::create(&path).unwrap();
        file.write_all(&header).unwrap();
        for _ in 0..frames {
            file.write_all(&(-0x4000_0000_i32).to_le_bytes()).unwrap();
        }
        drop(file);
        let peaks = scan(&path).unwrap();
        assert!((decode_peak(peaks.low[0]) + 0.5).abs() < 0.01);
    }
    /// ⛔ **A `.wavelyne` must not be able to make Wavelyne talk to another machine.**
    ///
    /// ⚠ `AudioSource.path` is a bare string in a hand-editable manifest, and
    /// opening a project draws its clips, which asks for their peaks. A UNC path
    /// there turned "open this file somebody sent me" into "authenticate to
    /// somebody else's server" — on Windows the SMB redirector does it without
    /// asking, and the NetNTLMv2 exchange it leaks is crackable offline.
    #[test]
    fn a_network_path_is_refused_before_it_is_opened() {
        for hostile in [
            r"\\attacker.example.com\share\take.wav",
            r"\\?\UNC\attacker.example.com\share\take.wav",
            r"\\host@SSL@443\DavWWWRoot\take.wav",
        ] {
            let error = scan(hostile).expect_err("a network path must not be opened");
            assert!(
                matches!(error, PeakError::NotLocal),
                "{hostile} was refused as {error:?}, which is not the refusal that matters"
            );
        }
    }

    /// ⚠ The device namespace is not a file either, and `\\.\PhysicalDrive0`
    /// is a thing a hostile file can ask for by name.
    #[test]
    fn a_device_path_is_refused() {
        let error = scan(r"\\.\PhysicalDrive0").expect_err("a device path must not be opened");
        assert!(matches!(error, PeakError::NotLocal), "refused as {error:?}");
    }

    /// ⚠ A relative path resolves against whatever the process's working
    /// directory happens to be, which is not a place anybody chose.
    #[test]
    fn a_relative_path_is_refused() {
        let error = scan("take.wav").expect_err("a relative path must not be opened");
        assert!(matches!(error, PeakError::NotLocal), "refused as {error:?}");
    }

    /// ⛔ **The public question answers exactly what the guard does** — SEC-F1.
    /// `wavelyne-app` asks it before a `canonicalize` or a `metadata`, and a
    /// second opinion about what is local would be a second place to be wrong.
    #[test]
    fn is_local_file_is_the_guard_and_nothing_else() {
        for refused in [
            r"\\attacker.example.com\share\take.wav",
            r"\\?\UNC\attacker.example.com\share\take.wav",
            r"\\host@SSL@443\DavWWWRoot\take.wav",
            r"\\.\PhysicalDrive0",
            "take.wav",
        ] {
            assert!(
                !is_local_file(Path::new(refused)),
                "{refused} was called local"
            );
        }
        let path = temp("is-local.wav");
        assert!(is_local_file(&path), "{} is a local file", path.display());
    }

    /// ⛔ And an ordinary local file still reads — the guard must not be a wall.
    #[test]
    fn a_local_absolute_path_is_still_read() {
        let path = temp("local-guard.wav");
        write_wav(&path, 1, 48_000, &[0.5_f32; 64]);
        let peaks = scan(&path).expect("a local file is exactly what this is for");
        assert!(!peaks.high.is_empty());
    }

    /// ⛔⛔ **THE FAST PATH AND THE SLOW PATH MUST AGREE, EXACTLY.**
    ///
    /// ⚠ **This is the whole licence for `data_sha256` to exist.** A pack's
    /// badge compares its hash against another machine's, and `relink` decides
    /// whether a producer owns a sample by it — so a fast path that differed from
    /// `scan` by one byte would tell two people who own the same pack that they
    /// do not, and there would be nothing on screen to suggest why.
    #[test]
    fn the_hash_only_path_matches_the_decoding_one() {
        let dir = std::env::temp_dir().join("wavelyne-hash-parity");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // ⚠ Several shapes, because the frame alignment is where the two could
        // diverge: mono and stereo, an odd frame count, and an empty one.
        let cases: [(&str, u16, Vec<f32>); 4] = [
            ("mono.wav", 1, vec![0.5, -0.5, 0.25]),
            ("stereo.wav", 2, vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6]),
            ("odd.wav", 2, vec![0.9; 7]),
            ("empty.wav", 1, Vec::new()),
        ];
        for (name, channels, samples) in cases {
            let path = dir.join(name);
            write_wav(&path, channels, 44_100, &samples);

            let slow = scan(&path).unwrap().sha256;
            let fast = data_sha256(&path).unwrap();

            assert_eq!(
                fast.map(|hash| hash.to_vec()).unwrap_or_default(),
                slow,
                "⛔⛔ `data_sha256` disagreed with `scan` on {name}. Two producers                  who own the same pack would be told they do not."
            );
        }
    }
}
