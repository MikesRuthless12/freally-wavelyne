//! ⛔⛔ **SESSION TIMELAPSE — DERIVED FROM THE LOG, NEVER CAPTURED** — TASK-120,
//! FR-060, § F-25.
//!
//! ▶ *"A finished 'how I made this beat' video from a session you were going to
//! have anyway."*
//!
//! # ⛔⛔ THERE IS NO CAPTURE LOOP, AND THAT IS THE WHOLE DESIGN
//!
//! Owner's answer to Q5, 2026-09-09. § F-25 specified a worker that snapshotted
//! the arrangement every few seconds behind a titlebar toggle. **That mechanism
//! does not exist here and must not be added.** Every past moment of a session
//! is already reconstructible — [`wavelyne_project::rewind::replay_to`] plus
//! [`wavelyne_project::op::Operation::timestamp`] — so the frames are *rebuilt
//! on demand at export time*.
//!
//! ✅ **What deriving buys, and why it is not merely cheaper:**
//!
//! - **0 % CPU during the session instead of 1 %.** No worker, no per-frame IPC,
//!   no scratch files, nothing to leave running across sessions.
//! - ⛔⛔ **It works for a session nobody thought to record.** § F-25's own worst
//!   case is the producer who has the session of their life and never armed the
//!   toggle. Deriving removes that case entirely rather than mitigating it.
//!
//! ⛔ **So four of § F-25's rules describe a mechanism that is gone:** *"Off by
//! default"*, *"a dot shows it is running"*, *"never cost more than 1 % CPU"* and
//! *"never leave capture running silently across sessions"*. There is no toggle
//! and no dot to build. ⚠ § F-25's `timelapse_cost.rs` is therefore **not** the
//! gate: what costs time now is the **replay**, and `timelapse_replay_cost.rs`
//! measures that instead.
//!
//! # ✅ THE CONTAINER IS AN APNG, AND THE UI MUST SAY WHAT THAT COSTS
//!
//! The `png` crate is already in `Cargo.lock` and already in
//! `THIRD-PARTY-NOTICES.md`, so this costs no new dependency, no licence review
//! and no credits regeneration. ⚠ § F-25's *"a small WebM writer reusing the VP8
//! encoder already linked for Phase 9.5"* is **void** — the owner decided on
//! 2026-09-09 that Phase 9.5's media rides the webview's WebRTC stack, so there
//! is no Rust VP8 encoder in this tree and there never will be.
//!
//! ⛔ **An APNG is not a video file.** It cannot be uploaded to YouTube or
//! TikTok and the files are large. The export dialog says so before the producer
//! presses anything — discovering it at somebody else's upload box is the
//! failure this note exists to prevent.
//!
//! # ⛔⛔ TWO OF § F-25'S SIX CHAPTER SOURCES ARE ABSENT FROM [`ChapterCause`]
//!
//! § F-25 lists six: the first clip on a track of a new kind, the first mixer
//! touch, the first plugin load, **the first export**, the start of a room, and
//! **the start of a Kumite battle**.
//!
//! ⚠ **The 2026-09-09 amendment dropped the last two because neither feature
//! existed. Both exist now — TASK-125 built the companion export and TASK-114
//! built Kumite — and they are still absent, for a better reason:**
//!
//! ⛔ **Neither an export nor a battle is an `Operation`.** They change no
//! project state, so they are not in the log, so a derivation that reads only
//! the log cannot see them. Recording them would mean writing a session event
//! into the operation log purely so this module could read it back — which would
//! put a non-mutation in a producer's undo history, and the log's own header
//! forbids exactly that.
//!
//! ▶ **They are left as a compile error waiting here, not as a TODO comment.**
//! [`ChapterCause::label_key`] and [`derive_chapters`] both match exhaustively
//! with no wildcard arm, and `timelapse_chapters.rs` walks [`ChapterCause::ALL`]
//! against all eighteen catalogues. So adding a variant does not compile until
//! its derivation exists, and does not pass until its key is translated
//! everywhere. That is the honest way to record a missing chapter; a stub would
//! be the eighteenth dead mechanism.
//!
//! # ⛔ THE GEOMETRY IS FIXED BY THE **FINAL** PROJECT
//!
//! Rows are the final track list and the x-axis is the final song length, so a
//! clip placed at bar 40 lands at bar 40 in every frame it exists in and the
//! arrangement *fills up* rather than rescaling under itself. ⚠ A per-frame
//! rescale reads as camera shake and makes the earliest frames — one clip,
//! stretched across the whole width — actively misleading about what was there.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::id::ClipId;
use wavelyne_project::op::{Operation, ProjectField, Target};
use wavelyne_project::track::TrackKind;
use wavelyne_project::{AuthorId, Project};

/// ⛔ **The most frames one export may hold.**
///
/// ⚠ A bound because both halves of the product it protects are unbounded
/// otherwise: the producer picks seconds and frames-per-second independently, and
/// an APNG is a full raster per frame. 1 800 is sixty seconds at thirty.
pub const MAX_FRAMES: u32 = 1_800;

/// The fewest frames that is still an animation.
pub const MIN_FRAMES: u32 = 2;

/// The slowest frame rate the dialog offers.
pub const MIN_FPS: u32 = 2;

/// ⛔ The fastest. ⚠ An APNG's delay is `delay_num / delay_den` seconds, so a
/// rate above this buys nothing a viewer will honour and costs a whole raster.
pub const MAX_FPS: u32 = 30;

/// The shortest export.
pub const MIN_SECONDS: u32 = 1;

/// The longest.
pub const MAX_SECONDS: u32 = 120;

/// ⛔ **How big one exported frame is.**
///
/// ⚠ Two sizes, not a free pair of numbers. An APNG's cost is `width × height ×
/// frames` before compression, and a text field there is a way to ask for a
/// two-gigabyte file by accident.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum FrameSize {
    /// 640×360 — what Discord previews inline.
    Small,
    /// 1280×720 — legible on a monitor, and roughly four times the bytes.
    Large,
}

impl FrameSize {
    /// Its width in pixels.
    #[must_use]
    pub const fn width(self) -> u32 {
        match self {
            Self::Small => 640,
            Self::Large => 1_280,
        }
    }

    /// Its height in pixels.
    #[must_use]
    pub const fn height(self) -> u32 {
        match self {
            Self::Small => 360,
            Self::Large => 720,
        }
    }
}

/// ⛔ **Why a chapter is here.**
///
/// See the module header for the two of § F-25's six that are deliberately
/// absent, and for why adding one must not compile until it is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ChapterCause {
    /// ⚠ The first operation in the log — where the session begins.
    ///
    /// ⚠ **Not one of § F-25's six**, and it is here because a chapter list with
    /// no origin makes the first real chapter read as the start of the session
    /// rather than as the moment it names.
    SessionStart,
    /// The first clip landed on an audio track.
    FirstAudioClip,
    /// The first clip landed on a MIDI track.
    FirstMidiClip,
    /// The first clip landed on a group bus.
    FirstGroupClip,
    /// A fader, pan, mute, solo, arm or monitor moved for the first time.
    FirstMixerTouch,
    /// The first device landed in any chain, the master's included.
    FirstDevice,
    /// ⛔ **Somebody else's first edit arrived** — which is what the start of a
    /// room looks like from inside the log, and the only part of it that is
    /// derivable at all.
    RoomOpened,
}

impl ChapterCause {
    /// ⛔ **Every cause, for the gate that holds the catalogues to this list.**
    ///
    /// ⚠ Written out rather than derived: a new variant has to be added here by
    /// hand, and `timelapse_chapters.rs` fails until it has a translation in all
    /// eighteen catalogues.
    pub const ALL: [Self; 7] = [
        Self::SessionStart,
        Self::FirstAudioClip,
        Self::FirstMidiClip,
        Self::FirstGroupClip,
        Self::FirstMixerTouch,
        Self::FirstDevice,
        Self::RoomOpened,
    ];

    /// A stable key for the label, for the front end to translate.
    ///
    /// ⚠ Not a translated string — Rust has no locale here, and eighteen
    /// catalogues live on the other side of the seam. ⛔ Exhaustive on purpose.
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::SessionStart => "timelapse.chapter.sessionStart",
            Self::FirstAudioClip => "timelapse.chapter.firstAudioClip",
            Self::FirstMidiClip => "timelapse.chapter.firstMidiClip",
            Self::FirstGroupClip => "timelapse.chapter.firstGroupClip",
            Self::FirstMixerTouch => "timelapse.chapter.firstMixerTouch",
            Self::FirstDevice => "timelapse.chapter.firstDevice",
            Self::RoomOpened => "timelapse.chapter.roomOpened",
        }
    }
}

/// One chapter, as the dialog lists it and the ribbon marks it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Chapter {
    /// Why it is here.
    pub cause: ChapterCause,
    /// When it happened, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub at_ms: i64,
    /// ⛔ **How far into the session it sits, 0.0 to 1.0.** What the ribbon draws
    /// and what the sidecar's timestamp is computed from — so a chapter's place
    /// in the *output* is derived from one number rather than from the frame
    /// count twice.
    pub through: f32,
    /// The operation's stamp, so a chapter can be scrubbed to.
    #[ts(type = "number")]
    pub lamport: u64,
}

/// What the producer asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TimelapseOptions {
    /// How long the output plays for.
    pub seconds: u32,
    /// Frames per second.
    pub fps: u32,
    /// How big each frame is.
    pub size: FrameSize,
    /// ⛔ Whether to write the chapter list beside the picture. § F-25's
    /// *"whether to include the chapter track"*.
    pub include_chapters: bool,
}

impl Default for TimelapseOptions {
    fn default() -> Self {
        Self {
            seconds: 15,
            fps: 12,
            size: FrameSize::Small,
            include_chapters: true,
        }
    }
}

impl TimelapseOptions {
    /// ⛔ **The options as they will actually be used.**
    ///
    /// ⚠ Clamped here rather than trusted, because these three numbers arrive
    /// from the page and multiply into an allocation. ⛔ The frame count is
    /// clamped *after* the multiplication as well: 120 s × 30 fps is 3 600
    /// frames, and each of the two bounds on its own lets that through.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            seconds: self.seconds.clamp(MIN_SECONDS, MAX_SECONDS),
            fps: self.fps.clamp(MIN_FPS, MAX_FPS),
            ..self
        }
    }

    /// How many frames this asks for, bounded by [`MAX_FRAMES`].
    #[must_use]
    pub fn frames(self) -> u32 {
        let wanted = self.clamped();
        wanted
            .seconds
            .saturating_mul(wanted.fps)
            .clamp(MIN_FRAMES, MAX_FRAMES)
    }
}

/// What the dialog shows before anything is written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TimelapsePlan {
    /// How many frames will be written.
    pub frames: u32,
    /// How many operations the session holds.
    pub operations: u32,
    /// ⛔ **How long the session lasted**, in milliseconds — the distance
    /// between the first and last operation, not how long the application was
    /// open.
    #[ts(type = "number")]
    pub session_ms: i64,
    /// The chapters, in time order.
    pub chapters: Vec<Chapter>,
    /// Each frame's width.
    pub width: u32,
    /// Each frame's height.
    pub height: u32,
    /// ⛔ **Whether there is anything to export at all.** A session with fewer
    /// than two operations has no span to sample, and the dialog says so rather
    /// than offering a button that writes a still.
    pub exportable: bool,
}

/// What was written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TimelapseReport {
    /// Where the picture went.
    pub path: String,
    /// How many frames it holds.
    pub frames: u32,
    /// How big the file is, in bytes.
    #[ts(type = "number")]
    pub bytes: u64,
    /// Where the chapter list went, when one was asked for.
    pub chapters_path: Option<String>,
}

/// What can go wrong.
#[derive(Debug, thiserror::Error)]
pub enum TimelapseError {
    /// The session is too short to sample.
    #[error("this session has no span to sample yet")]
    TooShort,
    /// The picture could not be written.
    #[error("the timelapse could not be written: {0}")]
    Write(#[from] std::io::Error),
    /// The encoder refused.
    #[error("the timelapse could not be encoded: {0}")]
    Encode(#[from] png::EncodingError),
}

/// ⛔ **Walks the log once and says where the chapters are.**
///
/// ⚠ **One pass, one project.** The obvious shape — replay to each candidate
/// moment and compare — is O(operations²) and was the first thing tried; this
/// applies each operation to a single shadow project and watches what changes,
/// which is the same cost as one replay.
///
/// ⛔ The shadow is built from `author`, `name` and `created_at` exactly as
/// `session_rewind` builds its own, and the caller's project is never touched.
#[must_use]
pub fn derive_chapters(
    author: AuthorId,
    name: &str,
    created_at: i64,
    operations: &[Operation],
) -> Vec<Chapter> {
    let Some((first, last)) = span_of(operations) else {
        return Vec::new();
    };
    let span = (last - first).max(1);

    let mut shadow = Project::new(author, name, created_at);
    let mut found: Vec<Chapter> = Vec::new();
    // ⚠ A set rather than seven booleans: the "have we already said this" test
    // is the same test for every cause, and seven flags is seven chances to
    // check the wrong one.
    let mut said: BTreeSet<ChapterCause> = BTreeSet::new();
    // ⚠ A `Vec` rather than a set: `TrackKind` is not `Ord`, there are four of
    // them, and a linear scan over four is not worth a newtype.
    let mut kinds_with_clips: Vec<TrackKind> = Vec::new();

    for operation in operations {
        let mut note = |cause: ChapterCause, said: &mut BTreeSet<ChapterCause>| {
            if said.insert(cause) {
                found.push(Chapter {
                    cause,
                    at_ms: operation.timestamp,
                    #[allow(clippy::cast_precision_loss)]
                    through: ((operation.timestamp - first) as f32 / span as f32).clamp(0.0, 1.0),
                    lamport: operation.lamport,
                });
            }
        };

        note(ChapterCause::SessionStart, &mut said);

        // ⛔ **Somebody else's edit IS the room**, and it is the only part of a
        // room that reaches the log at all.
        //
        // ⛔ CRAPP12 — **an UNATTRIBUTED edit is nobody.** A template's tracks
        // are committed as `AuthorId::nil()` (`Session::commit_unattributed`)
        // before the producer touches anything, and every session opened from
        // one drew a "Room opened" chapter at 00:00 with nobody else there.
        if operation.author != author && !operation.author.is_nil() {
            note(ChapterCause::RoomOpened, &mut said);
        }

        // ⚠ **`OpKind::Mix` is the closest the log gets, and it is not exact.**
        // ▶ Found by `/code-review`: `ops::set_clip_gain` also stamps `Mix`, so a
        // producer dragging a CLIP's gain in the arrangement raises this chapter
        // without having touched a mixer control. ⛔ Narrowed to the targets a
        // mixer strip actually writes — a track's own fields and the master — so
        // a clip edit no longer counts. A `ClipField::GainDb` edit is a clip
        // edit whatever kind it carries.
        //
        // ⚠ The redundant `kind.coalesces() &&` that used to be here was always
        // true when the second half was: `coalesces()` is
        // `matches!(self, Mix | EditDeviceParam)`.
        // ⚠ TASK-420: *Mix it for me* and a strip's applied suggestion touch the
        // mixer as surely as a fader does.
        if matches!(
            operation.kind,
            wavelyne_project::op::OpKind::Mix
                | wavelyne_project::op::OpKind::MixItForMe
                | wavelyne_project::op::OpKind::ApplySuggestion
        ) && operation.edits.iter().any(|edit| {
            matches!(
                edit.target,
                Target::TrackField { .. }
                    | Target::Track { .. }
                    | Target::ProjectField {
                        field: ProjectField::MasterChain
                    }
            )
        }) {
            note(ChapterCause::FirstMixerTouch, &mut said);
        }

        // ⚠ Read BEFORE the operation is applied, so the comparison below is
        // against the state this operation changed rather than against itself.
        let devices_before = touched_chain_devices(&shadow, operation);
        let clips_touched = clips_in(operation);

        let _ = shadow.apply(operation);

        if devices_before == 0 && touched_chain_devices(&shadow, operation) > 0 {
            note(ChapterCause::FirstDevice, &mut said);
        }

        for clip in clips_touched {
            let Some(kind) = shadow
                .clip(clip)
                .and_then(|clip| shadow.track(clip.track_id))
                .map(|track| track.kind)
            else {
                continue;
            };
            if kinds_with_clips.contains(&kind) {
                continue;
            }
            kinds_with_clips.push(kind);
            match kind {
                TrackKind::Audio => note(ChapterCause::FirstAudioClip, &mut said),
                TrackKind::Midi => note(ChapterCause::FirstMidiClip, &mut said),
                TrackKind::Group => note(ChapterCause::FirstGroupClip, &mut said),
                // ⚠ The master holds no clips. If one ever lands there it is a
                // defect elsewhere, and inventing a chapter for it would hide
                // that rather than report it.
                TrackKind::Master => {}
            }
        }
    }

    found
}

/// Every clip id an operation names, however it names it.
fn clips_in(operation: &Operation) -> Vec<ClipId> {
    operation
        .edits
        .iter()
        .filter_map(|edit| match edit.target {
            Target::Clip { id } | Target::ClipField { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

/// ⛔ **How many devices sit in the chains this operation touches.**
///
/// ⚠ Only the touched chains, not every chain in the project: a device can only
/// arrive through a whole-[`Target::Track`] replace or through
/// [`ProjectField::MasterChain`], so counting the rest on every operation would
/// be O(tracks) per operation for an answer that cannot have changed.
fn touched_chain_devices(project: &Project, operation: &Operation) -> usize {
    operation
        .edits
        .iter()
        .map(|edit| match edit.target {
            Target::Track { id } => project
                .track(id)
                .map_or(0, |track| track.chain.devices.len()),
            Target::ProjectField {
                field: ProjectField::MasterChain,
            } => project.master_chain().devices.len(),
            _ => 0,
        })
        .sum()
}

/// ⛔ **The earliest and latest timestamps ANYWHERE in the log.**
///
/// ⛔⛔ **Every operation, not the first and the last.** ▶ Found by
/// `/code-review`. The log is ordered by **lamport stamp, not by wall clock**,
/// and in a room the peers' clocks differ — so an operation in the MIDDLE can
/// carry a stamp later than the last one's. The first version took
/// `first.min(last)` and `first.max(last)`, and with such an operation present
/// the frame loop's `while operations[next].timestamp <= at` never advanced past
/// it: that operation and **every operation after it** were silently never
/// applied. The animation stopped mid-session and the final frame was not the
/// finished project — contradicting the loop's own comment.
///
/// ⚠ One pass over stamps that are already in memory. A session long enough for
/// this to cost anything is one where the replay dominates by orders of
/// magnitude.
fn span_of(operations: &[Operation]) -> Option<(i64, i64)> {
    let mut stamps = operations.iter().map(|operation| operation.timestamp);
    let first = stamps.next()?;
    Some(stamps.fold((first, first), |(low, high), at| {
        (low.min(at), high.max(at))
    }))
}

/// ⛔ **What the dialog shows before the producer commits to writing anything.**
#[must_use]
pub fn plan(project: &Project, options: TimelapseOptions) -> TimelapsePlan {
    let operations = project.log().operations();
    let chapters = derive_chapters(
        project.author(),
        project.name(),
        project.created_at(),
        operations,
    );
    let session_ms = span_of(operations).map_or(0, |(first, last)| last - first);
    let size = options.size;
    TimelapsePlan {
        frames: options.frames(),
        operations: u32::try_from(operations.len()).unwrap_or(u32::MAX),
        session_ms,
        chapters,
        width: size.width(),
        height: size.height(),
        // ⛔ Two operations is the fewest that has a *between*. One operation is
        // a picture, and a one-frame animation is a lie about what happened.
        exportable: operations.len() >= 2 && session_ms > 0,
    }
}

/// ⛔⛔ **Writes the timelapse, deriving every frame from the log.**
///
/// ⚠ `to` is the picture. The chapter list, when asked for, is written beside it
/// with the same stem and a `.txt` extension — the caller supplies the labels
/// already translated, because Rust has no locale and the eighteen catalogues
/// live on the page's side of the seam.
///
/// ⛔ **`labels` is indexed by the chapter's position**, so a caller that hands
/// back fewer labels than there are chapters gets the untranslated key rather
/// than a panic or a silently shortened list.
pub fn write(
    project: &Project,
    options: TimelapseOptions,
    labels: &[String],
    to: &Path,
) -> Result<TimelapseReport, TimelapseError> {
    let operations = project.log().operations();
    let plan = plan(project, options);
    if !plan.exportable {
        return Err(TimelapseError::TooShort);
    }
    let Some((first, last)) = span_of(operations) else {
        return Err(TimelapseError::TooShort);
    };
    let span = (last - first).max(1);

    let options = options.clamped();
    let frames = plan.frames;
    let size = options.size;
    let canvas = Canvas::new(project, size, &plan.chapters);

    let file = std::fs::File::create(to)?;
    let buffered = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(buffered, size.width(), size.height());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // ⛔ **`Fast`, and that is a measurement rather than a preference.** An
    // export is up to 1 800 full rasters and the producer is waiting; `Balanced`
    // spends most of that time squeezing frames that are mostly flat fill and
    // already compress well. ⚠ `fdeflate`'s fast path is what makes the
    // difference, and the file is the same picture either way.
    encoder.set_compression(png::Compression::Fast);
    encoder.set_animated(frames, 0)?;
    // ⚠ `1 / fps` seconds. The denominator is the rate, which is why the rate is
    // bounded to something a `u16` holds exactly.
    encoder.set_frame_delay(1, u16::try_from(options.fps).unwrap_or(u16::MAX))?;
    let mut writer = encoder.write_header()?;

    // ⛔ **One shadow project, walked forward.** Replaying from zero for each of
    // up to 1 800 frames is O(frames × operations); this is O(operations), and
    // the difference is the whole cost of the feature.
    let mut shadow = Project::new(project.author(), project.name(), project.created_at());
    let mut next = 0_usize;
    // ⚠ **One raster for the whole export**, overwritten per frame — see
    // [`Canvas::draw`].
    let mut pixels = vec![0_u8; canvas.still.len()];

    for frame in 0..frames {
        // ⚠ The LAST frame lands exactly on `last`, so the final picture is the
        // session as it actually ended rather than one sample short of it.
        let through = if frames <= 1 {
            1.0
        } else {
            f64::from(frame) / f64::from(frames - 1)
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let at = first + (span as f64 * through).round() as i64;

        while next < operations.len() && operations[next].timestamp <= at {
            let _ = shadow.apply(&operations[next]);
            next += 1;
        }

        #[allow(clippy::cast_possible_truncation)]
        canvas.draw(&mut pixels, &shadow, through as f32);
        writer.write_image_data(&pixels)?;
    }
    writer.finish()?;

    let bytes = std::fs::metadata(to).map(|meta| meta.len()).unwrap_or(0);
    let chapters_path = if options.include_chapters {
        Some(write_chapter_list(&plan, labels, options, to)?)
    } else {
        None
    };

    Ok(TimelapseReport {
        path: to.display().to_string(),
        frames,
        bytes,
        chapters_path,
    })
}

/// Where the chapter list goes for a picture at `to`.
#[must_use]
pub fn chapter_list_path(to: &Path) -> PathBuf {
    to.with_extension("chapters.txt")
}

/// ⛔ **The chapter list, at the output's own timestamps.**
///
/// ⚠ The times are *in the exported animation*, not in the session — a chapter
/// list whose stamps ran to three hours would be useless beside a fifteen-second
/// file.
fn write_chapter_list(
    plan: &TimelapsePlan,
    labels: &[String],
    options: TimelapseOptions,
    to: &Path,
) -> Result<String, TimelapseError> {
    let path = chapter_list_path(to);
    let mut out = std::io::BufWriter::new(std::fs::File::create(&path)?);
    for (at, chapter) in plan.chapters.iter().enumerate() {
        let seconds = f64::from(chapter.through) * f64::from(options.seconds);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = seconds as u32;
        let label = labels
            .get(at)
            .map_or_else(|| chapter.cause.label_key().to_owned(), Clone::clone);
        writeln!(out, "{:02}:{:02} {}", whole / 60, whole % 60, label)?;
    }
    out.flush()?;
    Ok(path.display().to_string())
}

// ── The picture ────────────────────────────────────────────────────────────
//
// ⛔ **This palette is the TIMELAPSE's, not the application's**, and it is
// deliberately not read from the theme tokens. A producer working in the light
// theme and a producer working in the dark theme must post the same picture of
// the same session; a timelapse that changed colour with a preference would make
// two exports of one session look like two different sessions. ⚠ It is also the
// only copy, so there is no second place for it to drift from.

/// The paper.
const BACKGROUND: [u8; 3] = [0x0d, 0x0f, 0x12];
/// A track row that exists.
const ROW: [u8; 3] = [0x16, 0x1a, 0x1f];
/// A track row that exists and is the other one, so rows are countable.
const ROW_ALT: [u8; 3] = [0x12, 0x15, 0x1a];
/// The ribbon's unfilled part.
const RIBBON: [u8; 3] = [0x1e, 0x23, 0x2a];
/// The ribbon's filled part, and the mark.
const ACCENT: [u8; 3] = [0xd8, 0x4c, 0x3c];
/// A chapter tick.
const CHAPTER: [u8; 3] = [0xf2, 0xc4, 0x5a];

/// ⛔ **Everything about the picture that does not change between frames.**
///
/// ⚠ Built once. The row rectangles, the tick-to-pixel scale and the chapter
/// marks are all functions of the FINAL project — see the module header — so
/// recomputing them 1 800 times would be 1 800 identical answers. ⚠ And so is
/// the picture they paint before a single clip is drawn — see `still`.
struct Canvas {
    width: usize,
    height: usize,
    /// Where each track's row sits, by track id, as `(top, bottom)` rows.
    rows: Vec<Row>,
    /// Whether the ribbon has to be painted again in every frame, after the
    /// clips. See [`Self::draw`].
    ribbon_again: bool,
    /// ⛔ **The paper, every row and the ribbon's unfilled part, painted once.**
    /// ⚠ Every frame starts as a copy of this, rather than repainting the same
    /// few hundred thousand pixels from nothing 1 800 times.
    still: Vec<u8>,
    /// The tick the x-axis ends at.
    end_tick: u64,
    /// The lane's left edge and width, in pixels.
    lane_x: usize,
    lane_w: usize,
    /// The ribbon's top edge and height.
    ribbon_y: usize,
    ribbon_h: usize,
    /// Where each chapter's tick falls, in pixels from `lane_x`.
    chapter_marks: Vec<usize>,
}

impl Canvas {
    fn new(project: &Project, size: FrameSize, chapters: &[Chapter]) -> Self {
        let width = size.width() as usize;
        let height = size.height() as usize;
        let margin = width / 32;
        let ribbon_h = (height / 24).max(4);
        let ribbon_y = height.saturating_sub(margin + ribbon_h);
        let lane_x = margin;
        let lane_w = width.saturating_sub(margin * 2).max(1);
        let lane_y = margin;
        let lane_h = ribbon_y.saturating_sub(margin + lane_y).max(1);

        let tracks = project.tracks();
        let mut rows = Vec::with_capacity(tracks.len());
        // ⚠ The lowest edge any row above this one reaches.
        let mut reached = 0_usize;
        if !tracks.is_empty() {
            for (at, track) in tracks.iter().enumerate() {
                let top = lane_y + lane_h * at / tracks.len();
                let bottom = lane_y + lane_h * (at + 1) / tracks.len();
                // ⚠ A one-pixel gutter between rows, but only when a row is
                // tall enough to still be visible without it. Two hundred
                // tracks in 300 px is one pixel each, and taking that pixel
                // away would draw nothing at all.
                let bottom = if bottom - top > 2 { bottom - 1 } else { bottom };
                let bottom = bottom.max(top + 1);
                let base = if at % 2 == 0 { ROW } else { ROW_ALT };
                rows.push(Row {
                    id: track.id,
                    top,
                    bottom,
                    base,
                    // ⚠ More tracks than pixels puts two rows on one line, and
                    // then a row's paint lands on the clips of the row above
                    // it — so that row is painted again, in order, per frame.
                    again: top < reached,
                });
                reached = reached.max(bottom);
            }
        }

        let end_tick = project.content_end_tick().max(1);
        let chapter_marks = chapters
            .iter()
            .map(|chapter| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = (f64::from(chapter.through) * (lane_w.saturating_sub(1)) as f64) as usize;
                at
            })
            .collect();

        // ⚠ A clip is drawn inside its row's band, so the ribbon only has to
        // be painted over the clips again when a row reaches down into it.
        let ribbon_again = rows.iter().any(|row| row.bottom > ribbon_y);

        let mut canvas = Self {
            width,
            height,
            rows,
            ribbon_again,
            still: Vec::new(),
            end_tick,
            lane_x,
            lane_w,
            ribbon_y,
            ribbon_h,
            chapter_marks,
        };
        let mut still = vec![0_u8; width * height * 3];
        for chunk in still.chunks_exact_mut(3) {
            chunk.copy_from_slice(&BACKGROUND);
        }
        for row in &canvas.rows {
            canvas.paint_row(&mut still, row);
        }
        canvas.paint_ribbon(&mut still);
        canvas.still = still;
        canvas
    }

    /// One frame, as RGB rows, into `pixels`.
    ///
    /// ⛔ **The same picture, pixel for pixel, as painting every layer from
    /// nothing** — the paper, then each row followed by its clips, then the
    /// ribbon. `still` holds the layers that never change; a row whose paint
    /// would land on an earlier row's clips is painted again here, in its
    /// place, and so is the ribbon when a row reaches into it. Nothing else in
    /// the still can be drawn over by a clip.
    fn draw(&self, pixels: &mut [u8], project: &Project, through: f32) {
        pixels.copy_from_slice(&self.still);

        for row in &self.rows {
            let &Row {
                id, top, bottom, ..
            } = row;
            if row.again {
                self.paint_row(pixels, row);
            }
            let Some(track) = project.track(id) else {
                // ⛔ **A track that does not exist YET still draws its row.**
                // The geometry is the final project's, so an empty row is the
                // honest picture of a track nobody has added — and it is what
                // stops every other row jumping when it arrives.
                continue;
            };
            for clip in project.clips_on(id) {
                let colour = rgb(clip.color.unwrap_or(track.color));
                let from = self.column(clip.start_tick);
                let to = self.column(clip.start_tick.saturating_add(clip.length_ticks));
                self.fill(
                    pixels,
                    self.lane_x + from,
                    top,
                    // ⚠ At least one pixel: a sixteenth-note in a four-minute
                    // song is a fraction of a column, and a clip that drew as
                    // nothing would make the timelapse claim the producer's
                    // edit never happened.
                    (to.saturating_sub(from)).max(1),
                    bottom - top,
                    colour,
                );
            }
        }

        if self.ribbon_again {
            self.paint_ribbon(pixels);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let filled = (f64::from(through) * self.lane_w as f64) as usize;
        self.fill(
            pixels,
            self.lane_x,
            self.ribbon_y,
            filled.min(self.lane_w),
            self.ribbon_h,
            ACCENT,
        );
        for &mark in &self.chapter_marks {
            self.fill(
                pixels,
                self.lane_x + mark,
                self.ribbon_y,
                (self.width / 320).max(2),
                self.ribbon_h,
                CHAPTER,
            );
        }
    }

    /// A row's empty band, across the whole lane.
    fn paint_row(&self, pixels: &mut [u8], row: &Row) {
        self.fill(
            pixels,
            self.lane_x,
            row.top,
            self.lane_w,
            row.bottom - row.top,
            row.base,
        );
    }

    /// The ribbon's unfilled part.
    fn paint_ribbon(&self, pixels: &mut [u8]) {
        self.fill(
            pixels,
            self.lane_x,
            self.ribbon_y,
            self.lane_w,
            self.ribbon_h,
            RIBBON,
        );
    }

    /// Which column a tick falls in.
    fn column(&self, tick: u64) -> usize {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let at =
            ((tick.min(self.end_tick) as f64 / self.end_tick as f64) * self.lane_w as f64) as usize;
        at.min(self.lane_w)
    }

    /// ⚠ Clipped, not asserted. Every caller here is in range by construction,
    /// and a rounding error at the last column must not panic in an export.
    fn fill(&self, pixels: &mut [u8], x: usize, y: usize, w: usize, h: usize, colour: [u8; 3]) {
        let x_end = (x + w).min(self.width);
        let y_end = (y + h).min(self.height);
        for row in y..y_end.min(self.height) {
            let start = (row * self.width + x.min(self.width)) * 3;
            let end = (row * self.width + x_end) * 3;
            if end <= start || end > pixels.len() {
                continue;
            }
            for chunk in pixels[start..end].chunks_exact_mut(3) {
                chunk.copy_from_slice(&colour);
            }
        }
    }
}

/// Where one track's row sits, in pixel rows.
struct Row {
    id: wavelyne_project::id::TrackId,
    top: usize,
    bottom: usize,
    base: [u8; 3],
    /// ⚠ Whether this row's band overlaps a row above it, so its paint has to
    /// go down again in every frame, after that row's clips.
    again: bool,
}

/// `0x00RRGGBB` as three bytes.
const fn rgb(colour: u32) -> [u8; 3] {
    [
        ((colour >> 16) & 0xff) as u8,
        ((colour >> 8) & 0xff) as u8,
        (colour & 0xff) as u8,
    ]
}
