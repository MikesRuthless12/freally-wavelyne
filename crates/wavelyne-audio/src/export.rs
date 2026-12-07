//! ⛔⛔ **WRITING A BOUNCE TO DISK — TASK-097.**
//!
//! ▶ `wavelyne_app::bounce` already renders: [`render`] gives the summed mix and
//! [`stems`] gives one buffer per track. **This is the other half** — turning a
//! buffer into a file a producer can hand to somebody.
//!
//! ⚠ **The rendering and the encoding are deliberately apart.** A bounce that
//! encoded as it rendered could not offer a range, could not be cancelled
//! between the two, and would have to know about file formats on a path that is
//! otherwise pure DSP.
//!
//! ## ⛔ FOUR RULES, AND EACH ONE IS SOMEBODY'S LOST AFTERNOON
//!
//! 1. ⛔⛔ **It fails BEFORE rendering if the target is unwritable, not
//!    after.** Finding out about a read-only folder or a full disk after forty
//!    minutes of a stem bounce is the failure this rule exists to prevent.
//!    [`Plan::preflight`] is that check, and it runs before a single frame.
//! 2. ⛔ **Determinate progress.** An export knows exactly how many frames it
//!    has to write, so it says how many it has written. Never a spinner —
//!    Build Philosophy § 5, and the same rule TASK-092's indexer follows.
//! 3. ⛔ **Cancellable at any point, leaving NO half-written file.** A
//!    cancelled export that left a plausible-looking `.wav` behind would be
//!    worse than one that refused, because the producer would find it later and
//!    believe it.
//! 4. ⚠ **Bit depth and sample rate are the producer's**, and dither is offered
//!    only where it means something.
//!
//! ## ⛔⛔ FIVE FORMATS, AND THE LICENCE POSITION IS THE INTERESTING PART
//!
//! **WAV and AIFF are hand-written here**, dependency-free — both are simple
//! chunked containers and Wavelyne already writes WAV headers by hand for takes.
//!
//! **FLAC, Ogg Vorbis and MP3 come from three crates, and all three are
//! `Apache-2.0`, pure Rust, with no C or FFI:**
//!
//! | | Crate | Licence |
//! |---|---|---|
//! | FLAC | `flacenc` | **Apache-2.0** |
//! | Ogg Vorbis | `rusty_vorbis` | **Apache-2.0** |
//! | MP3 | `rusty_mp3` | **Apache-2.0** |
//!
//! ⛔⛔ **`deny.toml` WAS NOT TOUCHED, AND `cargo deny check licenses` SAYS
//! `licenses ok`.** That is the whole point: HANDOFF trap 2 is about weakening
//! the allowlist to fit a dependency, and nothing here needed it.
//!
//! ⚠ **AND THE ROADMAP'S OWN RESEARCH ON MP3 IS OUT OF DATE.** TASK-097A says
//! *"every mature one (LAME, Shine) is LGPL — which `deny.toml`'s allowlist does
//! not carry"*, and that was true of the ones it named: `mp3lame-encoder` and
//! `mp3lame-sys` are **LGPL-3.0** and were checked and rejected here.
//! `rusty_mp3` is a **pure-Rust Apache-2.0 encoder** that did not exist when
//! that paragraph was written — and it was **already in this workspace's
//! dependency graph**, pulled in by `wavelyne-link`. ▶ **So MP3 is not a Q4
//! question any more, and the three-options conversation that entry asks for
//! does not need to happen.**
//!
//! ⚠ **`rusty_vorbis` is version 0.1.1 — "the first pure-Rust Ogg Vorbis
//! encoder".** It is young, and that is a real risk for a format whose whole
//! job is to open in somebody else's software. ⛔ It is gated by **structure**
//! here — the Ogg pages, their CRCs and the three setup headers are asserted
//! against the specification rather than against the encoder's own opinion of
//! itself — and `docs/runbooks` should carry a real listen before 1.0.
//!
//! ⚠ **Ogg framing is Wavelyne's own**, because `rusty_vorbis` emits Vorbis
//! *packets* and its page writer is test-only. See [`OggStream`].

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔ **What a bounce can be written as.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Format {
    /// RIFF/WAVE. ⚠ The one every DAW on every platform opens.
    Wav,
    /// Apple's AIFF. ⚠ Big-endian, and otherwise the same shape as WAV.
    Aiff,
    /// Lossless, compressed — `flacenc`.
    Flac,
    /// Ogg Vorbis — `rusty_vorbis`, framed into Ogg pages here.
    Ogg,
    /// ⛔ **MP3, and it is Apache-2.0 rather than LGPL** — `rusty_mp3`. See the
    /// module note on why this is no longer a Q4 question.
    Mp3,
}

impl Format {
    /// Every format the picker shows. ⚠ Including the ones that are not built,
    /// because a format shown as unavailable *with a reason* is better than one
    /// silently missing — TASK-097A's own rule for MP3.
    pub const ALL: &'static [Self] = &[Self::Wav, Self::Aiff, Self::Flac, Self::Ogg, Self::Mp3];

    /// ⛔ **Whether this build can actually write it.**
    ///
    /// ⚠ **All five, as of TASK-097.** The method stays rather than being
    /// deleted: AAC is still unbuilt, and a picker that shows a format
    /// unavailable *with a reason* is TASK-097A's own rule. A constant `true`
    /// today is the honest answer to a question worth keeping.
    #[must_use]
    pub const fn available(self) -> bool {
        matches!(
            self,
            Self::Wav | Self::Aiff | Self::Flac | Self::Ogg | Self::Mp3
        )
    }

    /// ⛔ **Whether the format keeps every bit it was given.**
    ///
    /// ⚠ Not decoration: [`Depth`] means nothing to a lossy format, and a
    /// picker that offered *32-bit float MP3* would be offering a combination
    /// that cannot exist.
    #[must_use]
    pub const fn lossless(self) -> bool {
        matches!(self, Self::Wav | Self::Aiff | Self::Flac)
    }

    /// ⛔⛔ **THE HIGHEST SAMPLE RATE THE FORMAT CAN HOLD**, or `None` for no
    /// limit this product reaches.
    ///
    /// ▶ Review item 7, 2026-09-25: MPEG-1 Layer III tops out at 48 kHz and
    /// `rusty_mp3` refuses anything above it — so once IA6 made exports render
    /// at the chosen rate, every MP3 export at 88.2 kHz or more rendered the
    /// whole song and then failed at the encoder. ⚠ One answer, asked by the
    /// renderer (which renders an MP3 at this rate), by [`Plan::preflight`]
    /// (which refuses above it before anything is written) and by the picker
    /// (which says so beside the rate).
    #[must_use]
    pub const fn max_rate(self) -> Option<u32> {
        match self {
            Self::Mp3 => Some(48_000),
            Self::Wav | Self::Aiff | Self::Flac | Self::Ogg => None,
        }
    }

    /// ⛔ **The depth actually WRITTEN when `depth` is asked for.**
    ///
    /// ⚠ FLAC stores integers: float asked of it is written at 24 bits —
    /// see [`flac_bits`]. Every other format writes what it is asked.
    #[must_use]
    pub const fn written_depth(self, depth: Depth) -> Depth {
        match (self, depth) {
            (Self::Flac, Depth::Float32) => Depth::Int24,
            _ => depth,
        }
    }

    /// ⛔⛔ **WHETHER DITHER DOES ANYTHING FOR THIS FORMAT AT `depth`.**
    ///
    /// ⚠ Asked of the depth WRITTEN, not of the picker's label — review item
    /// 16, 2026-09-25: a FLAC asked for as float throws bits away at 24, and
    /// the question asked of "32-bit float" said no, so the dither the encoder
    /// was written to apply there was unreachable. ⚠ Never for a lossy format:
    /// it re-quantises to its own representation, and noise aimed at a bit
    /// depth it does not have is noise for nothing.
    #[must_use]
    pub const fn dithers_at(self, depth: Depth) -> bool {
        self.lossless() && self.written_depth(depth).takes_dither()
    }

    /// The extension, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
        }
    }

    /// ⚠ The stable token, for the same reason `tags::Role` has one: a format
    /// name crossing the seam is a string vocabulary, and a typo in one is a
    /// picker entry that silently never matches.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
        }
    }

    /// The format whose [`Self::token`] is `token`, or `None` for one nothing
    /// knows.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|format| format.token() == token)
    }
}

/// ⛔ **How many bits per sample.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Depth {
    /// 16-bit integer. ⚠ CD depth, and the one that wants dither.
    Int16,
    /// 24-bit integer. ⚠ The usual delivery depth.
    Int24,
    /// 32-bit float. ⛔ **Lossless from the mixer**, which works in float — so
    /// this is the only depth where nothing at all is decided about the audio.
    Float32,
}

impl Depth {
    /// Every depth, in the order a picker lists them.
    pub const ALL: &'static [Self] = &[Self::Int16, Self::Int24, Self::Float32];

    /// Bits.
    #[must_use]
    pub const fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Float32 => 32,
        }
    }

    /// The depth of `bits` (32 is float), or `None` for a count no encoder
    /// writes.
    #[must_use]
    pub fn from_bits(bits: u16) -> Option<Self> {
        Self::ALL.iter().copied().find(|depth| depth.bits() == bits)
    }

    /// Bytes per sample.
    #[must_use]
    pub const fn bytes(self) -> usize {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Float32 => 4,
        }
    }

    /// ⛔⛔ **WHETHER DITHER MEANS ANYTHING AT THIS DEPTH.**
    ///
    /// ⚠ **Dither is noise added to mask the error of THROWING BITS AWAY.**
    /// Going to float throws none away, so dithering to it adds noise and
    /// removes nothing — it is strictly worse than not. TASK-097A says the
    /// setting must carry the note that it applies only when reducing depth;
    /// this is that note as a function, so the encoder cannot get it wrong even
    /// if the interface does.
    #[must_use]
    pub const fn takes_dither(self) -> bool {
        matches!(self, Self::Int16 | Self::Int24)
    }
}

/// ⛔ **Which part of the song to write**, in frames at the export's rate.
///
/// ⚠ **Frames, not bars or seconds.** The caller converts once, against the
/// tempo map, so this cannot be handed a range in the wrong unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Range {
    /// The first frame written.
    pub from: usize,
    /// One past the last. ⚠ `0` means *to the end* — see [`Self::clamped`].
    pub to: usize,
}

impl Range {
    /// The whole thing.
    #[must_use]
    pub const fn all() -> Self {
        Self { from: 0, to: 0 }
    }

    /// ⛔ **The range this actually covers, inside `frames`.**
    ///
    /// ⚠ **A range that starts past the end is EMPTY, not the whole file.** A
    /// producer who typed a bar number beyond the song should get nothing and
    /// be told, not a full-length bounce that ignored what they asked for.
    #[must_use]
    pub fn clamped(self, frames: usize) -> (usize, usize) {
        let from = self.from.min(frames);
        let to = if self.to == 0 {
            frames
        } else {
            self.to.min(frames)
        };
        (from, to.max(from))
    }
}

/// ⛔ **Everything an export needs to know before it starts.**
#[derive(Clone, Debug)]
pub struct Plan {
    /// Where to write.
    pub path: PathBuf,
    /// What to write it as.
    pub format: Format,
    /// How many bits.
    pub depth: Depth,
    /// The rate the SAMPLES are at.
    ///
    /// ⚠ **Not a resample instruction.** Converting rate is the renderer's job
    /// — it renders at the rate the producer asked for — and doing it here
    /// would be a second resampler with its own quality.
    pub sample_rate: u32,
    /// How many channels the samples are interleaved at.
    pub channels: u16,
    /// Which part.
    pub range: Range,
    /// Whether to dither. ⚠ Ignored where it means nothing —
    /// [`Depth::takes_dither`].
    pub dither: bool,
}

/// Why an export could not happen, or could not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportError {
    /// ⛔ **The format is not built into this binary.** See [`Format::available`].
    Unavailable(Format),
    /// ⛔⛔ **THE TARGET CANNOT BE WRITTEN, AND THIS IS RAISED BEFORE ANY
    /// RENDERING.** Read-only folder, missing folder, a name the platform
    /// refuses, or a file already there that cannot be replaced.
    Unwritable(String),
    /// ⛔ There is not enough room. ⚠ Also raised before rendering.
    NoRoom {
        /// How many bytes the file will take.
        needed: u64,
    },
    /// The producer asked for a range with nothing in it.
    EmptyRange,
    /// ⛔ **The format cannot hold this rate** — see [`Format::max_rate`].
    /// ⚠ Raised before rendering, like every other refusal here.
    RateTooHigh {
        /// The format asked for.
        format: Format,
        /// The rate asked for.
        rate: u32,
        /// The most it can hold.
        max: u32,
    },
    /// ⚠ Cancelled. **Nothing was left behind** — see [`write`].
    Cancelled,
    /// Anything the filesystem raised on the way.
    Io(String),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(format) => {
                write!(out, "this build cannot write {}", format.extension())
            }
            Self::Unwritable(why) => write!(out, "that file cannot be written: {why}"),
            Self::NoRoom { needed } => {
                write!(out, "there is not enough room — {needed} bytes are needed")
            }
            Self::EmptyRange => write!(out, "that range has nothing in it"),
            Self::RateTooHigh { format, rate, max } => write!(
                out,
                "{} cannot hold {rate} Hz — {max} Hz is the most it carries",
                format.extension().to_uppercase()
            ),
            Self::Cancelled => write!(out, "the export was cancelled"),
            Self::Io(why) => write!(out, "{why}"),
        }
    }
}

impl std::error::Error for ExportError {}

/// ⛔ **How far through an export is**, and it is always a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Frames written.
    #[ts(type = "number")]
    pub done: u64,
    /// Frames to write. ⚠ Known before the first one — see [`Plan::preflight`].
    #[ts(type = "number")]
    pub total: u64,
}

impl Progress {
    /// How far through, `0…1`. ⚠ An empty export is done, not stuck at zero.
    #[must_use]
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.done as f64 / self.total as f64
        }
    }
}

impl Plan {
    /// How many frames this plan will write out of a buffer of `frames`.
    #[must_use]
    pub fn frames_of(&self, frames: usize) -> usize {
        let (from, to) = self.range.clamped(frames);
        to - from
    }

    /// ⛔⛔ **EVERYTHING THAT CAN REFUSE, CHECKED BEFORE A SINGLE FRAME IS
    /// RENDERED.**
    ///
    /// ▶ TASK-097: *"fails **before** rendering if the target is unwritable,
    /// not after."* ⚠ Forty minutes of a stem bounce followed by *"cannot write
    /// that file"* is the failure this exists to prevent, and the only way to
    /// prevent it is to ask the questions first.
    ///
    /// ⛔ **It actually opens the file**, rather than inspecting permissions and
    /// reasoning about them. Permissions are not the only reason a write fails —
    /// a path that is a directory, a name the platform refuses, a folder that
    /// does not exist, a file another program is holding — and the only
    /// reliable question is the one the filesystem answers.
    ///
    /// # Errors
    /// [`ExportError`], and every variant here is raised before any work.
    pub fn preflight(&self, frames: usize) -> Result<Progress, ExportError> {
        let progress = self.encodable(frames)?;

        // ⚠ **The folder first**, because "no such directory" and "permission
        // denied" are different sentences and a producer can act on each.
        self.folder_is_there()?;

        // ⛔ **Open it for real.** See the note above.
        let probe = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.path)
            .map_err(|error| ExportError::Unwritable(error.to_string()))?;
        drop(probe);
        // ⚠ **The probe file is removed again if it was ours to make.** A
        // pre-flight that left an empty file behind would be a pre-flight that
        // changed the disk to ask a question.
        if self.path.metadata().is_ok_and(|meta| meta.len() == 0) {
            let _ = std::fs::remove_file(&self.path);
        }

        Ok(progress)
    }

    /// ⛔ **The refusals that are about the bytes, not the disk** — a format
    /// this build cannot write, a rate its encoder would refuse, a range with
    /// nothing in it. [`Self::preflight`]'s first half, and all [`encode`]
    /// asks, since it opens nothing.
    fn encodable(&self, frames: usize) -> Result<Progress, ExportError> {
        self.codec_takes()?;
        let writing = self.frames_of(frames);
        if writing == 0 {
            return Err(ExportError::EmptyRange);
        }
        self.holds(writing as u64)?;
        Ok(Progress {
            done: 0,
            total: writing as u64,
        })
    }

    /// ⛔ **What the encoder refuses before a byte is written** — a format this
    /// build cannot write, and (review item 7) a rate it would refuse at the end
    /// rather than here. Asked by [`Self::encodable`] and by [`Writer::new`].
    fn codec_takes(&self) -> Result<(), ExportError> {
        if !self.format.available() {
            return Err(ExportError::Unavailable(self.format));
        }
        if let Some(max) = self.format.max_rate() {
            if self.sample_rate > max {
                return Err(ExportError::RateTooHigh {
                    format: self.format,
                    rate: self.sample_rate,
                    max,
                });
            }
        }
        Ok(())
    }

    /// ⛔⛔ **WHETHER THE FILE'S HEADER CAN MEASURE `frames`** — review 425.2.
    /// A WAV's and an AIFF's lengths are 32-bit, so past 4 GiB of samples the
    /// file is refused rather than written with a length that lies: 6 h 12 min
    /// of 24-bit stereo at 48 kHz, 46 minutes of float at 192. ⚠ One rule, asked
    /// twice: by [`Self::preflight`] — so a caller that knows its length (an
    /// export streamed as it renders knows it up front) refuses before anything
    /// is rendered, TASK-097's rule — and by [`Writer::finish`] over what was
    /// written.
    ///
    /// # Errors
    /// [`ExportError::Io`], naming FLAC.
    pub fn holds(&self, frames: u64) -> Result<(), ExportError> {
        if !matches!(self.format, Format::Wav | Format::Aiff) {
            return Ok(());
        }
        let payload = frames
            .saturating_mul(u64::from(self.channels.max(1)))
            .saturating_mul(self.depth.bytes() as u64);
        if u32::try_from(payload.saturating_add(64)).is_err() {
            return Err(ExportError::Io(format!(
                "a {} holds at most 4 GB, and this one would be {} MB — choose FLAC for a song this long",
                self.format.extension().to_uppercase(),
                payload / 1_000_000
            )));
        }
        Ok(())
    }

    /// ⚠ **A folder that is not there is said as one**, before anything opens
    /// a file in it — asked by [`Self::preflight`] and by [`FileWriter::create`].
    fn folder_is_there(&self) -> Result<(), ExportError> {
        if let Some(folder) = self.path.parent() {
            if !folder.as_os_str().is_empty() && !folder.is_dir() {
                return Err(ExportError::Unwritable(format!(
                    "there is no folder at {}",
                    folder.display()
                )));
            }
        }
        Ok(())
    }
}

/// ⛔ **A cancellation somebody else can set.**
///
/// ⚠ **An `AtomicBool` rather than a channel**, because the writer only has to
/// *ask*, never to wait — and a channel would put a receive in the middle of a
/// tight write loop.
pub type Cancel = Arc<AtomicBool>;

/// ⛔⛔ **WRITE A BUFFER TO A FILE.**
///
/// `on_progress` is called as frames go down, so a caller can draw a
/// determinate bar. ⚠ **It is called with the total from the start**, not with
/// a total that grows.
///
/// ⛔ **Cancelling leaves NOTHING behind.** The file is removed on the way out
/// of every failure path, including a cancellation — a half-written `.wav` with
/// a plausible header is a file a producer will find later and believe.
///
/// ⚠ Since TASK-422 this is [`FileWriter`] handed the buffer in pieces: one
/// writer, whether the song is held whole or streamed as it renders.
///
/// # Errors
/// [`ExportError`].
pub fn write(
    plan: &Plan,
    samples: &[f32],
    cancel: &Cancel,
    mut on_progress: impl FnMut(Progress),
) -> Result<Progress, ExportError> {
    let frames = samples.len() / usize::from(plan.channels.max(1));
    // ⚠ **Called for its refusals, which is the point of TASK-097's headline
    // rule** — the count it answers is rebuilt below against the clamped range.
    plan.preflight(frames)?;
    let (from, to) = plan.range.clamped(frames);
    let channels = usize::from(plan.channels.max(1));
    let mut writer = FileWriter::create(plan)?;
    let progress = push_range(
        &mut |piece| writer.push(piece),
        samples,
        from,
        to,
        channels,
        cancel,
        &mut on_progress,
    )?;
    writer.finish()?;
    Ok(progress)
}

/// ⛔⛔ **[`write`], INTO MEMORY: THE SAME BYTES, HANDED BACK.**
///
/// ▶ For a caller that hands a file over as bytes rather than saving one — a
/// drag out of the window (`wavelyne_app::dragout`), which wrote each file to
/// a scratch folder, read it back and deleted it, only because this writer
/// knew nothing but a path. ⛔ **One body for both** ([`Writer`]), so a
/// dragged file and an exported one are the same file, byte for byte.
///
/// ⚠ **`plan.path` is never opened**: it names the file the bytes are for,
/// and seeds its dither exactly as `write`'s does. Refused, before any work,
/// for what `write` refuses about the bytes (`Plan::preflight`'s first half);
/// never cancelled, since it is one call.
///
/// # Errors
/// [`ExportError`].
pub fn encode(plan: &Plan, samples: &[f32]) -> Result<Vec<u8>, ExportError> {
    let frames = samples.len() / usize::from(plan.channels.max(1));
    plan.encodable(frames)?;
    let (from, to) = plan.range.clamped(frames);
    let channels = usize::from(plan.channels.max(1));
    let mut writer = Writer::new(plan, std::io::Cursor::new(Vec::new()))?;
    push_range(
        &mut |piece| writer.push(piece),
        samples,
        from,
        to,
        channels,
        &Cancel::default(),
        &mut |_| {},
    )?;
    Ok(writer.finish()?.into_inner())
}

/// ⚠ **Chunked, so cancellation is checked often without checking it per
/// sample.** 4 096 frames is about 85 ms at 48 kHz — fast enough that a press
/// of Cancel feels immediate, rare enough that the atomic load is nothing.
const CHUNK: usize = 4_096;

/// `samples`' frames `from..to` handed to `push` a [`CHUNK`] at a time, the
/// cancellation asked between pieces and the progress told after each.
fn push_range(
    push: &mut dyn FnMut(&[f32]) -> Result<(), ExportError>,
    samples: &[f32],
    from: usize,
    to: usize,
    channels: usize,
    cancel: &Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Progress, ExportError> {
    let mut progress = Progress {
        done: 0,
        total: (to - from) as u64,
    };
    let mut at = from;
    while at < to {
        if cancel.load(Ordering::Relaxed) {
            return Err(ExportError::Cancelled);
        }
        let end = (at + CHUNK).min(to);
        let (start, stop) = (
            (at * channels).min(samples.len()),
            (end * channels).min(samples.len()),
        );
        push(&samples[start..stop])?;
        // ⚠ A buffer whose last frame is short (not a whole number of
        // channels) is padded with silence, as the writer always did.
        let short = (end - at) * channels - (stop - start);
        if short > 0 {
            push(&vec![0.0; short])?;
        }
        progress.done = (end - from) as u64;
        on_progress(progress);
        at = end;
    }
    Ok(progress)
}

/// ⛔ **How many frames go to a codec at a time.**
///
/// ⚠ Chosen so cancellation is checked several times a second on a long bounce
/// without the atomic load costing anything — the same reasoning as the PCM
/// path's chunk, and deliberately the same order of magnitude. ⛔ Since
/// TASK-422 the [`Writer`] gathers whatever it is handed into pieces of exactly
/// this length before a codec sees them, so a file is the same bytes however
/// its caller cut it.
const CODEC_CHUNK: usize = 16_384;

/// ⛔⛔ **THE WRITER THAT STREAMS — TASK-422, FR-129 (*"exports past ten
/// minutes: the cap lifted, the writer streaming to disk"*).**
///
/// ▶ The export rendered the whole song into memory and then wrote it, which is
/// why a song could not be longer than ten minutes: at 192 kHz that buffer was
/// already 0.9 GB. ⛔ **This writes as it is handed samples**, so what it holds
/// is a few blocks, whatever the length of the song:
///
/// - **WAV and AIFF** go straight through to `out`; the header is written
///   first with no length and written again, the same length, by [`Self::finish`]
///   once the length is known — which is why `out` must seek.
/// - **FLAC** is encoded a block at a time (`flacenc`'s own frame encoder, its
///   `STREAMINFO` rewritten at the end with the length and the MD5).
/// - **Ogg Vorbis and MP3** are encoders that already take PCM in pieces.
///
/// ⚠ **Gathered into [`CODEC_CHUNK`]-frame pieces before any codec sees them**,
/// so the bytes do not depend on how the caller cut the song: a render's
/// 2 048-frame blocks and a held buffer's one call write the same file.
///
/// ⚠ **What it holds is measured, not promised** — [`Self::held_bytes`], which
/// `a_twenty_minute_export_holds_what_a_one_minute_one_holds` reads.
pub struct Writer<W: Write + Seek> {
    out: W,
    plan: Plan,
    channels: usize,
    /// Frames handed in so far.
    frames: u64,
    codec: Codec,
}

/// What a [`Writer`] encodes with.
enum Codec {
    /// WAV or AIFF: samples through the dither, straight to the file.
    Pcm(Dither),
    Flac(Box<FlacWriter>),
    Ogg(Box<OggWriter>),
    Mp3(Box<Mp3Writer>),
}

impl<W: Write + Seek> Writer<W> {
    /// A writer of `plan`'s format into `out`, its header written. Refused,
    /// before any byte, for what [`Plan::preflight`] refuses about the bytes —
    /// a format this build cannot write, a rate its encoder would refuse.
    ///
    /// # Errors
    /// [`ExportError`].
    pub fn new(plan: &Plan, mut out: W) -> Result<Self, ExportError> {
        plan.codec_takes()?;
        let channels = usize::from(plan.channels.max(1));
        let codec = match plan.format {
            Format::Wav | Format::Aiff => {
                pcm_header(&mut out, plan, 0, channels).map_err(io_error)?;
                Codec::Pcm(Dither::for_file(
                    plan.dither && plan.depth.takes_dither(),
                    &plan.path,
                ))
            }
            Format::Flac => Codec::Flac(Box::new(FlacWriter::new(plan, channels, &mut out)?)),
            Format::Ogg => Codec::Ogg(Box::new(OggWriter::new(plan, channels))),
            Format::Mp3 => Codec::Mp3(Box::new(Mp3Writer::new(plan, channels))),
        };
        Ok(Self {
            out,
            plan: plan.clone(),
            channels,
            frames: 0,
            codec,
        })
    }

    /// Frames handed in so far.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// ⛔ **What this writer holds in memory, in bytes**: its own buffers, at
    /// their capacity — the gathered piece a codec has not taken yet, the
    /// encoded frame on its way out, an Ogg page being filled. ⚠ Not `out`'s
    /// (a [`FileWriter`] adds its `BufWriter`'s) and not inside the codec
    /// crates, whose state is a frame's worth by their design.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        match &self.codec {
            Codec::Pcm(_) => 0,
            Codec::Flac(flac) => flac.held_bytes(),
            Codec::Ogg(ogg) => ogg.held_bytes(),
            Codec::Mp3(mp3) => mp3.held_bytes(),
        }
    }

    /// The next interleaved samples, any length — a whole number of frames is
    /// expected; a remainder is carried into the next push.
    ///
    /// # Errors
    /// [`ExportError::Io`] when the disk refuses, or the codec does.
    pub fn push(&mut self, samples: &[f32]) -> Result<(), ExportError> {
        match &mut self.codec {
            Codec::Pcm(noise) => {
                for &sample in samples {
                    write_sample(&mut self.out, &self.plan, sample, noise).map_err(io_error)?;
                }
            }
            Codec::Flac(flac) => flac.push(samples, &mut self.out)?,
            Codec::Ogg(ogg) => ogg.push(samples, &mut self.out)?,
            Codec::Mp3(mp3) => mp3.push(samples, &mut self.out)?,
        }
        self.frames += (samples.len() / self.channels) as u64;
        Ok(())
    }

    /// The last of it written and the header made true: `out`, handed back.
    ///
    /// # Errors
    /// [`ExportError::EmptyRange`] when nothing was handed in, or
    /// [`ExportError::Io`].
    pub fn finish(mut self) -> Result<W, ExportError> {
        if self.frames == 0 {
            return Err(ExportError::EmptyRange);
        }
        let frames = usize::try_from(self.frames).unwrap_or(usize::MAX);
        match self.codec {
            Codec::Pcm(_) => {
                // ⛔ **A WAV or an AIFF cannot hold more than 4 GiB**: its
                // lengths are 32-bit — [`Plan::holds`], which `preflight` asks
                // before anything is rendered, asked again of what was written.
                self.plan.holds(self.frames)?;
                let payload = frames
                    .saturating_mul(self.channels)
                    .saturating_mul(self.plan.depth.bytes());
                // ⛔ **An odd-length chunk is padded to an even one** — review
                // item 16. RIFF and IFF chunks are both even-aligned: without the
                // byte a reader that walks the chunks lands one short of whatever
                // follows. The headers count it.
                if payload % 2 == 1 {
                    self.out.write_all(&[0]).map_err(io_error)?;
                }
                self.out.seek(SeekFrom::Start(0)).map_err(io_error)?;
                pcm_header(&mut self.out, &self.plan, frames, self.channels).map_err(io_error)?;
                self.out.seek(SeekFrom::End(0)).map_err(io_error)?;
            }
            Codec::Flac(flac) => flac.finish(&mut self.out)?,
            Codec::Ogg(ogg) => ogg.finish(&mut self.out)?,
            Codec::Mp3(mp3) => mp3.finish(&mut self.out)?,
        }
        self.out.flush().map_err(io_error)?;
        Ok(self.out)
    }
}

/// The header of a WAV or an AIFF of `frames`: the same length whatever
/// `frames` is, so [`Writer::finish`] writes it again in place.
fn pcm_header(out: &mut impl Write, plan: &Plan, frames: usize, channels: usize) -> io::Result<()> {
    match plan.format {
        Format::Aiff => write_aiff_header(out, plan, frames, channels),
        _ => write_wav_header(out, plan, frames * channels * plan.depth.bytes()),
    }
}

fn io_error(error: io::Error) -> ExportError {
    ExportError::Io(error.to_string())
}

/// ⛔⛔ **A FILE WRITTEN AS IT RENDERS — TASK-422.** A [`Writer`] into a
/// temporary beside the target, renamed over it by [`Self::finish`].
///
/// ⛔ **Dropped unfinished, it leaves NOTHING behind** — a cancelled export, a
/// render that failed half-way, a panic: the temporary is removed, and no file
/// with a plausible header waits where the producer will look for a finished
/// one.
pub struct FileWriter {
    writer: Option<Writer<BufWriter<File>>>,
    scratch: PathBuf,
    path: PathBuf,
}

impl FileWriter {
    /// Opens the temporary beside `plan.path` and writes the header.
    ///
    /// # Errors
    /// [`ExportError`]: what [`Writer::new`] refuses, a folder that is not
    /// there, or a file that cannot be created.
    pub fn create(plan: &Plan) -> Result<Self, ExportError> {
        plan.folder_is_there()?;
        let scratch = plan
            .path
            .with_extension(format!("{}.part", plan.format.extension()));
        // ⛔ **A temporary of its own, never what was at its name** — review
        // 425.2 (security), the spool's rule. `File::create` truncated
        // whatever it found, so a link left there had the export written into
        // the file it named: a temporary a killed export left is removed, a
        // link is removed rather than followed, and the file is made new
        // (`create_new` refuses, should the name be taken back in between).
        let unwritable = |error: io::Error| ExportError::Unwritable(error.to_string());
        std::fs::remove_file(&scratch)
            .or_else(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(error)
                }
            })
            .map_err(unwritable)?;
        let file = File::options()
            .write(true)
            .create_new(true)
            .open(&scratch)
            .map_err(unwritable)?;
        let writer = match Writer::new(plan, BufWriter::new(file)) {
            Ok(writer) => writer,
            Err(error) => {
                let _ = std::fs::remove_file(&scratch);
                return Err(error);
            }
        };
        Ok(Self {
            writer: Some(writer),
            scratch,
            path: plan.path.clone(),
        })
    }

    /// Frames written so far.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.writer.as_ref().map_or(0, Writer::frames)
    }

    /// ⛔ **What this writer holds in memory**: [`Writer::held_bytes`] and the
    /// file's own buffer.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.writer
            .as_ref()
            .map_or(0, |writer| writer.held_bytes() + writer.out.capacity())
    }

    /// The next interleaved samples — see [`Writer::push`].
    ///
    /// # Errors
    /// [`ExportError`].
    pub fn push(&mut self, samples: &[f32]) -> Result<(), ExportError> {
        match self.writer.as_mut() {
            Some(writer) => writer.push(samples),
            None => Err(ExportError::Io("the file was already finished".to_owned())),
        }
    }

    /// The file made whole and renamed into place.
    ///
    /// # Errors
    /// [`ExportError`]; the temporary is removed whatever went wrong.
    pub fn finish(mut self) -> Result<u64, ExportError> {
        let Some(writer) = self.writer.take() else {
            return Err(ExportError::Io("the file was already finished".to_owned()));
        };
        let frames = writer.frames();
        let finished = writer.finish().and_then(|out| {
            out.into_inner()
                .map_err(|error| ExportError::Io(error.to_string()))
        });
        match finished {
            Ok(file) => {
                drop(file);
                std::fs::rename(&self.scratch, &self.path).map_err(|error| {
                    let _ = std::fs::remove_file(&self.scratch);
                    ExportError::Io(error.to_string())
                })?;
                Ok(frames)
            }
            Err(error) => {
                let _ = std::fs::remove_file(&self.scratch);
                Err(error)
            }
        }
    }
}

impl Drop for FileWriter {
    fn drop(&mut self) {
        if let Some(writer) = self.writer.take() {
            // ⛔ Unfinished: nothing is left behind.
            drop(writer);
            let _ = std::fs::remove_file(&self.scratch);
        }
    }
}

/// ⛔ **FLAC, a block at a time** — `flacenc`'s own frame encoder over each
/// [`flacenc::config::Encoder::block_size`] frames as they arrive, the
/// `STREAMINFO` written first with no length and again at the end with the
/// length, the frame sizes and the MD5 — what `encode_with_fixed_block_size`
/// builds in memory, written as it goes.
struct FlacWriter {
    config: flacenc::error::Verified<flacenc::config::Encoder>,
    /// An empty stream: its `STREAMINFO` is the header, kept up to date.
    stream: flacenc::component::Stream,
    framebuf: flacenc::source::FrameBuf,
    context: flacenc::source::Context,
    quantiser: FlacQuantiser,
    block: usize,
    channels: usize,
    /// The block being gathered, quantised.
    pending: Vec<i32>,
    /// The encoded frame on its way out.
    sink: flacenc::bitsink::ByteSink,
}

impl FlacWriter {
    fn new(plan: &Plan, channels: usize, out: &mut impl Write) -> Result<Self, ExportError> {
        use flacenc::error::Verify;
        let flac = |error: &dyn std::fmt::Debug| ExportError::Io(format!("{error:?}"));
        let bits = flac_bits(plan.depth);
        let config = flacenc::config::Encoder::default()
            .into_verified()
            .map_err(|error| flac(&error))?;
        let block = config.block_size;
        let mut stream = flacenc::component::Stream::new(plan.sample_rate as usize, channels, bits)
            .map_err(|error| flac(&error))?;
        stream
            .stream_info_mut()
            .set_block_sizes(block, block)
            .map_err(|error| flac(&error))?;
        let mut writer = Self {
            config,
            stream,
            framebuf: flacenc::source::FrameBuf::with_size(channels, block)
                .map_err(|error| flac(&error))?,
            context: flacenc::source::Context::new(bits, channels),
            quantiser: FlacQuantiser::new(plan),
            block,
            channels,
            pending: Vec::with_capacity(block * channels),
            sink: flacenc::bitsink::ByteSink::new(),
        };
        writer.write_header(out)?;
        Ok(writer)
    }

    fn held_bytes(&self) -> usize {
        self.pending.capacity() * std::mem::size_of::<i32>() + self.sink.as_slice().len()
    }

    /// `fLaC` and the `STREAMINFO` as it stands: 42 bytes, whatever it says.
    fn write_header(&mut self, out: &mut impl Write) -> Result<(), ExportError> {
        use flacenc::component::BitRepr;
        self.sink.clear();
        self.stream
            .write(&mut self.sink)
            .map_err(|error| ExportError::Io(format!("{error:?}")))?;
        out.write_all(self.sink.as_slice()).map_err(io_error)
    }

    fn push(&mut self, samples: &[f32], out: &mut impl Write) -> Result<(), ExportError> {
        let whole = self.block * self.channels;
        for &sample in samples {
            self.pending.push(self.quantiser.next(sample));
            if self.pending.len() == whole {
                self.encode(out)?;
            }
        }
        Ok(())
    }

    /// The gathered block (whole frames of it) encoded and written.
    fn encode(&mut self, out: &mut impl Write) -> Result<(), ExportError> {
        use flacenc::component::BitRepr;
        use flacenc::source::Fill;
        let flac = |error: &dyn std::fmt::Debug| ExportError::Io(format!("{error:?}"));
        let whole = self.pending.len() - self.pending.len() % self.channels;
        if whole == 0 {
            return Ok(());
        }
        let block = &self.pending[..whole];
        self.framebuf
            .fill_interleaved(block)
            .map_err(|error| flac(&error))?;
        self.context
            .fill_interleaved(block)
            .map_err(|error| flac(&error))?;
        let number = self.context.current_frame_number().unwrap_or(0);
        let frame = flacenc::encode_fixed_size_frame(
            &self.config,
            &self.framebuf,
            number,
            self.stream.stream_info(),
        )
        .map_err(|error| flac(&error))?;
        self.stream.stream_info_mut().update_frame_info(&frame);
        self.sink.clear();
        frame.write(&mut self.sink).map_err(|error| flac(&error))?;
        out.write_all(self.sink.as_slice()).map_err(io_error)?;
        self.pending.clear();
        Ok(())
    }

    fn finish(mut self, out: &mut (impl Write + Seek)) -> Result<(), ExportError> {
        self.encode(out)?;
        // ⚠ As `encode_with_fixed_block_size` leaves it: the block sizes set
        // before the first frame and narrowed by each, the MD5 of every
        // sample, the length counted.
        let info = self.stream.stream_info_mut();
        info.set_md5_digest(&self.context.md5_digest());
        info.set_total_samples(self.context.total_samples());
        out.seek(SeekFrom::Start(0)).map_err(io_error)?;
        self.write_header(out)?;
        out.seek(SeekFrom::End(0)).map_err(io_error)?;
        Ok(())
    }
}

/// ⛔ **Ogg Vorbis, a piece at a time** — packets from `rusty_vorbis`, framed
/// by [`OggStream`].
struct OggWriter {
    encoder: rusty_vorbis::VorbisEncoder,
    ogg: OggStream,
    channels: usize,
    sample_rate: u32,
    headed: bool,
    pending: Vec<f32>,
}

impl OggWriter {
    fn new(plan: &Plan, channels: usize) -> Self {
        Self {
            encoder: rusty_vorbis::VorbisEncoder::new(rusty_vorbis::VorbisEncoderConfig {
                quality: rusty_vorbis::quality01_from_vorbis_q(OGG_QUALITY),
                ..rusty_vorbis::VorbisEncoderConfig::default()
            }),
            ogg: OggStream::new(0x524F_4E49),
            channels,
            sample_rate: plan.sample_rate,
            headed: false,
            pending: Vec::with_capacity(CODEC_CHUNK * channels),
        }
    }

    fn held_bytes(&self) -> usize {
        self.pending.capacity() * std::mem::size_of::<f32>() + self.ogg.held_bytes()
    }

    fn push(&mut self, samples: &[f32], out: &mut impl Write) -> Result<(), ExportError> {
        let whole = CODEC_CHUNK * self.channels;
        let mut at = 0;
        while at < samples.len() {
            let take = (whole - self.pending.len()).min(samples.len() - at);
            self.pending.extend_from_slice(&samples[at..at + take]);
            at += take;
            if self.pending.len() == whole {
                self.encode(out)?;
            }
        }
        Ok(())
    }

    /// The gathered piece through the encoder, every packet it gives written.
    fn encode(&mut self, out: &mut impl Write) -> Result<(), ExportError> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let stereo = u16::try_from(self.channels).unwrap_or(2);
        self.encoder
            .push_pcm_f32(&self.pending, stereo, self.sample_rate)
            .map_err(|error| ExportError::Io(format!("{error:?}")))?;
        self.pending.clear();

        // ⚠ The three setup headers are only known after the encoder has been
        // configured by the first push, so they go out here — the first pages
        // of the file, as the specification requires.
        if !self.headed {
            let headers = self.encoder.headers();
            for (at, header) in headers.iter().enumerate() {
                self.ogg.packet(out, header, 0, false).map_err(io_error)?;
                // ⚠ The identification header sits alone on the first page.
                if at == 0 {
                    self.ogg.flush_page(out).map_err(io_error)?;
                }
            }
            self.ogg.flush_page(out).map_err(io_error)?;
            self.headed = true;
        }

        while let Ok(packet) = self.encoder.next_packet() {
            if packet.data.is_empty() {
                break;
            }
            self.ogg
                .packet(out, &packet.data, packet.pts, false)
                .map_err(io_error)?;
        }
        Ok(())
    }

    fn finish(mut self, out: &mut impl Write) -> Result<(), ExportError> {
        self.encode(out)?;
        self.encoder.finish();
        // ⚠ The last packets are collected first so the final one can carry
        // the end-of-stream flag, which a player needs to know the file ended
        // rather than was truncated.
        let mut last = Vec::new();
        while let Ok(packet) = self.encoder.next_packet() {
            if packet.data.is_empty() {
                break;
            }
            last.push(packet);
        }
        for (at, packet) in last.iter().enumerate() {
            let end = at + 1 == last.len();
            self.ogg
                .packet(out, &packet.data, packet.pts, end)
                .map_err(io_error)?;
        }
        self.ogg.finish(out).map_err(io_error)
    }
}

/// ⛔ **MP3 — 320 kbps CBR**, a piece at a time.
struct Mp3Writer {
    encoder: rusty_mp3::Mp3Encoder,
    channels: usize,
    sample_rate: u32,
    pending: Vec<f32>,
}

impl Mp3Writer {
    fn new(plan: &Plan, channels: usize) -> Self {
        Self {
            encoder: rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
                bitrate_kbps: MP3_KBPS,
                ..rusty_mp3::Mp3EncoderConfig::default()
            }),
            channels,
            sample_rate: plan.sample_rate,
            pending: Vec::with_capacity(CODEC_CHUNK * channels),
        }
    }

    fn held_bytes(&self) -> usize {
        self.pending.capacity() * std::mem::size_of::<f32>()
    }

    fn push(&mut self, samples: &[f32], out: &mut impl Write) -> Result<(), ExportError> {
        let whole = CODEC_CHUNK * self.channels;
        let mut at = 0;
        while at < samples.len() {
            let take = (whole - self.pending.len()).min(samples.len() - at);
            self.pending.extend_from_slice(&samples[at..at + take]);
            at += take;
            if self.pending.len() == whole {
                self.encode(out)?;
            }
        }
        Ok(())
    }

    fn encode(&mut self, out: &mut impl Write) -> Result<(), ExportError> {
        if self.pending.is_empty() {
            return Ok(());
        }
        self.encoder
            .push_pcm_f32(
                &self.pending,
                u16::try_from(self.channels).unwrap_or(2),
                self.sample_rate,
            )
            .map_err(|error| ExportError::Io(format!("{error:?}")))?;
        self.pending.clear();
        self.drain(out)
    }

    /// Every frame the encoder has ready, written.
    fn drain(&mut self, out: &mut impl Write) -> Result<(), ExportError> {
        while let Ok(packet) = self.encoder.next_packet() {
            if packet.is_empty() {
                break;
            }
            out.write_all(&packet).map_err(io_error)?;
        }
        Ok(())
    }

    fn finish(mut self, out: &mut impl Write) -> Result<(), ExportError> {
        self.encode(out)?;
        self.encoder.finish();
        self.drain(out)
    }
}

/// ⛔ **FLAC is integer-only.** Float is not a thing it can store, so a request
/// for 32-bit float becomes 24-bit — the deepest it does — rather than a
/// refusal. ⚠ Said out loud here because a producer who asked for float and got
/// 24 deserves the reason to exist somewhere.
const fn flac_bits(depth: Depth) -> usize {
    match depth {
        Depth::Int16 => 16,
        Depth::Int24 | Depth::Float32 => 24,
    }
}

/// ⛔ **Float to FLAC's integers, one sample at a time.**
///
/// ⛔⛔ **CRPA22: THROUGH THE WAV PATH'S OWN [`quantise`] AND [`Dither`].** It
/// had its own arithmetic, and it was wrong twice: the 24-bit scale was
/// `32 767 × 256 = 8 388 352` rather than `8 388 607`, so no 24-bit FLAC could
/// reach full scale and the same mix as WAV and as FLAC did not null — and the
/// producer's dither setting was never read. One quantiser means one answer.
struct FlacQuantiser {
    scale: f32,
    noise: Dither,
}

impl FlacQuantiser {
    fn new(plan: &Plan) -> Self {
        let bits = flac_bits(plan.depth);
        let scale = if bits == 16 { 32_767.0 } else { 8_388_607.0 };
        // ⚠ **By the bits actually WRITTEN.** Float asked of FLAC is written at
        // 24 bits, which throws bits away — the one thing dither is for — so
        // [`Depth::takes_dither`] is asked of the depth FLAC writes, not of the
        // label the picker showed.
        let written = Format::Flac.written_depth(plan.depth);
        Self {
            scale,
            noise: Dither::for_file(plan.dither && written.takes_dither(), &plan.path),
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn next(&mut self, sample: f32) -> i32 {
        quantise(sample, &mut self.noise, self.scale) as i32
    }
}

/// ⛔ **The Ogg Vorbis quality**, on Vorbis's own `-q` scale.
///
/// ⚠ **`-q 6`, about 192 kbps**, which is where Vorbis stops being arguable for
/// a mix somebody will listen to rather than master. ⚠ TASK-097A gives Settings
/// the job of making this choosable.
pub const OGG_QUALITY: f64 = 6.0;

/// ⛔ **The MP3 bitrate.**
///
/// ⚠ **320 kbps, and it is not a guess.** MP3 is the format a producer reaches
/// for to *send* a mix, so the one thing it must not do is add audible damage
/// to a reference. ⚠ TASK-097A gives Settings the job of making this
/// choosable; until it does, the default is the one that is hardest to complain
/// about.
pub const MP3_KBPS: u32 = 320;

/// ⛔⛔ **OGG PAGE FRAMING, WRITTEN HERE BECAUSE NOTHING ELSE WILL.**
///
/// `rusty_vorbis` produces Vorbis **packets**; a `.ogg` file is those packets
/// inside Ogg **pages**, and its own page writer is test-only.
///
/// ⚠ **A page is not a packet.** One page carries whole packets, part of one,
/// or several — described by a *segment table* of up-to-255-byte lacing values
/// where a value of exactly 255 means *"and it continues"*. A packet whose
/// length is a multiple of 255 therefore needs a **trailing zero lacing value**,
/// and forgetting it is the classic Ogg muxer bug: the file plays and the last
/// packet is silently joined to the next one.
struct OggStream {
    serial: u32,
    sequence: u32,
    /// Packets waiting to go into the next page.
    laced: Vec<u8>,
    body: Vec<u8>,
    granule: i64,
}

impl OggStream {
    /// What its page being filled holds, in bytes — [`Writer::held_bytes`].
    fn held_bytes(&self) -> usize {
        self.laced.capacity() + self.body.capacity()
    }

    const fn new(serial: u32) -> Self {
        Self {
            serial,
            sequence: 0,
            laced: Vec::new(),
            body: Vec::new(),
            granule: 0,
        }
    }

    /// Adds a packet, flushing a page whenever the segment table fills.
    fn packet(
        &mut self,
        out: &mut impl Write,
        data: &[u8],
        granule: i64,
        end: bool,
    ) -> io::Result<()> {
        self.granule = granule;
        let mut left = data.len();
        let mut at = 0;
        loop {
            let take = left.min(255);
            self.laced.push(u8::try_from(take).unwrap_or(255));
            self.body.extend_from_slice(&data[at..at + take]);
            at += take;
            left -= take;
            // ⛔ **A packet whose length is a multiple of 255 needs a trailing
            // zero**, or the next packet is joined to it. See the type note.
            if take < 255 {
                break;
            }
            if self.laced.len() == 255 {
                self.write_page(out, false)?;
            }
        }
        if self.laced.len() >= 255 {
            self.write_page(out, false)?;
        }
        if end {
            self.write_page(out, true)?;
        }
        Ok(())
    }

    /// Writes whatever is pending as one page.
    fn flush_page(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.laced.is_empty() {
            return Ok(());
        }
        self.write_page(out, false)
    }

    fn finish(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.laced.is_empty() {
            return Ok(());
        }
        self.write_page(out, true)
    }

    fn write_page(&mut self, out: &mut impl Write, end: bool) -> io::Result<()> {
        let mut page = Vec::with_capacity(27 + self.laced.len() + self.body.len());
        page.extend_from_slice(b"OggS");
        page.push(0); // stream structure version
                      // ⚠ Bit 1 is beginning-of-stream, bit 2 is end-of-stream.
        page.push(u8::from(self.sequence == 0) << 1 | u8::from(end) << 2);
        page.extend_from_slice(&self.granule.to_le_bytes());
        page.extend_from_slice(&self.serial.to_le_bytes());
        page.extend_from_slice(&self.sequence.to_le_bytes());
        // ⚠ The checksum goes in as zero and is patched in below.
        page.extend_from_slice(&0_u32.to_le_bytes());
        page.push(u8::try_from(self.laced.len()).unwrap_or(255));
        page.extend_from_slice(&self.laced);
        page.extend_from_slice(&self.body);

        let crc = ogg_crc(&page);
        page[22..26].copy_from_slice(&crc.to_le_bytes());
        out.write_all(&page)?;

        self.sequence += 1;
        self.laced.clear();
        self.body.clear();
        Ok(())
    }
}

/// ⛔ **Ogg's CRC-32, which is NOT the usual one.**
///
/// ⚠ Polynomial `0x04c11db7`, **no input or output reflection and no final
/// XOR** — where the CRC-32 everything else uses reflects both and inverts.
/// Using the common one produces a file that looks right in a hex editor and is
/// rejected by every decoder, which is a long afternoon.
fn ogg_crc(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for byte in bytes {
        crc ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// ⛔ **One sample, at the plan's depth.**
fn write_sample(
    out: &mut impl Write,
    plan: &Plan,
    sample: f32,
    noise: &mut Dither,
) -> io::Result<()> {
    match plan.depth {
        Depth::Float32 => {
            // ⛔ **Nothing is decided.** The mixer works in float, so this is
            // the one depth that is lossless and the one that must not clamp:
            // a bounce a producer intends to master needs its overs intact.
            match plan.format {
                Format::Aiff => out.write_all(&sample.to_be_bytes()),
                _ => out.write_all(&sample.to_le_bytes()),
            }
        }
        Depth::Int16 => {
            let value = quantise(sample, noise, 32_767.0) as i16;
            match plan.format {
                Format::Aiff => out.write_all(&value.to_be_bytes()),
                _ => out.write_all(&value.to_le_bytes()),
            }
        }
        Depth::Int24 => {
            let value = quantise(sample, noise, 8_388_607.0) as i32;
            let bytes = value.to_le_bytes();
            match plan.format {
                // ⚠ Big-endian and the top three bytes, in that order.
                Format::Aiff => out.write_all(&[bytes[2], bytes[1], bytes[0]]),
                _ => out.write_all(&bytes[0..3]),
            }
        }
    }
}

/// ⛔ **Float to integer, with the clamp and the dither in the right order.**
///
/// ⚠ **Dither is added BEFORE rounding and the clamp is applied AFTER**, which
/// is the only order that works: dithering after the round does nothing at all,
/// and clamping before it lets the added noise push a full-scale sample back
/// over.
#[allow(clippy::cast_possible_truncation)]
fn quantise(sample: f32, noise: &mut Dither, scale: f32) -> f32 {
    let dithered = sample * scale + noise.next();
    dithered.round().clamp(-scale - 1.0, scale)
}

/// ⛔ **TPDF dither**, which is the one that decorrelates the error.
///
/// ⚠ **Triangular, from two rectangular draws.** A single uniform draw leaves
/// the quantisation error correlated with the signal, which is audible as the
/// noise floor moving with the music — the thing dither exists to stop.
struct Dither {
    on: bool,
    state: u32,
}

/// The generator's start when nothing better is known. ⚠ Never zero: xorshift
/// stays at zero for ever from zero.
const DITHER_SEED: u32 = 0x2545_F491;

impl Dither {
    /// ⚠ From the one fixed seed — the gates' generator. A file is dithered
    /// through [`Self::for_file`].
    #[cfg(test)]
    const fn new(on: bool) -> Self {
        Self {
            on,
            state: DITHER_SEED,
        }
    }

    /// ⛔⛔ **A GENERATOR OF THIS FILE'S OWN** — review item 16, 2026-09-25.
    ///
    /// ▶ Every file started from the one constant, so every stem of an export
    /// carried the SAME noise, sample for sample. Summed on somebody's mixer,
    /// thirty-two stems' dither added coherently — 30 dB of it where
    /// independent noise adds 15 — a noise floor the producer never had.
    ///
    /// ⚠ **Seeded from the file's path** (FNV-1a), not from a clock: stems have
    /// different paths, so their noise is independent, and the same export to
    /// the same place is the same bytes — a bounce stays reproducible.
    fn for_file(on: bool, path: &Path) -> Self {
        let mut hash: u32 = 0x811C_9DC5;
        for byte in path.to_string_lossy().bytes() {
            hash ^= u32::from(byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        Self {
            on,
            state: if hash == 0 { DITHER_SEED } else { hash },
        }
    }

    fn draw(&mut self) -> f32 {
        // ⚠ xorshift32: enough for noise, and no dependency.
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        #[allow(clippy::cast_precision_loss)]
        {
            self.state as f32 / u32::MAX as f32
        }
    }

    fn next(&mut self) -> f32 {
        if !self.on {
            return 0.0;
        }
        // ⚠ Two draws minus one gives a triangular distribution over ±1 LSB.
        self.draw() - self.draw()
    }
}

fn write_wav_header(out: &mut impl Write, plan: &Plan, payload: usize) -> io::Result<()> {
    let block_align = plan.channels * (plan.depth.bits() / 8);
    let byte_rate = plan.sample_rate * u32::from(block_align);
    let payload = u32::try_from(payload).unwrap_or(u32::MAX);
    // ⛔ 1 is PCM, 3 is IEEE float. A 24-bit file tagged as float opens as
    // noise in half the software that reads it.
    let tag: u16 = if plan.depth == Depth::Float32 { 3 } else { 1 };
    // ⚠ The RIFF size counts the `data` chunk's pad byte; `data`'s own size
    // does not — see the pad in `write_into`.
    let pad = payload & 1;

    out.write_all(b"RIFF")?;
    out.write_all(&payload.saturating_add(36 + pad).to_le_bytes())?;
    out.write_all(b"WAVE")?;
    out.write_all(b"fmt ")?;
    out.write_all(&16_u32.to_le_bytes())?;
    out.write_all(&tag.to_le_bytes())?;
    out.write_all(&plan.channels.to_le_bytes())?;
    out.write_all(&plan.sample_rate.to_le_bytes())?;
    out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&plan.depth.bits().to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&payload.to_le_bytes())?;
    Ok(())
}

fn write_aiff_header(
    out: &mut impl Write,
    plan: &Plan,
    frames: usize,
    channels: usize,
) -> io::Result<()> {
    let payload = frames * channels * plan.depth.bytes();
    let ssnd = u32::try_from(payload + 8).unwrap_or(u32::MAX);
    let float = plan.depth == Depth::Float32;
    // ⛔⛔ **CRPA3: AN AIFF-C `COMM` IS NOT AN AIFF `COMM`.** After the rate it
    // carries a compression type and a Pascal-string name, and the file carries
    // an `FVER`. This wrote AIFF's 18-byte `COMM` and no `FVER` into an `AIFC`,
    // which a strict reader refuses and a lenient one reads four bytes of
    // `SSND` as the compression type.
    let name_bytes = u32::try_from(pstring_len(AIFC_FLOAT_NAME)).unwrap_or(0);
    let comm: u32 = if float { 18 + 4 + name_bytes } else { 18 };
    let fver: u32 = if float { 8 + 4 } else { 0 };
    // ⚠ `FORM` counts `SSND`'s pad byte; `SSND`'s own size does not — see the
    // pad in `write_into`.
    let pad = u32::from(payload % 2 == 1);
    let form = (4 + fver + 8 + comm + 8 + pad).saturating_add(ssnd);

    out.write_all(b"FORM")?;
    out.write_all(&form.to_be_bytes())?;
    // ⛔ **`AIFC` for float, `AIFF` for integer.** Float samples are an AIFF-C
    // extension; writing them into a plain `AIFF` produces a file that some
    // software opens as silence and some refuses.
    out.write_all(if float { b"AIFC" } else { b"AIFF" })?;

    if float {
        // ⚠ The AIFF-C version stamp, which the specification requires and
        // Apple's own reader checks: version 1, `0xA2805140`.
        out.write_all(b"FVER")?;
        out.write_all(&4_u32.to_be_bytes())?;
        out.write_all(&AIFC_VERSION_1.to_be_bytes())?;
    }

    out.write_all(b"COMM")?;
    out.write_all(&comm.to_be_bytes())?;
    out.write_all(&u16::try_from(channels).unwrap_or(2).to_be_bytes())?;
    out.write_all(&u32::try_from(frames).unwrap_or(u32::MAX).to_be_bytes())?;
    out.write_all(&plan.depth.bits().to_be_bytes())?;
    out.write_all(&extended80(f64::from(plan.sample_rate)))?;
    if float {
        // ⛔ `fl32` — 32-bit IEEE float, big-endian, the type Core Audio and
        // libsndfile both write and read.
        out.write_all(b"fl32")?;
        write_pstring(out, AIFC_FLOAT_NAME)?;
    }

    out.write_all(b"SSND")?;
    out.write_all(&ssnd.to_be_bytes())?;
    // ⚠ Offset and block size, both zero — the samples start immediately.
    out.write_all(&0_u32.to_be_bytes())?;
    out.write_all(&0_u32.to_be_bytes())?;
    Ok(())
}

/// The AIFF-C version stamp for version 1 — the only version there is.
const AIFC_VERSION_1: u32 = 0xA280_5140;

/// The human-readable name of the `fl32` compression type.
const AIFC_FLOAT_NAME: &[u8] = b"32-bit floating point";

/// ⚠ **A Pascal string's size on disk**: a count byte, the bytes, and a pad
/// byte when that total is odd — IFF chunks are even-aligned within.
const fn pstring_len(text: &[u8]) -> usize {
    let raw = 1 + text.len();
    raw + (raw & 1)
}

fn write_pstring(out: &mut impl Write, text: &[u8]) -> io::Result<()> {
    out.write_all(&[u8::try_from(text.len()).unwrap_or(u8::MAX)])?;
    out.write_all(text)?;
    if (1 + text.len()) & 1 == 1 {
        out.write_all(&[0])?;
    }
    Ok(())
}

/// ⛔ **AIFF stores its sample rate as an 80-bit IEEE 754 extended float**, a
/// format nothing else in this product uses and nothing in Rust provides.
///
/// ⚠ Written out by hand: sign, a 15-bit exponent biased by 16 383, and a
/// 64-bit mantissa **with its leading 1 explicit** — which is the part that is
/// different from every other float and the part that is got wrong.
///
/// ⛔⛔ **CRPA3: AND IT WAS GOT WRONG.** The mantissa was normalised into
/// `[0.5, 1)` and then written as though it were `[1, 2)` — so the exponent
/// was one too high and every AIFF claimed TWICE its rate: 44.1 kHz as 88.2,
/// played an octave up at double speed by every other program. The old gate
/// decoded with the same off-by-one and passed. ▶ Normalised into `[1, 2)`
/// here, where bit 63 of the mantissa IS the explicit leading 1.
fn extended80(value: f64) -> [u8; 10] {
    let mut out = [0_u8; 10];
    if value <= 0.0 {
        return out;
    }
    let mut exponent = 16_383_i32;
    let mut mantissa = value;
    while mantissa >= 2.0 {
        mantissa /= 2.0;
        exponent += 1;
    }
    while mantissa < 1.0 {
        mantissa *= 2.0;
        exponent -= 1;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bits = (mantissa * 2.0_f64.powi(63)) as u64;
    out[0..2].copy_from_slice(&(exponent as u16).to_be_bytes());
    out[2..10].copy_from_slice(&bits.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The whole-buffer encoders the streaming [`Writer`] replaced (TASK-422), kept
    /// word for word as the reference it is held to**: `the_streaming_writer_writes_what_the_whole_buffer_writer_wrote`
    /// compares every format's bytes against these.
    mod whole_buffer {
        use super::super::*;

        /// ⚠ A unit, so the codec arms all return the same shape as each other.
        pub(super) struct ExportUnit;

        /// ⛔ FLAC — lossless, so [`Depth`] is honoured exactly.
        #[allow(clippy::too_many_arguments)]
        pub(super) fn encode_flac(
            out: &mut impl Write,
            plan: &Plan,
            samples: &[f32],
            channels: usize,
            cancel: &Cancel,
            progress: &mut Progress,
            on_progress: &mut impl FnMut(Progress),
        ) -> Result<ExportUnit, ExportError> {
            use flacenc::component::BitRepr;
            use flacenc::error::Verify;

            let bits = flac_bits(plan.depth);
            let mut quantiser = FlacQuantiser::new(plan);

            let mut pcm: Vec<i32> = Vec::with_capacity(samples.len());
            for chunk in samples.chunks(CODEC_CHUNK * channels) {
                if cancel.load(Ordering::Relaxed) {
                    return Err(ExportError::Cancelled);
                }
                for sample in chunk {
                    pcm.push(quantiser.next(*sample));
                }
                progress.done = (pcm.len() / channels) as u64;
                on_progress(*progress);
            }

            let config = flacenc::config::Encoder::default()
                .into_verified()
                .map_err(|error| ExportError::Io(format!("{error:?}")))?;
            let source = flacenc::source::MemSource::from_samples(
                &pcm,
                channels,
                bits,
                plan.sample_rate as usize,
            );
            let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
                .map_err(|error| ExportError::Io(format!("{error:?}")))?;

            let mut sink = flacenc::bitsink::ByteSink::new();
            stream
                .write(&mut sink)
                .map_err(|error| ExportError::Io(format!("{error:?}")))?;
            out.write_all(sink.as_slice())
                .map_err(|error| ExportError::Io(error.to_string()))?;
            Ok(ExportUnit)
        }

        /// ⛔ **Ogg Vorbis** — packets from `rusty_vorbis`, framed by [`OggStream`].
        #[allow(clippy::too_many_arguments)]
        pub(super) fn encode_ogg(
            out: &mut impl Write,
            plan: &Plan,
            samples: &[f32],
            channels: usize,
            cancel: &Cancel,
            progress: &mut Progress,
            on_progress: &mut impl FnMut(Progress),
        ) -> Result<ExportUnit, ExportError> {
            let mut encoder = rusty_vorbis::VorbisEncoder::new(rusty_vorbis::VorbisEncoderConfig {
                quality: rusty_vorbis::quality01_from_vorbis_q(OGG_QUALITY),
                ..rusty_vorbis::VorbisEncoderConfig::default()
            });

            let mut ogg = OggStream::new(0x524F_4E49);
            let stereo = u16::try_from(channels).unwrap_or(2);
            let mut written = 0_usize;
            let mut headed = false;

            for chunk in samples.chunks(CODEC_CHUNK * channels) {
                if cancel.load(Ordering::Relaxed) {
                    return Err(ExportError::Cancelled);
                }
                encoder
                    .push_pcm_f32(chunk, stereo, plan.sample_rate)
                    .map_err(|error| ExportError::Io(format!("{error:?}")))?;

                // ⛔⛔ **THE HEADERS ARE WRITTEN AFTER THE FIRST PUSH, NOT BEFORE IT.**
                //
                // ⚠ `VorbisEncoder::new` takes only a quality and a bitrate hint; the
                // encoder learns its **rate and channel count from the first
                // `push_pcm_f32`**, and `headers()` answers for a 0 Hz mono stream until
                // it has. Writing them first produces a file whose identification
                // header disagrees with its audio — which decodes as silence or as
                // noise, depending on the decoder.
                if !headed {
                    // ⛔ **The identification header gets a page of its own.** That is
                    // the specification, not a preference: a decoder reads it from the
                    // first page of the stream, and one that shares a page with the
                    // comment header is a file half the world refuses.
                    let headers = encoder.headers();
                    for (at, header) in headers.iter().enumerate() {
                        ogg.packet(out, header, 0, false)
                            .map_err(|error| ExportError::Io(error.to_string()))?;
                        if at == 0 {
                            ogg.flush_page(out)
                                .map_err(|error| ExportError::Io(error.to_string()))?;
                        }
                    }
                    ogg.flush_page(out)
                        .map_err(|error| ExportError::Io(error.to_string()))?;
                    headed = true;
                }

                while let Ok(packet) = encoder.next_packet() {
                    if packet.data.is_empty() {
                        break;
                    }
                    ogg.packet(out, &packet.data, packet.pts, false)
                        .map_err(|error| ExportError::Io(error.to_string()))?;
                }
                written += chunk.len() / channels;
                progress.done = written as u64;
                on_progress(*progress);
            }

            encoder.finish();
            let mut last = Vec::new();
            while let Ok(packet) = encoder.next_packet() {
                if packet.data.is_empty() {
                    break;
                }
                last.push(packet);
            }
            for (at, packet) in last.iter().enumerate() {
                // ⛔ **The final page carries the end-of-stream flag.** Without it a
                // decoder cannot tell a finished file from a truncated one, and several
                // report the last seconds as corrupt.
                let end = at + 1 == last.len();
                ogg.packet(out, &packet.data, packet.pts, end)
                    .map_err(|error| ExportError::Io(error.to_string()))?;
            }
            ogg.finish(out)
                .map_err(|error| ExportError::Io(error.to_string()))?;
            Ok(ExportUnit)
        }

        /// ⛔ **MP3** — raw Layer III frames, which is what a `.mp3` file is.
        #[allow(clippy::too_many_arguments)]
        pub(super) fn encode_mp3(
            out: &mut impl Write,
            plan: &Plan,
            samples: &[f32],
            channels: usize,
            cancel: &Cancel,
            progress: &mut Progress,
            on_progress: &mut impl FnMut(Progress),
        ) -> Result<ExportUnit, ExportError> {
            let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
                bitrate_kbps: MP3_KBPS,
                ..rusty_mp3::Mp3EncoderConfig::default()
            });

            let mut written = 0_usize;
            for chunk in samples.chunks(CODEC_CHUNK * channels) {
                if cancel.load(Ordering::Relaxed) {
                    return Err(ExportError::Cancelled);
                }
                encoder
                    .push_pcm_f32(
                        chunk,
                        u16::try_from(channels).unwrap_or(2),
                        plan.sample_rate,
                    )
                    .map_err(|error| ExportError::Io(format!("{error:?}")))?;
                while let Ok(packet) = encoder.next_packet() {
                    if packet.is_empty() {
                        break;
                    }
                    out.write_all(&packet)
                        .map_err(|error| ExportError::Io(error.to_string()))?;
                }
                written += chunk.len() / channels;
                progress.done = written as u64;
                on_progress(*progress);
            }

            encoder.finish();
            while let Ok(packet) = encoder.next_packet() {
                if packet.is_empty() {
                    break;
                }
                out.write_all(&packet)
                    .map_err(|error| ExportError::Io(error.to_string()))?;
            }
            Ok(ExportUnit)
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("wavelyne-export-{name}"));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn plan(path: PathBuf, format: Format, depth: Depth) -> Plan {
        Plan {
            path,
            format,
            depth,
            sample_rate: 48_000,
            channels: 2,
            range: Range::all(),
            dither: false,
        }
    }

    /// A second of a quiet tone.
    fn tone(frames: usize) -> Vec<f32> {
        (0..frames * 2)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = (n / 2) as f32 / 40.0;
                0.5 * phase.sin()
            })
            .collect()
    }

    fn never() -> Cancel {
        Arc::new(AtomicBool::new(false))
    }

    // ── The rule that matters most ────────────────────────────────────────

    /// ⛔⛔ **TASK-097's headline rule.**
    #[test]
    fn an_unwritable_target_is_refused_before_anything_is_rendered() {
        let path = std::env::temp_dir()
            .join("wavelyne-export-no-such-folder")
            .join("bounce.wav");
        let plan = plan(path, Format::Wav, Depth::Int24);

        // ⚠ `preflight` is a separate call precisely so a caller can make it
        // before rendering. This asserts it refuses without being handed a
        // single sample.
        let refusal = plan
            .preflight(48_000)
            .expect_err("a missing folder was accepted");

        assert!(matches!(refusal, ExportError::Unwritable(_)), "{refusal:?}");
    }

    /// ⛔ **A file being written never writes through what was at its
    /// temporary's name** — review 425.2 (security), the spool's rule
    /// (`wavelyne_app::spool`). ▶ `FileWriter::create` opened the `.part`
    /// beside the target with `File::create`, truncating whatever it found: a
    /// link left at that name had the export written into the file it named.
    /// ⚠ A hard link stands in for a planted symbolic one (no privilege needed).
    #[test]
    fn a_file_writer_never_writes_through_a_link_at_its_temporary() {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-export-planted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let precious = dir.join("precious.txt");
        std::fs::write(&precious, b"keep me").expect("written");
        let target = dir.join("mix.wav");
        std::fs::hard_link(&precious, dir.join("mix.wav.part")).expect("a link at the temporary");

        let mut writer =
            FileWriter::create(&plan(target.clone(), Format::Wav, Depth::Int16)).expect("opens");
        writer.push(&tone(4_800)).expect("writes");
        writer.finish().expect("finishes");

        assert_eq!(
            std::fs::read(&precious).expect("still there"),
            b"keep me",
            "⛔ the export was written through a link at its temporary"
        );
        assert!(std::fs::read(&target)
            .expect("the mix")
            .starts_with(b"RIFF"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔⛔ **A WAV OR AN AIFF PAST 4 GiB IS REFUSED BEFORE ANYTHING IS
    /// RENDERED** — TASK-097's rule, review 425.2. ▶ Since TASK-422 lifted the
    /// ten-minute cap, the 32-bit length was asked only by [`Writer::finish`]:
    /// a 47-minute set at 192 kHz in float WAV rendered whole, wrote 4 GB, and
    /// was refused at the end. ⚠ `preflight` knows the length, so it asks.
    #[test]
    fn a_wav_or_an_aiff_past_four_gigabytes_is_refused_before_anything_is_rendered() {
        // ⚠ 47 minutes of float stereo at 192 kHz: 4.33 GB of samples.
        let frames = 47 * 60 * 192_000;
        for format in [Format::Wav, Format::Aiff] {
            let path = scratch(&format!("too-long.{}", format.extension()));
            let plan = Plan {
                sample_rate: 192_000,
                ..plan(path.clone(), format, Depth::Float32)
            };
            let refusal = plan
                .preflight(frames)
                .expect_err("⛔ a file its header cannot measure was accepted");
            assert!(refusal.to_string().contains("FLAC"), "{refusal}");
            assert!(!path.exists());
        }
        // ⚠ FLAC's lengths are 36-bit, and a song a minute shorter fits a WAV.
        let flac = Plan {
            sample_rate: 192_000,
            ..plan(scratch("too-long.flac"), Format::Flac, Depth::Float32)
        };
        flac.preflight(frames).expect("a FLAC holds it");
        let wav = Plan {
            sample_rate: 192_000,
            ..plan(scratch("long-enough.wav"), Format::Wav, Depth::Float32)
        };
        wav.preflight(46 * 60 * 192_000)
            .expect("46 minutes fit a WAV");
    }

    /// ⛔ **`encode` is `write`'s bytes, in memory** — for every format and
    /// with the dither on, because the dither is seeded by the plan's path and
    /// the path is the one thing `encode` never opens. ⚠ A drag out of the
    /// window hands these bytes over (`wavelyne_app::dragout`), so a dragged
    /// file and an exported one must be the same file.
    #[test]
    fn encoding_in_memory_is_the_file_write_puts_on_disk() {
        let samples = tone(12_000);
        for &format in Format::ALL {
            for &depth in Depth::ALL {
                let path = scratch(&format!("encode-{depth:?}.{}", format.extension()));
                let plan = Plan {
                    dither: true,
                    ..plan(path.clone(), format, depth)
                };
                write(&plan, &samples, &never(), |_| {}).expect("written");
                let on_disk = std::fs::read(&path).expect("read back");
                let _ = std::fs::remove_file(&path);

                let in_memory = encode(&plan, &samples).expect("encoded");
                assert!(
                    in_memory == on_disk,
                    "{format:?} at {depth:?}: encode and write disagree"
                );
                assert!(!path.exists(), "encode touched the disk");
            }
        }
        // ⚠ And it refuses what `write` refuses, before any work.
        let empty = plan(scratch("encode-empty.wav"), Format::Wav, Depth::Int24);
        assert!(matches!(encode(&empty, &[]), Err(ExportError::EmptyRange)));
    }

    #[test]
    fn the_preflight_does_not_leave_a_file_behind() {
        // ⚠ A check that changed the disk to ask a question would be a check
        // that leaves an empty `.wav` in a producer's bounce folder.
        let path = scratch("probe.wav");
        let plan = plan(path.clone(), Format::Wav, Depth::Int24);

        plan.preflight(1_000).expect("writable");

        assert!(!path.exists(), "the pre-flight left its probe behind");
    }

    #[test]
    fn every_format_the_picker_shows_can_actually_be_written() {
        // GATE: a picker that offered a format and then failed would be worse
        // than one that says so - TASK-097A's own rule, and the reason
        // `available()` survives even though it answers true for all five.
        for format in Format::ALL {
            assert!(
                format.available(),
                "{} is listed and this build cannot write it",
                format.extension()
            );
        }
    }

    #[test]
    fn depth_means_nothing_to_a_lossy_format_and_the_type_says_so() {
        // A picker offering "32-bit float MP3" would be offering a combination
        // that cannot exist.
        assert!(Format::Wav.lossless());
        assert!(Format::Aiff.lossless());
        assert!(Format::Flac.lossless());
        assert!(!Format::Ogg.lossless());
        assert!(!Format::Mp3.lossless());
    }

    // -- The three codecs, and each is checked as a FILE ------------------

    /// A FLAC FILE, CHECKED BY ITS MAGIC AND ITS SIZE.
    ///
    /// NOT "the encoder returned Ok". The whole risk of a codec is that it
    /// produces bytes nothing else will open, so the gate asks the questions a
    /// decoder asks: the stream marker, and that there is audio after it.
    #[test]
    fn a_flac_is_a_flac() {
        let path = scratch("bounce.flac");
        let plan = plan(path.clone(), Format::Flac, Depth::Int24);

        write(&plan, &tone(48_000), &never(), |_| {}).expect("wrote");

        let bytes = std::fs::read(&path).expect("read");
        assert_eq!(&bytes[0..4], b"fLaC", "no FLAC stream marker");
        assert!(bytes.len() > 1_000, "a FLAC of {} bytes", bytes.len());
        let _ = std::fs::remove_file(&path);
    }

    /// AN OGG FILE, CHECKED PAGE BY PAGE AGAINST THE SPECIFICATION.
    ///
    /// `rusty_vorbis` is version 0.1.1 - the first pure-Rust Vorbis encoder -
    /// and the Ogg framing around it is Wavelyne's own. So this is gated by
    /// STRUCTURE rather than by the encoder's opinion of itself: the capture
    /// pattern, the CRC of every page, and the three setup headers.
    #[test]
    fn an_ogg_is_a_valid_ogg_stream() {
        let path = scratch("bounce.ogg");
        let plan = plan(path.clone(), Format::Ogg, Depth::Float32);

        write(&plan, &tone(48_000), &never(), |_| {}).expect("wrote");

        let bytes = std::fs::read(&path).expect("read");
        assert_eq!(&bytes[0..4], b"OggS", "no Ogg capture pattern");

        // Every page's CRC is checked, which is the one thing a muxer gets
        // wrong that still looks right in a hex editor - Ogg's CRC-32 is
        // unreflected with no final XOR, unlike the common one.
        let mut at = 0_usize;
        let mut pages = 0;
        let mut first_page_packets = 0;
        while at + 27 <= bytes.len() {
            assert_eq!(&bytes[at..at + 4], b"OggS", "page {pages} lost its magic");
            let segments = bytes[at + 26] as usize;
            let table = &bytes[at + 27..at + 27 + segments];
            let body: usize = table.iter().map(|n| *n as usize).sum();
            let end = at + 27 + segments + body;

            // NOTE: the CRC ALGORITHM is checked against an external vector
            // in `the_ogg_crc_is_oggs_and_not_the_common_one` - re-deriving it
            // here with the same function that wrote it would be an identity
            // that passes for any algorithm at all.
            let mut page = bytes[at..end].to_vec();
            let claimed = u32::from_le_bytes([page[22], page[23], page[24], page[25]]);
            page[22..26].copy_from_slice(&0_u32.to_le_bytes());
            assert_eq!(
                ogg_crc(&page),
                claimed,
                "page {pages} carries a checksum the writer did not produce"
            );

            if pages == 0 {
                first_page_packets = segments;
                // Bit 1 of the header type is beginning-of-stream.
                assert_eq!(
                    bytes[at + 5] & 0x02,
                    0x02,
                    "the first page is not marked BOS"
                );
            }
            pages += 1;
            at = end;
        }
        assert_eq!(at, bytes.len(), "the file has a trailing partial page");
        assert!(
            pages >= 3,
            "only {pages} pages - this is not a Vorbis stream"
        );
        // The identification header is alone on the first page.
        assert_eq!(
            first_page_packets, 1,
            "the identification header shares its page, which half the world refuses"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// OGG'S CRC-32 IS NOT THE COMMON ONE, AND THIS IS THE GATE THAT KNOWS IT.
    ///
    /// Polynomial 0x04c11db7, initial value zero, NO input or output
    /// reflection and NO final XOR - where the CRC-32 in every zip file and
    /// every `crc32` function reflects both and inverts. Using the common one
    /// produces a file that looks right in a hex editor and is rejected by
    /// every decoder.
    ///
    /// THE FIRST DRAFT OF THIS GATE WAS WORTHLESS AND WAS CAUGHT BY WATCHING IT
    /// FAIL. It walked the written pages and recomputed each checksum with
    /// `ogg_crc` - the same function that wrote them - so swapping in the
    /// common reflected CRC-32 changed both sides and all 37 tests stayed
    /// green. A gate that asks the product's own predicate on both sides is an
    /// identity. This one holds it against an EXTERNAL value.
    #[test]
    fn the_ogg_crc_is_oggs_and_not_the_common_one() {
        // The standard check string for a CRC configuration, and the value this
        // configuration is defined to produce for it. Computed independently.
        assert_eq!(
            ogg_crc(b"123456789"),
            0x89A1_897F,
            "this is not poly 0x04c11db7 / init 0 / unreflected"
        );
        // The common reflected CRC-32 answers 0xCBF43926 for the same string,
        // so a gate that passes above cannot be running that one.
        assert_ne!(ogg_crc(b"123456789"), 0xCBF4_3926);
        assert_eq!(ogg_crc(b""), 0);
        assert_eq!(ogg_crc(b"OggS"), 0x5FB0_A94F);
    }

    #[test]
    fn the_ogg_identification_header_says_the_rate_the_audio_is_at() {
        // THE BUG THIS CATCHES. `VorbisEncoder` learns its rate from the FIRST
        // PUSH, not from its config - so headers written before any audio
        // describe a 0 Hz mono stream, and the file decodes as silence or as
        // noise depending on the decoder.
        let path = scratch("rate.ogg");
        let mut plan = plan(path.clone(), Format::Ogg, Depth::Float32);
        plan.sample_rate = 48_000;

        write(&plan, &tone(24_000), &never(), |_| {}).expect("wrote");

        let bytes = std::fs::read(&path).expect("read");
        // The identification packet begins after the 27-byte page header and
        // its one-entry segment table.
        let packet = &bytes[28..];
        assert_eq!(&packet[1..7], b"vorbis", "not an identification header");
        let channels = packet[11];
        let rate = u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]);
        assert_eq!(channels, 2, "the header claims {channels} channels");
        assert_eq!(rate, 48_000, "the header claims {rate} Hz");
        let _ = std::fs::remove_file(&path);
    }

    /// AN MP3, AND ITS LICENCE IS THE POINT.
    ///
    /// TASK-097A said MP3 was a Q4 question because "every mature one (LAME,
    /// Shine) is LGPL". `mp3lame-encoder` and `mp3lame-sys` ARE LGPL-3.0 -
    /// checked, and rejected. `rusty_mp3` is Apache-2.0 and pure Rust, and
    /// `cargo deny check licenses` passes with `deny.toml` untouched.
    #[test]
    fn an_mp3_is_a_sequence_of_layer_iii_frames() {
        let path = scratch("bounce.mp3");
        let plan = plan(path.clone(), Format::Mp3, Depth::Int16);

        write(&plan, &tone(48_000), &never(), |_| {}).expect("wrote");

        let bytes = std::fs::read(&path).expect("read");
        assert!(bytes.len() > 1_000, "an MP3 of {} bytes", bytes.len());
        // The frame sync: eleven set bits. A .mp3 is nothing but frames, so the
        // first two bytes are the first one's sync word.
        assert_eq!(bytes[0], 0xFF, "no frame sync at the start");
        assert_eq!(bytes[1] & 0xE0, 0xE0, "the sync word is incomplete");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_compressed_export_reports_determinate_progress_too() {
        // A codec's packet count is not known in advance, so a bar driven by
        // OUTPUT would have a denominator nobody can supply. These are driven
        // by INPUT frames, which are known - see `encode_compressed`.
        for format in [Format::Flac, Format::Ogg, Format::Mp3] {
            let path = scratch(&format!("prog.{}", format.extension()));
            let plan = plan(path.clone(), format, Depth::Int16);
            let mut seen: Vec<Progress> = Vec::new();

            write(&plan, &tone(60_000), &never(), |p| seen.push(p)).expect("wrote");

            assert!(!seen.is_empty(), "{} reported nothing", format.extension());
            assert!(
                seen.iter().all(|p| p.total == 60_000),
                "{}'s total moved",
                format.extension()
            );
            assert_eq!(seen.last().map(|p| p.done), Some(60_000));
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn cancelling_a_compressed_export_leaves_nothing_either() {
        for format in [Format::Flac, Format::Ogg, Format::Mp3] {
            let path = scratch(&format!("cancel.{}", format.extension()));
            let plan = plan(path.clone(), format, Depth::Int16);
            let cancel = Arc::new(AtomicBool::new(true));

            let outcome = write(&plan, &tone(60_000), &cancel, |_| {});

            assert_eq!(outcome, Err(ExportError::Cancelled));
            assert!(!path.exists(), "{} left a file", format.extension());
        }
    }

    #[test]
    fn a_lossy_export_is_smaller_than_the_pcm_it_came_from() {
        // The cheapest possible check that a codec did something. An encoder
        // that silently passed PCM through would produce a file the size of the
        // input, and every other gate here would still pass.
        let frames = 48_000;
        let pcm = tone(frames);
        for format in [Format::Ogg, Format::Mp3] {
            let path = scratch(&format!("small.{}", format.extension()));
            let plan = plan(path.clone(), format, Depth::Int16);

            write(&plan, &pcm, &never(), |_| {}).expect("wrote");

            let size = std::fs::metadata(&path).expect("stat").len();
            let raw = (frames * 2 * 2) as u64;
            assert!(
                size < raw,
                "{} produced {size} bytes from {raw} of PCM",
                format.extension()
            );
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn an_empty_range_is_refused_rather_than_writing_a_headers_only_file() {
        let mut plan = plan(scratch("empty.wav"), Format::Wav, Depth::Int24);
        plan.range = Range { from: 500, to: 500 };
        assert_eq!(plan.preflight(1_000), Err(ExportError::EmptyRange));
    }

    #[test]
    fn a_range_beyond_the_end_is_empty_rather_than_the_whole_song() {
        // ⚠ A producer who typed a bar number past the end should get nothing
        // and be told — not a full-length bounce that ignored what they asked.
        let range = Range {
            from: 9_000,
            to: 9_500,
        };
        assert_eq!(range.clamped(1_000), (1_000, 1_000));
    }

    // ── Cancellation leaves nothing ───────────────────────────────────────

    #[test]
    fn cancelling_leaves_no_file_at_all() {
        // ⛔⛔ **A half-written `.wav` with a plausible header is a file a
        // producer will find later and believe.**
        let path = scratch("cancelled.wav");
        let plan = plan(path.clone(), Format::Wav, Depth::Int24);
        let cancel = Arc::new(AtomicBool::new(true));

        let outcome = write(&plan, &tone(48_000), &cancel, |_| {});

        assert_eq!(outcome, Err(ExportError::Cancelled));
        assert!(!path.exists(), "a cancelled export left {}", path.display());
        assert!(
            !path.with_extension("wav.part").exists(),
            "a cancelled export left its scratch file"
        );
    }

    #[test]
    fn cancelling_partway_through_still_leaves_nothing() {
        let path = scratch("midway.wav");
        let plan = plan(path.clone(), Format::Wav, Depth::Int16);
        let cancel = never();
        let flag = Arc::clone(&cancel);

        let outcome = write(&plan, &tone(200_000), &cancel, move |progress| {
            // ⚠ Cancelled from inside the progress callback, which is where a
            // producer's press actually arrives from.
            if progress.done > 8_000 {
                flag.store(true, Ordering::Relaxed);
            }
        });

        assert_eq!(outcome, Err(ExportError::Cancelled));
        assert!(!path.exists());
    }

    // ── Determinate progress ──────────────────────────────────────────────

    #[test]
    fn progress_knows_its_total_from_the_first_call() {
        let path = scratch("progress.wav");
        let plan = plan(path.clone(), Format::Wav, Depth::Int16);
        let mut seen: Vec<Progress> = Vec::new();

        write(&plan, &tone(20_000), &never(), |progress| {
            seen.push(progress)
        })
        .expect("wrote");

        assert!(!seen.is_empty());
        // ⛔ **Every call carries the same total.** A total that grew would be
        // a bar going backwards.
        assert!(seen.iter().all(|p| p.total == 20_000), "{seen:?}");
        assert_eq!(seen.last().map(|p| p.done), Some(20_000));
        assert!((seen.last().expect("some").fraction() - 1.0).abs() < 1e-9);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn progress_only_goes_forwards() {
        let path = scratch("forwards.wav");
        let plan = plan(path.clone(), Format::Wav, Depth::Int16);
        let mut seen: Vec<u64> = Vec::new();

        write(&plan, &tone(30_000), &never(), |progress| {
            seen.push(progress.done)
        })
        .expect("wrote");

        assert!(seen.windows(2).all(|pair| pair[1] >= pair[0]), "{seen:?}");
        let _ = std::fs::remove_file(&path);
    }

    // ── The files themselves ──────────────────────────────────────────────

    #[test]
    fn a_wav_has_the_size_its_header_claims() {
        // ⛔ **A header that lies is a file that opens in one editor and not
        // another**, found by somebody else, later.
        for depth in Depth::ALL {
            let path = scratch(&format!("sized-{}.wav", depth.bits()));
            let plan = plan(path.clone(), Format::Wav, *depth);
            let frames = 1_000;

            write(&plan, &tone(frames), &never(), |_| {}).expect("wrote");

            let bytes = std::fs::read(&path).expect("read");
            let claimed = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
            let payload = frames * 2 * depth.bytes();
            assert_eq!(claimed as usize, payload, "at {} bits", depth.bits());
            assert_eq!(bytes.len(), 44 + payload, "at {} bits", depth.bits());
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn a_wav_says_pcm_for_integers_and_float_for_float() {
        // ⛔ **A 24-bit file tagged as float opens as noise** in half the
        // software that reads it.
        for (depth, tag) in [
            (Depth::Int16, 1_u16),
            (Depth::Int24, 1),
            (Depth::Float32, 3),
        ] {
            let path = scratch(&format!("tag-{}.wav", depth.bits()));
            let plan = plan(path.clone(), Format::Wav, depth);

            write(&plan, &tone(100), &never(), |_| {}).expect("wrote");

            let bytes = std::fs::read(&path).expect("read");
            assert_eq!(
                u16::from_le_bytes([bytes[20], bytes[21]]),
                tag,
                "at {} bits",
                depth.bits()
            );
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn an_aiff_is_big_endian_and_says_aifc_only_for_float() {
        // ⛔ Float samples are an AIFF-C extension; in a plain `AIFF` some
        // software opens them as silence and some refuses the file.
        for (depth, form) in [
            (Depth::Int16, b"AIFF"),
            (Depth::Int24, b"AIFF"),
            (Depth::Float32, b"AIFC"),
        ] {
            let path = scratch(&format!("aiff-{}.aiff", depth.bits()));
            let plan = plan(path.clone(), Format::Aiff, depth);

            write(&plan, &tone(100), &never(), |_| {}).expect("wrote");

            let bytes = std::fs::read(&path).expect("read");
            assert_eq!(&bytes[0..4], b"FORM");
            assert_eq!(&bytes[8..12], form, "at {} bits", depth.bits());
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn the_aiff_sample_rate_survives_the_80_bit_float() {
        // ⛔ **The leading 1 is EXPLICIT in an 80-bit extended**, unlike every
        // other float, and that is the part that gets written wrong — giving a
        // file that plays at half speed or twice it.
        //
        // ⛔⛔ **CRPA3: THIS GATE DECODED WITH THE ENCODER'S OWN BUG.** It read
        // the mantissa as `m / 2⁶⁴` — a fraction in `[0.5, 1)` — which is
        // exactly the mistake the encoder made, so a file every other program
        // played at double speed round-tripped here. The explicit integer bit
        // is bit 63: the significand is `m / 2⁶³`, in `[1, 2)`. Changed with
        // the fix, and `the_aiff_sample_rate_is_these_exact_bytes` now holds
        // the encoding against the specification's bytes rather than itself.
        let bytes = extended80(48_000.0);
        let exponent = u16::from_be_bytes([bytes[0], bytes[1]]);
        let mantissa = u64::from_be_bytes([
            bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
        ]);
        #[allow(clippy::cast_precision_loss)]
        let value =
            (mantissa as f64 / 2.0_f64.powi(63)) * 2.0_f64.powi(i32::from(exponent) - 16_383);
        assert!(
            (value - 48_000.0).abs() < 1.0,
            "48 kHz round-tripped as {value}"
        );
    }

    /// ⛔⛔ **CRPA3: THE RATE, BYTE FOR BYTE, AGAINST THE SPECIFICATION.**
    ///
    /// ▶ The round-trip test above decoded with the same off-by-one the encoder
    /// had, so it passed over files every other program played an octave up at
    /// double speed. These are the bytes Apple's own files carry.
    #[test]
    fn the_aiff_sample_rate_is_these_exact_bytes() {
        assert_eq!(
            extended80(44_100.0),
            [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0],
            "44.1 kHz"
        );
        assert_eq!(
            extended80(48_000.0),
            [0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0],
            "48 kHz"
        );
        assert_eq!(
            extended80(96_000.0),
            [0x40, 0x0F, 0xBB, 0x80, 0, 0, 0, 0, 0, 0],
            "96 kHz"
        );
        assert_eq!(
            extended80(22_050.0),
            [0x40, 0x0D, 0xAC, 0x44, 0, 0, 0, 0, 0, 0],
            "22.05 kHz"
        );
    }

    /// Walks an IFF `FORM`'s chunks: `(id, offset of the body, body length)`.
    fn iff_chunks(bytes: &[u8]) -> Vec<([u8; 4], usize, usize)> {
        let mut out = Vec::new();
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let id = [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
            let size =
                u32::from_be_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]])
                    as usize;
            out.push((id, at + 8, size));
            // ⚠ IFF chunks are padded to an even length.
            at += 8 + size + (size & 1);
        }
        out
    }

    /// ⛔⛔ **CRPA3: AN AIFF-C IS NOT AN AIFF WITH A DIFFERENT FORM TYPE.**
    ///
    /// ▶ Its `COMM` carries a compression type and a Pascal-string name after
    /// the rate, and the file carries an `FVER`. The writer emitted the 18-byte
    /// AIFF `COMM` and no `FVER`, which a strict reader refuses and a lenient
    /// one reads four bytes of `SSND` as the compression type.
    #[test]
    fn an_aifc_float_file_carries_fver_and_the_full_comm() {
        let path = scratch("aifc-structure.aiff");
        let plan = plan(path.clone(), Format::Aiff, Depth::Float32);
        let frames = 100;
        write(&plan, &tone(frames), &never(), |_| {}).expect("wrote");
        let bytes = std::fs::read(&path).expect("read");

        assert_eq!(&bytes[0..4], b"FORM");
        assert_eq!(&bytes[8..12], b"AIFC");
        let form = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        assert_eq!(form, bytes.len() - 8, "the FORM size is not the file");

        let chunks = iff_chunks(&bytes);
        let ids: Vec<&[u8; 4]> = chunks.iter().map(|(id, _, _)| id).collect();
        assert_eq!(ids, vec![b"FVER", b"COMM", b"SSND"], "chunk order");

        let (_, fver, fver_len) = chunks[0];
        assert_eq!(fver_len, 4);
        assert_eq!(
            &bytes[fver..fver + 4],
            &0xA280_5140_u32.to_be_bytes(),
            "FVER is not AIFC version 1"
        );

        let (_, comm, comm_len) = chunks[1];
        let name = b"32-bit floating point";
        assert_eq!(
            comm_len,
            18 + 4 + 1 + name.len(),
            "the COMM chunk is AIFF's"
        );
        assert_eq!(&bytes[comm..comm + 2], &2_u16.to_be_bytes(), "channels");
        assert_eq!(
            &bytes[comm + 2..comm + 6],
            &(frames as u32).to_be_bytes(),
            "frames"
        );
        assert_eq!(&bytes[comm + 6..comm + 8], &32_u16.to_be_bytes(), "bits");
        assert_eq!(&bytes[comm + 8..comm + 18], &extended80(48_000.0));
        assert_eq!(&bytes[comm + 18..comm + 22], b"fl32", "compression type");
        assert_eq!(usize::from(bytes[comm + 22]), name.len(), "pstring count");
        assert_eq!(&bytes[comm + 23..comm + 23 + name.len()], name);

        let (_, ssnd, ssnd_len) = chunks[2];
        assert_eq!(ssnd_len, 8 + frames * 2 * 4);
        assert_eq!(ssnd + ssnd_len, bytes.len(), "the audio is not last");
        let _ = std::fs::remove_file(&path);
    }

    /// ⚠ The integer AIFF keeps its 18-byte `COMM` and needs no `FVER`, and its
    /// `FORM` size is the file's.
    #[test]
    fn an_integer_aiff_keeps_the_plain_comm() {
        for depth in [Depth::Int16, Depth::Int24] {
            let path = scratch(&format!("aiff-plain-{}.aiff", depth.bits()));
            let plan = plan(path.clone(), Format::Aiff, depth);
            write(&plan, &tone(100), &never(), |_| {}).expect("wrote");
            let bytes = std::fs::read(&path).expect("read");
            let form = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
            assert_eq!(form, bytes.len() - 8, "at {} bits", depth.bits());
            let chunks = iff_chunks(&bytes);
            let ids: Vec<&[u8; 4]> = chunks.iter().map(|(id, _, _)| id).collect();
            assert_eq!(ids, vec![b"COMM", b"SSND"], "at {} bits", depth.bits());
            assert_eq!(chunks[0].2, 18, "at {} bits", depth.bits());
            let _ = std::fs::remove_file(&path);
        }
    }

    /// ⛔⛔ **CRPA22: FLAC's 24-BIT SCALE IS WAV'S 24-BIT SCALE.**
    ///
    /// ▶ It was `32 767 × 256 = 8 388 352`, not `8 388 607`: every 24-bit FLAC
    /// came out 0.0003 dB quiet and could never reach full scale, and the same
    /// mix exported as WAV and as FLAC did not null.
    #[test]
    fn a_24_bit_flac_quantises_exactly_as_a_24_bit_wav() {
        let flac = plan(scratch("flac-scale.flac"), Format::Flac, Depth::Int24);
        let mut quantiser = FlacQuantiser::new(&flac);
        let mut none = Dither::new(false);
        for sample in [1.0_f32, 0.5, -0.25, 0.123_456, -1.0] {
            #[allow(clippy::cast_possible_truncation)]
            let wav = quantise(sample, &mut none, 8_388_607.0) as i32;
            assert_eq!(quantiser.next(sample), wav, "{sample} at 24 bits");
        }
        let mut quantiser = FlacQuantiser::new(&flac);
        assert_eq!(quantiser.next(1.0), 8_388_607, "full scale is not reached");
        // ⚠ Symmetric about zero, as WAV's is; only an over reaches the one
        // extra negative code, and it clamps there rather than wrapping.
        assert_eq!(quantiser.next(-1.0), -8_388_607);
        assert_eq!(quantiser.next(-1.5), -8_388_608);
        assert_eq!(quantiser.next(1.5), 8_388_607);

        let flac16 = plan(scratch("flac-scale16.flac"), Format::Flac, Depth::Int16);
        let mut quantiser = FlacQuantiser::new(&flac16);
        assert_eq!(quantiser.next(1.0), 32_767);
        assert_eq!(quantiser.next(-1.0), -32_767);
        assert_eq!(quantiser.next(-1.5), -32_768);
    }

    /// ⛔⛔ **CRPA22: A FLAC HONOURS DITHER, AS A WAV DOES.** It was ignored
    /// outright: the checkbox did nothing for one of the three lossless formats.
    #[test]
    fn dither_changes_a_16_bit_flac() {
        let mut a = plan(scratch("fd16-off.flac"), Format::Flac, Depth::Int16);
        a.dither = false;
        let mut b = plan(scratch("fd16-on.flac"), Format::Flac, Depth::Int16);
        b.dither = true;

        write(&a, &tone(4_000), &never(), |_| {}).expect("wrote");
        write(&b, &tone(4_000), &never(), |_| {}).expect("wrote");

        assert_ne!(
            std::fs::read(&a.path).expect("read"),
            std::fs::read(&b.path).expect("read"),
            "dither was asked for on a 16-bit FLAC and changed nothing"
        );
        let _ = std::fs::remove_file(&a.path);
        let _ = std::fs::remove_file(&b.path);
    }

    /// ⚠ **Float asked of FLAC is 24-bit, which THROWS BITS AWAY** — so dither,
    /// when asked for, applies there too. It is the rule `takes_dither` states
    /// about the bits actually written, not about the label on the picker.
    #[test]
    fn a_flac_dithers_by_the_depth_it_actually_writes() {
        let mut off = plan(scratch("fdf-off.flac"), Format::Flac, Depth::Float32);
        off.dither = false;
        let mut on = off.clone();
        on.dither = true;
        let mut quiet_off = FlacQuantiser::new(&off);
        let mut quiet_on = FlacQuantiser::new(&on);
        let differs = (0..1_000).any(|n| {
            #[allow(clippy::cast_precision_loss)]
            let sample = (n as f32 * 0.01).sin() * 1e-4;
            quiet_off.next(sample) != quiet_on.next(sample)
        });
        assert!(differs, "a float-asked FLAC ignored dither at 24 bits");
    }

    #[test]
    fn a_range_writes_only_that_part() {
        let path = scratch("ranged.wav");
        let mut plan = plan(path.clone(), Format::Wav, Depth::Int16);
        plan.range = Range { from: 100, to: 300 };

        write(&plan, &tone(1_000), &never(), |_| {}).expect("wrote");

        let bytes = std::fs::read(&path).expect("read");
        assert_eq!(bytes.len(), 44 + 200 * 2 * 2);
        let _ = std::fs::remove_file(&path);
    }

    // ── Dither ────────────────────────────────────────────────────────────

    #[test]
    fn dither_is_ignored_where_it_would_only_add_noise() {
        // ⛔⛔ **Dither masks the error of THROWING BITS AWAY.** Going to float
        // throws none away, so dithering to it adds noise and removes nothing.
        assert!(Depth::Int16.takes_dither());
        assert!(Depth::Int24.takes_dither());
        assert!(!Depth::Float32.takes_dither());
    }

    #[test]
    fn a_float_export_is_bit_identical_with_dither_on_or_off() {
        // ⚠ The gate for the rule above, driven through the writer rather than
        // read off the flag — `takes_dither` could say the right thing and the
        // encoder still ignore it.
        let mut a = plan(scratch("dither-off.wav"), Format::Wav, Depth::Float32);
        a.dither = false;
        let mut b = plan(scratch("dither-on.wav"), Format::Wav, Depth::Float32);
        b.dither = true;

        write(&a, &tone(500), &never(), |_| {}).expect("wrote");
        write(&b, &tone(500), &never(), |_| {}).expect("wrote");

        assert_eq!(
            std::fs::read(&a.path).expect("read"),
            std::fs::read(&b.path).expect("read"),
            "dither changed a float export, which throws no bits away"
        );
        let _ = std::fs::remove_file(&a.path);
        let _ = std::fs::remove_file(&b.path);
    }

    #[test]
    fn dither_changes_a_16_bit_export() {
        let mut a = plan(scratch("d16-off.wav"), Format::Wav, Depth::Int16);
        a.dither = false;
        let mut b = plan(scratch("d16-on.wav"), Format::Wav, Depth::Int16);
        b.dither = true;

        write(&a, &tone(2_000), &never(), |_| {}).expect("wrote");
        write(&b, &tone(2_000), &never(), |_| {}).expect("wrote");

        assert_ne!(
            std::fs::read(&a.path).expect("read"),
            std::fs::read(&b.path).expect("read"),
            "dither was asked for at 16 bits and changed nothing"
        );
        let _ = std::fs::remove_file(&a.path);
        let _ = std::fs::remove_file(&b.path);
    }

    /// ⛔⛔ **Review item 16 — EVERY FILE GETS ITS OWN DITHER.**
    ///
    /// ▶ The generator started from one constant, so every stem of an export
    /// carried the SAME noise, sample for sample: summed on somebody's mixer,
    /// thirty-two stems' dither added coherently — 30 dB of it where it should
    /// have been 15 — which is a noise floor the producer never had.
    #[test]
    fn two_files_do_not_carry_the_same_dither() {
        let mut a = plan(scratch("seed-a.wav"), Format::Wav, Depth::Int16);
        a.dither = true;
        let mut b = plan(scratch("seed-b.wav"), Format::Wav, Depth::Int16);
        b.dither = true;
        // ⚠ Silence, so every non-zero code in the file IS the dither.
        let silence = vec![0.0_f32; 2 * 2_000];
        write(&a, &silence, &never(), |_| {}).expect("wrote");
        write(&b, &silence, &never(), |_| {}).expect("wrote");
        let first = std::fs::read(&a.path).expect("read");
        let second = std::fs::read(&b.path).expect("read");
        assert!(
            first[44..].iter().any(|byte| *byte != 0),
            "the fixture carries no dither at all, so this proves nothing"
        );
        assert_ne!(
            first[44..],
            second[44..],
            "⛔ two stems carry identical dither, which sums coherently"
        );
        let _ = std::fs::remove_file(&a.path);
        let _ = std::fs::remove_file(&b.path);
    }

    /// ⛔ **Review item 7 — AN MP3 ABOVE 48 kHz IS REFUSED BEFORE ANYTHING IS
    /// WRITTEN**, not by the encoder at the end. ⚠ The renderer renders an MP3
    /// at [`Format::max_rate`], so the product never gets here; this is the
    /// encoder's own lock.
    #[test]
    fn an_mp3_above_its_rate_is_refused_before_a_frame_is_written() {
        let path = scratch("fast.mp3");
        let mut fast = plan(path.clone(), Format::Mp3, Depth::Int16);
        fast.sample_rate = 96_000;
        assert_eq!(
            fast.preflight(1_000),
            Err(ExportError::RateTooHigh {
                format: Format::Mp3,
                rate: 96_000,
                max: 48_000
            })
        );
        assert!(!path.exists(), "the refusal left a file behind");
        // ⚠ And 48 kHz is fine — the limit is the format's, not a guess.
        fast.sample_rate = 48_000;
        assert!(fast.preflight(1_000).is_ok());
        // ⚠ Nothing else has a limit this product reaches.
        for format in [Format::Wav, Format::Aiff, Format::Flac, Format::Ogg] {
            assert_eq!(format.max_rate(), None, "{}", format.extension());
        }
    }

    /// ⛔ **Review item 16 — dither is asked of the depth WRITTEN.**
    #[test]
    fn dither_is_asked_of_the_depth_actually_written() {
        assert!(
            Format::Flac.dithers_at(Depth::Float32),
            "FLAC writes float at 24"
        );
        assert!(!Format::Wav.dithers_at(Depth::Float32));
        assert!(!Format::Aiff.dithers_at(Depth::Float32));
        assert!(Format::Wav.dithers_at(Depth::Int16));
        assert!(
            !Format::Mp3.dithers_at(Depth::Int16),
            "a lossy format never"
        );
        assert_eq!(Format::Flac.written_depth(Depth::Float32), Depth::Int24);
        assert_eq!(Format::Wav.written_depth(Depth::Float32), Depth::Float32);
    }

    /// ⛔ **And the same for WAV**: a mono 24-bit file with an odd number of
    /// frames has an odd `data` chunk, which RIFF pads the same way.
    #[test]
    fn an_odd_length_wav_data_chunk_is_padded() {
        let path = scratch("odd-data.wav");
        let mut mono = plan(path.clone(), Format::Wav, Depth::Int24);
        mono.channels = 1;
        write(&mono, &[0.25, -0.25, 0.5], &never(), |_| {}).expect("wrote");
        let bytes = std::fs::read(&path).expect("read");
        let riff = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        assert_eq!(riff, bytes.len() - 8, "the RIFF size is not the file");
        let data = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize;
        assert_eq!(data, 9, "the data size counts the pad byte");
        assert_eq!(bytes.len(), 44 + 9 + 1, "the pad byte is missing");
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ **Review item 16 — AN ODD-LENGTH `SSND` IS PADDED.** IFF chunks are
    /// even-aligned; a mono 24-bit file with an odd number of frames has an odd
    /// payload, and without the pad byte a reader that walks chunks lands one
    /// byte short of whatever follows. ⚠ Latent — the product writes stereo —
    /// and a writer should not depend on that.
    #[test]
    fn an_odd_length_ssnd_is_padded_to_an_even_file() {
        let path = scratch("odd-ssnd.aiff");
        let mut mono = plan(path.clone(), Format::Aiff, Depth::Int24);
        mono.channels = 1;
        write(&mono, &[0.25, -0.25, 0.5], &never(), |_| {}).expect("wrote");
        let bytes = std::fs::read(&path).expect("read");
        let form = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        assert_eq!(form, bytes.len() - 8, "the FORM size is not the file");
        assert_eq!(bytes.len() % 2, 0, "⛔ the file ends on an odd byte");
        let chunks = iff_chunks(&bytes);
        let (id, ssnd, ssnd_len) = chunks[chunks.len() - 1];
        assert_eq!(&id, b"SSND");
        // ⚠ The chunk's size excludes the pad; the walk includes it.
        assert_eq!(ssnd_len, 8 + 3 * 3, "the SSND size counts the pad byte");
        assert_eq!(ssnd + ssnd_len + 1, bytes.len(), "the pad byte is missing");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_full_scale_sample_does_not_wrap_when_dithered() {
        // ⛔ **The clamp is AFTER the dither**, or added noise pushes a
        // full-scale sample over and it wraps to the opposite polarity — an
        // audible click in the loudest part of the bounce.
        let mut noise = Dither::new(true);
        for _ in 0..10_000 {
            let value = quantise(1.0, &mut noise, 32_767.0);
            assert!(value <= 32_767.0, "{value} exceeded full scale");
            let value = quantise(-1.0, &mut noise, 32_767.0);
            assert!(value >= -32_768.0, "{value} exceeded full scale");
        }
    }
    // ── TASK-422: the writer that streams ─────────────────────────────────

    /// What the whole-buffer writer wrote for `plan` — the reference the streaming
    /// [`Writer`] is held to (`whole_buffer`'s encoders, and the PCM path's
    /// header-then-samples-then-pad, as they were).
    fn whole_buffer_bytes(plan: &Plan, samples: &[f32]) -> Vec<u8> {
        let channels = usize::from(plan.channels);
        let frames = samples.len() / channels;
        let mut out = Vec::new();
        let mut progress = Progress {
            done: 0,
            total: frames as u64,
        };
        let cancel = never();
        match plan.format {
            Format::Wav | Format::Aiff => {
                let payload = frames * channels * plan.depth.bytes();
                if plan.format == Format::Wav {
                    write_wav_header(&mut out, plan, payload).expect("memory");
                } else {
                    write_aiff_header(&mut out, plan, frames, channels).expect("memory");
                }
                let mut noise =
                    Dither::for_file(plan.dither && plan.depth.takes_dither(), &plan.path);
                for &sample in samples {
                    write_sample(&mut out, plan, sample, &mut noise).expect("memory");
                }
                if payload % 2 == 1 {
                    out.push(0);
                }
            }
            Format::Flac => {
                whole_buffer::encode_flac(
                    &mut out,
                    plan,
                    samples,
                    channels,
                    &cancel,
                    &mut progress,
                    &mut |_| {},
                )
                .map(|_| ())
                .expect("flac");
            }
            Format::Ogg => {
                whole_buffer::encode_ogg(
                    &mut out,
                    plan,
                    samples,
                    channels,
                    &cancel,
                    &mut progress,
                    &mut |_| {},
                )
                .map(|_| ())
                .expect("ogg");
            }
            Format::Mp3 => {
                whole_buffer::encode_mp3(
                    &mut out,
                    plan,
                    samples,
                    channels,
                    &cancel,
                    &mut progress,
                    &mut |_| {},
                )
                .map(|_| ())
                .expect("mp3");
            }
        }
        out
    }

    /// ⛔⛔ **TASK-422: THE STREAMING WRITER IS THE WRITER THAT WAS, BYTE FOR BYTE**
    /// — every format, every depth, dither on and off, and however the samples are
    /// cut: one call, or a render's blocks of odd lengths.
    #[test]
    fn the_streaming_writer_writes_what_the_whole_buffer_writer_wrote() {
        // ⚠ Long enough for several FLAC blocks and two codec pieces, and a last
        // piece of each that is short.
        let samples = tone(40_000);
        for &format in Format::ALL {
            for &depth in Depth::ALL {
                for dither in [false, true] {
                    let mut plan = plan(
                        PathBuf::from(format!("ref.{}", format.extension())),
                        format,
                        depth,
                    );
                    plan.dither = dither;
                    let reference = whole_buffer_bytes(&plan, &samples);
                    let whole = encode(&plan, &samples).expect("encodes");
                    assert!(
                        whole == reference,
                        "{format:?} {depth:?} dither {dither}: {} bytes against the whole-buffer writer's {}",
                        whole.len(),
                        reference.len()
                    );
                    let mut writer =
                        Writer::new(&plan, std::io::Cursor::new(Vec::new())).expect("opens");
                    let mut at = 0;
                    for frames in [2_048, 1, 333, 16_384, 7].iter().cycle() {
                        let end = (at + frames * 2).min(samples.len());
                        writer.push(&samples[at..end]).expect("pushes");
                        at = end;
                        if at == samples.len() {
                            break;
                        }
                    }
                    assert_eq!(writer.frames(), 40_000);
                    let streamed = writer.finish().expect("finishes").into_inner();
                    assert!(
                        streamed == reference,
                        "{format:?} {depth:?} dither {dither}: cut into pieces, {} bytes against {}",
                        streamed.len(),
                        reference.len()
                    );
                }
            }
        }
    }

    /// FNV-1a over bytes, 64-bit — a checksum this test can compute on both sides.
    fn fnv(hash: u64, bytes: &[u8]) -> u64 {
        bytes.iter().fold(hash, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

    /// Frame `n` of a test song: two ramps that never repeat within a block, so a
    /// dropped, repeated or reordered block changes the checksum.
    fn song_frame(n: u64) -> (f32, f32) {
        #[allow(clippy::cast_precision_loss)]
        let left = ((n % 9_973) as f32 / 9_973.0) - 0.5;
        #[allow(clippy::cast_precision_loss)]
        let right = 0.25 - ((n % 7_919) as f32 / 15_838.0);
        (left, right)
    }

    /// ⛔⛔ **TASK-422 (FR-129): A TWENTY-MINUTE EXPORT, WRITTEN AS IT RENDERS** —
    /// its length and its checksum against bytes worked out here, independently of
    /// the writer (a 16-bit WAV is arithmetic), and the writer's own buffers no
    /// bigger at twenty minutes than at one. ⚠ The writer's buffers, measured
    /// ([`FileWriter::held_bytes`]) — not the operating system's view of the
    /// process, which moves for reasons that are nobody's.
    #[test]
    fn a_twenty_minute_export_holds_what_a_one_minute_one_holds() {
        const RATE: u64 = 48_000;
        const BLOCK: u64 = 2_048;
        let frames = 20 * 60 * RATE;
        let path = scratch("twenty-minutes.wav");
        let plan = plan(path.clone(), Format::Wav, Depth::Int16);
        let mut writer = FileWriter::create(&plan).expect("opens");
        let mut block = Vec::with_capacity(2 * 2_048);
        let mut expected = Vec::with_capacity(4 * 2_048);
        let payload = frames * 4;
        // ⚠ The header, written out by hand: RIFF, a 16-byte PCM `fmt `, `data`.
        let mut header = Vec::new();
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&u32::try_from(payload + 36).expect("fits").to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16_u32.to_le_bytes());
        header.extend_from_slice(&1_u16.to_le_bytes());
        header.extend_from_slice(&2_u16.to_le_bytes());
        header.extend_from_slice(&48_000_u32.to_le_bytes());
        header.extend_from_slice(&192_000_u32.to_le_bytes());
        header.extend_from_slice(&4_u16.to_le_bytes());
        header.extend_from_slice(&16_u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&u32::try_from(payload).expect("fits").to_le_bytes());
        let mut want = fnv(FNV_START, &header);
        let mut held_at_one_minute = None;
        let mut most_held = 0;
        let mut n = 0;
        while n < frames {
            block.clear();
            expected.clear();
            for frame in n..(n + BLOCK).min(frames) {
                let (left, right) = song_frame(frame);
                block.extend_from_slice(&[left, right]);
                for sample in [left, right] {
                    #[allow(clippy::cast_possible_truncation)]
                    let value = (sample * 32_767.0).round().clamp(-32_768.0, 32_767.0) as i16;
                    expected.extend_from_slice(&value.to_le_bytes());
                }
            }
            writer.push(&block).expect("writes");
            want = fnv(want, &expected);
            n += BLOCK;
            most_held = most_held.max(writer.held_bytes());
            if held_at_one_minute.is_none() && n >= 60 * RATE {
                held_at_one_minute = Some(writer.held_bytes());
            }
        }
        assert_eq!(writer.frames(), frames);
        let held_at_one_minute = held_at_one_minute.expect("a minute went by");
        assert_eq!(
            most_held, held_at_one_minute,
            "⛔ the writer held {most_held} bytes at its most, against {held_at_one_minute} after one minute"
        );
        assert!(most_held <= 64 * 1024, "the writer held {most_held} bytes");
        assert_eq!(writer.finish().expect("finishes"), frames);

        let written = std::fs::metadata(&path).expect("the file is there").len();
        assert_eq!(written, 44 + payload, "the file's length");
        // Read back in pieces, never whole.
        let mut file = File::open(&path).expect("opens");
        let mut got = FNV_START;
        let mut buffer = vec![0_u8; 1 << 20];
        loop {
            let read = std::io::Read::read(&mut file, &mut buffer).expect("reads");
            if read == 0 {
                break;
            }
            got = fnv(got, &buffer[..read]);
        }
        assert_eq!(got, want, "the file's checksum");
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ **A file the writer did not finish leaves nothing** — the render failed,
    /// the producer cancelled, the writer was dropped.
    #[test]
    fn an_unfinished_streamed_file_leaves_nothing_behind() {
        let path = scratch("unfinished.flac");
        let plan = plan(path.clone(), Format::Flac, Depth::Int24);
        let mut writer = FileWriter::create(&plan).expect("opens");
        writer.push(&tone(10_000)).expect("writes");
        let part = path.with_extension("flac.part");
        assert!(part.exists(), "it writes beside the target as it goes");
        drop(writer);
        assert!(!part.exists(), "⛔ the temporary outlived the writer");
        assert!(!path.exists(), "⛔ an unfinished file was put in place");
    }

    /// ⛔ A writer handed nothing writes nothing: a header-only file is refused.
    #[test]
    fn a_streamed_file_with_nothing_in_it_is_refused() {
        let path = scratch("nothing.wav");
        let writer =
            FileWriter::create(&plan(path.clone(), Format::Wav, Depth::Int24)).expect("opens");
        assert!(matches!(writer.finish(), Err(ExportError::EmptyRange)));
        assert!(!path.exists());
    }
}
