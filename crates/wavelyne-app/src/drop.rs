//! ⛔⛔ **WHAT A FILE DRAGGED ONTO THE ARRANGEMENT BECOMES** — TASK-049,
//! FR-052.
//!
//! ▶ **The task has been unchecked twice.** It was first ticked over a webview
//! `onDragOver`/`onDrop` pair that **cannot fire** — Tauri owns the drop and
//! hands the paths to Rust — and the Phase Gate 4 security review then removed
//! `arrangement_import`'s `path` parameter, because a path the page supplies is
//! persisted into `AudioSource.path` and reopened on every draw. ⛔ **So a drop
//! can only ever be accepted in Rust**, and this module is where it is decided.
//!
//! # Why the decision is here and not in `src-tauri`
//!
//! ⚠ Everything below is a claim about a project and a file kind, and none of it
//! needs a window. The seam does the two things only it can — receive the OS
//! event and read the disk — and hands the results here.
//!
//! # ⛔ What this module refuses, and why each refusal exists
//!
//! - **MIDI onto an audio track, and audio onto a MIDI one.** The roadmap's own
//!   words: *"dragging MIDI over an audio track shows a refusal cursor and does
//!   nothing — it does not create a track silently"*. A silent new track is the
//!   worse failure: the producer aimed at a lane, missed by one, and got a
//!   fourteenth track they did not ask for.
//! - **Anything onto a group or the master.** Neither holds clips.
//! - **A file this build cannot read.** ⚠ It is named in the refusal rather than
//!   skipped, because a drag of six files where one was ignored looks exactly
//!   like a drag of five.

use wavelyne_project::op::{Edit, OpKind, Target, Value};
use wavelyne_project::ops;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::TrackKind;
use wavelyne_project::{AudioSource, Project, Track, TrackId};
use serde::Serialize;
use ts_rs::TS;

/// ⛔ **What a dragged file is, as far as a track is concerned.**
///
/// ⚠ **Decided by extension and nothing else, deliberately.** Sniffing the
/// bytes would be a read of every file under the pointer while the producer is
/// still holding the mouse button down — and the answer would arrive after the
/// drop it was meant to inform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum DropKind {
    /// Samples. Lands on an audio track.
    Audio,
    /// Notes. Lands on a MIDI track.
    Midi,
    /// ⛔ **Neither, and it is drawn as a refusal rather than dropped
    /// silently.** A producer who drags a `.pdf` onto a DAW has made a mistake
    /// and is entitled to be told so.
    Unknown,
}

/// ⛔ **The extensions the preview and the importer agree on.**
///
/// ⚠ **`wav` only for audio, and that is not an oversight.** It is what
/// `wavelyne_explorer::peaks::scan` reads; listing `mp3` here would draw an
/// accepting cursor over a file the import then refuses, which is the interface
/// lying about what it can do.
#[must_use]
pub fn kind_of(name: &str) -> DropKind {
    let lowered = name.to_ascii_lowercase();
    let extension = lowered.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    match extension {
        "wav" | "wave" => DropKind::Audio,
        "mid" | "midi" => DropKind::Midi,
        _ => DropKind::Unknown,
    }
}

/// ⛔ **Whether a kind of file may land on a kind of track.**
///
/// ⚠ **One function, asked by both ends.** The page asks it (through the
/// candidate list) to draw the refusal before the button is released, and this
/// module asks it again to refuse the import. ▶ Two spellings of one rule is
/// how a cursor that says yes meets an importer that says no.
#[must_use]
pub const fn accepts(track: TrackKind, kind: DropKind) -> bool {
    match (track, kind) {
        (TrackKind::Audio, DropKind::Audio) | (TrackKind::Midi, DropKind::Midi) => true,
        // ⛔ A group is a bus and the master is the end of the graph. Neither
        // holds clips, so a drop on one is a miss rather than an instruction.
        _ => false,
    }
}

/// What one file turned out to hold, once the seam had read it.
///
/// ⚠ **The decode happens at the seam and the placement happens here**, so this
/// module can be driven with a note list rather than with a file on a disk.
#[derive(Clone, Debug)]
pub enum Landing {
    /// A file of samples, already scanned.
    Audio {
        /// The source as the project will hold it.
        source: Box<AudioSource>,
        /// How long it plays for, in seconds.
        seconds: f64,
    },
    /// A Standard MIDI File, already read.
    Midi {
        /// What the producer will see the pattern called.
        name: String,
        /// Its notes, in seconds from the start of the file.
        notes: Vec<wavelyne_explorer::smf::Note>,
        /// How long the file is, in seconds.
        seconds: f64,
    },
}

impl Landing {
    /// Which kind of track it belongs on.
    #[must_use]
    pub const fn kind(&self) -> DropKind {
        match self {
            Self::Audio { .. } => DropKind::Audio,
            Self::Midi { .. } => DropKind::Midi,
        }
    }

    /// What the clip and the track it may create are called.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Audio { source, .. } => &source.name,
            Self::Midi { name, .. } => name,
        }
    }

    /// How long it is, in seconds.
    #[must_use]
    pub const fn seconds(&self) -> f64 {
        match self {
            Self::Audio { seconds, .. } | Self::Midi { seconds, .. } => *seconds,
        }
    }
}

/// Where the producer let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Onto {
    /// A track that is already there.
    Track(TrackId),
    /// ⛔ **Empty ground, below the last track.** The roadmap: *"dropping into
    /// empty space DOES create the correct track kind, named after the file"*.
    NewTrack,
}

/// Why a drop was refused, in the producer's terms.
///
/// ⚠ **Each variant is a different sentence**, because *"that lane cannot hold
/// this"* and *"Wavelyne cannot read this file"* are different things to be told,
/// and one refusal for both would make them the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The pointer was over a track that cannot hold this kind of file.
    WrongKind {
        /// What the file is.
        file: DropKind,
        /// What the track is.
        track: TrackKind,
    },
    /// The track under the pointer is not in the project any more.
    NoSuchTrack,
    /// Nothing was being dragged.
    Nothing,
}

impl Refusal {
    /// ⛔ **What the seam says when a drop is refused after the fact.**
    ///
    /// ⚠ **A sentence and not an i18n key, deliberately.** The refusal a
    /// producer actually meets is drawn by the page *before* they let go — it
    /// knows [`accepts`] through the candidate list and colours the target — and
    /// that text is the page's, in the producer's language. This one is the
    /// backstop for a drop whose track vanished between the press and the
    /// release, and it goes through the same `problem` slot every other command
    /// error does.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::WrongKind { file, track } => format!(
                "{} cannot go on {} track",
                match file {
                    DropKind::Audio => "audio",
                    DropKind::Midi => "MIDI",
                    DropKind::Unknown => "that file",
                },
                match track {
                    TrackKind::Audio => "an audio",
                    TrackKind::Midi => "a MIDI",
                    TrackKind::Group => "a group",
                    TrackKind::Master => "the master",
                }
            ),
            Self::NoSuchTrack => "that track is not there any more".to_owned(),
            Self::Nothing => "nothing was being dragged".to_owned(),
        }
    }
}

/// One file under the pointer, as the page draws it.
///
/// ⚠ **The name, never the path.** The page has no use for a path — it cannot
/// open one — and sending it would put the producer's directory layout into a
/// webview for a tooltip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct DropCandidate {
    /// The file's own name, extension included.
    pub name: String,
    /// What it would become.
    pub kind: DropKind,
}

/// ⛔ **What is being dragged, and over which window.**
///
/// ⚠ **The window's label is here because the ARRANGEMENT IS DETACHABLE.** The
/// position rides one snapshot every window reads, so without this a drop over
/// the mixer's own window would be acted on by whichever window happens to be
/// drawing the arrangement — with coordinates measured against a different
/// window's top-left corner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct DropOffer {
    /// The label of the window the drag is over. ⚠ Empty when nothing is.
    pub window: String,
    /// The files, in the order the operating system gave them.
    pub files: Vec<DropCandidate>,
}

/// ⛔⛔ **EVERY DROPPED FILE, AS ONE OPERATION.**
///
/// ⛔ **One gesture, one undo press** — the rule `capture_take` carries and for
/// the same reason. A producer who drags four loops in and presses `Ctrl+Z`
/// means *"not that"*, not *"remove the fourth"*.
///
/// ⚠ **The sources come before the clips that name them**, because edits apply
/// in order and a clip pointing at a source that does not exist yet is refused
/// by `Project::apply` — which is the check working, not a bug to route around.
///
/// # Errors
/// [`Refusal`], one variant per reason.
pub fn plan(
    project: &Project,
    landings: &[Landing],
    onto: Onto,
    start_tick: u64,
) -> Result<(OpKind, Vec<Edit>), Refusal> {
    if landings.is_empty() {
        return Err(Refusal::Nothing);
    }

    // ⛔ **Refuse the whole drag rather than part of it.** A drop of three files
    // where the middle one was silently skipped leaves a producer counting
    // clips to find out what happened.
    if let Onto::Track(id) = onto {
        let track = project.track(id).ok_or(Refusal::NoSuchTrack)?;
        if let Some(bad) = landings.iter().find(|one| !accepts(track.kind, one.kind())) {
            return Err(Refusal::WrongKind {
                file: bad.kind(),
                track: track.kind,
            });
        }
    }

    let mut edits: Vec<Edit> = Vec::new();
    // ⛔ **Files land END TO END, not on top of each other.** Dropping a folder
    // of loops onto one lane and getting them all stacked at the same tick is a
    // pile, not an arrangement.
    let mut at = start_tick;

    for landing in landings {
        // ⚠ A clip is never zero long; the floor is the LENGTH's, not the
        // conversion's — see `ticks_for`.
        let length_ticks = ticks_for(project, at, landing.seconds()).max(1);
        let track_id = match onto {
            Onto::Track(id) => id,
            Onto::NewTrack => {
                let kind = match landing.kind() {
                    DropKind::Midi => TrackKind::Midi,
                    // ⚠ Unknown cannot reach here: a `Landing` is only built
                    // for a file the seam decoded.
                    DropKind::Audio | DropKind::Unknown => TrackKind::Audio,
                };
                // ⛔ **Named after the file**, which is the roadmap's word and
                // the only name a producer has for it at that moment.
                let track = Track::new(kind, landing.name());
                let id = track.id;
                edits.extend(ops::add_track(track).1);
                id
            }
        };

        match landing {
            Landing::Audio { source, .. } => {
                edits.extend(
                    ops::import_audio(
                        (**source).clone(),
                        track_id,
                        at,
                        length_ticks,
                        landing.name(),
                    )
                    .1,
                );
            }
            Landing::Midi { notes, .. } => {
                let source = pattern_from(project, at, length_ticks, landing.name(), notes);
                let source_id = source.id;
                edits.push(ops::edit(
                    Target::MidiSource { id: source_id },
                    Value::MidiSource(Box::new(source)),
                ));
                edits.extend(
                    ops::place_pattern(track_id, source_id, at, length_ticks, landing.name()).1,
                );
            }
        }

        at = at.saturating_add(length_ticks);
    }

    Ok((OpKind::AddClip, edits))
}

/// ⛔ **A `.mid`'s notes, on the PROJECT's grid.**
///
/// ⚠ **The file's seconds are converted against the project's tempo map, from
/// the tick it lands on.** A loop written at 120 BPM dropped into a 174 BPM
/// project has to cover the bars it covers *here* — a straight tick copy would
/// put it at the wrong tempo, and a straight seconds copy would ignore the map
/// the rest of the project is on.
fn pattern_from(
    project: &Project,
    start_tick: u64,
    length_ticks: u64,
    name: &str,
    notes: &[wavelyne_explorer::smf::Note],
) -> MidiSource {
    let mut source = MidiSource::empty(name, length_ticks.max(1));
    for note in notes {
        let start = ticks_for(project, start_tick, note.start);
        // ⚠ **Never zero.** A zero-length note is refused on apply, and a note
        // shorter than one tick is a note that was played, not an error.
        let length = ticks_for(project, start_tick.saturating_add(start), note.duration).max(1);
        // ⛔ **An imported or recorded note plays every time, at the velocity
        // it was played at** — `ops::note`'s defaults. B5-2's chance and B5-3's
        // deviation are things a producer ADDS afterwards; a file reader that
        // invented either would be rewriting somebody else's performance.
        let made = ops::note(
            project.author(),
            start,
            length,
            note.key.min(127),
            // ⚠ A zero-velocity note is a note-OFF and never reaches here —
            // `smf::read` pairs those away — but the model refuses one, so the
            // floor is stated rather than assumed.
            note.velocity.clamp(1, 127),
        );
        source.notes.insert(made.id, made);
    }
    source
}

/// ⛔⛔ **WHETHER A DROPPED FILE HAS TO BE TAKEN INTO WAVELYNE'S OWN STORE.**
///
/// ▶ Owner report, 2026-09-05: *"when i dragged audio stems onto 'Freally Wavelyne'
/// from 'Freally MIDI Master' it did not play the audio clips at all."*
///
/// ## ⛔ What actually happens to a stem dragged out of another application
///
/// A cross-application drag on Windows carries `CF_HDROP` — real file paths —
/// and the source application writes those files somewhere before it starts the
/// drag. `Freally MIDI Master` writes them under **the system temporary
/// directory** (`fmm-…`), which is correct for it: it has handed the bytes over
/// and its own rule is that a drag folder holding audio is never deleted *by
/// it*.
///
/// ⛔ **But Wavelyne then stored the temp path in the project and read the file
/// back on every play.** Windows clears `%TEMP%`, the producer clears `%TEMP%`,
/// disk-cleanup clears `%TEMP%` — and when it goes, `Playback::fill` finds no
/// file, returns without writing a sample, and the transport rolls on. The clip
/// is still drawn, still named, still the right length, and silent. **That is
/// the report, exactly.**
///
/// ⚠ **And it is worse than an ordinary missing file**, because nothing the
/// producer did moved it. A sample they deleted themselves is a mistake they can
/// reason about; a file that was never theirs to keep is not.
///
/// ## ⚠ Why this is a fact and not a heuristic
///
/// The test is *"is this path inside the directory this operating system hands
/// out for files that may be deleted at any time"* — [`std::env::temp_dir`],
/// which is the same answer the source application asked for when it chose where
/// to write. It is not a guess about filenames, applications or intent.
///
/// ⛔ **Everything else is deliberately left where it is.** A producer dropping
/// a loop out of their own sample library wants a reference to their library,
/// not a second copy of it per project — copying everything would silently
/// double a 2 GB folder and is the behaviour producers complain about in other
/// DAWs. So the rule is narrow and it is the whole rule: **a file the system may
/// delete is copied; a file the producer keeps is referenced.**
#[must_use]
pub fn must_be_copied_in(path: &std::path::Path) -> bool {
    let temp = std::env::temp_dir();
    // ⚠ **Canonicalised on both sides**, because `%TEMP%` on Windows is
    // routinely handed out in its 8.3 short form (`C:\Users\MIKEN~1\AppData\...`)
    // while a path arriving on a drop is long. Comparing the two as written
    // answers "no" for a file that is plainly inside it.
    let of = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    of(path).starts_with(of(&temp))
}

/// How many ticks a span of seconds covers, starting at `from`.
///
/// ⚠ **Measured from where it lands rather than from zero**, because a tempo
/// map means the same number of seconds is a different number of ticks in
/// different bars.
///
/// ⛔ CRAPP13 — **zero seconds is zero ticks.** This floored every answer at one
/// tick — a rule for LENGTHS — and it is also asked for where a note STARTS, so
/// the downbeat of every dropped `.mid` landed a tick late. The floor lives at
/// the two call sites that want a length.
fn ticks_for(project: &Project, from: u64, seconds: f64) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    let at = project.seconds_at(from);
    wavelyne_project::timeline::tick_at(at + seconds, project.ppq(), project.tempo_map())
        .saturating_sub(from)
}

/// ⛔ **Reads one dropped file into something the planner can place.**
///
/// # Errors
/// A sentence naming what went wrong: a file this build cannot read, a truncated
/// one, a MIDI file with no notes, or a kind Wavelyne does not import.
///
/// ⚠ **The decode is here and the placement is in `wavelyne-app`**, so the rules
/// about what may land where can be tested without a file on a disk.
pub fn landing_for(path: &std::path::Path) -> Result<Landing, String> {
    landing_in(path, crate::imports_dir)
}

/// [`landing_for`], taking a `%TEMP%` file into the folder `imports` names —
/// so the copy's lifetime can be tested against a scratch folder rather than a
/// producer's real Imports. ⚠ A closure, because asking for the real folder
/// creates it, and a drop that copies nothing must not.
fn landing_in(
    path: &std::path::Path,
    imports: impl FnOnce() -> Option<std::path::PathBuf>,
) -> Result<Landing, String> {
    // ⛔⛔ **A FILE THE SYSTEM MAY DELETE IS TAKEN IN BEFORE IT IS READ.**
    //
    // ▶ Owner report, 2026-09-05: *"when i dragged audio stems onto 'Freally
    // Wavelyne' from 'Freally MIDI Master' it did not play the audio clips at
    // all."* The stems were in `%TEMP%`, the project stored that path, and by
    // the time anything played them the folder was gone — a clip that draws,
    // names itself and is silent.
    //
    // ⚠ **Before the scan, not after.** The scan is what validates a drop, and
    // validating the original while committing the copy would be two files.
    // Everything downstream — the peaks, the `sha256`, the `AudioSource.path` —
    // then describes the one file that will still be there.
    //
    // ⛔ **A failure to copy is a REFUSAL, not a silent fall-back to the
    // original.** Landing the temp path anyway is precisely the defect: it
    // works for the rest of the session and is silent on the next open, which
    // is the worst of both. ▶ `must_be_copied_in` carries why
    // the rule is exactly this narrow.
    //
    // ⛔⛔ **ONLY AUDIO IS TAKEN IN, AND A COPY THAT DOES NOT LAND GOES** —
    // review item 15, 2026-09-25.
    //
    // ▶ Two leaks. **A `.mid` was copied too**, and a MIDI drop's notes are
    // read into the project right here — no clip ever names the file again —
    // so every `%TEMP%` MIDI drop left a copy in Imports that nothing read and
    // nothing removed. ⛔ **And a file that failed its scan kept its copy**:
    // this returned the scan's error, and `arrangement_drop`'s clean-up only
    // knows the landings that SUCCEEDED, so the failing file's full-size copy
    // was referenced by nothing, for ever.
    let dropped = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !must_be_copied_in(path) || kind_of(&dropped) != DropKind::Audio {
        return read_landing(path);
    }
    let dir = imports().ok_or_else(|| "this machine has no writable imports folder".to_owned())?;
    let taken = take_in_to(&dir, path)?;
    read_landing(&taken).inspect_err(|_| {
        // ⚠ `take_in_to` claimed this name with `create_new`, so it is a file
        // this drop made and nothing else can be using.
        let _ = std::fs::remove_file(&taken);
    })
}

/// ⛔ **Reads one file** — the one dropped, or the copy [`landing_in`] took of
/// it — into something the planner can place.
fn read_landing(path: &std::path::Path) -> Result<Landing, String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.clone());

    match kind_of(&name) {
        DropKind::Audio => {
            // ⛔ The scan is the validation: a file this build cannot read
            // errors with a sentence naming what it is, and nothing is
            // committed.
            let peaks = wavelyne_explorer::peaks::scan(path).map_err(|error| error.to_string())?;
            // ⛔ **A file that ends early is refused rather than imported
            // wrong** — `place_recording`'s rule, and for its reason: `scan`
            // answers with no `sha256` at all when a chunk claims more bytes
            // than the file holds, so every truncated import would share one
            // all-zero content address.
            if peaks.truncated {
                return Err(format!(
                    "{name} ends before its own header says it should — repair it before importing"
                ));
            }
            let seconds = if peaks.sample_rate == 0 {
                0.0
            } else {
                #[allow(clippy::cast_precision_loss)]
                {
                    peaks.frames as f64 / f64::from(peaks.sample_rate)
                }
            };
            let mut sha256 = [0_u8; 32];
            for (slot, byte) in sha256.iter_mut().zip(peaks.sha256.iter()) {
                *slot = *byte;
            }
            Ok(Landing::Audio {
                source: Box::new(wavelyne_project::AudioSource {
                    id: wavelyne_project::AudioSourceId::new(),
                    name: stem,
                    path: Some(path.to_string_lossy().into_owned()),
                    embedded: false,
                    channels: peaks.channels,
                    sample_rate: peaks.sample_rate,
                    frames: peaks.frames,
                    peaks_chunk: None,
                    sha256,
                    // ⚠ Derived on the way OUT, by `AudioSource::shared` — the
                    // path is still here and still true on this machine, and it
                    // is the only place the pack's name can be read from.
                    need: None,
                    recorded: false,
                }),
                seconds,
            })
        }
        DropKind::Midi => {
            let bytes = std::fs::read(path).map_err(|error| format!("{name}: {error}"))?;
            // ⚠ **`wavelyne_explorer::smf` is the ONE reader**, the same one the
            // browser previews a `.mid` with. Two readers of one format is two
            // answers about the same file.
            let midi = wavelyne_explorer::smf::read(&bytes)
                .map_err(|_| format!("{name} is not a MIDI file Wavelyne can read"))?;
            if midi.notes.is_empty() {
                return Err(format!("{name} has no notes in it"));
            }
            Ok(Landing::Midi {
                name: stem,
                seconds: midi.seconds,
                notes: midi.notes,
            })
        }
        DropKind::Unknown => Err(format!(
            "Wavelyne does not import {name} — a drop takes .wav and .mid"
        )),
    }
}

/// ⛔ **Copies a dropped file into Wavelyne's own store, under a name that cannot
/// collide and cannot escape the folder.**
///
/// ⚠ **The stem is rebuilt from the file's own, never used as given.** The name
/// arrives from a drag — which is to say from another program — and it is about
/// to become a path component. `takewire::safe_stem` keeps letters in any
/// script, digits, spaces, hyphens and underscores and turns everything else
/// into a space, so `..\..\autoexec` is a filename rather than a traversal.
/// ⛔ The extension is taken from `kind_of`'s own answer rather than from the
/// string, so a file called `kick.wav.exe` cannot become one here.
///
/// ⚠ **The counter is what makes two drops of `kick.wav` two files.** Overwriting
/// would silently repoint an earlier clip at later audio.
///
/// ⚠ Into the folder the caller names — [`landing_in`] hands it Imports — so
/// the failure paths can be tested against a scratch folder rather than a
/// producer's real imports.
fn take_in_to(dir: &std::path::Path, path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "import".to_owned());
    // ⛔⛔ **THROUGH `safe_stem` — THIS WAS A FOURTH COPY OF THE SCRUB.**
    //
    // ▶ `takewire::safe_stem`'s own doc lists the copies it replaced and says
    // they *"had already drifted"*. This one drifted three more ways: it
    // replaced with `_` where the shared one uses a space, it capped at a
    // hard-coded 80 against `MAX_TAKE_NAME_CHARS`, and it never trimmed the
    // trailing dots and spaces the scrub itself can produce.
    //
    // ⛔ **And it did not call `is_device_name`.** A dropped `NUL.wav` or
    // `COM1.wav` therefore landed at that literal path — on Windows those open
    // the device rather than a file, `create_new` succeeds, the bytes go
    // nowhere, and the producer gets a clip that draws and is silent.
    let sanitised =
        crate::takewire::safe_stem(&stem, crate::takewire::MAX_TAKE_NAME_CHARS, "import");

    let extension = match kind_of(&path.to_string_lossy()) {
        DropKind::Audio => "wav",
        DropKind::Midi => "mid",
        // ⚠ Unreachable in practice — `landing_for` refuses an unknown kind a
        // few lines later — but a copy is not the place to decide that, and a
        // silent `.bin` beside the takes would be a file nobody can explain.
        DropKind::Unknown => {
            return Err(format!(
                "Wavelyne does not import {} — a drop takes .wav and .mid",
                path.file_name().unwrap_or_default().to_string_lossy()
            ))
        }
    };

    for attempt in 0..1_000 {
        let candidate = if attempt == 0 {
            dir.join(format!("{sanitised}.{extension}"))
        } else {
            dir.join(format!("{sanitised} {attempt}.{extension}"))
        };
        // ⚠ **`create_new`, so the check and the claim are one operation.** Two
        // drops landing at once would otherwise both see the name free.
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let copied = copy_into(&mut file, path, &candidate);
                // ⛔⛔ IA8 — **A COPY THAT FAILED LEAVES NOTHING BEHIND.** The
                // name was claimed by `create_new`; a read or a write that then
                // failed left the empty or partial file in Imports, referenced
                // by nothing, under the name the next drop of the same sample
                // would have had. ⚠ Closed before it is removed — Windows will
                // not delete a file that is still open.
                drop(file);
                if let Err(error) = copied {
                    let _ = std::fs::remove_file(&candidate);
                    return Err(error);
                }
                return Ok(candidate);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(format!(
                    "{} could not be created: {error}",
                    candidate.display()
                ))
            }
        }
    }
    Err(format!(
        "there are already a thousand imports called {sanitised} — rename the file"
    ))
}

/// ⛔ **The bytes of `from`, streamed into a file [`take_in_to`] just claimed.**
///
/// ⚠ **Streamed, not read whole.** A dropped stem can be hundreds of megabytes,
/// and holding all of it to write it straight back out bought nothing. ⚠ By hand
/// rather than `io::copy`, so a failed read and a failed write still say which
/// they were.
fn copy_into(
    file: &mut std::fs::File,
    from: &std::path::Path,
    candidate: &std::path::Path,
) -> Result<(), String> {
    use std::io::{Read as _, Write as _};
    let unreadable = |error: std::io::Error| {
        format!(
            "{} could not be read: {error}",
            from.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    let unwritable =
        |error: std::io::Error| format!("{} could not be written: {error}", candidate.display());
    let mut source = std::fs::File::open(from).map_err(unreadable)?;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = match source.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(unreadable(error)),
        };
        file.write_all(&buffer[..read]).map_err(unwritable)?;
    }
    file.flush().map_err(unwritable)
}

/// ⚠ Whether a clip is what this module put there — used by the tests below and
/// by nothing else, which is why it is private.
#[cfg(test)]
fn content_kind(content: &wavelyne_project::clip::ClipContent) -> DropKind {
    use wavelyne_project::clip::ClipContent;
    match content {
        ClipContent::Audio { .. } => DropKind::Audio,
        ClipContent::Midi { .. } => DropKind::Midi,
        _ => DropKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_project() -> Project {
        Project::new(wavelyne_project::AuthorId::new(), "Drop", 0)
    }

    fn wav(name: &str, seconds: f64) -> Landing {
        Landing::Audio {
            source: Box::new(AudioSource {
                id: wavelyne_project::AudioSourceId::new(),
                name: name.to_owned(),
                path: Some(format!("C:/samples/{name}.wav")),
                embedded: false,
                channels: 2,
                sample_rate: 48_000,
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                frames: (seconds * 48_000.0) as u64,
                peaks_chunk: None,
                sha256: [0; 32],
                need: None,
                recorded: false,
            }),
            seconds,
        }
    }

    fn mid(name: &str, seconds: f64) -> Landing {
        Landing::Midi {
            name: name.to_owned(),
            notes: vec![wavelyne_explorer::smf::Note {
                start: 0.0,
                duration: seconds,
                key: 60,
                velocity: 100,
            }],
            seconds,
        }
    }

    fn audio_track(project: &mut Project) -> TrackId {
        let track = Track::new(TrackKind::Audio, "Audio");
        let id = track.id;
        project
            .commit(ops::add_track(track), 0)
            .expect("a track is addable");
        id
    }

    fn midi_track(project: &mut Project) -> TrackId {
        let track = Track::new(TrackKind::Midi, "Notes");
        let id = track.id;
        project
            .commit(ops::add_track(track), 0)
            .expect("a track is addable");
        id
    }

    #[test]
    fn a_wav_is_audio_a_mid_is_notes_and_a_pdf_is_neither() {
        assert_eq!(kind_of("Kick.WAV"), DropKind::Audio);
        assert_eq!(kind_of("loop.wave"), DropKind::Audio);
        assert_eq!(kind_of("verse.mid"), DropKind::Midi);
        assert_eq!(kind_of("verse.MIDI"), DropKind::Midi);
        assert_eq!(kind_of("contract.pdf"), DropKind::Unknown);
        // ⚠ A file with no extension at all, which is what a folder looks like.
        assert_eq!(kind_of("Samples"), DropKind::Unknown);
        // ⛔ **`.mp3` is NOT audio here**, and that is deliberate: the importer
        // reads WAV. An accepting cursor over a file the import refuses is the
        // interface lying about what it can do.
        assert_eq!(kind_of("song.mp3"), DropKind::Unknown);
    }

    #[test]
    fn the_rule_the_cursor_draws_is_the_rule_the_import_enforces() {
        assert!(accepts(TrackKind::Audio, DropKind::Audio));
        assert!(accepts(TrackKind::Midi, DropKind::Midi));
        assert!(!accepts(TrackKind::Audio, DropKind::Midi));
        assert!(!accepts(TrackKind::Midi, DropKind::Audio));
        // ⛔ A bus holds no clips.
        assert!(!accepts(TrackKind::Group, DropKind::Audio));
        assert!(!accepts(TrackKind::Master, DropKind::Audio));
        assert!(!accepts(TrackKind::Audio, DropKind::Unknown));
    }

    #[test]
    fn midi_onto_an_audio_track_is_refused_and_creates_nothing() {
        // ⛔⛔ **The roadmap's own sentence**: it *"does not create a track
        // silently"*. The producer aimed at a lane and missed by one.
        let mut project = a_project();
        let track = audio_track(&mut project);
        let before = project.clip_count();

        let refused = plan(&project, &[mid("Verse", 2.0)], Onto::Track(track), 0);

        assert_eq!(
            refused,
            Err(Refusal::WrongKind {
                file: DropKind::Midi,
                track: TrackKind::Audio,
            })
        );
        assert_eq!(project.clip_count(), before, "nothing was added");
    }

    #[test]
    fn audio_onto_a_midi_track_is_refused_the_same_way() {
        let mut project = a_project();
        let track = midi_track(&mut project);
        assert!(matches!(
            plan(&project, &[wav("Kick", 1.0)], Onto::Track(track), 0),
            Err(Refusal::WrongKind { .. })
        ));
    }

    #[test]
    fn one_bad_file_refuses_the_whole_drag_rather_than_landing_the_rest() {
        // ⚠ A drop of three where the middle one was skipped leaves a producer
        // counting clips to find out what happened.
        let mut project = a_project();
        let track = audio_track(&mut project);
        let landings = [wav("A", 1.0), mid("B", 1.0), wav("C", 1.0)];
        assert!(matches!(
            plan(&project, &landings, Onto::Track(track), 0),
            Err(Refusal::WrongKind { .. })
        ));
    }

    #[test]
    fn a_drop_on_a_track_that_has_gone_says_so() {
        let project = a_project();
        assert_eq!(
            plan(
                &project,
                &[wav("Kick", 1.0)],
                Onto::Track(TrackId::new()),
                0
            ),
            Err(Refusal::NoSuchTrack)
        );
    }

    #[test]
    fn dropping_nothing_is_refused_rather_than_committed_as_an_empty_operation() {
        // ⚠ An empty gesture would be an undo press that undoes nothing.
        let project = a_project();
        assert_eq!(
            plan(&project, &[], Onto::NewTrack, 0),
            Err(Refusal::Nothing)
        );
    }

    #[test]
    fn empty_space_makes_the_right_kind_of_track_named_after_the_file() {
        let mut project = a_project();
        let (kind, edits) = plan(&project, &[mid("Verse Keys", 2.0)], Onto::NewTrack, 0)
            .expect("empty space accepts anything readable");
        project.commit((kind, edits), 0).expect("it applies");

        let track = project
            .tracks()
            .into_iter()
            .find(|track| track.name == "Verse Keys")
            .expect("the track is named after the file");
        assert_eq!(track.kind, TrackKind::Midi, "a .mid makes a MIDI track");
        assert_eq!(project.clips_on(track.id).len(), 1);
    }

    #[test]
    fn every_file_in_one_drag_is_one_operation_and_one_undo() {
        // ⛔ Four loops dragged in and `Ctrl+Z` means *"not that"*, not
        // *"remove the fourth"*.
        let mut project = a_project();
        let track = audio_track(&mut project);
        let before = project.log().len();

        let landings = [wav("A", 1.0), wav("B", 1.0), wav("C", 1.0)];
        let gesture = plan(&project, &landings, Onto::Track(track), 0).expect("all audio");
        project.commit(gesture, 0).expect("it applies");

        assert_eq!(
            project.log().len(),
            before + 1,
            "three files became more than one operation"
        );
        assert_eq!(project.clips_on(track).len(), 3);
    }

    #[test]
    fn files_land_end_to_end_rather_than_on_top_of_each_other() {
        let mut project = a_project();
        let track = audio_track(&mut project);
        let landings = [wav("A", 1.0), wav("B", 1.0)];
        let gesture = plan(&project, &landings, Onto::Track(track), 0).expect("all audio");
        project.commit(gesture, 0).expect("it applies");

        let mut clips = project.clips_on(track);
        clips.sort_by_key(|clip| clip.start_tick);
        let first = clips.first().expect("two clips");
        let second = clips.get(1).expect("two clips");
        assert_eq!(
            second.start_tick,
            first.start_tick + first.length_ticks,
            "the second landed on top of the first"
        );
    }

    #[test]
    fn a_midi_files_notes_are_converted_at_the_projects_tempo() {
        // ⛔⛔ **The file's seconds against the PROJECT's map.** A one-second
        // note at 120 BPM is half a bar; the same file dropped into a 60 BPM
        // project is a quarter of one. A reader that copied ticks straight
        // across would play it at the wrong tempo and look right.
        let mut project = a_project();
        let track = midi_track(&mut project);
        let ppq = u64::from(project.ppq());

        let gesture = plan(&project, &[mid("One", 1.0)], Onto::Track(track), 0).expect("midi");
        project.commit(gesture, 0).expect("it applies");

        let source = project
            .midi_sources()
            .next()
            .expect("the pattern is in the project");
        let note = source.notes.values().next().expect("the note came across");
        // ⚠ 120 BPM is two quarters a second, so one second is 2 × ppq ticks.
        assert_eq!(note.length_ticks, ppq * 2, "the tempo was not applied");
        assert_eq!(note.pitch, 60);
        assert_eq!(note.velocity, 100);
    }

    /// ⛔ **CRAPP13 — a note at the very start of a file lands on the very
    /// start of the pattern.** `ticks_for` answered one tick for zero seconds
    /// (a floor meant for LENGTHS), so every dropped `.mid` began a tick late
    /// and its downbeat sat off the grid.
    #[test]
    fn a_note_at_zero_seconds_lands_on_tick_zero() {
        let mut project = a_project();
        let track = midi_track(&mut project);
        let gesture = plan(&project, &[mid("One", 1.0)], Onto::Track(track), 0).expect("midi");
        project.commit(gesture, 0).expect("it applies");
        let source = project.midi_sources().next().expect("the pattern");
        let note = source.notes.values().next().expect("the note");
        assert_eq!(
            note.start_tick, 0,
            "⛔ the downbeat landed on tick {}",
            note.start_tick
        );
        // ⚠ And a length still never reaches zero.
        assert!(note.length_ticks >= 1);
    }

    /// ⛔⛔ **IA8 — A COPY THAT FAILS LEAVES NOTHING BEHIND.** `create_new`
    /// claimed the name, the read or the write failed, and the empty or partial
    /// file stayed in Imports — a file nothing refers to, under the name the
    /// next drop of that sample would have had.
    #[test]
    fn a_copy_that_fails_leaves_no_file_behind() {
        let dir = std::env::temp_dir().join("wavelyne-drop-take-in-fails");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        // ⚠ A source that cannot be opened: the claim succeeds, the read fails.
        let gone = dir.join("never-existed").join("Kick.wav");
        let refused = take_in_to(&dir, &gone);
        assert!(refused.is_err(), "a missing file was copied: {refused:?}");
        let left: Vec<_> = std::fs::read_dir(&dir)
            .expect("lists")
            .flatten()
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name())
            .collect();
        assert!(left.is_empty(), "⛔ a failed copy left {left:?} in Imports");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two scratch folders under `%TEMP%` — where a drop comes FROM, so
    /// `must_be_copied_in` says yes, and a stand-in for Imports.
    fn scratch_pair(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root =
            std::env::temp_dir().join(format!("wavelyne-drop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("from");
        let imports = root.join("imports");
        std::fs::create_dir_all(&from).expect("scratch");
        std::fs::create_dir_all(&imports).expect("scratch");
        (from, imports)
    }

    fn files_in(dir: &std::path::Path) -> Vec<std::ffi::OsString> {
        std::fs::read_dir(dir)
            .expect("lists")
            .flatten()
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name())
            .collect()
    }

    /// ⛔⛔ **Review item 15 — A `%TEMP%` FILE THAT FAILS ITS SCAN LEAVES NO
    /// COPY.** `landing_for` copied the file into Imports BEFORE the scan, then
    /// returned the scan's error — and the caller's clean-up only knew the
    /// landings that had SUCCEEDED, so the failing file's full-size copy stayed
    /// in Imports, referenced by nothing, for ever.
    #[test]
    fn a_temp_file_that_fails_its_scan_leaves_no_copy() {
        let (from, imports) = scratch_pair("scan-fails");
        let broken = from.join("Broken.wav");
        std::fs::write(&broken, b"this is not a RIFF file at all").expect("writes");
        assert!(must_be_copied_in(&broken), "the fixture is not in %TEMP%");

        let refused = landing_in(&broken, || Some(imports.clone()));

        assert!(refused.is_err(), "a file that is not audio landed");
        let left = files_in(&imports);
        assert!(
            left.is_empty(),
            "⛔ a refused drop left {left:?} in Imports"
        );
        let _ = std::fs::remove_dir_all(from.parent().expect("root"));
    }

    /// ⛔⛔ **Review item 15 — A `%TEMP%` `.mid` IS NOT COPIED AT ALL.** Its
    /// notes are read into the project on the spot and no clip ever names the
    /// file, so the copy in Imports was never read again and never removed.
    #[test]
    fn a_temp_midi_file_is_read_without_a_copy() {
        let (from, imports) = scratch_pair("midi");
        let song = wavelyne_explorer::smf::OutSong {
            ppq: 960,
            tempo: vec![(0, 120.0)],
            time_sig: vec![(0, 4, 4)],
            tracks: vec![wavelyne_explorer::smf::OutTrack {
                name: "Verse".to_owned(),
                notes: vec![wavelyne_explorer::smf::OutNote {
                    start_tick: 0,
                    length_ticks: 480,
                    pitch: 60,
                    velocity: 100,
                }],
            }],
        };
        let verse = from.join("Verse.mid");
        std::fs::write(&verse, wavelyne_explorer::smf::write(&song)).expect("writes");
        assert!(must_be_copied_in(&verse), "the fixture is not in %TEMP%");

        let landed = landing_in(&verse, || Some(imports.clone()));

        assert!(
            matches!(landed, Ok(Landing::Midi { .. })),
            "the MIDI file did not land: {landed:?}"
        );
        let left = files_in(&imports);
        assert!(
            left.is_empty(),
            "⛔ a MIDI drop left {left:?} in Imports, which nothing will ever read"
        );
        let _ = std::fs::remove_dir_all(from.parent().expect("root"));
    }

    /// ⚠ And a copy that works is the file, whole.
    #[test]
    fn a_copy_that_works_is_the_whole_file() {
        let dir = std::env::temp_dir().join("wavelyne-drop-take-in-works");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let from = dir.join("from");
        std::fs::create_dir_all(&from).expect("scratch");
        let original = from.join("Snare.wav");
        std::fs::write(&original, vec![7_u8; 200_000]).expect("writes");
        let taken = take_in_to(&dir, &original).expect("copies");
        assert_eq!(std::fs::read(&taken).expect("reads"), vec![7_u8; 200_000]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_clip_a_drop_makes_is_of_the_files_own_kind() {
        let mut project = a_project();
        let track = midi_track(&mut project);
        let gesture = plan(&project, &[mid("Keys", 2.0)], Onto::Track(track), 0).expect("midi");
        project.commit(gesture, 0).expect("it applies");
        let clips = project.clips_on(track);
        let clip = clips.first().expect("one clip");
        assert_eq!(content_kind(&clip.content), DropKind::Midi);
    }

    #[test]
    fn a_drop_lands_where_the_pointer_was_not_at_the_start_of_the_song() {
        let mut project = a_project();
        let track = audio_track(&mut project);
        let gesture = plan(&project, &[wav("Kick", 1.0)], Onto::Track(track), 3_840)
            .expect("audio onto audio");
        project.commit(gesture, 0).expect("it applies");
        let clips = project.clips_on(track);
        assert_eq!(clips.first().expect("one clip").start_tick, 3_840);
    }
}
