//! # ⛔⛔ HANDSCORE'S INTAKE: A FILE'S PARTS, AS MIDI TRACKS — TASK-362
//!
//! ▶ Freally Handscore read a recording or a `.mid` into its parts — the
//! melody, the chords, the bass, and a `.mid`'s counter-melody — and left the
//! drums out (its FR-033–FR-035, TASK-097–099). It comes into Wavelyne as an
//! **import, never a generator**: what lands is the file's own notes, split by
//! role. ⛔ Nothing here writes a note the file did not hold.
//!
//! # ⛔ The producer's door
//!
//! - **The explorer.** Right-click an audio or MIDI row — or press the menu key
//!   on it — and choose *Import as parts* (`src/components/explorer/Browser.tsx`,
//!   the seam's `intake_browsed`). ⚠ The row's path comes back from the page, so
//!   it is let in only by `preview::Roots::knows`, the record the browser's own
//!   preview reads by: a folder the producer chose in a native dialog.
//! - **Import as parts…**, beside *Add folder*: the operating system's own
//!   picker, offering the six audio formats and `.mid` (`intake_pick`). ⚠ The
//!   explorer lists WAV and MIDI only — what its preview can decode — so the
//!   picker is the door an AIFF, a FLAC, an MP3, an M4A or an OGG comes through.
//! - ⛔⛔ **A plain drop is unchanged.** A `.wav` dropped on the arrangement
//!   lands as an audio clip and a `.mid` as a MIDI clip (`drop.rs`); parts are
//!   only ever asked for.
//! - **The dropped clip's own menu**: right-click an audio clip and choose
//!   *Import as parts* (`ClipMenu.tsx`, the seam's `intake_clip`). ⛔ The page
//!   sends the clip's id, never a path: [`of_clip`] reads the file behind it
//!   from the project, as *Convert to MIDI* does, and its parts land from the
//!   clip's start, through the same job.
//!
//! # ⛔ The job
//!
//! [`Intake`] runs one file at a time on a worker thread of its own (decoding
//! five minutes of a recording and hearing it is seconds, never the window's),
//! as the clip conversion runs on Tauri's pool. ⛔ **Determinate**: the bar is
//! the step the job is on — reading, decoding, hearing — at a fixed point each
//! ([`Step::permille`]), only ever forward; never a spinner. ⛔ **Cancelable**:
//! a job let go (Cancel, or another file asked for) stops at its next step,
//! and whatever it brings back is dropped — it is never handed over, so the
//! project is never touched by it. ⚠ The shared decoder and the extractor have
//! no door to stop them mid-call; Handscore's worker said the same.
//!
//! ⚠ **Polled, not pushed.** The page asks `intake_poll` while a job runs, as
//! the explorer's indexing bar is asked — `app.emit` needs a capability this
//! product does not grant, and the meter snapshot's conversion courier belongs
//! to the clip conversion. ⛔ **The poll that finds a job finished lands it**,
//! once, as Handscore's `import_status` staged its loop: [`Intake::poll`] hands
//! a finished job over exactly once.
//!
//! - **Audio** is read by `freally_extract::decode` — the extractor's own decode
//!   door, symphonia beneath it: WAV, AIFF, FLAC, MP3, M4A (AAC or ALAC) and OGG
//!   (Vorbis), bounded at 128 MB and five minutes — and heard by
//!   `freally_extract::split_with`, the extractor every Freally product shares
//!   and the one the clip conversion hears with, against the project's tempo and
//!   metre where the parts will land ([`hear_at`]).
//! - **A `.mid`** is read by `wavelyne_explorer::smf` first — Wavelyne's own
//!   reader, so a file the drop and the browser refuse is refused here too —
//!   and split by MIDI Master's reader (`engine::smf_read::split`, through
//!   `wavelyne_score::import::from_midi`): channel 10 the drums, a chordal voice
//!   the chords, then lowest the bass and highest the melody.
//! - Either way the parts go through Handscore's own intake core,
//!   `wavelyne_score::import::from_clips`: the drums left out, at most
//!   [`import::IMPORT_MAX_BARS`] bars (a longer file is cut, and says so).
//!
//! # ⛔ The result: ONE operation
//!
//! Each part becomes a MIDI track named for its role (in the producer's
//! language — the page sends the names), on the default instrument
//! (`preview::MIDI_DEFAULT_INSTRUMENT`, through `smf_import::device_for`, the
//! one place a dropped `.mid` gets its default too), holding one clip named for
//! the file, from the tick the producer asked for: the playhead, or the clip's
//! start. ⛔ Tracks, patterns and clips are edits of **one** gesture, so one
//! press of undo takes the whole import back. ⚠ **On the project's grid, at the
//! project's tempo**: the file's top lands on that tick and the parts' beats on
//! the project's beats from where the file has its beat one ([`Made::beat_one`]
//! — a lead-in is kept, so the parts sound where the file does), as a song
//! dropped from MIDI Master does (`smf_import`: *ticks are the truth*); the
//! project's tempo map is never changed, and a recording read at another tempo
//! says so. ⛔⛔ **And only on the project it was asked over** ([`Over`],
//! [`plan_over`]): a project replaced while the file was heard — New, Open, a
//! room's snapshot, a recovery — never receives its parts.
//!
//! # ⛔ What it says ([`Said`])
//!
//! The parts found; of a recording's melody, chords and bass, the ones it could
//! not hear; that the drums were left out; that a sung line was left alone (the
//! extractor never turns a voice into a melody); that a long file was cut; the
//! tempo a recording was read at when it is not the project's; and what the
//! match check found. ⚠ **Names, never sentences** — the page says them in the
//! producer's language, Handscore's own `score` catalogue where its lines fit.
//!
//! # ⛔ The match check, and the blend
//!
//! - **The match check comes.** Handscore's `matching::check` is its melody
//!   check, not a measure of how faithfully the parts were heard: every line is
//!   fingerprinted against the classics and MIDI Master's novelty table, and a
//!   part that quotes a known melody is named with the song it matches. ⚠ In
//!   Handscore that locked the part out of drag and Export; **here it is said,
//!   and nothing is locked** — the parts are the producer's own file, and an
//!   export lock in Wavelyne is the owner's decision, not this task's.
//! - **The Audio ↔ MIDI blend waits** (`import_mix_set`). Handscore played the
//!   recording under its parts on its own clock, at an equal-power blend.
//!   Wavelyne's preview player plays a file by itself, not under the
//!   transport, so it cannot hold a recording in time under its parts; in the
//!   arrangement the blend is already there — the WAV dropped as a clip at the
//!   same tick, and the two tracks' faders — for the one format the
//!   arrangement's playback reads. A recording kept and mixed under its parts in
//!   any of the six formats waits for a decoder in playback.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use freally_extract::decode::{self, Refusal as DecodeRefusal};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::source::MidiSource;
use wavelyne_project::Project;
use wavelyne_score::import::{self, ImportError, Imported};
use wavelyne_score::matching::{self, MatchReport};
use wavelyne_score::model::{Origin, PartKind};

use crate::clipconvert::HearAt;
use crate::smf_import::{clean, device_for, part_track, rescale, write_note, Sound};

/// What a file is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// A recording, heard by `freally-extract`.
    Audio,
    /// A Standard MIDI File, split by MIDI Master's reader.
    Midi,
}

/// ⛔ **The recordings the intake reads** — what `freally_extract::decode`
/// decodes in this build (symphonia's WAV, AIFF, FLAC, MP3, MP4/AAC/ALAC and
/// Ogg/Vorbis). ⚠ A name, not a promise: the bytes decide, so a `.ogg` holding
/// Opus is refused by the decoder with its format named.
pub const AUDIO_EXTENSIONS: [&str; 8] = ["wav", "wave", "aif", "aiff", "flac", "mp3", "m4a", "ogg"];

/// The `.mid` file's two spellings.
pub const MIDI_EXTENSIONS: [&str; 2] = ["mid", "midi"];

/// ⛔ **What the picker offers: exactly what is taken**, so the dialog never
/// lists a file the intake then refuses.
pub const PICKED: [&str; 10] = [
    "wav", "wave", "aif", "aiff", "flac", "mp3", "m4a", "ogg", "mid", "midi",
];

/// The biggest `.mid` read — Handscore's cap. A recording's is the decoder's
/// own, [`decode::MAX_FILE_BYTES`].
pub const MAX_MIDI_BYTES: u64 = 4 * 1024 * 1024;

/// ⛔ **The longest track or clip name the intake gives**, in characters — a
/// name the page sent, or a file's, never a paragraph in a track header. ⚠ Far
/// inside the model's own `MAX_NAME_LEN` bytes, whatever the script.
pub const MAX_TRACK_NAME: usize = 64;

/// ⚠ The longest format name a refusal prints: an extension, upper-cased.
const MAX_FORMAT: usize = 8;

/// GM's drum channel, counted from zero.
const GM_DRUMS: u8 = 9;

/// A file's extension, lower-cased (`""` when it has none).
fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// ⛔ **The file's format by name, as a refusal says it** — `WAV`, `AIFF`,
/// `MIDI`, else its extension upper-cased, never longer than eight letters.
#[must_use]
pub fn format_of(path: &Path) -> String {
    match extension_of(path).as_str() {
        "wav" | "wave" => "WAV".to_owned(),
        "aif" | "aiff" => "AIFF".to_owned(),
        "mid" | "midi" => "MIDI".to_owned(),
        other => other
            .chars()
            .take(MAX_FORMAT)
            .collect::<String>()
            .to_ascii_uppercase(),
    }
}

/// ⛔ **What a file is, by its name**, or why it is not brought in at all.
///
/// # Errors
/// [`Why::Unsupported`], naming the format, for anything but the six audio
/// formats and `.mid`.
pub fn kind_of(path: &Path) -> Result<FileKind, Refused> {
    let extension = extension_of(path);
    if AUDIO_EXTENSIONS.contains(&extension.as_str()) {
        Ok(FileKind::Audio)
    } else if MIDI_EXTENSIONS.contains(&extension.as_str()) {
        Ok(FileKind::Midi)
    } else {
        Err(Refused::new(Why::Unsupported, path))
    }
}

/// ⛔ **Why a file did not come in** — one word per sentence the page says.
///
/// ⚠ **A name, never a sentence**: Rust has no locale, and the page says each
/// of these in the producer's language, naming [`Refused::format`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeWhy")]
#[serde(rename_all = "camelCase")]
pub enum Why {
    /// Not one of the six audio formats or `.mid`.
    Unsupported,
    /// One of them by name, and its bytes did not read as one.
    Undecodable,
    /// Audio in a codec this build cannot decode (an Opus `.ogg`).
    Codec,
    /// Longer than the extractor's five minutes.
    TooLong,
    /// Bigger than its kind's cap.
    TooLarge,
    /// It decoded to silence, or to nothing.
    Silent,
    /// ⚠ Handscore's own sentence: every part in it was drums (a `.mid`'s; a recording's
    /// drums are never told apart from the rest, so a drum loop is [`Why::NothingHeard`]).
    NothingFound,
    /// Nothing in it could be heard as notes at all.
    NothingHeard,
    /// Only a sung line — left alone, as the extractor always leaves a voice.
    VocalOnly,
    /// More in it than the parts can hold.
    TooMuch,
    /// Not there, or not readable.
    Unreadable,
    /// ⛔ On a network share or a device, never opened (SEC-F1).
    NotLocal,
    /// ⛔ Not in a folder the producer chose — a path the page sent and
    /// Wavelyne has no record of.
    Outside,
    /// The parts could not be committed; [`Refused::detail`] is the seam's own
    /// sentence.
    NotLanded,
    /// ⛔ The project was replaced while the file was heard (New, Open, a
    /// room's snapshot, a recovery), so its parts went nowhere ([`Over`]).
    Replaced,
    /// ⚠ **Never shown**: a job let go stops with this, and the worker drops
    /// whatever a let-go job brings back.
    LetGo,
}

/// ⛔ **A file that did not come in, and why.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeRefusal")]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    /// Why.
    pub why: Why,
    /// ⛔ **The file's format by name** — what the sentence names ([`format_of`]).
    pub format: String,
    /// ⚠ Only for [`Why::NotLanded`]: the seam's sentence. Empty otherwise.
    pub detail: String,
}

impl Refused {
    /// `why`, for the file at `path`.
    #[must_use]
    pub fn new(why: Why, path: &Path) -> Self {
        Self {
            why,
            format: format_of(path),
            detail: String::new(),
        }
    }

    /// `why`, with no file to name — the project's own refusals.
    #[must_use]
    pub const fn bare(why: Why) -> Self {
        Self {
            why,
            format: String::new(),
            detail: String::new(),
        }
    }

    /// The parts could not be committed, in the seam's own words.
    #[must_use]
    pub fn not_landed(detail: impl Into<String>) -> Self {
        Self {
            why: Why::NotLanded,
            format: String::new(),
            detail: detail.into(),
        }
    }
}

/// ⛔ **What the decoder's refusal means to a producer.**
///
/// ⚠ **Exhaustive on purpose**: a refusal a later tag of the extractor adds is
/// a compile error here, not a sentence that silently says the wrong thing.
fn said_of(refusal: &DecodeRefusal) -> Why {
    match refusal {
        DecodeRefusal::TooLong { .. } => Why::TooLong,
        DecodeRefusal::TooBig { .. } => Why::TooLarge,
        DecodeRefusal::Silent | DecodeRefusal::Empty => Why::Silent,
        DecodeRefusal::Codec(_) | DecodeRefusal::NoAudioTrack => Why::Codec,
        DecodeRefusal::Unopenable(_) | DecodeRefusal::Unreadable(_) => Why::Unreadable,
        DecodeRefusal::NotAudio(_)
        | DecodeRefusal::Truncated(_)
        | DecodeRefusal::Undecodable(_)
        | DecodeRefusal::BadRate(_)
        | DecodeRefusal::NoChannels
        | DecodeRefusal::FormatChanges
        | DecodeRefusal::NotFinite => Why::Undecodable,
    }
}

/// ⛔ **Which part of a job is running.**
///
/// ⚠ **An identifier, not a sentence** — the rule `clipconvert::Step` follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeStep")]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// The file's bytes, off the disk.
    Reading,
    /// A recording's samples, out of its container.
    Decoding,
    /// Finding the parts in them — the extractor, or MIDI Master's split.
    Hearing,
}

impl Step {
    /// ⛔ **How far the job is when this step begins, in thousandths** — a
    /// figure that only goes forward, and is never full until the parts land
    /// (`the_bar_only_ever_moves_forward`). ⚠ Hearing is the long one, so it
    /// starts early and owns most of the bar.
    #[must_use]
    pub const fn permille(self) -> u32 {
        match self {
            Self::Reading => 0,
            Self::Decoding => 100,
            Self::Hearing => 300,
        }
    }
}

/// ⛔ **What a part is for** — its track's name, and its place in the found list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "PartRole")]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// The tune.
    Melody,
    /// A second line beside it — a `.mid`'s; a recording's is never asked for.
    Counter,
    /// The harmony.
    Chords,
    /// The bassline.
    Bass,
}

impl Role {
    /// ⛔ **Top line to bottom**: the order the tracks land in, and are named in.
    pub const ORDER: [Self; 4] = [Self::Melody, Self::Counter, Self::Chords, Self::Bass];

    /// The role of one of Handscore's parts.
    const fn of(kind: PartKind) -> Self {
        match kind {
            PartKind::Melody => Self::Melody,
            PartKind::Counter => Self::Counter,
            PartKind::Chords => Self::Chords,
            PartKind::Bass => Self::Bass,
        }
    }

    /// ⚠ The name a track gets when the page sent none.
    const fn english(self) -> &'static str {
        match self {
            Self::Melody => "Melody",
            Self::Counter => "Counter-melody",
            Self::Chords => "Chords",
            Self::Bass => "Bass",
        }
    }
}

/// ⛔ **What each role's track is called, in the producer's language** — the
/// page's own words for them (Handscore's `score:tabs.*`), sent with the job.
///
/// ⚠ **From the page, so cleaned here**: control characters out, trimmed, at
/// most [`MAX_TRACK_NAME`] characters, and English when nothing is left.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase", default)]
pub struct PartNames {
    /// The melody's track.
    pub melody: String,
    /// The counter-melody's track.
    pub counter: String,
    /// The chords' track.
    pub chords: String,
    /// The bassline's track.
    pub bass: String,
}

impl PartNames {
    /// The name `role`'s track gets.
    #[must_use]
    pub fn of(&self, role: Role) -> String {
        let asked = match role {
            Role::Melody => &self.melody,
            Role::Counter => &self.counter,
            Role::Chords => &self.chords,
            Role::Bass => &self.bass,
        };
        let clean = capped(asked);
        if clean.is_empty() {
            role.english().to_owned()
        } else {
            clean
        }
    }
}

/// `text` without control characters, trimmed (`smf_import::clean`, the rule
/// a song drop's names keep), at most [`MAX_TRACK_NAME`] characters.
fn capped(text: &str) -> String {
    clean(text)
        .chars()
        .take(MAX_TRACK_NAME)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// ⛔ **What a job made**: the file's parts, and everything it has to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// The file's name without its extension — what its clips are called.
    pub name: String,
    /// What it was.
    pub kind: FileKind,
    /// ⛔ Handscore's import of it: the parts, at its own tempo, on its own
    /// beats from beat one.
    pub imported: Imported,
    /// The tempo a recording was read at — `None` when the extractor found no
    /// grid and took the project's, or for a `.mid`, whose beats are stated.
    pub read_bpm: Option<f32>,
    /// ⛔ A sung line was heard and left alone — never turned into a melody.
    pub vocal_left_alone: bool,
    /// The drums were heard and left out.
    pub drums_left_out: bool,
    /// ⛔ The match check, as the file came in.
    pub report: MatchReport,
    /// ⛔⛔ **Where the file's beat one is, in quarter notes from its top** —
    /// where its parts' tick zero sits in the file (`clipconvert::beat_one`):
    /// after a lead-in, or ahead of a file that starts after its beat. ⚠ Zero for
    /// a `.mid`, whose tick zero is its top, and for a recording read as whole
    /// bars.
    pub beat_one: f64,
}

/// ⛔⛔ **THE JOB: A FILE, READ INTO ITS PARTS** — heard against `at`, the
/// project's tempo and metre where they will land.
///
/// `wanted` is asked at each step, which the job is starting: `false` stops it
/// there with [`Why::LetGo`] and nothing made.
///
/// # Errors
/// [`Refused`], one [`Why`] per reason, naming the file's format.
pub fn read(path: &Path, at: HearAt, wanted: &dyn Fn(Step) -> bool) -> Result<Made, Refused> {
    let kind = kind_of(path)?;
    // ⛔⛔ **SEC-F1 — A PATH NOT ON THIS MACHINE IS NEVER OPENED.** Stat-ing a
    // share on Windows is an SMB request that hands the producer's NetNTLMv2
    // hash to whoever runs it; `peaks::is_local_file` is the one rule for it.
    if !wavelyne_explorer::peaks::is_local_file(path) {
        return Err(Refused::new(Why::NotLocal, path));
    }
    if !wanted(Step::Reading) {
        return Err(Refused::new(Why::LetGo, path));
    }
    let bytes = read_capped(path, kind)?;
    let name = title_of(path);
    match kind {
        FileKind::Audio => audio(bytes, path, name, at, wanted),
        FileKind::Midi => midi(&bytes, path, name, wanted),
    }
}

/// ⛔ **The file's bytes, never more than its kind's cap** — the size asked
/// before a byte is read, and the read itself bounded by the decoder's door
/// (`read_bounded`: a file that grows while it is read stops at the cap).
fn read_capped(path: &Path, kind: FileKind) -> Result<Vec<u8>, Refused> {
    let cap = match kind {
        FileKind::Midi => MAX_MIDI_BYTES,
        FileKind::Audio => decode::MAX_FILE_BYTES,
    };
    let meta = std::fs::metadata(path).map_err(|_| Refused::new(Why::Unreadable, path))?;
    // ⚠ A regular file only: a pipe named `loop.wav` would hold the read open
    // for ever.
    if !meta.is_file() {
        return Err(Refused::new(Why::Unreadable, path));
    }
    if meta.len() > cap {
        return Err(Refused::new(Why::TooLarge, path));
    }
    let bytes =
        decode::read_bounded(path).map_err(|refusal| Refused::new(said_of(&refusal), path))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > cap {
        return Err(Refused::new(Why::TooLarge, path));
    }
    Ok(bytes)
}

/// The file's name without its extension: what its clips are called.
fn title_of(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let title = capped(&stem);
    if title.is_empty() {
        "Import".to_owned()
    } else {
        title
    }
}

/// ⛔ **A recording's parts**: decoded by the extractor's door, heard by the
/// extractor, left to Handscore's import to keep its melody, chords and bass.
fn audio(
    bytes: Vec<u8>,
    path: &Path,
    name: String,
    at: HearAt,
    wanted: &dyn Fn(Step) -> bool,
) -> Result<Made, Refused> {
    if !wanted(Step::Decoding) {
        return Err(Refused::new(Why::LetGo, path));
    }
    let extension = extension_of(path);
    let (mono, _) = decode::decode_facts(bytes, Some(&extension), decode::MAX_EXTRACT_SECONDS)
        .map_err(|refusal| Refused::new(said_of(&refusal), path))?;
    if !wanted(Step::Hearing) {
        return Err(Refused::new(Why::LetGo, path));
    }
    // ⚠ The project's tempo breaks the reading's octave tie and nothing else
    // (`grid::fit`); its metre is the grid the parts are read on.
    #[allow(clippy::cast_possible_truncation)]
    let session_bpm = at.bpm as f32;
    let split = freally_extract::split_with(
        &mono,
        "intake",
        session_bpm,
        at.numerator,
        at.denominator,
        freally_extract::SplitOptions {
            // ⚠ Handscore's reading: the melody, chords and bass. A second line
            // out of a mixed-down file is the narrow reading Flipcopy asks for,
            // and not the intake's.
            countermelody: false,
            // ⛔ A producer's file is rarely cut to its bar line — a full mix
            // with a tail, an MP3's padding — so the tempo comes off the hits.
            free_tempo: true,
        },
    )
    .map_err(|_| Refused::new(Why::NothingHeard, path))?;
    // ⛔ The parts count from beat one, and beat one is where the grid put it.
    let beat_one = crate::clipconvert::beat_one(&mono, at, split.bpm) * f64::from(split.bpm) / 60.0;
    // ⛔ No key read from a recording (2026-12-05): naming a key from a chroma against stored
    // profiles is what US 10,283,101 B2 claims. The parts come in on the project's own.
    let key = None;
    // ⛔ A recording never says its drums were left out (2026-12-05): telling a kit from the rest
    // by its sound is what US 10,283,101 B2 claims, so the extractor makes no drum part from audio
    // and has nothing to say about one. A `.mid` still says so: its channel 10 states the kit.
    let drums_left_out = false;
    let vocal_left_alone = split.vocal_left_alone;
    let read_bpm = split.bpm_measured.then_some(split.bpm);
    let imported = import::from_clips(
        split
            .parts
            .into_iter()
            .map(|part| (part.part, part.pattern))
            .collect(),
        split.bpm,
        (at.numerator, at.denominator),
        key,
        Origin::ImportedAudio {
            file_name: name.clone(),
            check: None,
        },
    )
    .map_err(|error| unmade(&error, FileKind::Audio, vocal_left_alone, path))?;
    Ok(Made {
        beat_one,
        ..made(
            name,
            FileKind::Audio,
            imported,
            read_bpm,
            vocal_left_alone,
            drums_left_out,
        )
    })
}

/// ⛔ **A `.mid`'s parts**: read by Wavelyne's own reader, split by MIDI
/// Master's.
fn midi(
    bytes: &[u8],
    path: &Path,
    name: String,
    wanted: &dyn Fn(Step) -> bool,
) -> Result<Made, Refused> {
    // ⛔ **Wavelyne's reader decides whether Wavelyne reads it** — an SMPTE
    // division, a format 2, a truncated chunk are refused here exactly as the
    // drop and the browser refuse them.
    let song = wavelyne_explorer::smf::read_song(bytes)
        .map_err(|_| Refused::new(Why::Undecodable, path))?;
    // ⚠ What the file STATES: notes on channel 10. A kit on another channel is
    // left out by the split too, and said by the parts that are not there.
    let drums_left_out = song
        .tracks
        .iter()
        .any(|track| track.notes.iter().any(|note| note.channel == GM_DRUMS));
    if !wanted(Step::Hearing) {
        return Err(Refused::new(Why::LetGo, path));
    }
    let imported = import::from_midi(bytes, &name)
        .map_err(|error| unmade(&error, FileKind::Midi, false, path))?;
    Ok(made(
        name,
        FileKind::Midi,
        imported,
        None,
        false,
        drums_left_out,
    ))
}

/// Why Handscore's import made nothing of a file's parts.
fn unmade(error: &ImportError, kind: FileKind, vocal_left_alone: bool, path: &Path) -> Refused {
    let why = match (error, kind) {
        (ImportError::Empty, _) if vocal_left_alone => Why::VocalOnly,
        (ImportError::Empty, _) => Why::NothingFound,
        // ⚠ MIDI Master's reader refusing what Wavelyne's read is a file it
        // cannot split; the extractor's parts refused is more than they hold.
        (ImportError::Refused(_), FileKind::Midi) => Why::Undecodable,
        (ImportError::Refused(_), FileKind::Audio) => Why::TooMuch,
    };
    Refused::new(why, path)
}

/// The parts, checked as Handscore checks every song as it comes in — beat one
/// at the file's top.
fn made(
    name: String,
    kind: FileKind,
    imported: Imported,
    read_bpm: Option<f32>,
    vocal_left_alone: bool,
    drums_left_out: bool,
) -> Made {
    let report = matching::check(&imported.arrangement);
    Made {
        name,
        kind,
        imported,
        read_bpm,
        vocal_left_alone,
        drums_left_out,
        report,
        beat_one: 0.0,
    }
}

/// ⛔ **The project's tempo and metre at `tick`** — what a file is heard
/// against. ⚠ The clip conversion's own reading, the one door for both.
pub use crate::clipconvert::hear_at;

/// ⛔ **An audio clip's file, and where its parts land** — what the clip menu's
/// *Import as parts* hands the intake's job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfClip {
    /// ⛔ The file behind the clip — the PROJECT's record of it, never a path
    /// the page sent.
    pub path: PathBuf,
    /// ⛔ The clip's start: the file's top lands there, its parts where it
    /// sounds them ([`plan`]).
    pub at_tick: u64,
}

/// ⛔⛔ **THE CLIP'S DOOR: THE FILE BEHIND AN AUDIO CLIP, AS THE INTAKE TAKES
/// IT** — the arrangement's *Import as parts*.
///
/// ⛔ **The file is the one the project says is behind the clip**, as
/// `clipconvert::reading` finds one for *Convert to MIDI*: the page sends the
/// clip's id and nothing else. Refused by name before any job when there is no
/// file behind it — an embedded take — and, ⛔ SEC-F1, when it names a share or
/// a device, before anything touches it. ⚠ **No I/O here**: the seam asks this
/// under the session's lock, and a file that was there and is not is the job's
/// to refuse at its first step, by name, as the explorer's door refuses one.
///
/// ⚠ **The whole file, forwards, from the clip's start.** The job reads a file,
/// not a placement, so a clip trimmed from its left, or played reversed, still
/// brings in its file from the top.
///
/// # Errors
/// [`Why::Unreadable`] for a clip with no file behind it, [`Why::NotLocal`] for
/// one whose file is not on this machine — and [`Why::NotLanded`], in the clip
/// conversion's own words, for a clip that is not there or not audio: a race,
/// since the menu offers the entry only on an audio clip that is.
pub fn of_clip(project: &Project, clip: wavelyne_project::ClipId) -> Result<OfClip, Refused> {
    use crate::clipconvert::ReadRefusal;
    let said = |refusal: ReadRefusal| Refused::not_landed(refusal.message());
    let held = project
        .clip(clip)
        .ok_or_else(|| said(ReadRefusal::NoSuchClip))?;
    let wavelyne_project::ClipContent::Audio { source_id, .. } = held.content else {
        return Err(said(ReadRefusal::WrongKind));
    };
    let source = project
        .audio_source(source_id)
        .ok_or_else(|| said(ReadRefusal::NoSuchClip))?;
    let Some(path) = source.path.as_deref().map(PathBuf::from) else {
        return Err(Refused::bare(Why::Unreadable));
    };
    // ⛔⛔ SEC-F1 — `AudioSource::path` comes out of a `.wavelyne` file or a
    // peer's operation; a share is refused here, before the job could stat it.
    if !wavelyne_explorer::peaks::is_local_file(&path) {
        return Err(Refused::new(Why::NotLocal, &path));
    }
    Ok(OfClip {
        path,
        at_tick: held.start_tick,
    })
}

/// ⛔⛔ **THE CLIP'S JOB, AS ONE READ OF THE SESSION** — A1-9, review of
/// 2026-10-30.
///
/// ▶ The seam read the clip ([`of_clip`]) under the session's lock, gave it
/// back, and noted the project the job was asked over ([`Over`]) under a
/// second: an Open between the two noted the NEW project, so the old clip's
/// parts were let land in it. ⛔ **The file, where its parts land, the tempo
/// they are heard against and the project they may land on are read together
/// here**, from one borrow, and the seam calls this under one lock. ⚠ A kind
/// the intake does not read is refused here too, as `intake_begin` refuses one.
///
/// # Errors
/// [`of_clip`]'s refusals, and [`Why::Unsupported`] for a file the intake does
/// not read.
pub fn clip_job(
    session: &crate::session::Session,
    clip: wavelyne_project::ClipId,
    names: PartNames,
) -> Result<Job, Refused> {
    let asked = of_clip(session.project(), clip)?;
    kind_of(&asked.path)?;
    Ok(Job {
        hear: hear_at(session.project(), asked.at_tick),
        path: asked.path,
        at_tick: asked.at_tick,
        names,
        over: Over::of(session),
    })
}

/// ⛔⛔ **WHICH PROJECT A JOB WAS ASKED OVER** — its id and the session's
/// generation (`Session::generation`), the pair File ▸ Open's dialog guard notes
/// (`dialog_over` in the seam).
///
/// ▶ A job lands on the poll that finds it finished, seconds after it was asked
/// for. ⛔ A producer who opened another project meanwhile — or adopted a room's
/// snapshot, or accepted a recovery, which keep the id — must never find a file's
/// parts in it: [`plan_over`] refuses them with [`Why::Replaced`]. ⚠ An edit
/// moves neither, so a project worked on while the file was heard still gets
/// its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Over {
    project: wavelyne_project::id::ProjectId,
    generation: u64,
}

impl Over {
    /// The project `session` holds now.
    #[must_use]
    pub fn of(session: &crate::session::Session) -> Self {
        Self {
            project: session.project().id(),
            generation: session.generation(),
        }
    }
}

/// ⛔⛔ **[`plan`], ONLY ONTO THE PROJECT THE JOB WAS ASKED OVER.**
///
/// # Errors
/// [`Why::Replaced`] when `session`'s project is not the one `over` noted.
pub fn plan_over(
    session: &crate::session::Session,
    over: Over,
    made: &Made,
    at_tick: u64,
    names: &PartNames,
) -> Result<Planned, Refused> {
    if Over::of(session) != over {
        return Err(Refused::bare(Why::Replaced));
    }
    Ok(plan(session.project(), made, at_tick, names))
}

/// ⛔ **Where the file's top is, in ticks of a grid at `ppq`, from its beat
/// one** — `beat_one` quarter notes the other way, rounded to the tick. ⚠ A
/// figure that is not a number is no lead at all.
fn lead_ticks(beat_one: f64, ppq: u32) -> i64 {
    let ticks = (beat_one * f64::from(ppq)).round();
    if !ticks.is_finite() {
        return 0;
    }
    // ⚠ Saturating, as a float-to-integer cast is: no lead is an hour long.
    #[allow(clippy::cast_possible_truncation)]
    let ticks = ticks as i64;
    ticks
}

/// `tick`, moved `by` ticks — never before zero, never past the end.
const fn moved(tick: u64, by: i64) -> u64 {
    if by >= 0 {
        tick.saturating_add(by.unsigned_abs())
    } else {
        tick.saturating_sub(by.unsigned_abs())
    }
}

/// ⛔ **Parts that quote the same song**, for the result to name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeMatch")]
#[serde(rename_all = "camelCase")]
pub struct Matched {
    /// The classic's title, or `None` for a melody in MIDI Master's novelty
    /// table — *a well-known melody*.
    pub song: Option<String>,
    /// The parts that match it, top line first.
    pub parts: Vec<Role>,
}

/// ⛔⛔ **WHAT A FINISHED IMPORT HAS TO SAY FOR ITSELF.**
///
/// ⚠ **Names, never sentences**: the page words each in the producer's language.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeSaid")]
#[serde(rename_all = "camelCase")]
pub struct Said {
    /// The file it came from, without its extension.
    pub name: String,
    /// ⛔ The parts that landed, top line first — one track each.
    pub found: Vec<Role>,
    /// ⛔ **Of a recording's melody, chords and bass, the ones it could not
    /// hear** — FR-054's rule, said rather than invented. ⚠ Empty for a `.mid`,
    /// which holds what it holds.
    pub not_heard: Vec<Role>,
    /// The drums were heard and left out.
    pub drums_left_out: bool,
    /// ⛔ A sung line was heard and left alone.
    pub vocal_left_alone: bool,
    /// The file's own length in bars, when it was longer than
    /// [`import::IMPORT_MAX_BARS`] and cut.
    pub truncated_from: Option<u16>,
    /// ⚠ The tempo a recording was read at, when it is not the project's — the
    /// parts play at the project's.
    pub read_bpm: Option<f32>,
    /// The project's tempo where the parts landed.
    pub project_bpm: f64,
    /// ⛔ What the match check found: each song, and the parts that quote it.
    pub matches: Vec<Matched>,
    /// How many tracks it made.
    pub tracks: u32,
}

/// ⛔ **An import, planned: its one gesture and what it will have to say.**
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    /// What to commit — ONE operation, every track, pattern and clip in it.
    pub gesture: (OpKind, Vec<Edit>),
    /// What to tell the producer once it has committed.
    pub said: Said,
}

/// ⛔⛔ **THE PARTS, AS ONE OPERATION** — a MIDI track per role, top line
/// first, each on the default instrument and holding one clip named for the
/// file, from `at_tick`.
///
/// ⛔⛔ **The file's top at `at_tick`, its notes where it sounds them.** The
/// parts count from the file's beat one ([`Made::beat_one`]), so every note
/// is moved by where that is: after a lead-in, later; ahead of a file that
/// starts after its beat, earlier. ▶ They landed with beat one at `at_tick`
/// until `a_recording_with_a_lead_in_lands_its_parts_where_it_sounds_them`
/// caught it: 0.2 s of silence before a groove put every part a fifth of a
/// second early — never under the clip it was asked from, nor under the same
/// file dropped at the same tick.
///
/// ⚠ **Planned against the project as it is now**, not as it was when the job
/// started: a project that moved on while a file was heard still gets every
/// track below its last.
#[must_use]
pub fn plan(project: &Project, made: &Made, at_tick: u64, names: &PartNames) -> Planned {
    let arrangement = &made.imported.arrangement;
    let (from, to) = (arrangement.ppq, project.ppq());
    let lead = lead_ticks(made.beat_one, to);
    let scale = |tick: u32| moved(rescale(u64::from(tick), from, to), lead);
    // ⚠ Every pattern as long as the import, so the parts read as one block on
    // the arrangement and none loops early.
    let length = scale(arrangement.loop_ticks).max(1);
    let mut edits: Vec<Edit> = Vec::new();
    let mut found: Vec<Role> = Vec::new();

    for role in Role::ORDER {
        let Some(part) = arrangement
            .parts
            .iter()
            .find(|part| Role::of(part.kind) == role && !part.notes.is_empty())
        else {
            continue;
        };
        let name = names.of(role);
        let mut source = MidiSource::empty(name.clone(), length);
        for note in &part.notes {
            // ⚠ The END, rescaled, so two notes that touch still touch on the
            // project's grid — see `smf_import::write_note`.
            write_note(
                &mut source,
                project.author(),
                scale(note.start_tick),
                scale(note.start_tick.saturating_add(note.len_ticks)),
                note.pitch,
                note.vel,
            );
        }

        // ⛔ **The default instrument, built where a dropped `.mid`'s is**, so
        // the two cannot disagree about what "default" sounds like — and the
        // track, its pattern and its clip as a song drop lands each part.
        let (device, _) = device_for(&Sound::Default);
        edits.extend(part_track(
            &name, device, source, at_tick, length, &made.name,
        ));
        found.push(role);
    }

    let said = said(project, made, at_tick, found);
    Planned {
        // ⚠ A label, never the mechanism: an import is the tracks it made.
        gesture: (OpKind::AddTrack, edits),
        said,
    }
}

/// What a planned import says, once it has landed `found`.
fn said(project: &Project, made: &Made, at_tick: u64, found: Vec<Role>) -> Said {
    let project_bpm = wavelyne_project::timeline::tempo_at(at_tick, project.tempo_map());
    let not_heard = match made.kind {
        FileKind::Audio => [Role::Melody, Role::Chords, Role::Bass]
            .into_iter()
            // ⚠ A melody the vocal stood in for is said by that line instead.
            .filter(|role| {
                !found.contains(role) && !(*role == Role::Melody && made.vocal_left_alone)
            })
            .collect(),
        FileKind::Midi => Vec::new(),
    };
    let mut matches: Vec<Matched> = Vec::new();
    for hit in &made.report.matches {
        let role = Role::of(hit.part);
        match matches.iter_mut().find(|held| held.song == hit.song) {
            Some(held) if held.parts.contains(&role) => {}
            Some(held) => {
                held.parts.push(role);
                held.parts.sort_unstable();
            }
            None => matches.push(Matched {
                song: hit.song.clone(),
                parts: vec![role],
            }),
        }
    }
    Said {
        name: made.name.clone(),
        tracks: u32::try_from(found.len()).unwrap_or(u32::MAX),
        found,
        not_heard,
        drums_left_out: made.drums_left_out,
        vocal_left_alone: made.vocal_left_alone,
        truncated_from: made.imported.truncated_from,
        // ⚠ Only when it is not the project's: a recording heard at the tempo it
        // lands at has nothing to say about it.
        read_bpm: made
            .read_bpm
            .filter(|bpm| (f64::from(*bpm) - project_bpm).abs() > 0.5),
        project_bpm,
        matches,
    }
}

// ── The worker ──────────────────────────────────────────────────────────────

/// ⛔ **One job's inputs** — taken from the seam when the producer asked.
#[derive(Clone, Debug)]
pub struct Job {
    /// ⛔ The file, as the seam let it in: a picker's choice, or a path
    /// `Roots::knows` recorded.
    pub path: PathBuf,
    /// Where the parts land.
    pub at_tick: u64,
    /// The project's tempo and metre there, taken when the job was asked for.
    pub hear: HearAt,
    /// What the tracks are called.
    pub names: PartNames,
    /// ⛔ The project it was asked over — the only one its parts may land on.
    pub over: Over,
}

/// ⛔ **Where the job wanted now is**, as [`Intake::poll`] finds it.
#[derive(Debug)]
pub enum Polled {
    /// Nothing asked for — or what was, handed over or let go.
    Idle,
    /// Working.
    Running {
        /// Which job.
        job: u32,
        /// The step it is on.
        step: Step,
        /// The file's name, for the bar.
        name: String,
    },
    /// ⛔ Finished, with its parts — handed over once, to be planned and
    /// committed by the one who asked.
    Done {
        /// Which job.
        job: u32,
        /// What it made.
        made: Box<Made>,
        /// ⛔ What was asked: where its parts land, what they are called, and
        /// over which project.
        asked: Box<Job>,
    },
    /// Finished, with nothing made — handed over once.
    Failed {
        /// Which job.
        job: u32,
        /// Why.
        refused: Refused,
    },
}

/// The job slot, behind one lock.
#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Running {
        job: u32,
        step: Step,
        name: String,
    },
    Finished {
        job: u32,
        result: Result<Box<Made>, Refused>,
        asked: Box<Job>,
    },
}

/// What the seam and its worker threads share.
#[derive(Default)]
struct Shared {
    next: AtomicU32,
    slot: Mutex<Slot>,
}

impl Shared {
    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ⛔ **Whether `job` is still the one wanted**, and if so, that it is on
    /// `step` now. ⚠ Under the slot's lock, so a cancel cannot fall between the
    /// question and the answer.
    fn advance(&self, job: u32, step: Step) -> bool {
        match &mut *self.slot() {
            Slot::Running {
                job: held,
                step: at,
                ..
            } if *held == job => {
                *at = step;
                true
            }
            _ => false,
        }
    }

    /// `job`'s end, kept only while it is still the job wanted.
    fn finish(&self, job: u32, result: Result<Box<Made>, Refused>, asked: Box<Job>) {
        let mut slot = self.slot();
        if matches!(&*slot, Slot::Running { job: held, .. } if *held == job) {
            *slot = Slot::Finished { job, result, asked };
        }
    }
}

/// ⛔⛔ **THE INTAKE'S WORKER: ONE JOB WANTED AT A TIME.**
///
/// ⚠ **A thread per job, a generation per job.** Asking for another file, or
/// cancelling, makes the running one unwanted: it stops at its next step and
/// its end is dropped, so only the job wanted now is ever handed over — and a
/// job let go can never write its step over the next one's.
#[derive(Default)]
pub struct Intake {
    shared: Arc<Shared>,
}

impl Intake {
    /// ⛔ **`job`, as the job wanted now** — whatever ran before is let go. Its
    /// number.
    pub fn start(&self, job: Job) -> u32 {
        // ⚠ Never zero, which no job is.
        let id = self
            .shared
            .next
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1)
            .max(1);
        let name = job
            .path
            .file_name()
            .map(|name| capped(&name.to_string_lossy()))
            .unwrap_or_default();
        *self.shared.slot() = Slot::Running {
            job: id,
            step: Step::Reading,
            name,
        };
        let shared = Arc::clone(&self.shared);
        let kept = job.clone();
        let spawned = std::thread::Builder::new()
            .name("wavelyne-intake".to_owned())
            .spawn(move || {
                let wanted = |step: Step| shared.advance(id, step);
                let result = read(&job.path, job.hear, &wanted).map(Box::new);
                shared.finish(id, result, Box::new(job));
            });
        if spawned.is_err() {
            // ⚠ A machine that cannot start a thread is told so, never left on
            // a bar that does not move.
            let refused = Refused::new(Why::Unreadable, &kept.path);
            self.shared.finish(id, Err(refused), Box::new(kept));
        }
        id
    }

    /// ⛔ **Nothing wanted**: a job running is let go at its next step, and
    /// nothing it brings back is handed over.
    pub fn cancel(&self) {
        *self.shared.slot() = Slot::Idle;
    }

    /// ⛔ **Where the job wanted now is**; a finished one is handed over, once.
    #[must_use]
    pub fn poll(&self) -> Polled {
        let mut slot = self.shared.slot();
        match std::mem::take(&mut *slot) {
            Slot::Idle => Polled::Idle,
            Slot::Running { job, step, name } => {
                *slot = Slot::Running {
                    job,
                    step,
                    name: name.clone(),
                };
                Polled::Running { job, step, name }
            }
            Slot::Finished {
                job,
                result: Ok(made),
                asked,
            } => Polled::Done { job, made, asked },
            Slot::Finished {
                job,
                result: Err(refused),
                ..
            } => Polled::Failed { job, refused },
        }
    }
}

// ── The seam's answers ─────────────────────────────────────────────────────

/// ⛔ **What asking for an import answers.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeStart")]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state"
)]
pub enum Start {
    /// The job is running; ask `intake_poll` how far it has got.
    Running {
        /// Which job.
        job: u32,
        /// The file's name, for the bar.
        name: String,
    },
    /// ⛔ Refused before any work: a kind the intake does not read, or a path
    /// Wavelyne has no record of.
    Refused {
        /// Why.
        refused: Refused,
    },
    /// ⚠ The picker was closed: a change of mind, not a failure.
    Cancelled,
}

/// ⛔ **What `intake_poll` answers.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "IntakeStatus")]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state"
)]
pub enum Status {
    /// Nothing running, nothing to hand over.
    Idle,
    /// ⛔ Working: the step, and the bar's figure for it.
    Running {
        /// Which job.
        job: u32,
        /// The step it is on.
        step: Step,
        /// ⛔ How far through the whole job, in thousandths ([`Step::permille`]).
        permille: u32,
        /// The file's name, for the bar.
        name: String,
    },
    /// Ended, with nothing landed.
    Failed {
        /// Which job.
        job: u32,
        /// Why.
        refused: Refused,
    },
    /// ⛔ **Ended, its parts landed as one operation.**
    ///
    /// ⚠ Boxed: the seam is hundreds of bytes, and every other answer — sent
    /// several times a second while a job runs — would carry its size.
    Done {
        /// Which job.
        job: u32,
        /// What it has to say.
        said: Box<Said>,
        /// The seam after the change, so one round trip lights Undo and redraws.
        seam: Box<crate::SeamState>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use freally_extract::decode::Refusal as DecodeRefusal;

    #[test]
    fn every_format_the_task_names_is_taken_and_another_is_refused_by_name() {
        for (name, kind, format) in [
            ("a.wav", FileKind::Audio, "WAV"),
            ("a.WAVE", FileKind::Audio, "WAV"),
            ("a.aif", FileKind::Audio, "AIFF"),
            ("a.aiff", FileKind::Audio, "AIFF"),
            ("a.flac", FileKind::Audio, "FLAC"),
            ("a.mp3", FileKind::Audio, "MP3"),
            ("a.m4a", FileKind::Audio, "M4A"),
            ("a.ogg", FileKind::Audio, "OGG"),
            ("a.mid", FileKind::Midi, "MIDI"),
            ("a.MIDI", FileKind::Midi, "MIDI"),
        ] {
            let path = Path::new(name);
            assert_eq!(kind_of(path), Ok(kind), "{name}");
            assert_eq!(format_of(path), format, "{name}");
        }
        for (name, format) in [
            ("a.wma", "WMA"),
            ("a.opus", "OPUS"),
            ("a.txt", "TXT"),
            ("a", ""),
        ] {
            let refused = kind_of(Path::new(name));
            assert_eq!(
                refused,
                Err(Refused {
                    why: Why::Unsupported,
                    format: format.to_owned(),
                    detail: String::new()
                }),
                "{name}"
            );
        }
        // ⚠ A name the page will print is never a paragraph.
        assert!(
            format_of(Path::new("a.abcdefghijklmnopqrstuvwxyz"))
                .chars()
                .count()
                <= 8
        );
        // ⛔ The picker offers exactly what is taken.
        let mut both: Vec<&str> = AUDIO_EXTENSIONS
            .iter()
            .chain(&MIDI_EXTENSIONS)
            .copied()
            .collect();
        both.sort_unstable();
        let mut picked = PICKED.to_vec();
        picked.sort_unstable();
        assert_eq!(both, picked);
    }

    #[test]
    fn a_decoder_refusal_is_said_as_what_it_is() {
        assert_eq!(
            said_of(&DecodeRefusal::TooLong {
                seconds: 300,
                khz: 48
            }),
            Why::TooLong
        );
        assert_eq!(
            said_of(&DecodeRefusal::TooBig {
                mb: 200,
                max_mb: 128
            }),
            Why::TooLarge
        );
        assert_eq!(said_of(&DecodeRefusal::Silent), Why::Silent);
        assert_eq!(said_of(&DecodeRefusal::Empty), Why::Silent);
        assert_eq!(said_of(&DecodeRefusal::Codec("opus".into())), Why::Codec);
        assert_eq!(said_of(&DecodeRefusal::NoAudioTrack), Why::Codec);
        assert_eq!(
            said_of(&DecodeRefusal::NotAudio("?".into())),
            Why::Undecodable
        );
        assert_eq!(
            said_of(&DecodeRefusal::Truncated("?".into())),
            Why::Undecodable
        );
        assert_eq!(
            said_of(&DecodeRefusal::Unopenable("?".into())),
            Why::Unreadable
        );
    }

    #[test]
    fn a_part_name_from_the_page_is_cleaned_capped_and_never_empty() {
        let names = PartNames {
            melody: "  Melodie\u{0}\n ".to_owned(),
            counter: String::new(),
            chords: "\u{7}".to_owned(),
            bass: "B".repeat(500),
        };
        assert_eq!(names.of(Role::Melody), "Melodie");
        assert_eq!(names.of(Role::Counter), "Counter-melody");
        assert_eq!(names.of(Role::Chords), "Chords");
        assert_eq!(names.of(Role::Bass).chars().count(), MAX_TRACK_NAME);
    }

    #[test]
    fn a_tick_is_rescaled_to_the_projects_grid() {
        assert_eq!(rescale(480, 480, 960), 960);
        assert_eq!(rescale(960, 960, 960), 960);
        assert_eq!(rescale(1, 960, 480), 1, "half a tick rounds to the nearest");
        assert_eq!(rescale(u64::MAX, 1, 960), u64::MAX, "never overflows");
    }

    #[test]
    fn the_bar_only_ever_moves_forward() {
        let steps = [Step::Reading, Step::Decoding, Step::Hearing];
        assert!(steps
            .windows(2)
            .all(|pair| pair[0].permille() < pair[1].permille()));
        assert!(
            Step::Hearing.permille() < 1_000,
            "a job not landed is never a full bar"
        );
    }
}
