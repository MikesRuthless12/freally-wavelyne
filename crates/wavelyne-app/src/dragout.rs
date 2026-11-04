//! ⛔⛔ **WHAT A DRAG OUT OF THE ARRANGEMENT CARRIES** — TASK-367.
//!
//! A track, several tracks or the whole arrangement, dragged to the desktop or
//! into another program, as MIDI or as audio with the mix kept.
//!
//! ⚠ **Only the files are made here.** How a file leaves the window — the
//! native drag source on each platform, the prepare/status/start/cancel slot,
//! the spool folder and the rule that a dropped `.wav` is never deleted — is
//! Freally MIDI Master's `freally-drag`, which `src-tauri` hands these files
//! to. This module answers *what is dragged*: names and bytes, the way
//! MIDI Master's own `drag::render` answers it for a pattern.
//!
//! # ⛔ The export's own pieces, not second copies
//!
//! A part dragged out of Wavelyne and the same part exported with the companion
//! export must hold the same notes and the same sound. So the MIDI is
//! `wavelyne_explorer::smf::write` over notes placed by
//! `clipwindow::placed_notes` — the one placement rule — and the audio is
//! `bounce::render_hosted` written by `wavelyne_audio::export::write`, the
//! product's one writer.
//!
//! # ⛔ Two layouts, and Ctrl picks between them
//!
//! `freally-drag` spools a second set of the same material and hands it over
//! **while Ctrl (Command on macOS) is held**, swapping it in mid-gesture. So:
//!
//! | Picked | MIDI, plain | MIDI, Ctrl | Audio, plain | Audio, Ctrl |
//! |---|---|---|---|---|
//! | one track | its `.mid` | — | its stem | — |
//! | several | a `.mid` per part | one type-1 holding them | a stem per track | one file, them mixed |
//! | the arrangement | a `.mid` per part | one type-1 holding them | a stem per track | the mix |
//!
//! ⚠ **Every file starts at bar 1 and runs on the song's timeline**, like the
//! companion export's: dropped together at bar 1 they reassemble the
//! arrangement, a row each, and a lone part lands where it sits in the song.
//!
//! # ⛔ "With the mix kept"
//!
//! A stem is the track **soloed** through its own strip and the master chain —
//! fader, pan, devices, groups, the hosted plugins — exactly as
//! `companion::export` renders one, and with mutes cleared for the same reason:
//! a producer who picks up a muted part is asking for its sound, and a silent
//! `.wav` that looks right is the worst answer. ⚠ The arrangement's mix is the
//! session as it plays, mutes and solos and all (CRAPP2), and a selection's mix
//! is those tracks soloed together, so it passes the same master chain once.

use std::path::PathBuf;

use wavelyne_audio::export::{Depth, Format, Plan, Range};
use wavelyne_audio::mixer::{Mixer, SoloMode};
use wavelyne_explorer::smf::{self, OutSong, OutTrack};
use wavelyne_project::id::{MidiSourceId, TrackId};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};

use crate::bounce::{self, BounceError, Plugins, Reading};
// ⛔ **The companion export's own pieces, not second copies** — see the module
// note: its numbering and file-name rule, its notes and its header.
use crate::companion::{notes_of, numbered, safe, song_header};
use crate::exporting::ExportSettings;
use crate::mixer::Projection;

/// What is being picked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    /// One track or several. ⚠ Handed over in the order the arrangement draws
    /// them, whatever order they were picked in.
    Tracks(Vec<TrackId>),
    /// Every track in the arrangement.
    Arrangement,
}

/// One file a drop target is handed: its name, and its bytes.
///
/// ⚠ **The name is what the other program shows** — a clip's name in a DAW is
/// its file name — so it is the track's own, scrubbed by the product's one
/// filename rule ([`crate::takewire::safe_stem`]).
pub type File = (String, Vec<u8>);

/// What one drag carries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Files {
    /// What lands with no modifier held, in the order to hand it over.
    pub files: Vec<File>,
    /// ⛔ **The other layout, handed over while Ctrl is held** — or empty where
    /// Ctrl has nothing to choose between (one track). See the module header.
    pub alternative: Vec<File>,
}

/// Why a drag could not be made.
///
/// ⚠ **Each is a sentence the page shows as it is**, because the producer is
/// holding the mouse button down while they read it.
#[derive(Debug, thiserror::Error)]
pub enum DragError {
    /// Nothing was picked.
    #[error("there is nothing here to drag")]
    Nothing,
    /// A track the page named is not in the project — an undo, a peer's edit.
    #[error("that track is not in this project")]
    NoSuchTrack,
    /// A MIDI drag over tracks that hold no notes.
    #[error("none of these tracks hold notes, so there is no MIDI to drag")]
    NoNotes,
    /// An audio drag over tracks with nothing on them to hear.
    #[error("none of these tracks has anything on it to hear")]
    NothingToHear,
    /// The render refused — empty, too long, or more than the machine holds.
    #[error("{0}")]
    Bounce(#[from] BounceError),
    /// The audio could not be encoded.
    #[error("the audio could not be written: {0}")]
    Write(String),
    /// The producer let go, or started another drag, before it was ready.
    #[error("that drag was cancelled")]
    Cancelled,
    /// ⛔ **A classic's part that stays in Wavelyne** — FR-118 (TASK-408):
    /// only a classic's chords may be dragged out ([`Track::classic`]).
    #[error(
        "“{track}” is part of the classic “{classic}”: only a classic's chords may be dragged out of Wavelyne"
    )]
    StaysInApp {
        /// The track the part would leave through: the one picked, one under
        /// it, or the one whose notes it plays.
        track: String,
        /// The classic's title.
        classic: String,
    },
}

/// ⛔ **The tracks a subject names, in the order the arrangement draws them.**
///
/// ⚠ A track the page named that the project no longer holds is a refusal,
/// not a quiet omission: the page can hold an id across an undo or a peer's
/// edit, and a drag that silently handed over two of the three parts picked
/// would look exactly like one that handed over all three.
fn picked<'a>(project: &'a Project, subject: &Subject) -> Result<Vec<&'a Track>, DragError> {
    let picked: Vec<&Track> = match subject {
        Subject::Arrangement => project
            .tracks()
            .into_iter()
            .filter(|track| track.kind != TrackKind::Master)
            .collect(),
        Subject::Tracks(ids) => {
            if ids.is_empty() {
                return Err(DragError::Nothing);
            }
            if ids.iter().any(|id| project.track(*id).is_none()) {
                return Err(DragError::NoSuchTrack);
            }
            project
                .tracks()
                .into_iter()
                .filter(|track| ids.contains(&track.id))
                .collect()
        }
    };
    stays_in(project, &picked)?;
    Ok(picked)
}

/// ⛔⛔ **A CLASSIC'S PARTS STAY IN WAVELYNE** — FR-118 (TASK-408): every
/// door here starts from [`picked`], so a drag that would carry a classic's
/// melody, counter or bass out — the track itself, or a track playing its
/// notes — is refused before a byte is written, saying why. A classic's chords
/// carry no mark, and leave.
///
/// ⚠ **The whole drag is refused**, never quietly thinned: a drag that
/// silently left a part behind would look exactly like one that carried it
/// ([`picked`]'s own rule).
///
/// ⛔⛔ **And every track the drag carries, not only the one picked** — 425.2's
/// `/code-review`. ▶ A group's stem is the tracks under it soloed, so a group
/// holding the classic's melody carried it out as audio; and a classic's clip
/// copied onto another track (Ctrl-drag) plays the classic's own pattern there,
/// which carried it out through that track. ⛔ Both refused ([`carried`]); a
/// group of the chords alone still leaves.
///
/// ⛔⛔ **And the lock follows the MATERIAL** — the 425.2 follow-up (AR12). ▶
/// A classic's clip MOVED to a track of the producer's own left with it: the
/// mark was on the classic's tracks, and nothing marked the notes. ⛔ A
/// classic marks the patterns it lands too (`MidiSource::classic`, kept by
/// *Make unique*), so a track playing one is refused wherever it sits, with
/// the classic's own track gone. ⚠ A pattern a marked track plays still counts
/// — a file saved before patterns carried the mark. ⚠ Notes copied out of a
/// pattern into one of the producer's own are not followed (the roadmap's
/// note: clip copy and paste is not locked).
///
/// ⚠ **The one rule**: the companion export asks it of each MIDI part
/// (`companion::stays_in_app`), so what a drag refuses is never exported.
pub(crate) fn stays_in(project: &Project, picked: &[&Track]) -> Result<(), DragError> {
    let tracks = project.tracks();
    // The patterns that are a classic's, and the classic each is: marked
    // themselves, or played by a marked track.
    let mut material: Vec<(MidiSourceId, &str)> = project
        .midi_sources()
        .filter_map(|source| {
            source
                .classic
                .as_deref()
                .map(|classic| (source.id, classic))
        })
        .collect();
    for track in &tracks {
        if let Some(classic) = track.classic.as_deref() {
            material.extend(
                project
                    .clips_on(track.id)
                    .into_iter()
                    .filter_map(|clip| clip.content.midi_source().map(|id| (id, classic))),
            );
        }
    }
    if material.is_empty() && tracks.iter().all(|track| track.classic.is_none()) {
        return Ok(());
    }
    for track in picked {
        for heard in carried(project, track) {
            let classic = heard.classic.as_deref().or_else(|| {
                project
                    .clips_on(heard.id)
                    .into_iter()
                    .filter_map(|clip| clip.content.midi_source())
                    .find_map(|id| {
                        material
                            .iter()
                            .find(|(pattern, _)| *pattern == id)
                            .map(|&(_, classic)| classic)
                    })
            });
            if let Some(classic) = classic {
                return Err(DragError::StaysInApp {
                    track: heard.name.clone(),
                    classic: classic.to_owned(),
                });
            }
        }
    }
    Ok(())
}

/// ⛔ **Every track a drag of `track` carries the notes or the sound of**: the
/// track, and — a group — every track under it (its stem is them soloed); each
/// with every track whose notes reach it.
///
/// ⛔⛔ **To the end of the chain** — 425.2's last batch (AR1''). ▶ A track
/// playing another's notes plays what THAT track is fed as well: the engine
/// merges a routed part before the note chain and publishes the chain's
/// output. So X taking its notes from Y, and Y from a classic's melody, plays
/// the melody — and one hop followed let X's stem carry it out as audio. ⚠
/// Each track once, so a circle of routes, which a file can hold, ends: never
/// more steps than the project has tracks (`bounce::tracks_to_read`'s walk).
fn carried<'a>(project: &'a Project, track: &'a Track) -> Vec<&'a Track> {
    let mut carried = vec![track];
    if track.kind == TrackKind::Group {
        carried.extend(
            project
                .tracks()
                .into_iter()
                .filter(|other| other.id != track.id && under(project, other, track.id)),
        );
    }
    let mut walked = 0;
    while let Some(&next) = carried.get(walked) {
        walked += 1;
        let feeds = next.input.notes_from.and_then(|id| project.track(id));
        if let Some(feeds) = feeds.filter(|feeds| carried.iter().all(|seen| seen.id != feeds.id)) {
            carried.push(feeds);
        }
    }
    carried
}

/// Whether `track` sits anywhere under `group` — ⚠ bounded by the track count:
/// a project file is untrusted, and can carry a cycle (`ops::set_track_parent`'s
/// own rule).
fn under(project: &Project, track: &Track, group: TrackId) -> bool {
    let mut parent = track.parent_id;
    for _ in 0..project.track_count() {
        match parent {
            Some(id) if id == group => return true,
            Some(id) => parent = project.track(id).and_then(|above| above.parent_id),
            None => return false,
        }
    }
    false
}

/// One part's name: plain alone, numbered among several — the companion
/// export's numbering ([`numbered`]), so a folder or a drop target lists them
/// in the arrangement's order, and two tracks that share a name are still two
/// files rather than the second written over the first in the spool.
fn part_name(index: usize, total: usize, name: &str, extension: &str) -> String {
    if total == 1 {
        format!("{}.{extension}", safe(name))
    } else {
        numbered(index, total, name, extension)
    }
}

/// ⚠ **`tracks` in the song's header** ([`song_header`]): every file a drag
/// writes carries the whole tempo map and every metre, as the companion
/// export's do.
fn song(project: &Project, tracks: Vec<OutTrack>) -> OutSong {
    OutSong {
        tracks,
        ..song_header(project)
    }
}

/// The MIDI a drag of `subject` carries: a `.mid` per part, and — with more
/// than one — one type-1 file holding them all for Ctrl.
///
/// ⚠ **Only MIDI tracks with notes are parts.** An audio track has none to
/// write, and a `.mid` with nothing in it lands in a DAW as an empty clip the
/// producer then has to find and delete.
///
/// # Errors
/// [`DragError::Nothing`], [`DragError::NoSuchTrack`] or [`DragError::NoNotes`].
pub fn midi(project: &Project, subject: &Subject) -> Result<Files, DragError> {
    let parts: Vec<OutTrack> = picked(project, subject)?
        .into_iter()
        .filter(|track| track.kind == TrackKind::Midi)
        .map(|track| OutTrack {
            name: track.name.clone(),
            notes: notes_of(project, track.id),
        })
        .filter(|part| !part.notes.is_empty())
        .collect();
    if parts.is_empty() {
        return Err(DragError::NoNotes);
    }

    let total = parts.len();
    let files = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            (
                part_name(index, total, &part.name, "mid"),
                smf::write(&song(project, vec![part.clone()])),
            )
        })
        .collect();
    // ⛔ **Type 1, so every part keeps its own track** — the format § F-29's
    // companion file is, and the one a DAW opens as one row per part.
    let alternative = if total > 1 {
        vec![(
            format!("{}.mid", safe(project.name())),
            smf::write(&song(project, parts)),
        )]
    } else {
        Vec::new()
    };
    Ok(Files { files, alternative })
}

/// The session a render reads: the project, and the mixer it plays through.
#[derive(Clone, Copy, Debug)]
pub struct Session<'a> {
    /// The arrangement.
    pub project: &'a Project,
    /// ⚠ The session's mixer, as it is now. Never moved: every render takes a
    /// copy.
    pub mixer: &'a Mixer,
    /// Which channel each track is.
    pub projection: &'a Projection,
}

/// ⛔ **What a dragged file is written as: WAV, whatever Settings ▸ Export's
/// format says** — at the rate and depth chosen there.
///
/// ⚠ A drop target has to read it, and every DAW and every desktop reads a
/// WAV; an MP3 or an Ogg dropped into an arrangement is a file some hosts
/// refuse. The producer's format applies to files they SAVE, where they chose
/// the destination — MIDI Master's drag makes the same call. ⚠ Not normalised:
/// the file is the mix as it is, and a level the producer did not set is not
/// "the mix kept".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// The rate the render runs at.
    pub sample_rate: u32,
    /// The bits each sample is written with.
    pub depth: Depth,
    /// Whether the depth reduction is dithered.
    pub dither: bool,
    /// How long the render keeps going past the last clip, in frames.
    pub tail_frames: usize,
}

impl Delivery {
    /// What `settings` asks for, as a WAV.
    #[must_use]
    pub fn of(settings: &ExportSettings) -> Self {
        let mut wav = settings.clone();
        wav.format = Format::Wav.token().to_owned();
        let sample_rate = wav.render_rate();
        Self {
            sample_rate,
            depth: wav.chosen_depth().unwrap_or(Depth::Int24),
            dither: wav.dithers(),
            tail_frames: wav.tail_frames(sample_rate),
        }
    }

    /// ⛔ **One render as the bytes of a WAV**, through the product's one
    /// writer — `wavelyne_audio::export::encode`, which is `write`'s body
    /// into memory, so a dragged file is the file an export would write.
    ///
    /// ▶ Each file was written to a scratch folder of its own, read back and
    /// removed, only because the writer knew nothing but a path; and the spool
    /// then wrote it to disk again. ⚠ `name` is the plan's path, never opened:
    /// it seeds the dither, as a file's path does.
    fn encode(self, name: &str, samples: &[f32]) -> Result<Vec<u8>, DragError> {
        let plan = Plan {
            path: PathBuf::from(name),
            format: Format::Wav,
            depth: self.depth,
            sample_rate: self.sample_rate,
            channels: crate::bounce::CHANNELS,
            range: Range::all(),
            dither: self.dither,
        };
        wavelyne_audio::export::encode(&plan, samples)
            .map_err(|error| DragError::Write(error.to_string()))
    }
}

/// How finely one render's progress is counted — `bounce`'s parts per thousand.
const PER_RENDER: usize = 1_000;

/// ⛔ **Does this track have anything of its own to hear?**
///
/// ⚠ A clip, or the notes of another track it plays (`TrackInput::notes_from`).
/// Anything else renders a silent file the length of the song, which lands in
/// a DAW as a clip that looks like audio and is not.
fn sounds(project: &Project, track: &Track) -> bool {
    track.input.notes_from.is_some() || !project.clips_on(track.id).is_empty()
}

/// ⛔ **The tracks an audio drag of `subject` renders a stem of**, in the
/// arrangement's order — or [`DragError::NothingToHear`].
fn stems<'a>(project: &'a Project, subject: &Subject) -> Result<Vec<&'a Track>, DragError> {
    let stems: Vec<&Track> = picked(project, subject)?
        .into_iter()
        // ⚠ The whole arrangement is its playing parts. A group is not one of
        // them: soloing a part already sends it through every group above
        // it, so a group's stem would hand the same audio over twice.
        .filter(|track| match subject {
            Subject::Arrangement => matches!(track.kind, TrackKind::Audio | TrackKind::Midi),
            Subject::Tracks(_) => true,
        })
        .filter(|track| track.kind == TrackKind::Group || sounds(project, track))
        .collect();
    if stems.is_empty() {
        return Err(DragError::NothingToHear);
    }
    Ok(stems)
}

/// `mixer` with `tracks` soloed and nothing else — `mode` as a render presses
/// it: [`SoloMode::Exclusive`] for one stem (`bounce::render_hosted`'s own),
/// [`SoloMode::Add`] for a selection's mix.
fn soloed(mixer: &Mixer, projection: &Projection, tracks: &[&Track], mode: SoloMode) -> Mixer {
    let mut mixer = mixer.clone();
    mixer.clear_solos();
    for track in tracks {
        if let Some(channel) = projection.channel_of(track.id) {
            mixer.press_solo(channel, mode);
        }
    }
    mixer
}

/// ⛔⛔ **EVERY TRACK AN AUDIO DRAG OF `subject` READS** — whose plugins the
/// drag starts, and no others (B-4, review of 2026-10-30).
///
/// ▶ `drag_prepare` started an instance of every switched-on plugin in the
/// project — a round trip to each live one for its state, then a sandbox each
/// — for a drag of one track, devices in a switched-off group included. ⛔
/// **What [`audio`]'s renders read, asked render by render**: each stem
/// soloed on the copy with mutes cleared, and the Ctrl file's mix, through
/// [`bounce::tracks_to_read`] — the read set the render itself plays from,
/// with every track an audible one takes its notes or its key from. ⚠ And the
/// master, whose chain every render passes through.
///
/// # Errors
/// [`audio`]'s own refusals before it renders: nothing picked, a track that is
/// gone, nothing to hear.
pub fn tracks_to_start(
    session: Session<'_>,
    subject: &Subject,
) -> Result<std::collections::BTreeSet<TrackId>, DragError> {
    let project = session.project;
    let stems = stems(project, subject)?;
    let mut unmuted = session.mixer.clone();
    unmuted.clear_mutes();
    let mut read = std::collections::BTreeSet::new();
    for track in &stems {
        let mixer = soloed(&unmuted, session.projection, &[*track], SoloMode::Exclusive);
        read.extend(bounce::tracks_to_read(project, &mixer, session.projection));
    }
    if stems.len() > 1 {
        let mixer = match subject {
            Subject::Arrangement => session.mixer.clone(),
            Subject::Tracks(_) => soloed(&unmuted, session.projection, &stems, SoloMode::Add),
        };
        read.extend(bounce::tracks_to_read(project, &mixer, session.projection));
    }
    read.extend(
        project
            .tracks()
            .into_iter()
            .filter(|track| track.kind == TrackKind::Master)
            .map(|track| track.id),
    );
    Ok(read)
}

/// The audio a drag of `subject` carries, with the mix kept: a stem per track,
/// and — with more than one — one file of them mixed for Ctrl.
///
/// `plugins` renders every file — the same instances, rewound before each
/// (`bounce::Plugins::rewind`) — as the companion export's do. `step` is
/// told `done` of `total` as the renders go, and asked between them whether
/// the drag is still wanted: `freally_drag::Progress::step`, in the product.
/// ⚠ Nothing is written to disk here: each file is encoded in memory
/// (`Delivery::encode`), and the spool writes it.
///
/// ⛔ **Refused up front when the machine cannot hold it.** `freally-drag`
/// takes the files as bytes, so every finished file is held until the spool
/// writes them; [`bounce::preflight`] is asked for one render in flight plus
/// all of them, and names the minutes and the rate when it says no — rather
/// than an allocation failing half-way through somebody's session.
///
/// # Errors
/// Every [`DragError`].
pub fn audio(
    session: Session<'_>,
    subject: &Subject,
    settings: &ExportSettings,
    plugins: &mut dyn Plugins,
    step: &dyn Fn(usize, usize) -> bool,
) -> Result<Files, DragError> {
    let project = session.project;
    let stems = stems(project, subject)?;

    let delivery = Delivery::of(settings);
    let mixed = stems.len() > 1;
    let renders = stems.len() + usize::from(mixed);
    // ⚠ A WAV of `depth` is `depth.bytes()` for every four bytes of the `f32`
    // render it came from.
    let held = (renders * delivery.depth.bytes()).div_ceil(4);
    bounce::preflight(
        project,
        delivery.sample_rate,
        delivery.tail_frames,
        1 + held,
    )?;

    let render = |mixer: &Mixer,
                  solo: Option<TrackId>,
                  done: usize,
                  plugins: &mut dyn Plugins|
     -> Result<Vec<f32>, DragError> {
        // ⛔ **Asked BEFORE each render**: one cannot be stopped once it has
        // begun, so between them is where a drag the producer let go of
        // stops spending their machine.
        if !step(done * PER_RENDER, renders * PER_RENDER) {
            return Err(DragError::Cancelled);
        }
        let report = |permille: u32| {
            let _ = step(done * PER_RENDER + permille as usize, renders * PER_RENDER);
        };
        Ok(bounce::render_hosted(
            project,
            mixer,
            session.projection,
            delivery.sample_rate,
            solo,
            Reading::Audible,
            delivery.tail_frames,
            plugins,
            &report,
        )?)
    };

    // ⛔ **A copy with every mute cleared**, so a muted part's stem is its
    // sound — `companion::export`'s rule, for its reason. Built once.
    let mut unmuted = session.mixer.clone();
    unmuted.clear_mutes();
    let mut files = Vec::with_capacity(stems.len());
    for (index, track) in stems.iter().enumerate() {
        let name = part_name(index, stems.len(), &track.name, "wav");
        let samples = render(&unmuted, Some(track.id), index, plugins)?;
        files.push((name.clone(), delivery.encode(&name, &samples)?));
    }

    let alternative = if mixed {
        let mixer = match subject {
            // ⛔⛔ **The arrangement's mix is the session as it plays** —
            // CRAPP2: mutes and solos and all, the file a producer means by
            // "the mix".
            Subject::Arrangement => session.mixer.clone(),
            // ⚠ A selection's mix is those tracks soloed together, mutes
            // cleared as their stems are, so they pass the master chain once.
            Subject::Tracks(_) => soloed(&unmuted, session.projection, &stems, SoloMode::Add),
        };
        let name = format!("{}.wav", safe(project.name()));
        let samples = render(&mixer, None, stems.len(), plugins)?;
        vec![(name.clone(), delivery.encode(&name, &samples)?)]
    } else {
        Vec::new()
    };
    Ok(Files { files, alternative })
}
