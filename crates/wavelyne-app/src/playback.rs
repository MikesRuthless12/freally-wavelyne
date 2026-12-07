//! The worker that carries a project's clips to the audio thread.
//!
//! ⛔ **This is the stage TASK-053A adds, and until it existed the arrangement
//! was silent by construction.** `Mixer::to_graph` built the render plan from
//! channels alone — a clip a producer had recorded, placed, drawn, saved and
//! undone reached nothing that made a sound. The transport rolled, the playhead
//! moved, the meters worked, and the whole surface was a picture of a session
//! nobody could hear. ⚠ It was never anybody's task: `TASK-080A`'s signal-flow
//! line assumes a clip-playback stage and no task in the roadmap had been given
//! it, which is HANDOFF trap 10 in its purest form.
//!
//! # Where the work happens, and why it is here
//!
//! ⛔ **A clip's samples come off a disk, which the audio thread may not touch.**
//! So the split is three ways and this is the middle of it:
//!
//! ```text
//!   wavelyne-explorer          wavelyne-app (here)              wavelyne-audio
//!   ──────────────          ────────────────              ───────────
//!   opens the .wav   ──▶    walks the clips        ──▶    drains a ring
//!   decodes to f32          mixes down, gains,            and sums it into
//!                           fades, pushes                 the track's channel
//! ```
//!
//! ⚠ **Everything that can be done off the audio thread is done here**, and that
//! is not tidiness: the channel placement, the clip gain and both fades are a
//! multiply per sample each, and all three are known in advance. What crosses
//! the ring is finished audio, so the callback's whole job is a copy.
//!
//! ⛔ **Interleaved stereo, since the graph grew a second lane.** ▶ This was
//! mono from Phase 4 until Phase 7 — every stereo file a producer imported was
//! averaged to one channel *here*, before it ever reached the graph. See
//! `wavelyne_audio::player` for why the ring is interleaved and the graph planar.

use std::path::PathBuf;

use wavelyne_audio::notes::{NoteBank, NoteEvent, ANY_LAP};
use wavelyne_audio::player::PlayerBank;
use wavelyne_explorer::stream::Source;
use wavelyne_project::clip::{Clip, ClipContent};
use wavelyne_project::project::Project;
use wavelyne_project::{AudioSourceId, TrackId};

/// How many frames one fill pass writes per track, at most.
///
/// ⚠ Bounded so one track with a long clip cannot starve the others: the worker
/// goes round every track, then round again. 4 096 frames is about 85 ms at
/// 48 kHz — well under the ring, so a pass always makes progress without ever
/// filling it in one go.
const CHUNK_FRAMES: usize = 4_096;

/// ⛔ **How many channels the worker finishes and the ring carries.**
///
/// ⚠ The ring's number, which is the graph's number. See
/// [`wavelyne_audio::player::CHANNELS`] — three constants agreeing by accident is
/// how a frame's right channel ends up in the next frame's left.
const PLAYER_CHANNELS: usize = wavelyne_audio::player::CHANNELS;

/// How far a reported position may drift from the worker's own cursor before it
/// is treated as a seek, in frames.
///
/// ⛔ **The whole point is that ordinary progress is NOT a seek.** The engine
/// publishes the playhead at frame rate and the worker runs on its own clock, so
/// the two are always a little apart; treating that as a seek would abandon the
/// read-ahead sixty times a second and the session would be one long dropout.
/// ⚠ Half a second is far larger than any scheduling jitter and far smaller than
/// any drag a producer would call a jump.
///
/// ⛔⛔ **CRAPP8 — AND SO A LOCATE SHORTER THAN IT WAS NEVER HEARD.** A click on
/// the ruler a quarter of a second away kept playing the buffered audio, early
/// or late against the notes by the length of the jump. ⚠ The live worker no
/// longer guesses: it hears every jump from the transport through
/// [`Playback::follow`], and this rule is left only for a caller that never
/// follows — an offline render, whose playhead it sets itself.
const SEEK_TOLERANCE_FRAMES: i64 = 24_000;

/// ⛔ **The shortest thing a clip may loop.**
///
/// ⛔ **A bound because a `.wavelyne` is untrusted.** TASK-053A names this case:
/// *"a one-tick source under a two-hour clip is ten million repetitions, and a
/// file can ask for exactly that."* ⚠ A hundred frames is about two
/// milliseconds — far below anything a producer would loop deliberately, and far
/// above the length at which the repeats stop being audio and start being a
/// denial of service. Below it the clip plays its material once and then
/// silence, which is what it did before looping existed.
const MIN_LOOP_FRAMES: u64 = 100;

/// What one track should play next, decided under the project's lock.
///
/// ⛔ **So the decoding happens WITHOUT that lock.** Every command a producer
/// presses goes through `with_session`, and a worker holding it across a file
/// read would stall the whole window for as long as the disk took — on a network
/// share or a spinning disk, visibly. Planning is a few clip lookups and a
/// couple of clones; reading is the slow part, and it happens after the lock is
/// given back.
#[derive(Clone, Debug)]
pub struct Wanted {
    /// Which stream this is for.
    slot: u32,
    /// ⚠ Where that stream sat in `Playback::streams` when this was planned.
    /// **A hint, checked against `slot` before it is trusted** — the streams
    /// can be re-projected between a plan and its render. See
    /// `Playback::stream_of`.
    stream: usize,
    /// How many frames to write.
    frames: usize,
    /// What to play, or `None` for a gap between clips.
    clip: Option<Piece>,
    /// ⛔ **The other take across a comp seam** — TASK-059.
    ///
    /// ⛔ **A real crossfade, not a dip.** Both takes are read and mixed here,
    /// on the worker: fading one out and the other in on a single stream would
    /// duck the level at every seam, which is audible on anything sustained.
    crossfade: Option<Crossfade>,
}

/// ⛔ **One comp seam, as the worker renders it** — TASK-059.
#[derive(Clone, Debug)]
struct Crossfade {
    /// The take on the other side of the seam.
    other: Piece,
    /// Where the fade starts, in timeline frames.
    from_frame: u64,
    /// How long it lasts, in frames. ⚠ Never zero — the caller checks.
    length_frames: u64,
    /// The first frame of the chunk being rendered, in timeline frames.
    chunk_frame: u64,
    /// ⚠ Whether the MAIN piece is the one fading IN. The other fades out.
    rising: bool,
}

// ⚠ `REPITCH_RANGE` and `at_session_rate` live in `clipwindow`, beside the
// repitch rate they bound — one copy of each rule.
use crate::clipwindow::at_session_rate;

/// ⚠ **Which file a stream has open**: the source, and which of its renditions
/// (`rendition::Key::handle`; zero is the source's own file) — TASK-412. A moved
/// clip and its unmoved self are one source and two files, and the handle has
/// to be reopened when a rendition lands.
type Opened = (AudioSourceId, u128);

/// One clip's contribution to a chunk, with everything already worked out.
#[derive(Clone, Debug)]
struct Piece {
    source: AudioSourceId,
    /// ⛔ Which of the source's files this reads — see [`Opened`]. Zero is the
    /// source's own; anything else is the clip's rendition.
    rendition: u128,
    /// Where the file lives. ⚠ `None` for a source whose file has moved.
    path: Option<String>,
    /// ⛔ **The frame in the source this chunk starts at, at the SESSION's
    /// rate** — carried from TASK-053A.
    ///
    /// ⛔ **Session frames, not file frames.** A 44.1 kHz file in a 48 kHz
    /// session played about 1.5 semitones sharp until `Source::open_at` put the
    /// conversion behind the read. Everything in this module is in session
    /// frames now — clip lengths, fades, envelopes, comp seams and this — so
    /// there is one unit rather than two to convert between at every use.
    read_from: u64,
    /// ⛔⛔ **CR3 — THE FRACTION OF A FRAME `read_from` DOES NOT HOLD.**
    ///
    /// ▶ A repitched clip's read head is `start + into_clip * rate`, which is
    /// almost never a whole frame, and every chunk re-derived it as a whole
    /// frame and threw the rest away. At 1.37 the waveform stepped by up to a
    /// frame at every 4 096-frame seam: a phase jump about every 85 ms, heard
    /// as a click on anything sustained. ⚠ In `[0, 1)`, and zero at 1:1.
    read_frac: f64,
    /// How far into the clip this chunk starts, for the fades.
    into_clip: u64,
    /// The clip's whole length in frames, for the fade-out.
    clip_frames: u64,
    gain: f32,
    fade_in_frames: u64,
    fade_out_frames: u64,
    /// ⛔⛔ **SOURCE FRAMES ADVANCED PER OUTPUT FRAME** -- `StretchMode::Repitch`.
    ///
    /// ▶ 1.0 is native and is what every clip was until 2026-09-16, when the
    /// mode stopped being a field nothing read. Above 1.0 plays faster and
    /// higher; below, slower and lower. Pitch moves with speed, like tape --
    /// that is what Repitch MEANS, and it is why this is one number rather than
    /// a time-stretcher.
    ///
    /// ⚠ **Clamped to [`crate::clipwindow::REPITCH_RANGE`] when it is worked
    /// out**, not here. A ratio from a warp mark a producer dragged to one
    /// frame from its neighbour is an arbitrarily large number, and the read
    /// below would ask for an arbitrarily large source window for one block.
    rate: f64,
    /// ⛔ **Plays backwards** — TASK-055A, non-destructively.
    reversed: bool,
    /// ⛔ **The DC offset to subtract** — TASK-055A. ⚠ Zero is no removal.
    ///
    /// ⛔ **Subtracted BEFORE the gains, not after.** DC is an error in the
    /// samples themselves; scaling it first and removing it after would leave a
    /// residue that changes size as the envelope moves — an offset that
    /// *breathes* is worse than one that sits still.
    dc_offset: f32,
    /// ⛔ **The clip's gain envelope**, as (frame into the clip, gain).
    ///
    /// ⚠ Converted to FRAMES when the chunk is planned, so the renderer never
    /// touches a tempo map — it is on the far side of the project's lock.
    envelope: Vec<(u64, f32)>,
    /// ⛔ **How long the material is before it repeats** — `Clip::loop_enabled`.
    ///
    /// ⛔ **Zero is no loop, and that is the ordinary clip.** A looping clip
    /// plays its material over and over to fill its own length; without this
    /// `loop_enabled` was a field nobody read and a clip with looping on played
    /// once, which is trap 10 exactly.
    ///
    /// ⚠ In SESSION frames, like everything else here, and bounded — see
    /// `MIN_LOOP_FRAMES`.
    loop_frames: u64,
    /// ⛔ **Where the loop starts, in session frames from `read_from`'s own
    /// start.** ⚠ Zero for a clip whose loop is its whole material.
    loop_from: u64,
    /// ⛔ **The rate this source is opened at.**
    ///
    /// ⚠ Carried per piece rather than read from the worker, because a comp
    /// seam reads two sources in one pass and they need not be at one rate.
    session_rate: u32,
}

/// ⛔⛔ **WHAT THE TRANSPORT PUBLISHED, AS THE WORKER NEEDS IT** — CRAPP8,
/// CRPA11.
///
/// ⚠ Read in one go through `wavelyne_audio::engine::Controls::observe`, so the
/// position and the rings' clocks describe the same moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playhead {
    /// Where the playhead is, in timeline frames at the worker's rate.
    pub frame: u64,
    /// The same place in subticks, for the notes.
    pub subtick: u64,
    /// ⛔ How many times the transport has jumped — `Controls::jumps`.
    pub jumps: u64,
    /// ⛔ The loop the transport is wrapping at, in ticks — `Controls::live_loop`.
    pub looping: Option<(u64, u64)>,
    /// ⛔ Which pass of that loop the playhead is in — `Controls::laps`. R1
    /// (review item 1): the pass the notes pushed for it are stamped with.
    pub laps: u64,
    /// ⚠ Each ring's consumer clock at that moment, by slot. Empty means "read
    /// them now", which is exact for a caller that is not racing a callback.
    pub clocks: Vec<u64>,
}

/// One track's playback stream, as the worker sees it.
struct Stream {
    slot: u32,
    track: TrackId,
    /// The next timeline frame this track needs audio for.
    next_frame: u64,
    /// The file currently open, if any. ⚠ Kept between passes: reopening a
    /// `.wav` per block would be a file open per 85 ms per track.
    open: Option<(Opened, Source)>,
    /// ⛔ **How far ahead this track's NOTES have been pushed, in subticks.**
    ///
    /// ⛔ **Notes are pushed once and only once.** The worker runs fifty times a
    /// second over a window a beat wide, so without a high-water mark every note
    /// in that beat would be pushed on every pass — fifty note-ons for one hit,
    /// which is a stuck voice and a ring that overflows within a bar.
    ///
    /// ⚠ Reset by a seek, because the events for the bar the producer left are
    /// abandoned and the new bar's have never been sent.
    notes_to: u64,
    /// ⛔ **Which pass of the loop `notes_to` is in** — R1 (review item 1). One
    /// past the playhead's once the loop's start has been pushed ahead of the
    /// wrap; never more.
    notes_lap: u64,
    /// ⛔ The file on the OTHER side of a comp seam — TASK-059.
    ///
    /// ⚠ A second handle rather than reusing `open`: a crossfade reads both
    /// takes in one chunk, and swapping one handle back and forth would reopen
    /// two files per chunk for the length of every seam.
    other: Option<(Opened, Source)>,
    /// ⛔ **The fraction of a frame the timeline is past `next_frame`** —
    /// CRPA11. ⚠ Zero except inside a loop whose length is not a whole number
    /// of frames: the transport carries that fraction across every wrap, and a
    /// stream that wrapped on whole frames would drift from it by up to a frame
    /// a pass — ten frames out after twenty repeats. In `[0, 1)`.
    phase: f64,
    /// ⛔ **New since the last pass, and its ring not yet re-read** — a track
    /// added, or a slot handed to a new track. ▶ Slots are reused (`reproject`
    /// mints `max + 1`), so deleting the highest track and adding another gave
    /// the new one a ring still holding up to 680 ms of the deleted track's
    /// audio: it played first, on the new track's strip, and made the new
    /// track that late. Cleared by the seek that abandons it — in `follow`, or
    /// in `plan` for a caller that never follows.
    fresh: bool,
    /// ⛔⛔ **THE DRUM MAP ITS NOTES WERE PUSHED UNDER** — F2-8, M3's closeout
    /// round two: `clipwindow::drum_map`, the map while the track is a kit.
    /// ▶ A note's ON went out at its MAPPED pitch and, with the map changed
    /// or the drum view turned off before its OFF, the off went out at
    /// another — the mapped pitch hung on a hosted drum plugin until the
    /// transport stopped. A change abandons what was pushed for this track
    /// (`NoteRing::seek`, whose drain releases every pitch it had down) and
    /// pushes again under the new map. See `plan_notes`.
    mapped: Option<wavelyne_project::track::DrumMap>,
    /// ⛔⛔ **THE NOTES WHOSE ON THIS STREAM PUSHED AND WHOSE OFF IT HAS NOT**
    /// — R5B-2, M3's closeout round five. ▶ Notes go out a beat ahead, and an
    /// edit between a note's ON and its OFF — its step switched off, the
    /// pattern switched, a row's part relinked or removed, the clip muted,
    /// moved or deleted — took the OFF out of everything the worker reads: the
    /// note rang on until the loop's wrap, and in a song with no loop until
    /// Stop. ⚠ Each is checked against the heard project after an edit
    /// (`recheck`); one it no longer places, or whose OFF moved behind the
    /// high-water mark, gets an OFF at the next window's start — unless a note
    /// still placed holds the same key (R6A-2, see `Sounding`). ⚠ A record of
    /// the worker's own pushes, never a reading of the audio thread. Emptied
    /// by every seek — whose drain releases what the ring had down — and
    /// bounded by [`MAX_SOUNDING`].
    sounding: Vec<Sounding>,
    /// ⚠ An edit has landed since `sounding` was last checked — set by
    /// [`Playback::reproject`], the one path from the model to the worker, so
    /// a render that never edits never pays for the check.
    recheck: bool,
}

/// ⛔ **How many struck-and-not-released notes a stream remembers** — R5B-2.
/// ⚠ Twice the keys MIDI has: a ring has at most 128 pitches down, and two
/// overlapping notes on one pitch are legal. Past it a note is released only
/// by its own OFF, a wrap or a seek — as every note was before.
const MAX_SOUNDING: usize = 256;

/// ⛔ **One note a stream struck and has not released** — R5B-2.
///
/// ⛔⛔ **NAMED BY ITS KEY AND WHERE IT WAS STRUCK, NEVER BY ITS PART, ITS CLIP
/// OR ITS ID** — R6A-2, M3's closeout round six. ▶ Matched by part and note
/// id, *Make unique* — a new part and new note ids under a note still
/// sounding — read as the note taken away, and it was released at the next
/// window though the same note played on at the same place. ⚠ What sounds is
/// a key struck at a moment; any note placed on this track that strikes the
/// same key at the same moment carries it on, whoever's it is — and pattern
/// mode's copy mints new clips on every edit (`patternrack::placements`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sounding {
    /// The pitch its ON went out at — mapped and transposed.
    pitch: u8,
    /// Where its ON went out, in subticks.
    on: u64,
    /// The pass it was pushed in.
    pass: u64,
}

/// ⛔⛔ **WHERE AN EVENT GOES AMONG THE OTHERS ON ITS SUBTICK** — TASK-400B.
///
/// ▶ A pattern holds its notes by id, and the ids are random, so a window's
/// events were pushed in id order and the sort by subtick kept that order.
/// Two things went wrong on one subtick: a note struck again on the tick its
/// last one let go could go out BEFORE that release, which then let the new
/// strike go at once (a chord held for a bar and played again, Song Mode's
/// commonest shape); and a chord reached the instrument's voices in another
/// order from one drop to the next, so a patch with its own randomness per
/// voice played another chord than MIDI Master renders. ⚠ MIDI Master's writer
/// and renderers put every release first and strike from the lowest note up
/// (`engine::midi`, `part_to_stereo`); so does this. Found by
/// `tests/a_midi_master_song_drag_sounds_the_same_here.rs`.
///
/// ⚠ **A strike keeps the chokes it sends**: they are part of the strike, not
/// releases, and go out just before it (pushed first, kept there by the stable
/// sort) — so of two keys in one choke group struck together, the higher one
/// sounds, every time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum OnTick {
    /// A note let go, at its end or taken away (R5B-2) — by its pitch.
    Release(u8),
    /// A key struck, with the chokes it sends — by the pitch it strikes.
    Strike(u8),
}

// ⛔⛔ ── TASK-437T: WHAT A NOTE DOES PAST ITS STRIKE ─────────────────────────────────────────
// FL Studio's piano roll's slide and portamento notes, its per-note Mod X / Mod Y, and the
// release velocity a note always had and never sent — on the track's own wheels, which every
// stock instrument and every hosted plugin already hears (TASK-381); Mod X and Mod Y as the
// note's own timbre and pressure to an instrument that takes them per note ([`note_axes_of`]).
// See `wavelyne_project::source::NoteExpression`. ⚠ The planning side, never the audio
// thread: what is built here is pushed into the ring like every other event.

/// ⛔ **What a clip's notes ask of the track's wheels** — asked once per clip, so a pattern
/// that never uses an expression sends exactly what it always sent.
#[derive(Clone, Copy, Debug, Default)]
struct Expressive {
    /// A note glides or slides: the bend is the clip's, and every other strike starts unbent.
    bends: bool,
    /// A note carries a Mod X: every strike sets the mod wheel to its own.
    mod_x: bool,
    /// A note carries a Mod Y: every strike sets channel pressure to its own.
    mod_y: bool,
}

impl Expressive {
    fn of(all: &[crate::clipwindow::PlacedNote<'_>]) -> Self {
        all.iter().fold(Self::default(), |found, placed| {
            let expression = placed.note.expression;
            Self {
                bends: found.bends || expression.slide || expression.portamento,
                mod_x: found.mod_x || expression.mod_x != 0,
                mod_y: found.mod_y || expression.mod_y != 0,
            }
        })
    }
}

/// ⛔ **How long a portamento note takes to glide home** — a sixteenth, or the note when it is
/// shorter (FL Studio's slide time is its channel's; a pattern has no channel settings).
const GLIDE_TICKS: u64 = wavelyne_project::project::PPQ as u64 / 4;

/// ⛔ **How many steps a glide or a slide is drawn in** — enough that a bend of an octave moves
/// under a semitone a step, few enough that a bar of slides does not fill a block's ring.
const RAMP_STEPS: u64 = 16;

/// ⛔ **The least range a scheduled bend is said in** — MIDI's own default and the MIDI door's
/// (`Filter::bend_range`). ⚠ The ring carries a bend as MIDI's fourteen bits over its range, so
/// a ramp is said in the range that holds its widest point ([`range_for`]): a stock instrument
/// reads the semitones and is exact; a hosted plugin bends by its OWN range, and is exact for a
/// glide inside it (two semitones at its default).
const BEND_RANGE: u8 = 2;

/// ⛔ The range that holds a bend of `semitones`, never under [`BEND_RANGE`].
fn range_for(semitones: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wide = semitones.abs().ceil().min(127.0) as u8;
    wide.max(BEND_RANGE)
}

/// A bend of the track's wheel to `semitones`, at a subtick, said in `range`.
fn bend_at(at_subtick: u64, semitones: f32, range: u8) -> NoteEvent {
    NoteEvent {
        at_subtick,
        message: wavelyne_audio::midi::Message::PitchBend { semitones, range },
        tag: wavelyne_audio::notes::NO_TAG,
    }
}

/// ⛔ **A ramp of the wheel from `start` to `end` semitones across `[from, to]`**, its points
/// pushed only where they fall inside the window (`window`) — so a ramp longer than a
/// look-ahead goes out a piece a pass, each point exactly once.
fn ramp(
    keyed: &mut Vec<(OnTick, NoteEvent)>,
    key: OnTick,
    (from, to): (u64, u64),
    (start, end): (f32, f32),
    window: (u64, u64),
) {
    let span = to.saturating_sub(from);
    let steps = RAMP_STEPS.min(span).max(1);
    // ⚠ One range for the whole ramp, so a plugin's wheel moves evenly.
    let range = range_for(start.abs().max(end.abs()));
    for step in 0..=steps {
        let at = from + span * step / steps;
        if !(window.0..window.1).contains(&at) {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let share = step as f32 / steps as f32;
        keyed.push((key, bend_at(at, start + (end - start) * share, range)));
    }
}

/// ⚠ One occurrence of one note: a looping clip places the same note once a lap.
fn same(a: &crate::clipwindow::PlacedNote<'_>, b: &crate::clipwindow::PlacedNote<'_>) -> bool {
    std::ptr::eq(a.note, b.note) && a.on_tick == b.on_tick
}

/// Semitones from one pitch to another.
fn interval(from: u8, to: u8) -> f32 {
    f32::from(i16::from(to) - i16::from(from))
}

/// ⛔ **The note a slide bends, or a glide comes from**: of the clip's notes that strike (no
/// slide), the latest to start — under `placed` (still sounding at its start) for a slide,
/// strictly before it for a glide. ⚠ Ties go to the highest, the voice a line is heard as.
fn note_before<'a>(
    all: &'a [crate::clipwindow::PlacedNote<'a>],
    placed: &crate::clipwindow::PlacedNote<'_>,
    under: bool,
) -> Option<&'a crate::clipwindow::PlacedNote<'a>> {
    all.iter()
        .filter(|other| !other.note.expression.slide && !same(other, placed))
        .filter(|other| {
            if under {
                other.on_tick <= placed.on_tick && placed.on_tick < other.off_tick
            } else {
                other.on_tick < placed.on_tick
            }
        })
        .max_by_key(|other| (other.on_tick, other.pitch))
}

/// ⛔⛔ **A SLIDE'S BEND, OR A GLIDE'S** — TASK-437T.
///
/// - **A slide** bends the note under it from where the slide before it left the wheel (or
///   from home) to its own pitch, across its own length; the last slide over a note puts the
///   wheel home when that note lets go. A slide over nothing does nothing.
/// - **A portamento note** is struck bent to where the note before it was and glides home over
///   [`GLIDE_TICKS`] (or its length). ⚠ The strike's own point is pushed here, before the
///   strike is (the sort is stable), so the note starts where the last one was.
fn glide_events(
    all: &[crate::clipwindow::PlacedNote<'_>],
    placed: &crate::clipwindow::PlacedNote<'_>,
    window: (u64, u64),
    keyed: &mut Vec<(OnTick, NoteEvent)>,
) {
    const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
    let expression = placed.note.expression;
    if expression.slide {
        let Some(base) = note_before(all, placed, true) else {
            return;
        };
        // ⚠ The slides over the same note, in order: where the one before this left the wheel.
        let over = |other: &&crate::clipwindow::PlacedNote<'_>| {
            other.note.expression.slide
                && !same(other, placed)
                && base.on_tick <= other.on_tick
                && other.on_tick < base.off_tick
        };
        let before = all
            .iter()
            .filter(over)
            .filter(|other| other.on_tick < placed.on_tick)
            .max_by_key(|other| other.on_tick);
        let start = before.map_or(0.0, |other| interval(base.pitch, other.pitch));
        ramp(
            keyed,
            OnTick::Strike(base.pitch),
            (placed.on_tick * PER, placed.off_tick * PER),
            (start, interval(base.pitch, placed.pitch)),
            window,
        );
        let last = !all
            .iter()
            .filter(over)
            .any(|other| other.on_tick > placed.on_tick);
        let home = base.off_tick * PER;
        if last && (window.0..window.1).contains(&home) {
            keyed.push((OnTick::Release(base.pitch), bend_at(home, 0.0, BEND_RANGE)));
        }
        return;
    }
    if expression.portamento {
        if let Some(from) = note_before(all, placed, false) {
            let glide = GLIDE_TICKS.min(placed.off_tick - placed.on_tick);
            ramp(
                keyed,
                OnTick::Strike(placed.pitch),
                (placed.on_tick * PER, (placed.on_tick + glide) * PER),
                (interval(placed.pitch, from.pitch), 0.0),
                window,
            );
        } else if (window.0..window.1).contains(&(placed.on_tick * PER)) {
            // ⚠ Nothing before it to glide from: struck home, as any other strike.
            keyed.push((
                OnTick::Strike(placed.pitch),
                bend_at(placed.on_tick * PER, 0.0, BEND_RANGE),
            ));
        }
    }
}

/// ⛔⛔ **WHICH OF A NOTE'S OWN MODS THIS TRACK'S INSTRUMENT TAKES PER NOTE** — TASK-437T: a
/// stock instrument's own answer from the roster (`wavelyne_dsp::registry::note_axes`: Grain
/// Layers both, Siren pressure). ⚠ A hosted plugin takes neither: `wavelyne_host::Event` has no
/// note expression yet, so it reads both off its MIDI wheels, as every plugin does.
fn note_axes_of(track: &wavelyne_project::track::Track) -> wavelyne_dsp::device::NoteAxes {
    match crate::clipconvert::instrument_of(track).map(|device| &device.kind) {
        Some(wavelyne_project::track::DeviceKind::Stock { type_id }) => {
            wavelyne_dsp::registry::note_axes(type_id)
        }
        _ => wavelyne_dsp::device::NoteAxes::NONE,
    }
}

/// ⛔ **What a strike sets on the wheels, pushed just before it** — TASK-437T: in a clip whose
/// notes glide or slide, an ordinary strike starts home (so a slide stopped halfway never bends
/// the next note); Mod X is the mod wheel and Mod Y channel pressure, each note its own — save
/// the ones the instrument takes per note (`axes`), which [`owned_events`] sends instead.
fn strike_events(
    (expressive, axes): (&Expressive, wavelyne_dsp::device::NoteAxes),
    note: &wavelyne_project::source::Note,
    on: u64,
    key: OnTick,
    keyed: &mut Vec<(OnTick, NoteEvent)>,
) {
    if expressive.bends && !note.expression.portamento {
        keyed.push((key, bend_at(on, 0.0, BEND_RANGE)));
    }
    if expressive.mod_x && !axes.timbre {
        keyed.push((
            key,
            NoteEvent {
                at_subtick: on,
                message: wavelyne_audio::midi::Message::Control {
                    controller: wavelyne_audio::live::MOD_WHEEL,
                    value: note.expression.mod_x.min(127),
                },
                tag: wavelyne_audio::notes::NO_TAG,
            },
        ));
    }
    if expressive.mod_y && !axes.pressure {
        keyed.push((
            key,
            NoteEvent {
                at_subtick: on,
                message: wavelyne_audio::midi::Message::ChannelPressure {
                    value: note.expression.mod_y.min(127),
                },
                tag: wavelyne_audio::notes::NO_TAG,
            },
        ));
    }
}

/// ⛔⛔ **A NOTE'S OWN MOD X AND MOD Y, PUSHED JUST AFTER ITS STRIKE** — TASK-437T, for an
/// instrument that takes them per note (`axes`): the note's own timbre and pressure, so a chord's
/// notes each keep theirs and no held note is moved. ⚠ After the strike on its subtick (the sort
/// is stable), so the voice they belong to exists; every strike of a clip that uses one says its
/// own, at rest included — as the wheels do.
fn owned_events(
    (expressive, axes): (&Expressive, wavelyne_dsp::device::NoteAxes),
    note: &wavelyne_project::source::Note,
    (on, pitch): (u64, u8),
    key: OnTick,
    keyed: &mut Vec<(OnTick, NoteEvent)>,
) {
    if expressive.mod_x && axes.timbre {
        keyed.push((
            key,
            NoteEvent {
                at_subtick: on,
                message: wavelyne_audio::midi::Message::NoteTimbre {
                    note: pitch,
                    value: note.expression.mod_x.min(127),
                },
                tag: wavelyne_audio::notes::NO_TAG,
            },
        ));
    }
    if expressive.mod_y && axes.pressure {
        keyed.push((
            key,
            NoteEvent {
                at_subtick: on,
                message: wavelyne_audio::midi::Message::NotePressure {
                    note: pitch,
                    value: note.expression.mod_y.min(127),
                },
                tag: wavelyne_audio::notes::NO_TAG,
            },
        ));
    }
}

/// ⛔ **A note let go, as hard as it says** — TASK-437T. ⚠ A note at MIDI's 64 (every note
/// nobody gave a release) goes out as it always did, at 0: `hosting`'s neutral note-off, so
/// a plugin that maps release to a tail is not handed one nobody asked for.
fn released(off: u64, pitch: u8, note: &wavelyne_project::source::Note) -> NoteEvent {
    let velocity = if note.release_velocity == crate::editor::DEFAULT_RELEASE {
        0
    } else {
        note.release_velocity
    };
    NoteEvent::off_with(off, pitch, velocity)
}

/// ⛔ **Whether the heard project still places a note that holds `held`**: a
/// note on this track striking the same key at the same subtick, playing on
/// this pass (`key`, its `pass_key`), **with its OFF at or after `from`**,
/// where the windows will still push it — R6A-2: whatever its clip, its part
/// or its id. ⚠ Through `clipwindow::placed_notes`, the one placement rule: a
/// muted clip places nothing.
fn still_placed(project: &Project, track: TrackId, held: &Sounding, from: u64, key: u64) -> bool {
    const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
    let on_tick = held.on / PER;
    project
        .clips_between(track, on_tick, on_tick.saturating_add(1))
        .into_iter()
        .any(|clip| {
            crate::clipwindow::placed_notes(project, clip).any(|placed| {
                placed.pitch == held.pitch
                    && placed.on_tick * PER == held.on
                    && placed.off_tick * PER >= from
                    && placed.note.plays_at(held.on, key)
            })
        })
}

/// ⛔⛔ **THE LOOP THE TRANSPORT IS WRAPPING AT, IN TIMELINE FRAMES** — CRPA11.
///
/// ⚠ **Exact, not whole frames.** A loop is rarely a whole number of frames
/// long (ten ticks at 96 BPM is 312.5), and the transport wraps at the exact
/// point; see `Stream::phase`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LoopFrames {
    /// Where the loop starts, in frames.
    start: f64,
    /// Where it ends, in frames. ⚠ Always past `start`.
    end: f64,
}

impl LoopFrames {
    /// The loop `[start, end)` in ticks, through the project's tempo map.
    fn of(project: &Project, start: u64, end: u64, rate: u32) -> Self {
        let at = |tick: u64| {
            wavelyne_project::timeline::seconds_at(tick, project.ppq(), project.tempo_map())
                * f64::from(rate)
        };
        let (start, end) = (at(start), at(end));
        Self {
            start,
            end: end.max(start + 1.0),
        }
    }

    /// ⛔ **How many frames a stream at `at` may write before the transport
    /// wraps**, or `None` if it will not wrap. ⚠ The transport only wraps a
    /// playhead that is INSIDE the loop; one past the end plays straight on,
    /// and so does a stream that is.
    fn frames_to_wrap(self, at: f64) -> Option<usize> {
        if at >= self.end {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (self.end - at).ceil().max(1.0) as usize;
        Some(frames)
    }
}

/// ⚠ **The repitched path's scratch, kept between passes** — see
/// `Playback::read_resampled`.
///
/// ⚠ It used to be allocated per pass per repitched clip: a source window of a
/// few tens of thousands of samples and a `Vec` per channel, fifty times a
/// second. Both are cleared and refilled each pass, so keeping them changes
/// nothing but the allocations.
#[derive(Debug, Default)]
struct Repitch {
    /// The source window, interleaved, as `Source::read_at` hands it back.
    scratch: Vec<f32>,
    /// The same window, one `Vec` per channel.
    lanes: Vec<Vec<f32>>,
}

/// Fills every track's stream from the project's clips.
///
/// ⛔ **Off the audio thread, always.** It opens files, seeks in them and
/// decodes — see the module note.
pub struct Playback {
    streams: Vec<Stream>,
    sample_rate: u32,
    /// Where the worker believes the playhead is, in frames.
    cursor: u64,
    /// Scratch for one chunk of interleaved source audio. ⚠ Allocated once.
    interleaved: Vec<f32>,
    /// ⚠ The repitched path's own scratch, kept between passes — see
    /// [`Repitch`].
    repitch: Repitch,
    /// Scratch for one chunk of finished **interleaved stereo** audio, ready to
    /// push. ⚠ Allocated once, and [`PLAYER_CHANNELS`] times as long as a
    /// chunk's frame count.
    chunk: Vec<f32>,
    /// ⛔ **Where the note planner believes the playhead is, in subticks.**
    ///
    /// ⚠ On the worker rather than per stream, because a jump is a fact about
    /// the transport and every track's notes are abandoned together. See
    /// `plan_notes`.
    note_cursor: u64,
    /// ⛔ **Which pass of the transport this is** — B5-2's loop variation.
    ///
    /// ⚠ Bumped on every seek, which is the only moment the queued events are
    /// abandoned — see [`Self::seek_notes`] for why no other moment would be
    /// safe. ⛔ It is NOT saved and NOT sent: it is a property of this playback,
    /// so two peers listening to the same loop hear their own passes, exactly as
    /// they hear their own playhead.
    note_pass: u64,
    /// ⛔ Scratch for the OTHER take across a comp seam — TASK-059.
    ///
    /// ⚠ Allocated once and shaped like `chunk`. A crossfade needs both takes at
    /// the same time, and mixing them here — on the worker, off the audio thread
    /// — is what lets one ring per track carry a real crossfade rather than a
    /// dip.
    blend: Vec<f32>,
    /// ⛔⛔ **WHICH TRACKS THIS WORKER MAY READ FROM DISK**, or `None` for all
    /// of them.
    ///
    /// ⛔⛔ **`None` IS THE ONLY VALUE LIVE PLAYBACK MAY EVER HAVE**, and that
    /// is not caution. A producer un-mutes a track and expects it *now*; a
    /// worker that had stopped reading a muted track would have an empty ring
    /// and a silence the length of its read-ahead at the moment the mute came
    /// off. Live must read everything.
    ///
    /// ▶ **An offline render is the opposite case, and that is what makes this
    /// safe:** its audibility is fixed for its whole length — `bounce::render`
    /// clones the mixer, applies one exclusive solo, and never touches it again
    /// — so a track that is inaudible at the first block is inaudible at the
    /// last. Reading it decodes a whole file to multiply it by zero.
    ///
    /// ⚠ **The cost this removes is SQUARED in the track count.**
    /// `companion::export` calls `bounce::render` once per track, and each call
    /// planned every stream: a 32-track export did 32 x 32 track passes, and the
    /// disk read grew as the square of what a producer sees on screen.
    reading: Option<std::collections::BTreeSet<TrackId>>,
    /// ⛔ **The transport's jump count at the last [`Self::follow`]** — see
    /// `Controls::jumps`.
    jumps: u64,
    /// ⛔ **The loop the transport was wrapping at, at the last follow.**
    looping: Option<LoopFrames>,
    /// ⚠ **Whether anything has ever called [`Self::follow`].** A worker that
    /// follows the transport learns of every jump from it, so `plan` stops
    /// guessing at jumps from drift — which a loop wrap would look like. A
    /// caller that never follows (an offline render, a test) keeps the old
    /// drift rule.
    followed: bool,
    /// ⛔⛔ **WHICH PASS OF THE LOOP THE PLAYHEAD IS IN, AT THE LAST FOLLOW** —
    /// R1 (review item 1). `Controls::laps`; zero for a caller that never
    /// follows.
    note_lap: u64,
    /// ⛔ The pass `note_cursor` was in, at the last `plan_notes`.
    cursor_lap: u64,
    /// ⛔ **The loop the transport is wrapping at, in SUBTICKS**, at the last
    /// follow — the notes' own unit, as [`Self::looping`] is the audio's.
    note_loop: Option<(u64, u64)>,
}

impl Playback {
    /// A worker for a session at this rate, with no streams yet.
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        Self {
            streams: Vec::new(),
            sample_rate: sample_rate.max(1),
            cursor: 0,
            note_cursor: 0,
            note_pass: 0,
            // ⚠ Sized for the widest source `stream::Source` will hand back.
            interleaved: vec![0.0; CHUNK_FRAMES * 2],
            repitch: Repitch::default(),
            chunk: vec![0.0; CHUNK_FRAMES * PLAYER_CHANNELS],
            blend: vec![0.0; CHUNK_FRAMES * PLAYER_CHANNELS],
            // ⛔ Everything, which is what live playback needs and what a worker
            // that has not been told otherwise must do.
            reading: None,
            jumps: 0,
            looping: None,
            followed: false,
            note_lap: 0,
            cursor_lap: 0,
            note_loop: None,
        }
    }

    /// ⛔⛔ **Narrows what this worker reads to the tracks that can be heard.**
    ///
    /// ⚠ **For an OFFLINE render only** — see [`Self::reading`] for why live
    /// playback must never call this with anything but `None`.
    ///
    /// ⛔ **The set is the AUDIBLE set, not "the soloed track".** Soloing a
    /// track inside a group leaves the group audible too, and a group can carry
    /// clips of its own — so a filter that kept only the soloed track would drop
    /// audio that is genuinely in the mix, silently. `Mixer::audible` is the one
    /// answer to that question and this takes what it says.
    pub fn only_read(&mut self, tracks: Option<std::collections::BTreeSet<TrackId>>) {
        self.reading = tracks;
    }

    /// Whether this worker may read `track`.
    fn reads(&self, track: TrackId) -> bool {
        self.reading
            .as_ref()
            .is_none_or(|allowed| allowed.contains(&track))
    }

    /// ⛔ **Puts the worker on the rate the device opened at.**
    ///
    /// ⚠ A change re-seeks, because every cursor it holds is a frame index and
    /// a frame means something different at a different rate. A device that
    /// comes back after an unplug at 44.1 rather than 48 is exactly that case.
    pub fn set_sample_rate(&mut self, rate: u32) {
        let rate = rate.max(1);
        if rate == self.sample_rate {
            return;
        }
        self.sample_rate = rate;
        for stream in &mut self.streams {
            stream.next_frame = self.cursor;
        }
    }

    /// How many tracks it is feeding.
    #[must_use]
    pub fn len(&self) -> usize {
        self.streams.len()
    }

    /// Is it feeding nothing?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.streams.is_empty()
    }

    /// Which slot a track's audio goes to, if it has one.
    #[must_use]
    pub fn slot_of(&self, track: TrackId) -> Option<u32> {
        self.streams
            .iter()
            .find(|stream| stream.track == track)
            .map(|stream| stream.slot)
    }

    /// ⛔ **Assigns a stream slot to every track that plays something**, and
    /// forgets the rest.
    ///
    /// ⛔ **MIDI tracks too**, since TASK-053A's note stream was built: a
    /// track's slot is what names BOTH its audio ring and its note ring, and a
    /// MIDI track without one has nowhere for its notes to go. ⚠ Its audio
    /// ring carries silence, which costs a ring per MIDI track and buys the
    /// property that a channel cannot have its samples on one slot and its notes
    /// on another.
    ///
    /// ⚠ **A track keeps its slot across a rebuild.** The slot is what the
    /// render plan names, and re-minting them on every commit would make every
    /// edit swap which stream a channel plays — a click on every fader move.
    pub fn reproject(&mut self, project: &Project) {
        let wanted: Vec<TrackId> = project
            .tracks()
            .iter()
            .filter(|track| {
                matches!(
                    track.kind,
                    wavelyne_project::TrackKind::Audio | wavelyne_project::TrackKind::Midi
                )
            })
            .map(|track| track.id)
            .collect();

        // ⚠ Sets for the membership tests, and the list for the order new
        // slots are minted in.
        let keep: std::collections::BTreeSet<TrackId> = wanted.iter().copied().collect();
        self.streams.retain(|stream| keep.contains(&stream.track));
        // ⛔ R5B-2: an edit can take a sounding note's OFF away — each stream
        // checks what it struck on its next pass. See `Stream::sounding`.
        for stream in &mut self.streams {
            stream.recheck = true;
        }
        let mut have: std::collections::BTreeSet<TrackId> =
            self.streams.iter().map(|stream| stream.track).collect();
        let mut next = self.streams.iter().map(|s| s.slot + 1).max().unwrap_or(0);
        for track in wanted {
            if !have.insert(track) {
                continue;
            }
            self.streams.push(Stream {
                other: None,
                slot: next,
                track,
                next_frame: self.cursor,
                notes_to: 0,
                notes_lap: self.note_lap,
                open: None,
                phase: 0.0,
                // ⛔ Re-read before its first pass — see `Stream::fresh`.
                fresh: true,
                mapped: project
                    .track(track)
                    .and_then(crate::clipwindow::drum_map)
                    .cloned(),
                sounding: Vec::new(),
                recheck: false,
            });
            next += 1;
        }
    }

    /// How many slots a bank must have to feed every stream.
    #[must_use]
    pub fn slots_needed(&self) -> usize {
        self.streams
            .iter()
            .map(|stream| stream.slot as usize + 1)
            .max()
            .unwrap_or(0)
    }

    /// ⛔ **Puts every stream back where the playhead is**, abandoning what it
    /// had read ahead.
    ///
    /// ⛔ **For a bank that has just been replaced.** Growing the bank hands the
    /// engine brand-new, empty rings, and the streams' own cursors would still
    /// be wherever the old read-ahead had reached — so adding a track while
    /// rolling skipped up to a ring's worth of audio on **every** track at once.
    /// Found by the Phase Gate review.
    pub fn rewind(&mut self, bank: &PlayerBank) {
        let at = self.cursor;
        self.seek(bank, at);
        // ⚠ And re-read again, stamped, by the next `follow` — the cursor is
        // up to a pass stale, and the stamp is what places the new audio at
        // the moment it belongs to. A caller that never follows re-reads in
        // `plan`, from the position it passes.
        for stream in &mut self.streams {
            stream.fresh = true;
        }
    }

    /// ⛔⛔ **RE-READS THESE TRACKS' AUDIO FROM THE PLAYHEAD** at the next
    /// [`Self::follow`] — TASK-437S, the clip launcher: a launch changes what a
    /// track plays from a boundary that may be inside the audio it has already
    /// read ahead. ⚠ Only these streams: every other track keeps its buffer,
    /// so a launch on one track never drops a moment of another.
    pub fn refresh(&mut self, tracks: &[TrackId]) {
        for stream in &mut self.streams {
            if tracks.contains(&stream.track) {
                stream.fresh = true;
            }
        }
    }

    /// ⛔ **Moves every stream to a new position**, abandoning the read-ahead.
    ///
    /// ⚠ Called when the playhead jumps, and when playback starts. See
    /// `wavelyne_audio::player` for why nothing is cleared.
    pub fn seek(&mut self, bank: &PlayerBank, frame: u64) {
        self.cursor = frame;
        for stream in &mut self.streams {
            stream.next_frame = frame;
            stream.phase = 0.0;
            stream.fresh = false;
        }
        bank.seek_all();
    }

    /// ⛔⛔ **WHAT THE TRANSPORT DID SINCE THE LAST PASS** — CRAPP8, CRPA11.
    ///
    /// Called by the live worker before [`Self::plan`], with what
    /// `Controls::observe` read in one go. Three things can have happened, and
    /// each re-reads the rings from the playhead, stamped with the clock read
    /// beside it — see `PlayRing::seek_from`:
    ///
    /// - **A jump** (`jumps` moved) — a locate, a count-in's step back, Stop
    ///   going home. ▶ The worker used to learn of a locate only by the playhead
    ///   drifting half a second from its own cursor, so a click on the ruler a
    ///   quarter of a second away kept playing the audio it had buffered — early
    ///   or late against the notes by the length of the jump, and a click. The
    ///   notes go back with it.
    /// - **A different loop** (`looping` changed, or the tempo moved its
    ///   frames) — a stream that read past the new loop's end, or wrapped at
    ///   the old one, holds the wrong audio for the new one. ⚠ Only those: a
    ///   stream still on the straight line from the playhead is right as it is.
    /// - **A stream that is new** since the last pass — a track added, or a slot
    ///   handed to a new track, whose ring may still hold a deleted track's
    ///   leftovers.
    ///
    /// ⛔ **A loop WRAP is none of these.** It is not a jump, and the worker
    /// reads across it itself — see `plan` — so the audio after the loop end is
    /// the loop start, already in the ring, rather than a re-read 10–40 ms late
    /// on every repeat.
    pub fn follow(
        &mut self,
        project: &Project,
        players: &PlayerBank,
        notes: Option<&NoteBank>,
        playhead: &Playhead,
    ) {
        self.followed = true;
        let looping = playhead
            .looping
            .map(|(start, end)| LoopFrames::of(project, start, end, self.sample_rate));
        let jumped = playhead.jumps != self.jumps;
        let relooped = looping != self.looping;
        self.jumps = playhead.jumps;
        self.looping = looping;
        // ⛔ R1 (review item 1): the pass, and the loop in the notes' own unit.
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        self.note_lap = playhead.laps;
        let note_loop = playhead
            .looping
            .map(|(start, end)| (start.saturating_mul(PER), end.saturating_mul(PER)));
        let renoted = note_loop != self.note_loop;
        self.note_loop = note_loop;

        if jumped {
            self.cursor = playhead.frame;
        }
        #[allow(clippy::cast_precision_loss)]
        let head = playhead.frame as f64;
        for stream in &mut self.streams {
            // ⚠ **A new loop re-reads only a stream whose read-ahead it makes
            // wrong** — one that has wrapped under the old loop, or read past
            // the new loop's end while the playhead is inside it. Everything
            // else is the straight line from the playhead the new loop will
            // wrap at the right place anyway. ⛔ Re-reading every stream on
            // every loop change would drop a few milliseconds of every track at
            // the moment a count-in hands over to a looping take.
            let stale_loop = relooped && {
                let at = position_of(stream);
                at < head || looping.is_some_and(|span| head < span.end && at >= span.end)
            };
            if !(jumped || stale_loop || stream.fresh) {
                continue;
            }
            stream.fresh = false;
            stream.next_frame = playhead.frame;
            stream.phase = 0.0;
            if let Some(ring) = players.ring(stream.slot as usize) {
                // ⚠ The clock this ring had when the playhead was read, or
                // "now" for a caller that is not racing a callback.
                match playhead.clocks.get(stream.slot as usize) {
                    Some(clock) => ring.seek_from(*clock),
                    None => ring.seek(),
                }
            }
        }
        // ⛔ R1 (review item 1): a new loop with the old loop's NEXT pass
        // already pushed — its start, ahead of a wrap that will now not come
        // there — abandons the notes too. Anything else a new loop makes stale
        // is from a pass that is over, and the ring steps over it by itself.
        //
        // ⚠ KNOWN LIMIT — final review of 2026-09-25 (item 4): the next pass is
        // pushed a beat before the loop's end, so moving the loop or switching
        // it off in that last beat lands here — and `seek_notes` abandons
        // everything queued, so a note held across that moment is cut (its off
        // goes out with the rest) rather than ringing on. Accepted: it takes a
        // loop edit inside one beat of the wrap, and the notes resume from the
        // playhead at once. Keeping the held notes would mean abandoning only
        // the pushed next pass, which the ring cannot do by lap.
        let ahead_of_a_gone_loop = renoted
            && self
                .streams
                .iter()
                .any(|stream| stream.notes_lap > playhead.laps);
        if jumped || ahead_of_a_gone_loop {
            if let Some(notes) = notes {
                self.seek_notes(notes, playhead.subtick);
                self.note_cursor = playhead.subtick;
                self.cursor_lap = playhead.laps;
            }
        }
    }

    /// ⛔ **Abandons the notes as well** — TASK-053A's other half.
    ///
    /// ⚠ A separate function rather than a second argument to [`Self::seek`],
    /// because the two banks are held separately and a caller that has only one
    /// of them must still be able to seek. A seek that moved the audio and left
    /// the notes would play the bar the producer left, over the bar they went to.
    pub fn seek_notes(&mut self, bank: &NoteBank, position: u64) {
        let lap = self.note_lap;
        for stream in &mut self.streams {
            stream.notes_to = position;
            stream.notes_lap = lap;
            // ⚠ R5B-2: the drain releases what the ring had down.
            stream.sounding.clear();
        }
        // ⛔⛔ **EVERY SEEK IS A NEW PASS, AND THAT IS WHAT MAKES B5-2's CHANCE
        // VARY INSIDE A LOOP BRACE.**
        //
        // ▶ `Note::plays_at` is keyed on the timeline subtick, which a loop
        // rewinds to the same value every time round — so without this a hat at
        // `chance: 50` was present on every pass or absent on every pass, for as
        // long as the loop ran.
        //
        // ⚠ **Here rather than anywhere else**, because a seek is exactly where
        // the queued events are abandoned (`bank.seek_all()` below). A pass that
        // changed at any other moment could put a note's ON in one pass and its
        // OFF in the next, which is a stuck note.
        self.note_pass = self.note_pass.wrapping_add(1);
        bank.seek_all();
    }

    /// ⛔ **Pushes every note between `position` and `ahead` into the rings** —
    /// the half of TASK-053A that was carried.
    ///
    /// ⛔ **Under the project's lock, in SUBTICKS, and once each.** The clips
    /// and the patterns live behind the lock; the events do not need a tempo map
    /// at all, because a note's place is musical — see `wavelyne_audio::notes`.
    ///
    /// ⚠ `ahead` is how far to look; the caller decides, and the worker's own
    /// tick rate decides what is generous. Anything already pushed is skipped
    /// through each stream's own high-water mark.
    pub fn plan_notes(&mut self, project: &Project, bank: &NoteBank, position: u64, ahead: u64) {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        // ⛔ **A JUMP IS A SEEK, NOT A CATCH-UP**, exactly as the sample player
        // treats one: pushing everything between where the playhead was and
        // where it now is would play the intervening bars all at once.
        //
        // ⚠ **Against the last POSITION, not against how far ahead the notes
        // have been pushed.** Written the other way first, and
        // `a_note_is_pushed_once_however_often_the_worker_runs` said so: the
        // high-water mark is a beat ahead of the playhead by design, so every
        // pass read as a backwards jump and re-sent the whole beat — twenty
        // note-ons for one hit within half a second.
        //
        // ⚠ One beat of tolerance, in the project's own ticks, so no tempo
        // arithmetic is needed and a pass that runs late is not a seek.
        //
        // ⛔⛔ **A LOOP WRAP IS NOT A SEEK** — R1 (review item 1). ▶ The
        // playhead going BACK to the loop's start read as a backwards jump, so
        // every wrap abandoned the notes and re-pushed from wherever the
        // playhead had got to — and the notes between the loop's start and
        // there, the downbeat of every repeat, were never sent. ⚠ The pass
        // count says whether the transport wrapped: one more than last time is
        // the wrap, and only a playhead that moved within one pass is judged
        // by position. A real locate is `follow`'s to see.
        let tolerance = u64::from(project.ppq()) * PER;
        let lap = self.note_lap;
        let sought = if lap == self.cursor_lap {
            position < self.note_cursor || position > self.note_cursor.saturating_add(tolerance)
        } else {
            lap != self.cursor_lap.wrapping_add(1)
        };
        if sought {
            self.seek_notes(bank, position);
        }
        self.note_cursor = position;
        self.cursor_lap = lap;

        // ⛔ The loop the transport will wrap at, while the playhead is short
        // of its end — a playhead past the end plays straight on.
        let looping = self
            .note_loop
            .filter(|&(start, end)| start < end && position < end);
        // ⚠ A caller that never followed a transport knows no passes: its
        // events belong to whichever pass is playing.
        let followed = self.followed;

        // ⚠ The field rather than `reads`, because the loop below borrows
        // `self.streams` mutably and `reads` borrows the whole of `self`. Two
        // fields of one struct can be borrowed apart, so nothing is copied.
        let reading = self.reading.as_ref();
        let note_pass = self.note_pass;
        // ⛔ TASK-400B: each window's events with their place on their subtick
        // — see [`OnTick`]. ⚠ One buffer for the whole pass, drained into each
        // window's events once sorted: fifty passes a second over every track
        // allocate it once a pass, not once a window.
        let mut keyed: Vec<(OnTick, NoteEvent)> = Vec::new();
        for stream in &mut self.streams {
            // ⛔ Same filter as `plan`, and for the same reason: an inaudible
            // track's instrument renders into a channel multiplied by zero.
            if reading.is_some_and(|allowed| !allowed.contains(&stream.track)) {
                continue;
            }
            let ring = bank.ring(stream.slot as usize);

            // ⛔⛔ **F2-8 — A MAP CHANGED UNDER A SOUNDING NOTE RELEASES IT.**
            // The notes pushed under the old map are abandoned for this track
            // alone — the drain releases every pitch the ring had down, the
            // mapped one included — and pushed again from the playhead under
            // the new one. ⚠ A note already sounding is not struck again: it
            // stops, as at a locate. See `Stream::mapped`.
            let mapped = project
                .track(stream.track)
                .and_then(crate::clipwindow::drum_map);
            if mapped != stream.mapped.as_ref() {
                stream.mapped = mapped.cloned();
                if let Some(ring) = ring {
                    ring.seek();
                }
                stream.sounding.clear();
                stream.notes_lap = lap;
                stream.notes_to = position;
            }

            // ⛔ R1: where this stream's mark stands against the playhead's
            // pass. Behind it, the transport wrapped past what was pushed: that
            // pass is over — the ring steps over its leftovers — and pushing
            // resumes from the playhead. Two or more ahead, or ahead with the
            // loop gone, cannot be followed: abandoned, for this stream alone.
            let ahead_of_the_loop =
                stream.notes_lap > lap && (stream.notes_lap > lap + 1 || looping.is_none());
            if ahead_of_the_loop {
                if let Some(ring) = ring {
                    ring.seek();
                }
                stream.sounding.clear();
            }
            if stream.notes_lap < lap || ahead_of_the_loop {
                stream.notes_lap = lap;
                stream.notes_to = position;
            }
            // ⚠ R5B-2: a pass that is over took what it struck with it — the
            // wrap that ended it released the ring's notes (`NoteRing::release`).
            stream.sounding.retain(|held| held.pass >= lap);

            // ⛔⛔ **THE WINDOWS: THIS PASS UP TO THE LOOP'S END, AND THE NEXT
            // PASS FROM THE LOOP'S START** — R1 (review item 1). ▶ Pushed in
            // straight timeline, the look-ahead ran a beat past the loop's end,
            // and after the wrap the ring's head was an event the playhead
            // would never reach. ⚠ The next pass is pushed BEFORE the wrap so
            // its first notes are in the ring when the transport gets there,
            // stamped with its pass so the drain does not take them early.
            let mut windows: [(u64, u64, u64); 2] = [(0, 0, 0); 2];
            let mut count = 0;
            match looping {
                None => {
                    let from = stream.notes_to.max(position);
                    windows[0] = (from, ahead.max(from), lap);
                    count = 1;
                }
                Some((start, end)) => {
                    let spill = ahead.saturating_sub(end);
                    let next_to = start.saturating_add(spill).min(end);
                    if stream.notes_lap == lap {
                        let from = stream.notes_to.max(position);
                        windows[0] = (from, ahead.min(end).max(from), lap);
                        count = 1;
                        if spill > 0 {
                            windows[1] = (start, next_to, lap + 1);
                            count = 2;
                        }
                    } else if spill > 0 {
                        let from = stream.notes_to.max(start);
                        windows[0] = (from, next_to.max(from), lap + 1);
                        count = 1;
                    }
                }
            }
            let windows = &windows[..count];
            if windows.iter().all(|&(from, to, _)| to == from) {
                if let Some(&(_, to, pass)) = windows.last() {
                    stream.notes_to = to;
                    stream.notes_lap = pass;
                }
                continue;
            }

            // Each window's events, in order, with the pass it is stamped.
            let mut batches: [(Vec<NoteEvent>, u64); 2] = [(Vec::new(), 0), (Vec::new(), 0)];
            // ⛔ R5B-2: what this push strikes and does not release, and what
            // it releases — taken into `sounding` only once the ring has it.
            let mut struck: Vec<Sounding> = Vec::new();
            let mut ended: Vec<Sounding> = Vec::new();
            for (batch, &(from, to, pass)) in batches.iter_mut().zip(windows) {
                batch.1 = pass;
                if to == from {
                    continue;
                }
                // ⚠ B5-2's pass: a new one every seek AND every lap, so a hat at
                // `chance: 50` varies from one repeat of a loop to the next.
                // ⛔ F1, final review of 2026-09-25 (item 6): MIXED, not added —
                // see `pass_key`.
                let note_pass = pass_key(note_pass, pass);
                let events = &mut batch.0;
                // ⚠ Empty here: each window drains it below.
                debug_assert!(keyed.is_empty());

                // ⛔⛔ **R5B-2 — A NOTE AN EDIT TOOK AWAY BETWEEN ITS ON AND ITS
                // OFF IS RELEASED**, here at the window's start: the first
                // subtick the ring has not been pushed past, and the earliest an
                // event can go in without breaking its time order. ⚠ Pushed
                // before anything else in the window, so the stable sort below
                // keeps it ahead of a new strike on the same pitch at `from`.
                //
                // ⛔⛔ **AND NEVER A KEY A NOTE STILL PLACED HOLDS** — R6A-2. ▶ An
                // OFF releases a KEY: A held for two bars and B struck on the
                // same key inside it, deleting B cut A. ⚠ Each held note of this
                // pass is asked once; one taken away is let go silently while
                // another on its key is still placed — that one's own OFF
                // releases the key.
                if stream.recheck {
                    let asked: Vec<(Sounding, bool)> = stream
                        .sounding
                        .iter()
                        .filter(|held| held.pass == pass)
                        .map(|held| {
                            (
                                *held,
                                still_placed(project, stream.track, held, from, note_pass),
                            )
                        })
                        .collect();
                    for &(held, placed) in &asked {
                        if placed {
                            continue;
                        }
                        if !asked
                            .iter()
                            .any(|&(other, kept)| kept && other.pitch == held.pitch)
                        {
                            keyed.push((
                                OnTick::Release(held.pitch),
                                NoteEvent::off(from, held.pitch),
                            ));
                        }
                        ended.push(held);
                    }
                }

                // ⛔⛔ **THE KIT'S LANES — MUTE AND CHOKE, AND NEITHER WAS PLAYED.**
                //
                // ▶ `DrumGrid`'s **M** button and its choke picker have written
                // `Track::drum_lanes[].muted` and `.choke_group` through
                // `ops::set_drum_lane` since the drum grid existed. ⛔ The only
                // reader outside `wavelyne-project` was the view projection that
                // draws the grid — so the button latched, the number stuck, both
                // survived save and reload, and **the hat still sounded**. The
                // field's own documentation says what it is for: *"a voice in a
                // group silences every other voice in that group — what makes a
                // closed hat cut off an open one"*.
                //
                // ⚠ **Looked up once per stream, not per note.** A kit has a
                // handful of lanes and a bar has hundreds of notes; asking the
                // project inside the note loop would be the shape `Reading::Audible`
                // exists to undo, one layer up.
                // ⛔ R4-9: the lanes speak only while the track is a kit —
                // `clipwindow::kit_lanes`, what the roll draws.
                let track = project.track(stream.track);
                let lanes: &[wavelyne_project::track::DrumLane] =
                    track.map_or(&[], crate::clipwindow::kit_lanes);
                // ⛔ TASK-437T: which of a note's own mods its instrument takes per note — asked
                // once per stream, as the lanes are. See [`note_axes_of`].
                let axes = track.map_or(wavelyne_dsp::device::NoteAxes::NONE, note_axes_of);
                // ⛔ **One tick earlier than the window, because a note's OFF can
                // be the last thing a clip does.** A note that runs to its clip's
                // end has its *off* at exactly `end_tick` — and a clip that ends
                // there does not overlap a window that starts there, so the query
                // would not return it and the note would never stop. ⚠ Found by
                // the Phase Gate 5 review, which is also how the whole event-window
                // rule came to be re-derived.
                let first_tick = (from / PER).saturating_sub(1);
                for clip in project.clips_between(stream.track, first_tick, to.div_ceil(PER)) {
                    // ⛔⛔ **SP2 — THROUGH THE ONE PLACEMENT RULE.** This loop was the
                    // copy that had it right — the trim with `checked_sub`, the cut at
                    // the clip's end, the placement's transposition, a note pushed off
                    // the keyboard dropped rather than wrapped, a muted clip silent —
                    // and four other readers had it wrong. It now lives in
                    // `clipwindow::placed_notes`, and every reader asks there.
                    //
                    // ⚠ In the source's own order rather than time order, and
                    // deliberately: this emits an OFF as well as an ON, and an off's
                    // time is not its note's start. Sorting the finished events by
                    // subtick is the only order that is right.
                    // ⛔ TASK-437T: the clip's notes gathered once, for the notes that glide
                    // from the note before them or slide the note under them.
                    let all: Vec<crate::clipwindow::PlacedNote<'_>> =
                        crate::clipwindow::placed_notes(project, clip).collect();
                    let expressive = Expressive::of(&all);
                    for placed in &all {
                        let (note, pitch) = (placed.note, placed.pitch);
                        let (on, off) = (placed.on_tick * PER, placed.off_tick * PER);
                        // ⛔⛔ Which note of the song this is, as the sheet tags it too
                        // (step 4: the Sheets reader follows the notes played).
                        let tag = wavelyne_audio::notes::note_tag(
                            &clip.id.to_bytes(),
                            &note.id.to_bytes(),
                        );
                        // ⛔⛔ **TASK-437T — A SLIDE STRIKES NOTHING; A GLIDE RAMPS.** Before the
                        // early-out below, because a ramp's points fall in windows its note's
                        // own on and off may not. ⚠ Asked by the same chance and lane as a
                        // strike, so a slide that never plays bends nothing.
                        if expressive.bends
                            && note.plays_at(on, note_pass)
                            && wavelyne_project::track::kit_plays(lanes, pitch)
                        {
                            glide_events(&all, placed, (from, to), &mut keyed);
                        }
                        if note.expression.slide {
                            continue;
                        }
                        // ⚠ **An early-out only, and it has to agree with the two
                        // checks below.** It used to be `off <= from || on >= to`,
                        // which was the old whole-note-pair rule — and it skipped
                        // every note whose *off* landed exactly on the boundary the
                        // pass before, so a note-off could never be pushed at all.
                        if !(from..to).contains(&on) && !(from..to).contains(&off) {
                            continue;
                        }
                        // ⛔⛔ **B5-2, AND IT IS ASKED BEFORE EITHER EVENT.** ▶ The
                        // on and the off are pushed by the two `if`s below, which
                        // can fall in DIFFERENT PASSES for a note longer than one
                        // look-ahead. A coin tossed twice would give *note-on, no
                        // note-off* one time in four — a stuck note on the audio
                        // thread. ⚠ `Note::plays_at` is a pure function of the note
                        // and its subtick, so both passes get the same answer; see
                        // its doc for the whole argument.
                        if !note.plays_at(on, note_pass) {
                            continue;
                        }
                        // ⛔ **AN EVENT IS PUSHED WHEN ITS OWN SUBTICK IS IN THE
                        // WINDOW, AND ONLY THEN.** The windows are disjoint and
                        // advance, so each event goes in exactly once — and
                        // everything pushed in a pass is inside it, so the ring
                        // stays in time order.
                        //
                        // ⛔ **The off used to be pushed unconditionally**, which
                        // was two bugs at once: a note whose end lay past the
                        // look-ahead was re-pushed fifty times a second, and its
                        // far-future subtick sat at the HEAD of the ring — where
                        // `drain_until` stops on the first event past the span. One
                        // whole note at the top of a bar blocked every note behind
                        // it until the playhead reached its end. Found by the Phase
                        // Gate 5 review.
                        //
                        // ⛔⛔ **CR7 — A MUTED LANE STRIKES NOTHING, AND STILL
                        // RELEASES.** ▶ The whole note used to be dropped before
                        // either event, so muting a lane while its note rang — the
                        // on already pushed, the off still ahead — dropped the off:
                        // a stuck voice until the transport stopped. ⚠ The off is
                        // safe to send for a note that never sounded: a lane IS a
                        // pitch of the kit, so every note on it is muted with it, and
                        // an off for a pitch that is not sounding releases nothing.
                        // ⚠ The TRANSPOSED pitch, because that is the voice that
                        // would sound.
                        //
                        // ⛔ TASK-380A: **and a soloed lane silences the rest**,
                        // asked through `kit_plays` — the one question the
                        // export and the preview ask too — in this same pass.
                        let lane_plays = wavelyne_project::track::kit_plays(lanes, pitch);

                        if (from..to).contains(&on) && lane_plays {
                            // ⛔⛔ **THE CHOKE, PUSHED BEFORE THE STRIKE IT BELONGS
                            // TO.**
                            //
                            // ▶ *"A voice in a group silences every other voice in
                            // that group."* ⚠ The off and the on share a subtick,
                            // and `sort_by_key` is STABLE — so pushing the offs
                            // first is what keeps them first after the sort. A
                            // closed hat that arrived after its own choke would
                            // silence itself.
                            //
                            // ⚠ An off for a pitch that is not sounding is
                            // harmless: `NoteBank` has nothing to release. That is
                            // why this does not track what is ringing — state on
                            // the planning side would be a second answer to what the
                            // audio thread is doing.
                            if let Some(group) = lanes
                                .iter()
                                .find(|lane| lane.pitch == pitch)
                                .and_then(|lane| lane.choke_group)
                            {
                                for other in lanes.iter().filter(|lane| {
                                    lane.choke_group == Some(group) && lane.pitch != pitch
                                }) {
                                    keyed.push((
                                        OnTick::Strike(pitch),
                                        NoteEvent::off(on, other.pitch),
                                    ));
                                }
                            }

                            // ⛔ **B5-3.** ⚠ `struck_at`, not `velocity`: the
                            // deviation is decided from the same coordinate, so a
                            // bounce is reproducible and two peers hear one take.
                            // ⛔⛔ **TASK-398C: and the step's own pan and fine
                            // pitch, ON its strike** — the Pattern Rack's graph
                            // draws them and the owner asked for them HEARD
                            // (2026-11-02).
                            // ⛔ TASK-437T: and on the same subtick, BEFORE it (the sort is
                            // stable), the wheels its strike sets — see [`strike_events`].
                            let wheels = (&expressive, axes);
                            strike_events(wheels, note, on, OnTick::Strike(pitch), &mut keyed);
                            keyed.push((
                                OnTick::Strike(pitch),
                                NoteEvent::on_with(
                                    on,
                                    pitch,
                                    note.struck_at(on, note_pass),
                                    note.pan,
                                    note.fine,
                                )
                                .tagged(tag),
                            ));
                            // ⛔ TASK-437T: and just after it, its own mods — see [`owned_events`].
                            owned_events(
                                wheels,
                                note,
                                (on, pitch),
                                OnTick::Strike(pitch),
                                &mut keyed,
                            );
                        }
                        // ⛔ R5B-2: a strike whose OFF is in a later window is
                        // remembered until that OFF goes out.
                        let held = Sounding { pitch, on, pass };
                        if (from..to).contains(&on) && lane_plays && !(from..to).contains(&off) {
                            struck.push(held);
                        }
                        if (from..to).contains(&off) {
                            // ⛔ TASK-437T: let go as hard as it says — see [`released`].
                            keyed.push((
                                OnTick::Release(pitch),
                                released(off, pitch, note).tagged(tag),
                            ));
                            ended.push(held);
                        }
                    }
                }

                // ⛔ **In time order, because a ring is a queue.** The clips come
                // back in start order and the notes inside one do not, so a pattern
                // whose second note starts before its first ends would arrive with
                // its events interleaved wrongly. ⛔ TASK-400B: and on one
                // subtick in [`OnTick`]'s order, never the order the notes' ids
                // fell in.
                keyed.sort_by_key(|&(order, event)| (event.at_subtick, order));
                events.extend(keyed.drain(..).map(|(_, event)| event));
            }

            if let Some(ring) = ring {
                // ⛔ **A window is consumed only when it FITS** — both of them,
                // or neither. Advancing the high-water mark past events the
                // ring had no room for would lose them for ever — a note-on
                // with no off, or an off with no on. ⚠ Leaving the mark alone
                // retries the same windows next pass, by which time the
                // callback has drained.
                if batches
                    .iter()
                    .map(|(events, _)| events.len())
                    .sum::<usize>()
                    > ring.room()
                {
                    continue;
                }
                for (events, pass) in &batches[..count] {
                    if !events.is_empty() {
                        ring.push_lap(events, if followed { *pass } else { ANY_LAP });
                    }
                }
                // ⛔ R5B-2: what is sounding now, as the ring has it.
                stream.sounding.retain(|held| !ended.contains(held));
                for held in struck {
                    if stream.sounding.len() < MAX_SOUNDING {
                        stream.sounding.push(held);
                    }
                }
            } else {
                // ⚠ No ring, nothing sounding.
                stream.sounding.clear();
            }
            stream.recheck = false;
            if let Some(&(_, to, pass)) = windows.last() {
                stream.notes_to = to;
                stream.notes_lap = pass;
            }
        }
    }

    /// ⛔ **Decides what every stream should play next.** Under the project's
    /// lock, and nothing here touches a disk — see [`Wanted`].
    ///
    /// `position_frame` is where the engine says the playhead actually is. ⚠ A
    /// jump past [`SEEK_TOLERANCE_FRAMES`] re-seeds rather than trying to catch
    /// up, because catching up would play the intervening audio at speed.
    #[must_use]
    pub fn plan(
        &mut self,
        project: &Project,
        bank: &PlayerBank,
        position_frame: u64,
    ) -> Vec<Wanted> {
        // ⚠ **Only for a caller that does not follow the transport.** A
        // following worker hears of every jump from `follow` — CRAPP8 — and a
        // loop wrapping looks exactly like a jump back to this rule, which would
        // throw away the loop start the worker had already read across the wrap.
        let drift = position_frame as i64 - self.cursor as i64;
        if !self.followed && drift.abs() > SEEK_TOLERANCE_FRAMES {
            self.seek(bank, position_frame);
        } else {
            self.cursor = position_frame;
        }
        // ⛔ **A new stream abandons whatever its ring still holds** — see
        // `Stream::fresh`. A following worker did this in `follow`, stamped.
        for stream in &mut self.streams {
            if stream.fresh {
                stream.fresh = false;
                stream.next_frame = position_frame;
                stream.phase = 0.0;
                if let Some(ring) = bank.ring(stream.slot as usize) {
                    ring.seek();
                }
            }
        }

        let mut wanted = Vec::new();
        for (at, stream) in self.streams.iter().enumerate() {
            // ⛔⛔ **An offline render reads only what can be heard.** See
            // [`Self::reading`]: live playback is always `None` here, and an
            // offline render's audibility is fixed for its whole length.
            if !self.reads(stream.track) {
                continue;
            }
            let Some(ring) = bank.ring(stream.slot as usize) else {
                continue;
            };
            // ⚠ One chunk per track per pass, so a track with a long clip
            // cannot starve the others — see `CHUNK_FRAMES`.
            // ⛔ **Frames, because `CHUNK_FRAMES` is frames.** `room()` is
            // samples; comparing the two directly would have let a pass start
            // with half the room it needs and push a truncated chunk.
            if ring.room_frames() < CHUNK_FRAMES {
                continue;
            }
            let mut item = self.plan_one(project, at, stream);
            // ⛔⛔ **CRPA11 — A CHUNK STOPS WHERE THE TRANSPORT WRAPS**, and
            // `render` carries the stream back to the loop start. ▶ The worker
            // ignored the loop and read straight on past its end, so the
            // callback played the material after the brace until the worker
            // noticed the wrap, seeked, and restarted 10–40 ms late — every
            // repeat.
            if let Some(limit) = self
                .looping
                .and_then(|span| span.frames_to_wrap(position_of(stream)))
            {
                item.frames = item.frames.min(limit);
            }
            wanted.push(item);
        }
        wanted
    }

    /// What one stream should play next. `at` is where it is in
    /// [`Self::streams`].
    fn plan_one(&self, project: &Project, at: usize, stream: &Stream) -> Wanted {
        let ppq = project.ppq();
        let tempo = project.tempo_map();
        let from_frame = stream.next_frame;

        #[allow(clippy::cast_precision_loss)]
        let seconds = from_frame as f64 / f64::from(self.sample_rate);
        let tick = wavelyne_project::timeline::tick_at(seconds, ppq, tempo);

        let (chosen, covering) = heard_take(project, stream.track, tick);

        let Some(clip) = covering else {
            return Wanted {
                slot: stream.slot,
                stream: at,
                // ⛔ **Silence is written, not skipped.** A gap between clips is
                // part of the timeline, and a stream that only pushed audio
                // would run ahead of the playhead by the length of every
                // silence — so every clip after the first gap would play early.
                frames: self.silence_frames(project, stream.track, tick, from_frame),
                clip: None,
                crossfade: None,
            };
        };

        // ⚠ A MIDI clip on an audio track is a project that is already
        // inconsistent; it writes silence rather than stopping the transport.
        // `piece_of` refuses it too — this is the early exit that keeps the
        // chunk length honest.
        if !matches!(clip.content, ClipContent::Audio { .. }) {
            return Wanted {
                slot: stream.slot,
                stream: at,
                frames: CHUNK_FRAMES,
                clip: None,
                crossfade: None,
            };
        }

        let end_frame = self.frame_at(project, clip.end_tick());
        let remaining = end_frame.saturating_sub(from_frame) as usize;
        // ⚠ At least one frame, so a clip whose last tick has already passed
        // still makes progress rather than spinning on a zero-length chunk.
        let frames = remaining.clamp(1, CHUNK_FRAMES);
        // ⚠ Where this chunk ENDS, in ticks — a chunk is about 170 of them at
        // 120 BPM, and a seam anywhere inside it needs its crossfade. See
        // `seam_at`.
        #[allow(clippy::cast_precision_loss)]
        let end_seconds =
            from_frame.saturating_add(frames as u64) as f64 / f64::from(self.sample_rate);
        let end_of_chunk = wavelyne_project::timeline::tick_at(end_seconds, ppq, tempo);

        Wanted {
            slot: stream.slot,
            stream: at,
            frames,
            clip: self.piece_of(project, clip, from_frame),
            // ⚠ **The chunk's whole tick span**, not just its first tick —
            // see `seam_at`.
            crossfade: self.seam_at(
                project,
                stream.track,
                tick,
                end_of_chunk,
                from_frame,
                chosen,
            ),
        }
    }

    /// ⛔⛔ **WHAT RATE THIS CLIP PLAYS AT, FROM ITS WARP MARKS.**
    ///
    /// ▶ Two marks tie two source frames to two ticks. The source distance
    /// between them, at the session's rate, over the grid distance between them
    /// in frames, IS the ratio -- that is the whole of "follow the tempo", and
    /// it re-derives itself whenever the tempo map moves, because the grid side
    /// is measured through `frame_at`.
    ///
    /// ⚠ **`Off` and `Stretch` both answer 1.0, for different reasons.** `Off`
    /// is the producer asking for the samples at their own rate. `Stretch`
    /// (TASK-413) is read at 1:1 from its RENDITION, already stretched without
    /// moving its pitch (`rendition`) — resampling that read would move the
    /// pitch the stretch kept. See [`Self::piece_of`] for where its read head is.
    ///
    /// ⚠ **Fewer than two marks is 1.0 too.** One mark fixes a point and says
    /// nothing about a rate; zero says nothing at all. A clip is dropped in with
    /// none, so that is the ordinary answer.
    fn rate_of(&self, project: &Project, clip: &Clip) -> f64 {
        // ⚠ **`clipwindow::repitch_rate`, the one answer** — moved there because
        // `clipwindow::source_start_of` needs it too (CR4): a trimmed repitched
        // clip skips its trim at its own rate. Its doc carries every rule this
        // used to state here — the reversed and looping refusals, the one-mark
        // case, the file-versus-session frames and the clamp.
        crate::clipwindow::repitch_rate(project, clip, self.sample_rate)
    }

    /// ⛔ **One clip, worked out into everything the renderer needs.**
    ///
    /// ⚠ **One function, two callers**: the take that is playing and the take
    /// on the other side of a comp seam. Two copies of this would be two places
    /// the content offset, the fades and the envelope could drift apart — and
    /// the offset in particular is the rule a split sounds wrong without.
    fn piece_of(&self, project: &Project, clip: &Clip, from_frame: u64) -> Option<Piece> {
        let ClipContent::Audio {
            source_id,
            source_start_frame,
            reversed,
            ..
        } = clip.content
        else {
            return None;
        };
        let rate = self.rate_of(project, clip);
        let clip_start_frame = self.frame_at(project, clip.start_tick);
        let end_frame = self.frame_at(project, clip.end_tick());
        let into_clip = from_frame.saturating_sub(clip_start_frame);
        let source = project.audio_source(source_id);

        // ⛔ **The file's own offset, at the SESSION's rate** — carried from
        // TASK-053A. `source_start_frame` is a position in the FILE, and the
        // file need not be at the session's rate; adding a session frame to a
        // file frame is what made a 44.1 kHz sample play sharp.
        //
        // ⛔⛔ **AND IT IS `source_start_of`, NOT THE BARE FIELD.** A split, a
        // cut, a recording over a take and a left-edge drag all move
        // `content_offset_ticks` and leave `source_start_frame` where it was —
        // so reading the field alone made the tail of every split replay the
        // head. See `clipwindow`, which is where both halves are added up.
        let start_at_session = source.map_or(source_start_frame, |source| {
            at_session_rate(
                crate::clipwindow::source_start_of(project, clip, source.sample_rate),
                source.sample_rate,
                self.sample_rate,
            )
        });

        // ⛔ **How much material there is to repeat** — `Clip::loop_enabled`.
        //
        // ⚠ **From the source's own length**, minus where the clip starts in
        // it. A clip trimmed from the left loops the part it plays, which is
        // what a producer means by looping a trimmed clip.
        let material = source.map_or(0, |source| {
            at_session_rate(source.frames, source.sample_rate, self.sample_rate)
                .saturating_sub(start_at_session)
        });
        let loop_frames = if clip.loop_enabled && material >= MIN_LOOP_FRAMES {
            material
        } else {
            0
        };

        // ⛔ **The read head, whole frames and the fraction kept apart** — CR3,
        // see `Piece::read_frac`. ⚠ Scaled by the rate, or a repitched clip
        // would begin at the right sample and then drift: `into_clip` is in
        // OUTPUT frames and the source advances faster or slower than that.
        #[allow(clippy::cast_precision_loss)]
        let exact = into_clip as f64 * rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = exact.floor() as u64;
        #[allow(clippy::cast_precision_loss)]
        let read_frac = (exact - whole as f64).clamp(0.0, 1.0 - f64::EPSILON);
        // ⛔ `source_start_frame` is what honours a trimmed clip. Without it a
        // split replays its material from the beginning, which is what a split
        // sounds like when it is wrong.
        // ⚠ **Scaled by the rate**, or a repitched clip would begin at the right
        // sample and then drift: `into_clip` is in OUTPUT frames and the source
        // advances faster or slower than that.
        let mut read_from = start_at_session.saturating_add(whole);
        let mut path = source.and_then(|source| source.path.clone());
        let mut rendition = 0;

        // ⛔⛔ **A MOVED OR STRETCHED CLIP IS READ FROM ITS RENDITION** —
        // TASK-412, TASK-413. ⚠ `lookup` never touches the disk (this runs
        // under the project's lock); a rendition not made yet is handed to the
        // background worker and the clip plays as it did before the edit until
        // it lands — the unmoved file, a stretch at its material's own rate.
        // ⚠ Asked per chunk (about twelve a second a track), NOT cached by the
        // clip revision — the 425.2 review: a tempo edit moves a stretch's rate
        // (`clipwindow::stretch_rate`) and a relink moves its source's file, and
        // neither is a clip operation, so a revision-keyed plan would play the
        // wrong rendition. The plan and the lookup are a few small copies, a
        // hash of the moves and one map lookup, off the audio thread.
        if let Some(plan) = crate::rendition::plan(project, clip) {
            if let Some(made) = crate::rendition::shared().lookup(&plan) {
                path = Some(made.to_string_lossy().into_owned());
                rendition = plan.key.handle();
                // ⚠ A rendition `1 / r` times as long holds the material at
                // `start + into · r` at `start / r + into`: read at 1:1 from there.
                if let Some(walk) = plan.rate {
                    #[allow(
                        clippy::cast_precision_loss,
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss
                    )]
                    let start = (start_at_session as f64 / walk).floor() as u64;
                    read_from = start.saturating_add(into_clip);
                }
            }
        }

        Some(Piece {
            source: source_id,
            rendition,
            path,
            read_from,
            read_frac,
            loop_frames,
            loop_from: start_at_session,
            session_rate: self.sample_rate,
            into_clip,
            clip_frames: end_frame.saturating_sub(clip_start_frame),
            gain: wavelyne_audio::mixer::db_to_linear(clip.gain_db),
            rate,
            reversed,
            dc_offset: clip.dc_offset,
            // ⚠ Ticks to frames HERE, under the project's lock, because that is
            // where the tempo map is. A renderer that converted would need the
            // map on the far side of the lock this whole shape exists to give
            // back.
            envelope: clip
                .gain_points
                .iter()
                .map(|point| {
                    (
                        self.frame_at(project, clip.start_tick.saturating_add(point.tick))
                            .saturating_sub(clip_start_frame),
                        point.gain,
                    )
                })
                .collect(),
            fade_in_frames: self.fade_frames(project, clip.start_tick, clip.fade_in.length_ticks),
            // ⛔ **CRAPP16 — over the ticks it COVERS, which end at the clip's
            // end.** It was converted from the clip's START, so across a tempo
            // change the fade drawn over the last beat came out the length of
            // the first.
            fade_out_frames: self.fade_frames(
                project,
                clip.end_tick().saturating_sub(clip.fade_out.length_ticks),
                clip.fade_out.length_ticks,
            ),
        })
    }

    /// ⛔ **The other take across a comp seam, if this chunk is on one** —
    /// TASK-059.
    ///
    /// ⛔ **A real crossfade needs BOTH takes.** Fading one out and the other in
    /// on a single stream would duck the level at every seam, which is audible
    /// on anything sustained — a held note, a room tone, a pad. Both are read
    /// here, on the worker, and mixed before the ring.
    ///
    /// ⚠ `None` is the ordinary case: no comp, no seam nearby, or the take on
    /// the other side is not there to read.
    fn seam_at(
        &self,
        project: &Project,
        track: TrackId,
        tick: u64,
        end_tick: u64,
        from_frame: u64,
        chosen: Option<u32>,
    ) -> Option<Crossfade> {
        let held = project.track(track)?;
        let crossfade_ticks = held.comp_crossfade_ticks;
        if crossfade_ticks == 0 || held.comp.is_empty() {
            return None;
        }
        let chosen = chosen?;

        // ⚠ The seam nearest this CHUNK, within half a crossfade either side —
        // which is what makes the fade CENTRED on the join rather than starting
        // at it. A fade that started at the seam would be one take at full
        // level up to the join and a ramp after it: audibly lopsided.
        //
        // ⛔ **The chunk's whole span, not its first tick.** A chunk is 4 096
        // frames — about 170 ticks at 120 BPM — and the default crossfade is 30,
        // so a window of ±15 ticks around the chunk's START missed roughly five
        // seams in six. Those chunks rendered straight through the join as a
        // hard cut: the click TASK-059 exists to remove, on most of the seams a
        // producer makes. Found by the Phase Gate 5 review.
        let half = crossfade_ticks / 2;
        let seam = wavelyne_project::takes::seams(&held.comp)
            .into_iter()
            .find(|seam| end_tick + half >= *seam && *seam + half >= tick)?;

        // ⚠ The lane on the far side. `comp_at(seam)` is the incoming one, so
        // the outgoing is whatever is a tick before it.
        let incoming = wavelyne_project::takes::comp_at(&held.comp, seam)?;
        let outgoing = wavelyne_project::takes::comp_at(&held.comp, seam.saturating_sub(1))?;
        let far = if chosen == incoming {
            outgoing
        } else {
            incoming
        };
        if far == chosen {
            return None;
        }

        let other = project
            .clips_between(track, tick, tick.saturating_add(1))
            .into_iter()
            .find(|clip| {
                !clip.muted
                    && clip.take_lane == far
                    && matches!(clip.content, ClipContent::Audio { .. })
            })?;

        let piece = self.piece_of(project, other, from_frame)?;
        let from_tick = seam.saturating_sub(half);
        Some(Crossfade {
            other: piece,
            from_frame: self.frame_at(project, from_tick),
            // ⚠ At least one frame: a crossfade of zero frames would divide by
            // zero, and a seam shorter than a sample is a hard cut anyway.
            length_frames: self.fade_frames(project, from_tick, crossfade_ticks).max(1),
            chunk_frame: from_frame,
            rising: chosen == incoming,
        })
    }

    /// The timeline frame a tick falls on.
    fn frame_at(&self, project: &Project, tick: u64) -> u64 {
        crate::clipwindow::frames_between(project, 0, tick, self.sample_rate)
    }

    /// A fade's length in frames.
    fn fade_frames(&self, project: &Project, at_tick: u64, length_ticks: u64) -> u64 {
        if length_ticks == 0 {
            return 0;
        }
        self.frame_at(project, at_tick.saturating_add(length_ticks))
            .saturating_sub(self.frame_at(project, at_tick))
    }

    /// How many frames of silence to write before the next clip starts.
    fn silence_frames(
        &self,
        project: &Project,
        track: TrackId,
        tick: u64,
        from_frame: u64,
    ) -> usize {
        // ⚠ Look ahead by one chunk's worth of ticks, so a clip starting
        // inside this chunk is not overrun with silence.
        let ahead_tick = {
            #[allow(clippy::cast_precision_loss)]
            let seconds = (from_frame + CHUNK_FRAMES as u64) as f64 / f64::from(self.sample_rate);
            wavelyne_project::timeline::tick_at(seconds, project.ppq(), project.tempo_map())
        };
        let next_start = project
            .clips_between(track, tick, ahead_tick.max(tick + 1))
            .into_iter()
            .filter(|clip| clip.start_tick > tick)
            .map(|clip| clip.start_tick)
            .min();

        match next_start {
            None => CHUNK_FRAMES,
            Some(start) => (self.frame_at(project, start).saturating_sub(from_frame) as usize)
                .clamp(1, CHUNK_FRAMES),
        }
    }

    /// ⛔ **Reads the files and fills the rings.** No project lock is held here.
    pub fn render(&mut self, wanted: &[Wanted], bank: &PlayerBank) {
        for item in wanted {
            let Some(ring) = bank.ring(item.slot as usize) else {
                continue;
            };
            let frames = item.frames.min(CHUNK_FRAMES);
            if frames == 0 {
                continue;
            }
            let index = self.stream_of(item);
            self.render_one(item, frames, index);
            let taken = ring.push(&self.chunk[..frames * PLAYER_CHANNELS]);
            if let Some(stream) = index.and_then(|index| self.streams.get_mut(index)) {
                let before = position_of(stream);
                // ⛔ **The ring counts samples and a stream counts frames.**
                // The one conversion, in the one place — forgetting it advances
                // the read-ahead at twice the speed of the audio, and every clip
                // after the first would play early.
                stream.next_frame += (taken / PLAYER_CHANNELS) as u64;
                // ⛔⛔ **CRPA11 — AND AT THE LOOP END, BACK TO THE LOOP START,
                // FRACTION AND ALL.** `plan` stopped the chunk exactly where the
                // transport wraps; the fraction the loop length leaves over is
                // carried in `phase`, as the transport carries it in subticks.
                if let Some(span) = self.looping {
                    let after = position_of(stream);
                    if before < span.end && after >= span.end {
                        let back = (after - (span.end - span.start)).max(0.0);
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let whole = back.floor() as u64;
                        stream.next_frame = whole;
                        #[allow(clippy::cast_precision_loss)]
                        let phase = back - whole as f64;
                        stream.phase = phase;
                    }
                }
            }
        }
    }

    /// ⛔⛔ **FILLS EVERY STREAM THIS WORKER READS UNTIL IT HOLDS `frames` PAST
    /// `position_frame`** — IA1, for an offline render.
    ///
    /// ▶ A pass fills at most one chunk per track — 4 096 frames — and the
    /// bounce asks for blocks of 8 192. One pass per block starved every block
    /// by half: the players underran, and since a stream stays locked to the
    /// timeline (`PlayRing::pop` drops what the timeline passed), every clip
    /// came out with holes in it. ⚠ Plan and render until each stream is far
    /// enough ahead, or nothing more fits.
    ///
    /// ⚠ **Offline only.** The live worker is paced by the device and tops up
    /// fifty times a second; looping here would hold the project's lock.
    pub fn fill_ahead(
        &mut self,
        project: &Project,
        bank: &PlayerBank,
        position_frame: u64,
        frames: usize,
    ) {
        // ⚠ A bound, not a guess at the count: a pass makes at least a frame of
        // progress on every stream it plans, and a clip edge can make a chunk
        // short — so a few passes per block, and never an endless one.
        const MAX_PASSES: usize = 4_096;
        let until = position_frame.saturating_add(frames as u64);
        for _ in 0..MAX_PASSES {
            let behind = self.streams.iter().any(|stream| {
                self.reads(stream.track)
                    && bank.ring(stream.slot as usize).is_some()
                    && stream.next_frame < until
            });
            if !behind {
                return;
            }
            let wanted = self.plan(project, bank, position_frame);
            if wanted.is_empty() {
                return;
            }
            self.render(&wanted, bank);
        }
    }

    /// ⚠ **Where `item`'s stream is in [`Self::streams`] now.** The index the
    /// plan carried is trusted only while it still names the same slot: the
    /// streams can be re-projected between a plan and its render, and then the
    /// slot is looked for. Slots are unique, so either way it is the one
    /// stream that has it.
    fn stream_of(&self, item: &Wanted) -> Option<usize> {
        match self.streams.get(item.stream) {
            Some(stream) if stream.slot == item.slot => Some(item.stream),
            _ => self.streams.iter().position(|s| s.slot == item.slot),
        }
    }

    /// Renders one chunk into [`Self::chunk`], interleaved, for the stream at
    /// `index` — see [`Self::stream_of`].
    fn render_one(&mut self, item: &Wanted, frames: usize, index: Option<usize>) {
        for sample in self.chunk.iter_mut().take(frames * PLAYER_CHANNELS) {
            *sample = 0.0;
        }
        let Some(index) = index else {
            return;
        };
        let Some(piece) = item.clip.as_ref() else {
            return;
        };
        Self::fill(
            &mut self.streams[index].open,
            piece,
            frames,
            &mut self.interleaved,
            &mut self.chunk,
            &mut self.repitch,
        );

        // ⛔ **A comp seam is a real crossfade** — TASK-059. Both takes are
        // read and mixed HERE, on the worker: fading one out and the other in on
        // a single stream would duck the level at every seam, which is audible
        // on anything sustained.
        let Some(seam) = item.crossfade.as_ref() else {
            return;
        };
        for sample in self.blend.iter_mut().take(frames * PLAYER_CHANNELS) {
            *sample = 0.0;
        }
        Self::fill(
            &mut self.streams[index].other,
            &seam.other,
            frames,
            &mut self.interleaved,
            &mut self.blend,
            &mut self.repitch,
        );

        for frame in 0..frames {
            let at = seam.chunk_frame.saturating_add(frame as u64);
            #[allow(clippy::cast_precision_loss)]
            let across = ((at.saturating_sub(seam.from_frame)) as f32 / seam.length_frames as f32)
                .clamp(0.0, 1.0);
            // ⛔ **EQUAL POWER, not equal amplitude.** Two takes of one line are
            // partly correlated and partly not; a linear crossfade dips by up to
            // 3 dB in the middle of every seam, which is exactly the artefact
            // this whole feature exists to avoid.
            let rising = across.sqrt();
            let falling = (1.0 - across).sqrt();
            let (here, there) = if seam.rising {
                (rising, falling)
            } else {
                (falling, rising)
            };
            // ⛔ **The SAME pair of gains on both channels.** A crossfade is a
            // time gesture, not a pan: computing it per lane would be identical
            // arithmetic twice, and getting it not-identical would swing the
            // image across every seam.
            for lane in 0..PLAYER_CHANNELS {
                let at = frame * PLAYER_CHANNELS + lane;
                self.chunk[at] = self.chunk[at] * here + self.blend[at] * there;
            }
        }
    }

    /// ⛔ **Reads one piece into `out`**, placed in stereo with its gains
    /// applied.
    ///
    /// ⚠ **One function, two callers** — the take that is playing and the take
    /// on the other side of a seam. `open` is the caller's own handle, kept
    /// between passes: reopening a `.wav` per chunk would be a file open per
    /// 85 ms per take.
    fn fill(
        open: &mut Option<(Opened, Source)>,
        piece: &Piece,
        frames: usize,
        interleaved: &mut [f32],
        out: &mut [f32],
        repitch: &mut Repitch,
    ) {
        // ⛔ **A source whose file has moved plays silence and does not stop the
        // transport.** The project still opens and the clip draws as missing —
        // see `AudioSource`. One moved sample must never stop a session.
        let Some(path) = piece.path.as_ref() else {
            return;
        };
        let wanted: Opened = (piece.source, piece.rendition);
        if open.as_ref().map(|(id, _)| *id) != Some(wanted) {
            // ⛔ **Opened at the SESSION's rate** — carried from TASK-053A.
            // Everything past this point is in session frames; a 44.1 kHz file
            // in a 48 kHz session played sharp until the conversion moved behind
            // this read. See `wavelyne_explorer::resample`.
            match Source::open_at(PathBuf::from(path), piece.session_rate) {
                Ok(opened) => *open = Some((wanted, opened)),
                // ⚠ Unreadable is silence, for the same reason as missing.
                Err(_) => return,
            }
        }
        let Some((_, source)) = open.as_mut() else {
            return;
        };

        let channels = source.channels() as usize;
        if channels == 0 {
            return;
        }

        // ⛔ **READ AND DOWNMIX IN PIECES THE SCRATCH CAN HOLD.**
        //
        // ⛔ **The scratch is two channels wide and a file is not.** A `.wav`
        // may declare up to `MAX_CHANNELS`, and this used to slice
        // `interleaved[..frames * channels]` — which for a six-channel stem is
        // three times the buffer. The non-looping path clamped and played 28 ms
        // of every 85 ms as silence; the looping path added by TASK-053A's carry
        // did not clamp at all and panicked the worker thread, taking every
        // track's playback with it for the rest of the session. Both found by
        // the Phase Gate 5 review.
        //
        // ⚠ A pass per `per_pass` frames costs one extra seek per 85 ms of
        // audio on a stereo file — which is none, because a stereo chunk fits in
        // one pass.
        let per_pass = (interleaved.len() / channels).max(1);
        let mut done = 0;
        while done < frames {
            let run = per_pass.min(frames - done);
            let taken = Self::read_run(source, piece, done, run, channels, interleaved, repitch);
            if taken == 0 {
                break;
            }
            Self::place(piece, done, taken, channels, interleaved, out);
            done += taken;
        }
    }

    /// ⛔⛔ **A REPITCHED PASS: READ A SOURCE WINDOW, RESAMPLE IT.**
    ///
    /// ▶ `Source::read_at` answers whole frames at the native rate. Repitch
    /// needs a FRACTIONAL cursor, so this reads the span of source the pass
    /// covers plus the kernel's reach either side, then walks it at `rate`.
    ///
    /// ⛔ **`wavelyne_dsp::sample::read_scaled` does the interpolation**, not a
    /// second kernel written here. It is a band-limited windowed sinc that
    /// narrows itself above 1:1 -- which is the part that stops a clip pitched
    /// up from folding its own top octave back down as aliasing. `sample.rs`
    /// already records why there is one kernel and not several.
    ///
    /// ⚠ **Per lane, because interpolating interleaved data mixes the
    /// channels.** Reading `[L R L R]` as one array and stepping by a fraction
    /// averages a left sample with a right one, which collapses the image
    /// toward mono as the rate moves off 1.0.
    ///
    /// Answers how many OUTPUT frames were written.
    fn read_resampled(
        source: &mut Source,
        piece: &Piece,
        done: usize,
        run: usize,
        channels: usize,
        into: &mut [f32],
        repitch: &mut Repitch,
    ) -> usize {
        let Repitch { scratch, lanes } = repitch;
        let rate = piece.rate;
        // ⚠ The kernel reaches `HALF_TAPS * max(rate, 1)` either side, and
        // `read_scaled` is given a position relative to the window, so the
        // window carries that reach as a lead-in.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let reach = (wavelyne_dsp::sample::HALF_TAPS as f64 * rate.max(1.0)).ceil() as usize + 2;
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let span = (run as f64 * rate).ceil() as usize + reach * 2 + 2;

        // ⛔⛔ **THE LEAD-IN THIS WINDOW ACTUALLY GOT, WHICH IS NOT ALWAYS `reach`.**
        //
        // ⛔ `wanted - reach` was a `saturating_sub`, and near the start of a
        // file it saturates: an untrimmed clip has `read_from == 0`, so the read
        // begins at frame 0 with **no lead-in at all** while the cursor below
        // still stepped off `reach`. ▶ The first 18 to 66 output frames were
        // skipped, and at the next chunk boundary -- where `wanted` is finally
        // past `reach` and the lead-in is real -- the cursor jumped BACKWARDS by
        // that much. An audible click about 85 ms into every repitched clip that
        // starts at the beginning of its file, which is most of them.
        //
        // ⛔⛔ **CR3 — AND THE FRACTION IS CARRIED, NOT DROPPED.** The head is
        // `read_from + read_frac + done * rate`; its whole part picks the
        // window and its fraction is where the walk below starts inside it.
        // ▶ Both used to be truncated — once per chunk in `piece_of`, once per
        // pass here — and every truncation was a phase step in the output.
        #[allow(clippy::cast_precision_loss)]
        let exact = piece.read_frac + done as f64 * rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let step = exact.floor() as u64;
        #[allow(clippy::cast_precision_loss)]
        let frac = exact - step as f64;
        let wanted = piece.read_from.saturating_add(step);
        #[allow(clippy::cast_possible_truncation)]
        let lead = reach.min(usize::try_from(wanted).unwrap_or(usize::MAX));
        let from = wanted.saturating_sub(lead as u64);

        scratch.clear();
        scratch.resize(span * channels, 0.0);
        let taken = source.read_at(from, scratch.as_mut_slice()).unwrap_or(0);
        if taken == 0 {
            return 0;
        }

        // ⚠ Deinterleaved once per pass rather than per output frame: the
        // inner loop below reads each lane `run` times, and splitting inside it
        // would be `run * channels` bounds checks for the same answer.
        lanes.resize_with(channels, Vec::new);
        for lane in lanes.iter_mut() {
            lane.clear();
        }
        for frame in 0..taken {
            for (channel, lane) in lanes.iter_mut().enumerate() {
                lane.push(scratch[frame * channels + channel]);
            }
        }

        // ⛔ How many output frames this window can actually answer. Asking
        // past the end would write silence into the middle of a clip that has
        // material after it.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let usable = ((((taken.saturating_sub(reach)) as f64) - frac) / rate).floor() as usize;
        let wrote = usable.min(run);

        for frame in 0..wrote {
            #[allow(clippy::cast_precision_loss)]
            // ⚠ `lead`, not `reach` -- see where `from` is worked out. They
            // are equal everywhere but the first chunk of a clip that reads from
            // the very start of its file.
            let position = lead as f64 + frac + frame as f64 * rate;
            for (channel, lane) in lanes.iter().enumerate() {
                #[allow(clippy::cast_possible_truncation)]
                let value = wavelyne_dsp::sample::read_scaled(lane, position, rate) as f32;
                into[frame * channels + channel] = value;
            }
        }
        wrote
    }

    /// ⛔ **One pass of a piece's samples, in OUTPUT order.**
    ///
    /// Answers how many frames were written into `interleaved`. ⚠ Zero means
    /// the source ran out, which is silence rather than an error — a clip longer
    /// than its material plays to its end.
    fn read_run(
        source: &mut Source,
        piece: &Piece,
        done: usize,
        run: usize,
        channels: usize,
        interleaved: &mut [f32],
        repitch: &mut Repitch,
    ) -> usize {
        let into = &mut interleaved[..run * channels];

        // ⛔⛔ **REPITCH TAKES THE FRACTIONAL PATH** — `StretchMode::Repitch`.
        //
        // ▶ Everything below reads whole frames at the native rate, which is
        // what every clip did until 2026-09-16. A rate that is not 1.0 needs a
        // fractional cursor and a band-limited read, so it goes to
        // `read_resampled` instead.
        //
        // ⚠ **Not for a reversed or a looping clip, and that is VISIBLE rather
        // than silent.** Both of those choose which frames to read — backwards,
        // or wrapping — and combining either with a fractional cursor is a
        // second mapping to get right. The audio editor disables the mode with a
        // reason when the clip is reversed or looping, per § F-34, rather than
        // letting a producer set it and hear nothing change.
        //
        // ⛔⛔ **AND `rate_of` NOW ANSWERS 1.0 FOR BOTH, SO THIS IS THE SECOND
        // LOCK RATHER THAN THE ONLY ONE.** ⛔ It used to be the only one, and
        // it was not enough: declining to RESAMPLE still let `piece.rate` reach
        // the reversed branch below, which recovers its anchor by subtracting
        // `into_clip` **unscaled** — so the clip walked forward through the file
        // and ran off the end. See `rate_of`.
        if (piece.rate - 1.0).abs() > f64::EPSILON && !piece.reversed && piece.loop_frames == 0 {
            return Self::read_resampled(source, piece, done, run, channels, into, repitch);
        }

        // ⛔ **A LOOPING CLIP WRAPS BACK TO ITS MATERIAL'S START** —
        // `Clip::loop_enabled`, which nothing read until Phase 5.
        //
        // ⚠ **A pass can straddle the wrap**, so it is read in as many pieces
        // as it crosses. Reading one and leaving the rest would be a gap at
        // every repeat, which is the shape a loop is heard as when it is wrong.
        if piece.loop_frames > 0 && !piece.reversed {
            let mut filled = 0;
            while filled < run {
                let at = piece.into_clip.saturating_add((done + filled) as u64) % piece.loop_frames;
                let piece_run = ((piece.loop_frames - at) as usize).min(run - filled);
                let taken = source
                    .read_at(
                        piece.loop_from.saturating_add(at),
                        &mut into[filled * channels..(filled + piece_run) * channels],
                    )
                    .unwrap_or(0);
                if taken == 0 {
                    break;
                }
                filled += taken;
            }
            return filled;
        }

        // ⛔ **Reversed reads from the OTHER END, and flips what it read.**
        // Non-destructive: the file is untouched and the clip carries a flag —
        // see `ClipContent::Audio::reversed`. ⚠ The output frames of a pass map
        // to one contiguous source range, backwards; each pass flips its own.
        if piece.reversed {
            let base = piece.read_from.saturating_sub(piece.into_clip);
            let ends = piece
                .clip_frames
                .saturating_sub(piece.into_clip.saturating_add(done as u64));
            let from = base.saturating_add(ends.saturating_sub(run as u64));
            let taken = source.read_at(from, into).unwrap_or(0).min(run);
            // ⚠ By FRAME, not by sample: reversing an interleaved buffer
            // sample-by-sample swaps the channels as well as the time.
            for frame in 0..taken / 2 {
                let (low, high) = (frame * channels, (taken - 1 - frame) * channels);
                for channel in 0..channels {
                    into.swap(low + channel, high + channel);
                }
            }
            // ⛔⛔ **CRAPP14 — A SHORT READ BELONGS AT THE TAIL OF THE PASS.**
            // ▶ Output frame `k` of this pass is source frame `from + run - 1 -
            // k`, so when the clip runs past the end of its file the frames
            // that exist are the LAST `taken` of the pass, and the first `run -
            // taken` are past the file: silence. They were left at the head and
            // the pass answered `taken`, so the next pass re-read the same
            // frames — the end of the file played, then played again. ⚠ The
            // whole pass is answered, silence included: the caller stops on
            // zero, and a reversed clip longer than its file STARTS with
            // silence, which is not the end of it.
            if taken < run {
                let gap = run - taken;
                into.copy_within(..taken * channels, gap * channels);
                for sample in &mut into[..gap * channels] {
                    *sample = 0.0;
                }
            }
            return run;
        }

        source
            .read_at(piece.read_from.saturating_add(done as u64), into)
            .unwrap_or(0)
            .min(run)
    }

    /// ⛔ **Downmix, clip gain, envelope and both fades — one pass of them.**
    ///
    /// ⚠ Every one is a multiply the callback would otherwise do per sample,
    /// and all of them are known off the audio thread.
    fn place(
        piece: &Piece,
        done: usize,
        taken: usize,
        channels: usize,
        interleaved: &[f32],
        out: &mut [f32],
    ) {
        for frame in 0..taken {
            let source = frame * channels;
            // ⛔ **A mono source goes to BOTH sides at unity.**
            //
            // ⚠ Not at −3 dB. Where a mono clip *sits* in the image is the
            // strip's pan, and the strip pans a mono source with the constant
            // power law — see `wavelyne_audio::graph::PanLaw`. Attenuating here as
            // well would place it twice, which is the 3-dB-per-bus bug the two
            // laws exist to prevent.
            let (mut left, mut right) = if channels == 1 {
                (interleaved[source], interleaved[source])
            } else {
                (interleaved[source], interleaved[source + 1])
            };
            if channels > PLAYER_CHANNELS {
                // ⛔ **More channels than Wavelyne has, folded into the pair.**
                //
                // ⚠ Channels 0 and 1 ARE the stereo pair — that is what every
                // interleaved format says they are — and everything past them
                // joins both sides at equal power. A six-channel stem in a
                // two-channel product has to lose something; losing it evenly is
                // honest, and guessing a surround matrix would be inventing a
                // mix nobody made. ▶ What it replaced averaged all six into one
                // number and called it playback.
                let mut extra = 0.0_f32;
                for channel in PLAYER_CHANNELS..channels {
                    extra += interleaved[source + channel];
                }
                #[allow(clippy::cast_precision_loss)]
                let share = extra / (channels - PLAYER_CHANNELS) as f32;
                left += share * core::f32::consts::FRAC_1_SQRT_2;
                right += share * core::f32::consts::FRAC_1_SQRT_2;
            }

            let at = piece.into_clip + (done + frame) as u64;
            // ⛔ **One scale for both channels.** A clip's gain, its envelope and
            // its fades are all time gestures; applying them per lane would be
            // the same multiply twice, and any drift between the two would move
            // the image rather than the level.
            //
            // ⛔ **The envelope multiplies, it does not replace.** The clip's
            // fixed gain, its envelope and the track's automation are three
            // different controls — see `Clip::gain_points`.
            let scale = piece.gain
                * envelope_at(&piece.envelope, at)
                * fade_at(
                    at,
                    piece.clip_frames,
                    piece.fade_in_frames,
                    piece.fade_out_frames,
                );
            let slot = (done + frame) * PLAYER_CHANNELS;
            // ⛔ **DC comes off the SAMPLE, before every gain.** See
            // `Piece::dc_offset`.
            out[slot] = (left - piece.dc_offset) * scale;
            out[slot + 1] = (right - piece.dc_offset) * scale;
        }
    }
}

/// ⛔ **The playhead's subticks as a timeline frame, the sub-tick fraction
/// included** — CRAPP8, CRPA11.
///
/// ▶ The live worker divided down to whole TICKS first, which at 120 BPM is up
/// to 25 frames of error in where it believed the playhead was. A stamped seek
/// (`PlayRing::seek_from`) places fresh audio at exactly the frame this answers,
/// so the fraction is the difference between a seek that lands and one that
/// lands half a millisecond early. ⚠ Linear inside the tick, which is exact
/// under any tempo map: a tick is far shorter than any ramp.
#[must_use]
pub fn frame_of_subtick(project: &Project, subtick: u64, rate: u32) -> u64 {
    const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
    let tick = subtick / PER;
    let (ppq, map) = (project.ppq(), project.tempo_map());
    let here = wavelyne_project::timeline::seconds_at(tick, ppq, map);
    let next = wavelyne_project::timeline::seconds_at(tick.saturating_add(1), ppq, map);
    #[allow(clippy::cast_precision_loss)]
    let within = (subtick % PER) as f64 / PER as f64;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let frame = ((here + (next - here) * within) * f64::from(rate)).max(0.0) as u64;
    frame
}

/// ⛔⛔ **WHICH TAKE IS HEARD ON `track` AT `tick`** — the comp's choice of
/// lane there, and the audio clip it plays. The planner's one answer
/// (`plan_one`), and what the clip launcher's tests ask of a performance
/// (TASK-437S) — § 5, never a second reader.
///
/// ⛔ **THE COMP DECIDES WHICH TAKE IS HEARD** — TASK-059. A comp is a list of
/// CHOICES, not a copy: every take stays where it was recorded; what changes is
/// which lane this tick plays. A track whose comp says nothing about this tick
/// plays whatever is here in the ordinary way, which is what every session
/// that has never been comped is. See `takes::comp_at` — the ONE answer, and
/// the arrangement's take lanes draw from it too.
///
/// ⛔ **With nothing chosen, the LOWEST lane plays** — TASK-060. A producer who
/// cleared the comp over stacked takes must hear the same take every time.
/// Taking whichever the index happened to return first would make what is
/// heard depend on map order — and a shadow take could surface without anybody
/// choosing it, which is exactly what F-13 says must never happen. ⚠ A
/// one-tick window: what is playing *now*; the clip's own end decides how much
/// of a chunk it covers.
#[must_use]
pub fn heard_take(project: &Project, track: TrackId, tick: u64) -> (Option<u32>, Option<&Clip>) {
    let chosen = project
        .track(track)
        .and_then(|held| wavelyne_project::takes::comp_at(&held.comp, tick));
    let covering = project
        .clips_between(track, tick, tick.saturating_add(1))
        .into_iter()
        .filter(|clip| {
            !clip.muted
                && matches!(clip.content, ClipContent::Audio { .. })
                && chosen.is_none_or(|lane| clip.take_lane == lane)
        })
        .min_by_key(|clip| clip.take_lane);
    (chosen, covering)
}

/// ⚠ **Where a stream is on the timeline, fraction included** — see
/// `Stream::phase`.
fn position_of(stream: &Stream) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let whole = stream.next_frame as f64;
    whole + stream.phase
}

/// ⛔ **The envelope's gain at a frame into the clip.**
///
/// ⚠ **Linear between points, flat outside them.** A curve that fell to
/// silence before its first point would make every envelope start with a fade
/// nobody drew; holding the first value is what a producer means by *"from
/// here"*.
///
/// ⚠ An empty envelope is unity, so a clip nobody has drawn on is untouched.
fn envelope_at(points: &[(u64, f32)], at: u64) -> f32 {
    let Some(first) = points.first() else {
        return 1.0;
    };
    if at <= first.0 {
        return first.1;
    }
    // ⚠ A linear scan, and that is the right shape here: the bound is
    // `MAX_GAIN_POINTS` and a chunk walks forwards through a handful of them.
    let mut previous = *first;
    for point in points.iter().skip(1) {
        if at <= point.0 {
            let span = point.0.saturating_sub(previous.0);
            if span == 0 {
                return point.1;
            }
            #[allow(clippy::cast_precision_loss)]
            let progress = (at - previous.0) as f32 / span as f32;
            return previous.1 + (point.1 - previous.1) * progress;
        }
        previous = *point;
    }
    previous.1
}

/// The fade multiplier at a frame into a clip.
///
/// ⚠ **Equal power, not linear.** A linear crossfade dips in the middle, which
/// is audible as a hole on every join — the reason `FadeCurve::EqualPower` is
/// what the arrangement's fade drag commits.
#[must_use]
fn fade_at(at: u64, length: u64, fade_in: u64, fade_out: u64) -> f32 {
    let mut gain = 1.0_f32;
    if fade_in > 0 && at < fade_in {
        #[allow(clippy::cast_precision_loss)]
        let progress = at as f32 / fade_in as f32;
        gain *= progress.clamp(0.0, 1.0).sqrt();
    }
    if fade_out > 0 && length > 0 {
        let from = length.saturating_sub(fade_out);
        if at >= from {
            // ⚠ **Saturating**, because `at` can be past `length`. A comp
            // crossfade renders the FAR take for as many frames as the chosen
            // one needs, and the far take can be the shorter of the two — so
            // this subtracted with overflow (a panic under test, a wrap in
            // release that clamped to 1.0 and dropped the far take's fade-out).
            // Found by the Phase Gate 5 review.
            #[allow(clippy::cast_precision_loss)]
            let progress = length.saturating_sub(at) as f32 / fade_out as f32;
            gain *= progress.clamp(0.0, 1.0).sqrt();
        }
    }
    gain
}

/// ⛔⛔ **THE PASS A NOTE'S CHANCE IS ROLLED FOR** — F1, final review of
/// 2026-09-25 (item 6).
///
/// ▶ It was `seeks + lap`, and a sum forgets which half it came from: the pass
/// after a locate on lap L and the pass on lap L + 1 without one were the same
/// number, so every `chance` note asked both the same question. ⚠ Mixed, not
/// added — the lap through a 64-bit finaliser, XOR the seek count — and still
/// a pure function, so the on and the off of one occurrence get one answer.
/// ⚠ `(0, 0)` is `0`, and any lap 0 is its seek count as before: `clipconvert`
/// renders pass zero as "what a producer hears pressing play from the top".
const fn pass_key(seeks: u64, lap: u64) -> u64 {
    // ⚠ MurmurHash3's `fmix64`: a bijection, and zero goes to zero.
    let mut mixed = lap;
    mixed ^= mixed >> 33;
    mixed = mixed.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    mixed ^= mixed >> 33;
    mixed = mixed.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    mixed ^= mixed >> 33;
    seeks ^ mixed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipwindow::REPITCH_RANGE;

    /// ⛔⛔ **F1, final review of 2026-09-25 (item 6) — A LOCATE IS NOT THE
    /// NEXT LAP.**
    ///
    /// ▶ The pass a note's chance is rolled for was `seeks + lap`, so the pass
    /// after a locate on lap L and lap L + 1 without one summed to the same key
    /// — and a hat at `chance: 50` made exactly the same choices on both.
    #[test]
    fn a_locate_and_the_next_lap_roll_different_chances() {
        for seeks in 0..64_u64 {
            for lap in 0..64_u64 {
                assert_ne!(
                    pass_key(seeks + 1, lap),
                    pass_key(seeks, lap + 1),
                    "⛔ {} seeks on lap {lap} and {seeks} on lap {} are one pass",
                    seeks + 1,
                    lap + 1
                );
            }
        }
        // ⚠ And the choice itself differs, not just the number.
        let mut hat = wavelyne_project::ops::note(AuthorId::nil(), 0, 240, 42, 100);
        hat.chance = 50;
        let heard = |key: u64| -> Vec<bool> {
            (0..64_u64)
                .map(|step| hat.plays_at(step * 240 * 65_536, key))
                .collect()
        };
        assert_ne!(
            heard(pass_key(1, 0)),
            heard(pass_key(0, 1)),
            "⛔ a hat after a locate played the next lap's hits"
        );
        // ⚠ A pure function — the on and the off of one note get one answer —
        // and the first pass from the top is still pass zero.
        assert_eq!(pass_key(7, 3), pass_key(7, 3));
        assert_eq!(pass_key(0, 0), 0);
        assert_eq!(pass_key(5, 0), 5);
    }
    use wavelyne_project::clip::StretchMode;

    use std::io::Write;
    use wavelyne_project::project::Project;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId};

    /// A float32 `.wav` of a constant value, so a rendered block can be checked
    /// against a number rather than against a shape.
    fn tone(path: &std::path::Path, frames: u32, value: f32) {
        let data = frames * 4;
        let mut file = std::fs::File::create(path).expect("creates");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&3_u16.to_le_bytes()).unwrap();
        file.write_all(&1_u16.to_le_bytes()).unwrap();
        file.write_all(&48_000_u32.to_le_bytes()).unwrap();
        file.write_all(&(48_000_u32 * 4).to_le_bytes()).unwrap();
        file.write_all(&4_u16.to_le_bytes()).unwrap();
        file.write_all(&32_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data.to_le_bytes()).unwrap();
        for _ in 0..frames {
            file.write_all(&value.to_le_bytes()).unwrap();
        }
    }

    /// A mono `.wav` whose every sample says which frame it is.
    ///
    /// ⛔ **A constant tone cannot tell you WHERE in a file you are**, and that
    /// is what the read-ahead cursor is for. Every fixture here was a constant
    /// until Phase 7, so a worker that read the file at twice the speed would
    /// have produced exactly the same numbers.
    fn ramp(path: &std::path::Path, frames: u32) {
        let data = frames * 4;
        let mut file = std::fs::File::create(path).expect("creates");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&3_u16.to_le_bytes()).unwrap();
        file.write_all(&1_u16.to_le_bytes()).unwrap();
        file.write_all(&48_000_u32.to_le_bytes()).unwrap();
        file.write_all(&(48_000_u32 * 4).to_le_bytes()).unwrap();
        file.write_all(&4_u16.to_le_bytes()).unwrap();
        file.write_all(&32_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data.to_le_bytes()).unwrap();
        for frame in 0..frames {
            file.write_all(&(frame as f32 / frames as f32).to_le_bytes())
                .unwrap();
        }
    }

    /// A project with one audio track carrying one clip of a constant tone.
    fn session(name: &str, value: f32) -> (Project, TrackId, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("wavelyne-playback-{name}.wav"));
        let _ = std::fs::remove_file(&path);
        tone(&path, 48_000, value);

        let mut project = Project::new(AuthorId::nil(), "Playback", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");

        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "tone".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 48_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        // ⚠ One second at 120 BPM is two beats — 1 920 ticks at 960 PPQ.
        project
            .commit(ops::import_audio(source, id, 0, 1_920, "tone"), 2)
            .expect("commits")
            .expect("applies");
        (project, id, path)
    }

    #[test]
    fn a_clips_samples_reach_the_ring() {
        // ⛔ **The claim TASK-053A exists for.** Not "the worker ran" — that is
        // the version that passes while the arrangement is silent. This walks a
        // real project's clip, opens a real file, and asserts the **samples**
        // that come out the other side.
        let (project, track, path) = session("reaches", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        assert_eq!(worker.len(), 1, "the audio track got no stream");

        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let mut out = [0.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(read > 0, "nothing was written for a clip that is playing");
        assert!(
            (out[0] - 0.5).abs() < 1e-3,
            "the clip played {} where the file holds 0.5",
            out[0]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_read_ahead_advances_one_frame_per_frame_across_a_chunk_seam() {
        // ⛔⛔ **THE ONE CONVERSION IN THE STEREO PASS.** A ring counts SAMPLES
        // and a stream counts FRAMES, and `render` divides between them. Drop
        // the division and the worker reads the file at twice the speed: every
        // second chunk of every clip is skipped, and every clip after the first
        // plays early.
        //
        // ⚠ **Nothing caught it.** All 196 tests in this crate and all 15 in
        // `an_arrangement_plays` passed with the division removed, because every
        // fixture was a constant tone — the same number wherever you read it —
        // and every assertion looked at the first chunk. This one uses a ramp,
        // so a sample says which frame it is, and reads across the seam between
        // two chunks where the cursor is used.
        const FRAMES: u32 = 48_000;
        let path = std::env::temp_dir().join("wavelyne-playback-ramp.wav");
        let _ = std::fs::remove_file(&path);
        ramp(&path, FRAMES);

        let mut project = Project::new(AuthorId::nil(), "Ramp", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "ramp".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: u64::from(FRAMES),
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        project
            .commit(ops::import_audio(source, id, 0, 1_920, "ramp"), 2)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        // ⚠ Two passes, so the second one starts from the cursor the first
        // moved. One pass could never see this.
        for _ in 0..2 {
            let wanted = worker.plan(&project, &bank, 0);
            worker.render(&wanted, &bank);
        }

        let slot = worker.slot_of(id).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let wanted_frames = CHUNK_FRAMES + 8;
        let mut out = vec![0.0_f32; wanted_frames * PLAYER_CHANNELS];
        let read = ring.pop(&mut out);
        assert_eq!(
            read,
            wanted_frames * PLAYER_CHANNELS,
            "two passes did not fill two chunks"
        );

        // ⛔ **Every frame, in order, at one frame per frame.** The seam is at
        // `CHUNK_FRAMES`; the assertion is over all of it because a cursor that
        // is wrong is wrong everywhere after the first chunk.
        for frame in 0..wanted_frames {
            #[allow(clippy::cast_precision_loss)]
            let expected = frame as f32 / FRAMES as f32;
            let got = out[frame * PLAYER_CHANNELS];
            assert!(
                (got - expected).abs() < 1e-6,
                "frame {frame} played {got} where the file holds {expected}"
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_muted_clip_plays_silence() {
        let (mut project, track, path) = session("muted", 0.8);
        let clip = project.clips_between(track, 0, 10_000)[0].id;
        project
            .commit(ops::set_clip_muted(clip, true), 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let mut out = [9.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(read > 0, "a muted clip must still fill the timeline");
        assert!(
            out[..read].iter().all(|sample| sample.abs() < 1e-6),
            "a muted clip was audible"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_source_whose_file_has_moved_plays_silence_and_does_not_stop_anything() {
        // ⛔ Owner-facing rule from `AudioSource`: the project still opens and
        // the clip draws as missing. One moved sample must never stop a session.
        let (project, track, path) = session("moved", 0.9);
        std::fs::remove_file(&path).expect("removes");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        let mut out = [9.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(read > 0);
        assert!(out[..read].iter().all(|sample| sample.abs() < 1e-6));
    }

    #[test]
    fn a_gap_between_clips_is_written_as_silence_rather_than_skipped() {
        // ⛔ A stream that only pushed audio would run ahead of the playhead by
        // the length of every silence, and every clip after the first gap would
        // play early.
        let (project, track, path) = session("gap", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());

        // Past the end of the only clip.
        worker.seek(&bank, 96_000);
        let wanted = worker.plan(&project, &bank, 96_000);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot");
        let ring = bank.ring(slot as usize).expect("has a ring");
        assert!(!ring.is_empty(), "the gap wrote nothing at all");
        let mut out = [9.0_f32; 64];
        let read = ring.pop(&mut out);
        assert!(out[..read].iter().all(|sample| sample.abs() < 1e-6));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_track_keeps_its_slot_across_a_rebuild() {
        // ⛔ The slot is what the render plan names. Re-minting them on every
        // commit would swap which stream a channel plays — a click on every
        // fader move, which is the Phase Gate 2 meter-slot defect again.
        let (project, track, path) = session("slots", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let first = worker.slot_of(track);
        worker.reproject(&project);
        assert_eq!(worker.slot_of(track), first);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ordinary_progress_is_not_treated_as_a_seek() {
        // ⛔ The engine publishes the playhead at frame rate and the worker runs
        // on its own clock, so the two are always a little apart. Treating that
        // as a seek would abandon the read-ahead sixty times a second, and the
        // session would be one long dropout.
        let (project, track, path) = session("drift", 0.5);
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);

        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let before = bank.ring(slot).expect("ring").generation();
        // A block's worth of ordinary progress.
        let wanted = worker.plan(&project, &bank, 1_024);
        worker.render(&wanted, &bank);
        assert_eq!(
            bank.ring(slot).expect("ring").generation(),
            before,
            "ordinary progress abandoned the read-ahead"
        );

        // A drag across the arrangement.
        let wanted = worker.plan(&project, &bank, 4_000_000);
        worker.render(&wanted, &bank);
        assert_ne!(
            bank.ring(slot).expect("ring").generation(),
            before,
            "a jump did not re-seed"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_fade_in_starts_silent_and_reaches_unity() {
        assert!(fade_at(0, 1_000, 100, 0) < 0.01);
        assert!((fade_at(100, 1_000, 100, 0) - 1.0).abs() < 1e-6);
        assert!((fade_at(500, 1_000, 100, 0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_fade_out_reaches_silence_at_the_end() {
        assert!((fade_at(0, 1_000, 0, 100) - 1.0).abs() < 1e-6);
        assert!(fade_at(1_000, 1_000, 0, 100) < 0.01);
    }

    #[test]
    fn the_middle_of_an_equal_power_fade_is_above_a_linear_one() {
        // ⚠ A linear crossfade dips in the middle, which is audible as a hole on
        // every join. Equal power is 0.707 at the half-way point, not 0.5.
        let half = fade_at(50, 1_000, 100, 0);
        assert!(
            half > 0.6 && half < 0.8,
            "equal power at the half-way point: {half}"
        );
    }

    #[test]
    fn no_fade_is_unity_everywhere() {
        assert!((fade_at(0, 100, 0, 0) - 1.0).abs() < 1e-6);
        assert!((fade_at(99, 100, 0, 0) - 1.0).abs() < 1e-6);
    }
    /// ⛔⛔ **REPITCH ACTUALLY CHANGES THE SAMPLES, WHICH IS THE WHOLE CLAIM.**
    ///
    /// ▶ `StretchMode` and `warp_markers` were fields NOTHING read until
    /// 2026-09-16: the playback piece had no rate and every read was 1:1. A
    /// control over that would have been a switch that changed the project file
    /// and not the sound.
    ///
    /// ⚠ This drives `read_scaled` the way the worker does -- a ramp, walked at
    /// a rate -- and asserts the output is the ramp at that rate. A resampler
    /// that silently returned the input would pass a "did it run" test and fail
    /// this one.
    #[test]
    fn a_repitched_read_is_the_source_at_that_rate() {
        // A ramp, so every position has a value that says where it came from.
        let lane: Vec<f32> = (0..512).map(|at| at as f32).collect();

        // ⚠ Read well inside the lane, so the kernel's reach is fed at both
        // ends and the taps are not clamped against an edge.
        let at_one = wavelyne_dsp::sample::read_scaled(&lane, 200.0, 1.0);
        assert!(
            (at_one - 200.0).abs() < 0.5,
            "1:1 should be the sample itself, got {at_one}"
        );

        // ⛔ Double rate advances the source twice as fast: ten output frames
        // in is twenty source frames on.
        let start = 200.0;
        let ten_at_double = wavelyne_dsp::sample::read_scaled(&lane, start + 10.0 * 2.0, 2.0);
        assert!(
            (ten_at_double - 220.0).abs() < 1.0,
            "ten frames at 2x should be twenty on, got {ten_at_double}"
        );

        // ⛔ And half rate advances half as fast, which is the octave down.
        let ten_at_half = wavelyne_dsp::sample::read_scaled(&lane, start + 10.0 * 0.5, 0.5);
        assert!(
            (ten_at_half - 205.0).abs() < 1.0,
            "ten frames at 0.5x should be five on, got {ten_at_half}"
        );
    }

    /// The clip on this track, with the warp marks and flags a test wants.
    ///
    /// ⚠ Written through `ops` rather than poked into the project, so what is
    /// asserted below is reachable by the same door the audio editor uses.
    fn warped(
        project: &mut Project,
        track: TrackId,
        reversed: bool,
        looping: bool,
    ) -> wavelyne_project::clip::Clip {
        let clip = match project.clips_on(track).first().map(|clip| clip.id) {
            Some(id) => id,
            None => panic!("the fixture has no clip"),
        };

        // ⛔ **Two marks a whole octave apart**: 96 000 source frames over
        // 1 920 ticks, which is 48 000 session frames at 120 BPM — a rate of
        // exactly 2.0, well inside `REPITCH_RANGE`.
        let marks = vec![
            wavelyne_project::clip::WarpMarker {
                source_frame: 0,
                tick: 0,
            },
            wavelyne_project::clip::WarpMarker {
                source_frame: 96_000,
                tick: 1_920,
            },
        ];
        // ⛔⛔ **ONE AT A TIME, EACH BUILT FROM THE PROJECT THE LAST ONE LEFT.**
        //
        // ⚠ `edit_audio_clip` clones the clip, changes one field and emits a
        // **whole-clip replace**. ⛔ Building two of them from the same project
        // and committing both in order means the second carries a copy taken
        // before the first ran, so the first change is silently undone. The
        // negative control below is what found it: the rate came back 1.0
        // because `Stretch` had been overwritten by the marks.
        let mut changes = vec![
            ops::AudioClipEdit::Stretch(StretchMode::Repitch),
            ops::AudioClipEdit::WarpMarkers(marks),
        ];
        if reversed {
            changes.push(ops::AudioClipEdit::Reversed(true));
        }
        for (at, change) in changes.into_iter().enumerate() {
            let Some(gesture) = ops::edit_audio_clip(project, clip, change) else {
                panic!("the fixture's edit was refused");
            };
            project
                .commit(gesture, 10 + at as i64)
                .expect("commits")
                .expect("applies");
        }

        if looping {
            project
                .commit(ops::set_clip_loop(clip, true), 20)
                .expect("commits")
                .expect("applies");
        }
        project.clip(clip).expect("the clip is there").clone()
    }

    /// ⛔⛔ **REPITCH IS REAL WHEN NOTHING ELSE IS CHOOSING THE FRAMES.**
    ///
    /// ⚠ The negative control for the two cases below. Without it a `rate_of`
    /// that had simply stopped working would make both of them pass.
    #[test]
    fn a_warped_clip_reports_the_rate_its_marks_describe() {
        let (mut project, track, path) = session("rate-plain", 0.5);
        let clip = warped(&mut project, track, false, false);
        let worker = Playback::new(48_000);
        let rate = worker.rate_of(&project, &clip);
        assert!(
            (rate - 2.0).abs() < 1e-6,
            "two marks an octave apart gave a rate of {rate}"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔⛔ **A REVERSED CLIP PLAYS AT ITS OWN RATE, AND THAT IS NOT A DETAIL.**
    ///
    /// ▶ `AudioEditorView::can_repitch` is `!reversed && !loop_enabled` and
    /// the editor disables the control with a reason — so the product states
    /// this rule already. ⛔ `rate_of` never looked, and `read_run` only
    /// declined to RESAMPLE; it still carried `piece.rate` into the reversed
    /// branch, which recovers its anchor as `read_from - into_clip`, unscaled.
    /// With a rate of 2.0 that leaves `start + into_clip`, so the clip walked
    /// forward through the file as the pass advanced and ran off the end into
    /// silence.
    #[test]
    fn a_reversed_clip_is_never_repitched() {
        let (mut project, track, path) = session("rate-reversed", 0.5);
        let clip = warped(&mut project, track, true, false);
        let worker = Playback::new(48_000);
        assert!(
            (worker.rate_of(&project, &clip) - 1.0).abs() < f64::EPSILON,
            "a reversed clip was given a repitch rate"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ **And a repeating one is not either** — the milder twin. The looping
    /// branch ignores `rate` entirely, so the mode was a silent no-op rather
    /// than a wrong sound. ⚠ Silent is still wrong: `can_repitch` says the
    /// combination is refused and the engine has to agree.
    #[test]
    fn a_looping_clip_is_never_repitched() {
        let (mut project, track, path) = session("rate-looping", 0.5);
        let clip = warped(&mut project, track, false, true);
        let worker = Playback::new(48_000);
        assert!(
            (worker.rate_of(&project, &clip) - 1.0).abs() < f64::EPSILON,
            "a looping clip was given a repitch rate"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔⛔ **THE FIRST CHUNK OF A REPITCHED CLIP DOES NOT SKIP, AND THE SECOND
    /// DOES NOT JUMP BACK.**
    ///
    /// ▶ `read_resampled` reads the pass's span **plus the kernel's reach
    /// either side**, and then steps the cursor from `reach` into that window.
    /// ⛔ The read position was `wanted - reach` as a **`saturating_sub`**, and
    /// near the start of a file it saturates: an untrimmed clip has
    /// `read_from == 0`, so the window began at frame 0 with no lead-in at all
    /// while the cursor still stepped off `reach`.
    ///
    /// ⚠ Two consequences, and the second is the audible one. The clip's first
    /// 18 to 66 frames were **skipped**; then at the next chunk boundary
    /// `wanted` is finally past `reach`, the lead-in becomes real, and the
    /// cursor lands `reach` frames **earlier** than the frame before it. A
    /// discontinuity in a ramp is a click, about 85 ms in, on every repitched
    /// clip that starts at the beginning of its file — which is most of them.
    ///
    /// ⚠ **A ramp, not a tone.** Every sample says which frame it came from,
    /// so this can assert the cursor never goes backwards. A constant tone would
    /// pass with any cursor at all, which is how this survived.
    #[test]
    fn a_repitched_clip_reads_forward_from_its_very_first_frame() {
        let path = std::env::temp_dir().join("wavelyne-playback-leadin.wav");
        let _ = std::fs::remove_file(&path);
        // ⚠ Long enough to cross several passes at 1.5x.
        ramp(&path, 48_000);
        let mut source = match wavelyne_explorer::stream::Source::open_at(&path, 48_000) {
            Ok(source) => source,
            Err(error) => panic!("the fixture would not open: {error:?}"),
        };

        let piece = Piece {
            source: AudioSourceId::new(),
            rendition: 0,
            path: Some(path.to_string_lossy().into_owned()),
            read_from: 0,
            read_frac: 0.0,
            loop_frames: 0,
            loop_from: 0,
            session_rate: 48_000,
            into_clip: 0,
            clip_frames: 32_000,
            gain: 1.0,
            rate: 1.5,
            reversed: false,
            dc_offset: 0.0,
            envelope: Vec::new(),
            fade_in_frames: 0,
            fade_out_frames: 0,
        };

        // ⛔ Several passes, exactly as `render` drives it, with `done`
        // advancing — the second pass is where the old code jumped back.
        const RUN: usize = 512;
        let mut heard: Vec<f32> = Vec::new();
        let mut scratch = Repitch::default();
        let mut done = 0;
        while done < RUN * 4 {
            let mut into = vec![0.0_f32; RUN];
            let wrote = Playback::read_resampled(
                &mut source,
                &piece,
                done,
                RUN,
                1,
                &mut into,
                &mut scratch,
            );
            if wrote == 0 {
                break;
            }
            heard.extend_from_slice(&into[..wrote]);
            done += wrote;
        }

        assert!(
            heard.len() > RUN,
            "only {} frames came back; the read did not cross a pass boundary",
            heard.len()
        );

        // ⛔⛔ **It starts at the START.** The ramp is `frame / 48000`, so the
        // first output frame of an untrimmed clip is essentially zero. It was
        // `reach / 48000` — small, but it is material nobody hears again.
        assert!(
            heard[0] < 1.0 / 1_000.0,
            "the clip began {} into its own ramp, having skipped its opening",
            heard[0] * 48_000.0
        );

        // ⛔⛔ **AND IT NEVER GOES BACKWARDS.** This is the click. A ramp read
        // forward at any rate is monotonic; the jump at the pass boundary is the
        // one place it was not.
        //
        // ⚠ A tolerance of one source frame, because the windowed sinc rings
        // slightly and two adjacent outputs can tie.
        let tolerance = 1.5 / 48_000.0;
        for at in 1..heard.len() {
            assert!(
                heard[at] >= heard[at - 1] - tolerance,
                "the read jumped BACKWARDS at output frame {at}: {} then {}",
                heard[at - 1] * 48_000.0,
                heard[at] * 48_000.0
            );
        }

        let _ = std::fs::remove_file(&path);
    }

    // ── ⛔⛔ The defects the review found in the worker, each driven through
    // the worker's own plan/render and read back off the ring. ────────────────

    /// A mono float `.wav` whose sample at frame `n` is `sample(n)`.
    fn wav(path: &std::path::Path, frames: u32, sample: impl Fn(u32) -> f32) {
        let data = frames * 4;
        let mut bytes = Vec::with_capacity(44 + data as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&48_000_u32.to_le_bytes());
        bytes.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
        bytes.extend_from_slice(&4_u16.to_le_bytes());
        bytes.extend_from_slice(&32_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for frame in 0..frames {
            bytes.extend_from_slice(&sample(frame).to_le_bytes());
        }
        std::fs::write(path, bytes).expect("writes the fixture");
    }

    /// An audio track with one clip of the file at `path`, placed at tick 0 for
    /// `length` ticks. ⚠ The source is declared `frames` long.
    fn placed(
        name: &str,
        frames: u32,
        length: u64,
        sample: impl Fn(u32) -> f32,
    ) -> (
        Project,
        TrackId,
        wavelyne_project::ClipId,
        std::path::PathBuf,
    ) {
        let path = std::env::temp_dir().join(format!(
            "wavelyne-playback-{name}-{}.wav",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        wav(&path, frames, sample);
        let mut project = Project::new(AuthorId::nil(), "Worker", 0);
        let track = Track::new(TrackKind::Audio, "Vox");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let source = AudioSource {
            id: AudioSourceId::new(),
            name: name.to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: u64::from(frames),
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        project
            .commit(ops::import_audio(source, id, 0, length, name), 2)
            .expect("commits")
            .expect("applies");
        let clip = project.clips_on(id)[0].id;
        (project, id, clip, path)
    }

    /// ⛔ **Everything the ring hands the callback, in order**, `frames` of it,
    /// left channel — read the way the callback reads, in blocks, never asking
    /// for more than is there. `position` says where the transport is after
    /// `consumed` frames.
    fn heard_with(
        worker: &mut Playback,
        project: &Project,
        bank: &PlayerBank,
        slot: usize,
        frames: usize,
        position: impl Fn(usize) -> u64,
    ) -> Vec<f32> {
        const BLOCK: usize = 480;
        let mut out: Vec<f32> = Vec::with_capacity(frames);
        let mut block = vec![0.0_f32; BLOCK * PLAYER_CHANNELS];
        let mut passes = 0;
        while out.len() < frames {
            let wanted = worker.plan(project, bank, position(out.len()));
            worker.render(&wanted, bank);
            let Some(ring) = bank.ring(slot) else {
                panic!("the slot has no ring");
            };
            while ring.len() >= block.len() && out.len() < frames {
                ring.pop(&mut block);
                out.extend(block.chunks(PLAYER_CHANNELS).map(|frame| frame[0]));
            }
            passes += 1;
            assert!(passes < 20_000, "the worker stopped making progress");
        }
        out.truncate(frames);
        out
    }

    /// [`heard_with`] for a transport that simply rolls.
    fn heard(
        worker: &mut Playback,
        project: &Project,
        bank: &PlayerBank,
        slot: usize,
        frames: usize,
    ) -> Vec<f32> {
        heard_with(worker, project, bank, slot, frames, |consumed| {
            consumed as u64
        })
    }

    /// ⛔⛔ **CR3 — A REPITCHED READ CARRIES ITS FRACTION ACROSS THE CHUNK.**
    ///
    /// ▶ Every chunk re-derived its read head as `(into_clip * rate) as u64`,
    /// throwing away the fractional frame — so at 1.37 the waveform jumped by up
    /// to a frame at every 4 096-frame seam: a periodic phase step, heard as a
    /// click about every 85 ms on anything sustained. ⚠ A sine, not a ramp: a
    /// phase step in a sine is exactly the discontinuity the ear hears.
    #[test]
    fn a_repitched_sine_stays_continuous_across_chunk_seams() {
        const RATE: f64 = 1.37;
        let hz = 440.0_f64;
        let sine = |frame: u32| {
            #[allow(clippy::cast_possible_truncation)]
            let value =
                (0.5 * (std::f64::consts::TAU * hz * f64::from(frame) / 48_000.0).sin()) as f32;
            value
        };
        let (mut project, track, clip, path) = placed("repitch-sine", 144_000, 1_920, sine);
        let marks = vec![
            wavelyne_project::clip::WarpMarker {
                source_frame: 0,
                tick: 0,
            },
            wavelyne_project::clip::WarpMarker {
                source_frame: 65_760,
                tick: 1_920,
            },
        ];
        for (at, change) in [
            ops::AudioClipEdit::Stretch(StretchMode::Repitch),
            ops::AudioClipEdit::WarpMarkers(marks),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(gesture) = ops::edit_audio_clip(&project, clip, change) else {
                panic!("the fixture's edit was refused");
            };
            project
                .commit(gesture, 10 + at as i64)
                .expect("commits")
                .expect("applies");
        }
        let mut worker = Playback::new(48_000);
        assert!(
            (worker.rate_of(&project, project.clip(clip).expect("clip")) - RATE).abs() < 1e-9,
            "the fixture is not at 1.37"
        );
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let out = heard(&mut worker, &project, &bank, slot, 20_000);

        // ⚠ Past the kernel's lead-in at the very start of the file.
        let mut worst = (0_usize, 0.0_f64);
        for (frame, got) in out.iter().enumerate().skip(256) {
            #[allow(clippy::cast_precision_loss)]
            let expected =
                0.5 * (std::f64::consts::TAU * hz * frame as f64 * RATE / 48_000.0).sin();
            let error = (f64::from(*got) - expected).abs();
            if error > worst.1 {
                worst = (frame, error);
            }
        }
        assert!(
            worst.1 < 4e-3,
            "the repitched sine is {:.4} off at output frame {} — a phase step at a chunk seam",
            worst.1,
            worst.0
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔⛔ **CR7 — MUTING A DRUM LANE WHILE ITS NOTE RINGS STILL RELEASES IT.**
    ///
    /// ▶ A muted lane was skipped before BOTH the note-on and the note-off
    /// checks, so muting a lane after its on had been pushed dropped the off:
    /// a stuck voice until the transport stopped.
    #[test]
    fn muting_a_lane_while_its_note_sounds_still_releases_it() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Kit", 0);
        let mut track = Track::new(TrackKind::Midi, "Drums");
        // ⚠ A kit: its lanes speak only while it is one (R4-9).
        track.drum_kit = true;
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let lane = |muted: bool| wavelyne_project::track::DrumLane {
            pitch: 36,
            name: "Kick".to_owned(),
            muted,
            choke_group: None,
            soloed: false,
        };
        project
            .commit(ops::set_drum_lane(id, lane(false)), 2)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Beat", 7_680);
        let long = ops::note(AuthorId::nil(), 0, 3_840, 36, 100);
        source.notes.insert(long.id, long);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 3)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(id, source_id, 0, 7_680, "Beat"), 4)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        // The first beat: the on goes out.
        worker.plan_notes(&project, &notes, 0, 960 * PER);

        // ⛔ The producer mutes the lane while the note is still sounding.
        project
            .commit(ops::set_drum_lane(id, lane(true)), 5)
            .expect("commits")
            .expect("applies");
        for beat in 1..6_u64 {
            worker.plan_notes(&project, &notes, beat * 960 * PER, (beat + 1) * 960 * PER);
        }

        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let ring = notes.ring(slot).expect("has a ring");
        let mut events = [NoteEvent::off(0, 0); 16];
        let taken = ring.drain_until(u64::MAX, &mut events);
        let offs = events[..taken]
            .iter()
            .filter(|event| **event == NoteEvent::off(3_840 * PER, 36))
            .count();
        assert_eq!(
            offs,
            1,
            "the kick's note-off was dropped when its lane was muted — a stuck voice: {:?}",
            &events[..taken]
        );
    }

    /// ⛔⛔ **TASK-398C — A STEP'S OWN FINE PITCH AND PAN GO OUT ON ITS
    /// STRIKE.** The Pattern Rack's graph draws them and the owner asked for
    /// them HEARD (2026-11-02): the note-on carries them, so the instrument
    /// strikes the note with them. ⚠ A plain note is exactly what it always
    /// was, and a note its chance silences sends nothing.
    #[test]
    fn a_steps_own_pan_and_fine_pitch_go_out_on_its_strike() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Rack", 0);
        let track = Track::new(TrackKind::Midi, "Hats");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Beat", 7_680);
        let mut panned = ops::note(AuthorId::nil(), 0, 240, 42, 100);
        panned.pan = -100;
        panned.fine = 50;
        // ⚠ The negative control: a plain note sends nothing of its own.
        let plain = ops::note(AuthorId::nil(), 960, 240, 42, 100);
        // ⚠ Never plays: its expression is never sent either.
        let mut silenced = ops::note(AuthorId::nil(), 1_920, 240, 46, 100);
        silenced.pan = 100;
        silenced.fine = -25;
        silenced.chance = 0;
        // ⚠ Pan alone: the fine pitch in tune is not sent.
        let mut placed = ops::note(AuthorId::nil(), 2_880, 240, 38, 100);
        placed.pan = 30;
        for note in [panned, plain, silenced, placed] {
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(id, source_id, 0, 7_680, "Beat"), 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(&project, &notes, 0, 3_840 * PER);

        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let ring = notes.ring(slot).expect("has a ring");
        let mut events = [NoteEvent::off(0, 0); 32];
        let taken = ring.drain_until(u64::MAX, &mut events);
        assert_eq!(
            &events[..taken],
            &[
                NoteEvent::on_with(0, 42, 100, -100, 50),
                NoteEvent::off(240 * PER, 42),
                NoteEvent::on(960 * PER, 42, 100),
                NoteEvent::off(1_200 * PER, 42),
                NoteEvent::on_with(2_880 * PER, 38, 100, 30, 0),
                NoteEvent::off(3_120 * PER, 38),
            ],
            "⛔ a step's own pan and fine pitch did not go out on its strike"
        );
    }

    /// ⛔⛔ **STEP 4 — THE WORKER PLAYS EACH NOTE UNDER THE TAG ITS SHEET GIVES IT** (the
    /// owner's "Follow the played notes", 2026-12-06; Avid US 7,790,975 B2): the Sheets reader
    /// finds the note the engine is playing by that tag alone, so the two must be one — and one
    /// note placed twice is two notes of the song.
    #[test]
    fn the_worker_plays_each_note_under_the_tag_its_sheet_gives_it() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Tags", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Bar", 3_840);
        let note = ops::note(AuthorId::nil(), 0, 960, 60, 90);
        source.notes.insert(note.id, note);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        for (at, version) in [(0, 3), (3_840, 4)] {
            project
                .commit(ops::place_pattern(id, source_id, at, 3_840, "Bar"), version)
                .expect("commits")
                .expect("applies");
        }

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(&project, &notes, 0, 7_680 * PER);
        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let mut events = [NoteEvent::off(0, 0); 16];
        let taken = notes
            .ring(slot)
            .expect("has a ring")
            .drain_until(u64::MAX, &mut events);
        let played: Vec<(u64, u64)> = events[..taken]
            .iter()
            .filter(|event| matches!(event.message, wavelyne_audio::midi::Message::NoteOn { .. }))
            .map(|event| (event.at_subtick / PER, event.tag))
            .collect();
        let track = project.track(id).expect("the track");
        let sheet: Vec<(u64, u64)> = crate::score::tags_on(&project, track, &(0..=127))
            .into_iter()
            .map(|(on, _, tag)| (on, tag))
            .collect();
        assert_eq!(played.len(), 2, "{played:?}");
        assert_eq!(
            played, sheet,
            "the sheet's tags are the ones the worker plays"
        );
        assert_ne!(
            played[0].1, played[1].1,
            "one note placed twice is two notes"
        );
        assert!(played
            .iter()
            .all(|&(_, tag)| tag != wavelyne_audio::notes::NO_TAG));
    }

    /// ⛔⛔ **TASK-400B — ON ONE SUBTICK THE RELEASES GO OUT FIRST, AND A CHORD
    /// IS STRUCK FROM ITS LOWEST NOTE UP, WHATEVER ORDER ITS NOTES' IDS FALL
    /// IN.** ▶ Found by `tests/a_midi_master_song_drag_sounds_the_same_here.rs`
    /// on Song Mode's commonest shape, a chord held for a bar and played again.
    /// A pattern holds its notes by id, the ids are random, and the events of
    /// one subtick went out in id order: so the second bar's strike could go
    /// before the first bar's release, which then let the new strike go at
    /// once; and a chord reached the instrument's voices in another order from
    /// one drop to the next, so a patch with its own randomness per voice
    /// played another chord than MIDI Master renders. ⚠ MIDI Master's writer
    /// and renderers put the releases first and strike from the lowest note up.
    #[test]
    fn on_one_subtick_releases_go_first_and_a_chord_strikes_from_the_bottom() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Chords", 0);
        let track = Track::new(TrackKind::Midi, "Pad");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Bars", 7_680);
        // ⚠ The notes are walked in id order, so the ids go out in the order
        // that failed: the second bar's chord before the first's, each from
        // its top note down.
        let mut walked = Vec::new();
        for start in [3_840, 0] {
            for pitch in [67, 64, 60] {
                walked.push(ops::note(AuthorId::nil(), start, 3_840, pitch, 90));
            }
        }
        let mut ids: Vec<_> = walked.iter().map(|note| note.id).collect();
        ids.sort();
        for (note, id) in walked.iter_mut().zip(ids) {
            note.id = id;
        }
        for note in walked {
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(id, source_id, 0, 7_680, "Bars"), 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(&project, &notes, 0, 7_680 * PER);

        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let ring = notes.ring(slot).expect("has a ring");
        let mut events = [NoteEvent::off(0, 0); 32];
        let taken = ring.drain_until(u64::MAX, &mut events);
        let bar = 3_840 * PER;
        assert_eq!(
            &events[..taken],
            &[
                NoteEvent::on(0, 60, 90),
                NoteEvent::on(0, 64, 90),
                NoteEvent::on(0, 67, 90),
                NoteEvent::off(bar, 60),
                NoteEvent::off(bar, 64),
                NoteEvent::off(bar, 67),
                NoteEvent::on(bar, 60, 90),
                NoteEvent::on(bar, 64, 90),
                NoteEvent::on(bar, 67, 90),
            ],
            "⛔ a subtick's releases and strikes went out in the order their ids fell in"
        );
    }

    /// ⛔⛔ **F2-8 — TURNING THE DRUM VIEW OFF UNDER A MAPPED NOTE RELEASES
    /// THE PITCH IT STRUCK.** ▶ The map applies only while the track is a kit
    /// (R4-9), so a long note struck at its MAPPED pitch had its off sent at
    /// the RAW one once the view went off — the mapped pitch hung on a hosted
    /// drum plugin until the transport stopped. The same for a map changed or
    /// taken away under it.
    #[test]
    fn turning_the_drum_view_off_under_a_mapped_note_releases_it() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        for change in ["the view off", "the map away"] {
            let mut project = Project::new(AuthorId::nil(), "Kit", 0);
            let mut track = Track::new(TrackKind::Midi, "Drums");
            track.drum_kit = true;
            let id = track.id;
            project
                .commit(ops::add_track(track), 1)
                .expect("commits")
                .expect("applies");
            // ⚠ Toontrack's 22 plays as the closed hat, 42.
            let map = wavelyne_project::track::DrumMap {
                preset: wavelyne_project::track::DrumMapPreset::Toontrack,
                rows: Vec::new(),
            };
            project
                .commit(ops::set_drum_map(id, Some(map)), 2)
                .expect("commits")
                .expect("applies");
            let mut source = wavelyne_project::source::MidiSource::empty("Beat", 7_680);
            let long = ops::note(AuthorId::nil(), 0, 3_840, 22, 100);
            source.notes.insert(long.id, long);
            let source_id = source.id;
            project
                .commit(ops::add_midi_source(source), 3)
                .expect("commits")
                .expect("applies");
            project
                .commit(ops::place_pattern(id, source_id, 0, 7_680, "Beat"), 4)
                .expect("commits")
                .expect("applies");

            let mut worker = Playback::new(48_000);
            worker.reproject(&project);
            let notes = NoteBank::new(worker.slots_needed());
            worker.seek_notes(&notes, 0);
            worker.plan_notes(&project, &notes, 0, 960 * PER);
            let slot = worker.slot_of(id).expect("has a slot") as usize;
            let ring = notes.ring(slot).expect("has a ring");
            let mut events = [NoteEvent::off(0, 0); 16];
            // The audio thread plays the first beat: the mapped strike sounds.
            let taken = ring.drain_until(960 * PER, &mut events);
            assert!(
                events[..taken].contains(&NoteEvent::on(0, 42, 100)),
                "the mapped strike did not sound: {:?}",
                &events[..taken]
            );
            assert!(ring.is_down(42));

            let gesture = if change == "the view off" {
                ops::set_drum_kit(id, false)
            } else {
                ops::set_drum_map(id, None)
            };
            project
                .commit(gesture, 5)
                .expect("commits")
                .expect("applies");
            for beat in 1..6_u64 {
                worker.plan_notes(&project, &notes, beat * 960 * PER, (beat + 1) * 960 * PER);
            }
            let taken = ring.drain_until(u64::MAX, &mut events);
            assert!(
                !ring.is_down(42),
                "⛔ {change} under a mapped note left its pitch hanging: {:?}",
                &events[..taken]
            );
        }
    }

    /// The OFFs of `pitch` a ring was pushed, in ticks — everything the
    /// worker put in it, drained at once.
    fn offs_of(notes: &NoteBank, slot: usize, pitch: u8) -> Vec<u64> {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let ring = notes.ring(slot).expect("has a ring");
        let mut events = [NoteEvent::off(0, 0); 64];
        let taken = ring.drain_until(u64::MAX, &mut events);
        events[..taken]
            .iter()
            .filter(|event| **event == NoteEvent::off(event.at_subtick, pitch))
            .map(|event| event.at_subtick / PER)
            .collect()
    }

    /// ⛔⛔ **R6A-2 — A NOTE STILL PLACED IS NOT RELEASED FOR ANOTHER NOTE OF
    /// ITS PITCH.** ▶ R5B-2 releases a sounding note an edit took away, and it
    /// releases by PITCH: A held from bar 1 for two bars, B on the same key at
    /// beat 2, and deleting B sent an OFF at the next window that cut A — which
    /// was still placed, and before round five rang to its own end.
    #[test]
    fn deleting_one_of_two_notes_on_a_key_does_not_cut_the_one_still_placed() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Same key", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Part", 7_680);
        let a = ops::note(AuthorId::nil(), 0, 7_680, 60, 100);
        let b = ops::note(AuthorId::nil(), 960, 1_920, 60, 100);
        let b_id = b.id;
        source.notes.insert(a.id, a);
        source.notes.insert(b.id, b);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(id, source_id, 0, 7_680, "Part"), 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        // A's ON, then B's: both sounding, neither OFF pushed.
        worker.plan_notes(&project, &notes, 0, 960 * PER);
        worker.plan_notes(&project, &notes, 960 * PER, 1_920 * PER);

        project
            .commit(ops::remove_notes(source_id, &[b_id]), 4)
            .expect("commits")
            .expect("applies");
        worker.reproject(&project);
        for beat in 2..9_u64 {
            worker.plan_notes(&project, &notes, beat * 960 * PER, (beat + 1) * 960 * PER);
        }

        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let offs = offs_of(&notes, slot, 60);
        assert_eq!(
            offs,
            vec![7_680],
            "⛔⛔ A — still placed, to tick 7 680 — was released at ticks {offs:?}: the OFF for \
             the deleted B cut the key A holds"
        );
    }

    /// ⛔⛔ **R6A-2 — *MAKE UNIQUE* UNDER A SOUNDING NOTE DOES NOT CUT IT.** ▶
    /// The fork mints a new part and new note ids, so R5B-2's recheck — which
    /// matched a held note by its part and its id — found the note gone and
    /// released it, though the same note still played at the same place. The
    /// copies (`transform`, the editor's, `clipconvert`) are the same shape.
    #[test]
    fn make_unique_under_a_sounding_note_does_not_cut_it() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Unique", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Part", 7_680);
        let a = ops::note(AuthorId::nil(), 0, 7_680, 60, 100);
        source.notes.insert(a.id, a);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        let placed = ops::place_pattern(id, source_id, 0, 7_680, "Part");
        let clip = placed
            .1
            .iter()
            .find_map(|edit| match edit.target {
                wavelyne_project::op::Target::Clip { id } => Some(id),
                _ => None,
            })
            .expect("a clip");
        project
            .commit(placed, 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(&project, &notes, 0, 960 * PER);

        let unique = ops::make_clip_unique(&project, clip).expect("a MIDI clip");
        project
            .commit(unique, 4)
            .expect("commits")
            .expect("applies");
        worker.reproject(&project);
        for beat in 1..9_u64 {
            worker.plan_notes(&project, &notes, beat * 960 * PER, (beat + 1) * 960 * PER);
        }

        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let offs = offs_of(&notes, slot, 60);
        assert_eq!(
            offs,
            vec![7_680],
            "⛔⛔ the note — unchanged, still placed to tick 7 680 — was released at ticks \
             {offs:?} after Make unique"
        );
    }

    /// ⛔⛔ **R4-9 — A KIT'S LANES SPEAK ONLY WHILE THE TRACK IS A KIT.** ▶ A
    /// lane soloed in the drum view kept every other pitch silent after the
    /// view was turned off — a roll of notes that played nothing, with nothing
    /// on screen to say why. What you see is what you hear.
    #[test]
    fn a_lane_solo_is_heard_only_while_the_track_is_a_kit() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let mut project = Project::new(AuthorId::nil(), "Kit", 0);
        let mut track = Track::new(TrackKind::Midi, "Drums");
        track.drum_kit = true;
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let kick = wavelyne_project::track::DrumLane {
            pitch: 36,
            name: "Kick".to_owned(),
            muted: false,
            choke_group: None,
            soloed: true,
        };
        project
            .commit(ops::set_drum_lane(id, kick), 2)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Beat", 7_680);
        for pitch in [36, 38] {
            let note = ops::note(AuthorId::nil(), 0, 240, pitch, 100);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 3)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(id, source_id, 0, 7_680, "Beat"), 4)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::set_drum_kit(id, false), 5)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let notes = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&notes, 0);
        worker.plan_notes(&project, &notes, 0, 960 * PER);
        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let ring = notes.ring(slot).expect("has a ring");
        let mut events = [NoteEvent::off(0, 0); 16];
        let taken = ring.drain_until(u64::MAX, &mut events);
        let mut struck: Vec<u8> = events[..taken]
            .iter()
            .filter_map(|event| match event.message {
                wavelyne_audio::midi::Message::NoteOn { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        struck.sort_unstable();
        assert_eq!(
            struck,
            [36, 38],
            "⛔ a lane soloed in a drum view that is off still silences the snare"
        );
    }

    /// ⛔⛔ **CRAPP8 — A LOCATE MOVES THE AUDIO, HOWEVER SHORT THE JUMP.**
    ///
    /// ▶ The worker only re-read its rings when the playhead drifted more than
    /// half a second from its own cursor, so a click on the ruler a quarter of a
    /// second away kept playing the audio it had buffered — early against the
    /// notes by the length of the jump.
    #[test]
    fn a_short_locate_still_moves_the_audio() {
        let (project, track, _, path) = placed("locate", 48_000, 1_920, |frame| {
            #[allow(clippy::cast_precision_loss)]
            let value = frame as f32 / 48_000.0;
            value
        });
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        for _ in 0..2 {
            let wanted = worker.plan(&project, &bank, 0);
            worker.render(&wanted, &bank);
        }

        // A quarter of a second on — well inside the old tolerance.
        let to = 12_000_u64;
        worker.follow(
            &project,
            &bank,
            None,
            &Playhead {
                frame: to,
                subtick: 0,
                jumps: 1,
                looping: None,
                laps: 0,
                clocks: Vec::new(),
            },
        );
        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let out = heard_with(&mut worker, &project, &bank, slot, 64, |consumed| {
            to + consumed as u64
        });
        assert!(
            (out[0] - 0.25).abs() < 1e-4,
            "after a locate to 0.25 s the audio played {} s in",
            out[0]
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔⛔ **CRPA11 — AFTER THE LOOP END, THE LOOP START.**
    ///
    /// ▶ The worker ignored the loop: it read straight on past the loop end,
    /// so the callback played material after the brace until the worker saw the
    /// wrap, seeked, and restarted 10–40 ms late on every repeat.
    #[test]
    fn a_looping_transport_hears_the_loop_start_after_the_loop_end() {
        let (project, track, _, path) = placed("loop", 48_000, 1_920, |frame| {
            #[allow(clippy::cast_precision_loss)]
            let value = frame as f32 / 48_000.0;
            value
        });
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        // ⚠ A half-second loop — 24 000 frames at 120 BPM.
        worker.follow(
            &project,
            &bank,
            None,
            &Playhead {
                looping: Some((0, 960)),
                ..Playhead::default()
            },
        );
        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let out = heard_with(
            &mut worker,
            &project,
            &bank,
            slot,
            24_000 + 64,
            |consumed| (consumed % 24_000) as u64,
        );
        for (at, got) in out[24_000..].iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = at as f32 / 48_000.0;
            assert!(
                (got - expected).abs() < 1e-4,
                "{at} frames after the loop end the ring played {got} s into the file, not the loop start"
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    /// ⚠ The real callback and the real worker, around one MIDI track — see
    /// the two R1 loop tests below.
    struct LoopRig {
        project: Project,
        worker: Playback,
        players: std::sync::Arc<PlayerBank>,
        notes: std::sync::Arc<NoteBank>,
        slot: usize,
        audio: wavelyne_audio::schedule::AudioSide<wavelyne_audio::graph::RenderPlan>,
        timing: wavelyne_audio::schedule::AudioSide<wavelyne_audio::transport::Timing>,
        _plans: wavelyne_audio::schedule::Scheduler<wavelyne_audio::graph::RenderPlan>,
        _timings: wavelyne_audio::schedule::Scheduler<wavelyne_audio::transport::Timing>,
        transport: wavelyne_audio::transport::Transport,
        controls: wavelyne_audio::engine::Controls,
        meters: wavelyne_audio::meter::Meters,
        click: wavelyne_audio::click::Metronome,
    }

    impl LoopRig {
        /// A MIDI track playing `notes` (start tick, length, pitch) from a
        /// pattern `bars` bars long, the transport located to `at` ticks and
        /// rolling, with the loop `[0, 3 840)` ticks on.
        fn new(notes: &[(u64, u64, u8)], bars: u64, at: u64) -> Self {
            use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
            use wavelyne_audio::transport::{LoopRegion, Transport, SUBTICKS_PER_TICK};
            let mut project = Project::new(AuthorId::nil(), "Loop", 0);
            let track = Track::new(TrackKind::Midi, "Keys");
            let id = track.id;
            project
                .commit(ops::add_track(track), 1)
                .expect("commits")
                .expect("applies");
            let mut source = wavelyne_project::source::MidiSource::empty("Bars", 3_840 * bars);
            for &(start, length, pitch) in notes {
                let one = ops::note(AuthorId::nil(), start, length, pitch, 100);
                source.notes.insert(one.id, one);
            }
            let source_id = source.id;
            project
                .commit(ops::add_midi_source(source), 2)
                .expect("commits")
                .expect("applies");
            project
                .commit(
                    ops::place_pattern(id, source_id, 0, 3_840 * bars, "Bars"),
                    3,
                )
                .expect("commits")
                .expect("applies");

            let mut worker = Playback::new(48_000);
            worker.reproject(&project);
            let slot = worker.slot_of(id).expect("has a slot");
            let players = std::sync::Arc::new(PlayerBank::new(worker.slots_needed()));
            let bank = std::sync::Arc::new(NoteBank::new(worker.slots_needed()));
            let mut mixer = Mixer::new();
            let channel = mixer.add(ChannelKind::Track, "Keys");
            if let Some(strip) = mixer.get_mut(channel) {
                strip.notes = Some(slot);
            }
            let mut plan = mixer
                .to_graph(wavelyne_audio::graph::MAX_BLOCK_FRAMES, &mut NoVoices)
                .expect("the plan builds");
            plan.set_notes(std::sync::Arc::clone(&bank));
            let (plans, audio) = wavelyne_audio::schedule::channel();
            plans.publish(Box::new(plan));
            let (timings, timing) = wavelyne_audio::schedule::channel();
            let mut transport = Transport::new(48_000);
            assert!(transport.set_loop(Some(LoopRegion {
                start: 0,
                end: 3_840,
                enabled: true,
            })));
            let controls = wavelyne_audio::engine::Controls::default();
            controls.locate(at * SUBTICKS_PER_TICK);
            controls.play();
            Self {
                project,
                worker,
                players,
                notes: bank,
                slot: slot as usize,
                audio,
                timing,
                _plans: plans,
                _timings: timings,
                transport,
                controls,
                meters: wavelyne_audio::meter::Meters::new(4),
                click: wavelyne_audio::click::Metronome::new(),
            }
        }

        /// One 480-frame block of the callback, then the worker's pass, as
        /// `main.rs` runs it.
        fn step(&mut self) {
            use wavelyne_audio::engine::{render_block, Block};
            const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
            let mut output = [0.0_f32; 480 * 2];
            render_block(
                &mut self.audio,
                &mut self.timing,
                &mut self.transport,
                &self.controls,
                &self.meters,
                &wavelyne_audio::taps::Taps::none(),
                Block {
                    input: &[],
                    input_channels: 0,
                    output: &mut output,
                    output_channels: 2,
                },
                None,
                &mut self.click,
            );
            let players = std::sync::Arc::clone(&self.players);
            let (seen, clocks) = self.controls.observe(|| players.clocks());
            let frame = frame_of_subtick(&self.project, seen.position, 48_000);
            self.worker.follow(
                &self.project,
                &self.players,
                Some(&self.notes),
                &Playhead {
                    frame,
                    subtick: seen.position,
                    jumps: seen.jumps,
                    looping: seen.looping,
                    laps: seen.laps,
                    clocks,
                },
            );
            self.worker.plan_notes(
                &self.project,
                &self.notes,
                seen.position,
                seen.position + 960 * PER,
            );
        }

        /// Runs `blocks` blocks, counting how many times each of `pitches`
        /// went down.
        fn strikes(&mut self, blocks: usize, pitches: &[u8]) -> Vec<usize> {
            let mut struck = vec![0_usize; pitches.len()];
            let mut down = vec![false; pitches.len()];
            for _ in 0..blocks {
                self.step();
                let ring = self.notes.ring(self.slot).expect("has a ring");
                for (at, pitch) in pitches.iter().enumerate() {
                    let now = ring.is_down(*pitch);
                    if now && !down[at] {
                        struck[at] += 1;
                    }
                    down[at] = now;
                }
            }
            struck
        }
    }

    /// ⛔⛔ **R1 (review item 1) — A LOOP'S FIRST NOTE PLAYS ON EVERY PASS.**
    ///
    /// ▶ `plan_notes` knew nothing of the loop. It pushed a beat past the loop
    /// end in straight timeline, so after the wrap the ring's head was an event
    /// the playhead would never reach and nothing drained; the worker's next
    /// pass then saw the playhead go backwards, called it a seek, and re-pushed
    /// from wherever the playhead had got to — skipping everything between the
    /// loop start and there. The note ON the loop start was lost on every
    /// repeat after the first. Audio clips were fine; only MIDI.
    ///
    /// ⚠ Driven the way the product runs it: the real callback
    /// (`engine::render_block`, with a real `Transport` wrapping a real loop)
    /// and the worker's own pass after every block, fed from `observe`.
    #[test]
    fn a_looping_transport_plays_the_note_on_the_loop_start_on_every_pass() {
        // One bar: a C on the downbeat — the loop start — and an E on beat 3;
        // the loop entered a sixteenth before its end.
        let mut rig = LoopRig::new(&[(0, 480, 60), (1_920, 480, 64)], 1, 3_600);
        // 240 000 frames: the last sixteenth of pass 1, passes 2 and 3 whole,
        // and 42 000 frames of pass 4 — so the C (the downbeat) is owed on
        // passes 2, 3 and 4, and the E (beat 3, 48 000 frames in) on 2 and 3.
        let struck = rig.strikes(500, &[60, 64]);
        assert_eq!(
            struck[0], 3,
            "⛔ the note on the loop start was struck {} times in three repeats — dropped at the wrap",
            struck[0]
        );
        assert_eq!(
            struck[1], 2,
            "the note mid-loop was struck {} times",
            struck[1]
        );
        let ring = rig.notes.ring(rig.slot).expect("has a ring");
        assert!(
            ring.sounding() <= 1,
            "notes were left sounding: {}",
            ring.sounding()
        );
    }

    /// ⛔⛔ **R1 — A LOOP SWITCHED OFF AFTER ITS NEXT PASS WAS PUSHED PLAYS
    /// STRAIGHT ON.**
    ///
    /// ⚠ The next pass's notes wait in the ring for a wrap. Switch the loop off
    /// before it comes and that wrap never does — the ring's head would be a
    /// pass the transport never reaches, and every note behind it would wait
    /// for ever. The worker abandons them when the loop changes under them.
    #[test]
    fn a_loop_switched_off_after_its_next_pass_was_pushed_plays_straight_on() {
        // Two bars: a C on bar 1's downbeat and a G on bar 2's; bar 1 loops.
        let mut rig = LoopRig::new(&[(0, 480, 60), (3_840, 480, 67)], 2, 3_600);
        // Six blocks: still inside the loop, with its next pass pushed.
        let _ = rig.strikes(6, &[]);
        assert_eq!(rig.controls.laps(), 0, "the fixture wrapped already");
        rig.transport.set_loop(None);
        // On past the old loop's end and through bar 2's downbeat.
        let struck = rig.strikes(40, &[60, 67]);
        assert_eq!(
            struck,
            vec![0, 1],
            "⛔ with the loop switched off, bar 2's downbeat did not play (or bar 1's did)"
        );
    }

    /// ⛔⛔ **CRPA11 — AND IT WRAPS WHERE THE TRANSPORT WRAPS, EVERY TIME.**
    ///
    /// ⚠ A loop is rarely a whole number of frames. The transport carries the
    /// fraction; a worker that wrapped on whole frames would drift half a frame
    /// a pass here, and be ten frames out after twenty repeats.
    #[test]
    fn the_worker_wraps_where_the_transport_wraps_without_drifting() {
        use wavelyne_audio::transport::{LoopRegion, TempoMap, Transport, SUBTICKS_PER_TICK};
        let (mut project, track, _, path) = placed("loop-fraction", 96_000, 7_680, |frame| {
            #[allow(clippy::cast_precision_loss)]
            let value = frame as f32 / 96_000.0;
            value
        });
        // ⚠ Ten ticks at 96 BPM is 312.5 frames.
        project
            .commit(ops::set_tempo(96.0), 3)
            .expect("commits")
            .expect("applies");

        let mut transport = Transport::new(48_000);
        transport.set_tempo(TempoMap::new(96.0));
        assert!(transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 10,
            enabled: true,
        })));
        transport.play();
        // Where the transport wraps, in output frames.
        //
        // ⚠ **A wrap is a span that starts BEHIND where the one before it would
        // have reached**, not one that starts behind the one before's START.
        // This compared starts at first, and the very first wrap lands half a
        // frame past the loop start — AFTER a first span that began at the loop
        // start — so the transport's first wrap was never counted and every
        // comparison was one wrap out.
        let per_frame = transport.tempo().subticks_per_sample(0, 48_000);
        let mut wraps: Vec<usize> = Vec::new();
        let mut played = 0_usize;
        let mut reached: Option<f64> = None;
        while wraps.len() < 24 {
            let timeline = transport.advance(480);
            for span in timeline.spans() {
                // ⚠ Across blocks as well as inside one: a wrap can land on the
                // first frame of a block.
                #[allow(clippy::cast_precision_loss)]
                let start = span.start_subtick as f64;
                if reached.is_some_and(|continued| start < continued - per_frame / 2.0) {
                    wraps.push(played + span.start_frame);
                }
                #[allow(clippy::cast_precision_loss)]
                let frames = span.frames as f64;
                reached = Some(start + frames * per_frame);
            }
            played += 480;
        }

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        worker.follow(
            &project,
            &bank,
            None,
            &Playhead {
                looping: Some((0, 10)),
                ..Playhead::default()
            },
        );
        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let length = 312.5_f64;
        let out = heard_with(&mut worker, &project, &bank, slot, played, |consumed| {
            // ⚠ The published playhead, looped the way the transport loops it.
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let at = (consumed as f64 % length) as u64;
            let _ = SUBTICKS_PER_TICK;
            at
        });
        // Where the ring's material restarts.
        let restarts: Vec<usize> = (1..out.len())
            .filter(|&at| out[at] + 1e-6 < out[at - 1])
            .collect();
        assert!(
            restarts.len() >= wraps.len(),
            "the ring restarted {} times where the transport wrapped {}",
            restarts.len(),
            wraps.len()
        );
        for (index, (ring, transport)) in restarts.iter().zip(wraps.iter()).enumerate() {
            assert!(
                ring.abs_diff(*transport) <= 1,
                "wrap {index}: the ring restarted at frame {ring} and the transport at {transport}"
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔⛔ **CRAPP14 — A REVERSED CLIP RUNNING PAST ITS FILE IS SILENCE, THEN
    /// THE FILE BACKWARDS.**
    ///
    /// ▶ The short read at the end of the file was reversed into the HEAD of
    /// the pass rather than its tail, and the next pass re-read the same frames:
    /// the end of the file played, then played again — a stutter.
    #[test]
    fn a_reversed_clip_past_its_file_is_silent_then_plays_backwards() {
        // A 10 000-frame ramp under a 12 000-frame clip (480 ticks at 120 BPM).
        let (mut project, track, clip, path) = placed("reverse-short", 10_000, 480, |frame| {
            #[allow(clippy::cast_precision_loss)]
            let value = (frame + 1) as f32 / 10_000.0;
            value
        });
        let Some(gesture) =
            ops::edit_audio_clip(&project, clip, ops::AudioClipEdit::Reversed(true))
        else {
            panic!("the reverse was refused");
        };
        project
            .commit(gesture, 5)
            .expect("commits")
            .expect("applies");
        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let slot = worker.slot_of(track).expect("has a slot") as usize;
        let out = heard(&mut worker, &project, &bank, slot, 12_000);
        assert!(
            out[..2_000].iter().all(|sample| sample.abs() < 1e-6),
            "the frames before the file's end were not silence: {:?}",
            &out[..4]
        );
        for (at, got) in out[2_000..].iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = (10_000 - at) as f32 / 10_000.0;
            assert!(
                (got - expected).abs() < 1e-5,
                "output frame {} played {got} where the file backwards holds {expected}",
                2_000 + at
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ **CRAPP16 — A FADE-OUT IS AS LONG AS THE TIME IT COVERS.** It was
    /// converted at the clip's START, so across a tempo change the fade the
    /// producer drew over the last beat came out the length of the first.
    #[test]
    fn a_fade_out_is_measured_over_the_ticks_it_covers() {
        let (mut project, _, clip, path) = placed("fade-tempo", 96_000, 1_920, |_| 0.5);
        project
            .commit(
                ops::set_tempo_map(vec![
                    wavelyne_project::project::TempoMark {
                        tick: 0,
                        bpm: 120.0,
                        curve: wavelyne_project::project::TempoCurve::Instant,
                    },
                    wavelyne_project::project::TempoMark {
                        tick: 960,
                        bpm: 60.0,
                        curve: wavelyne_project::project::TempoCurve::Instant,
                    },
                ]),
                5,
            )
            .expect("commits")
            .expect("applies");
        let fade = wavelyne_project::clip::Fade {
            length_ticks: 960,
            curve: wavelyne_project::clip::FadeCurve::default(),
        };
        let Some(gesture) = ops::set_clip_fades(
            &project,
            clip,
            wavelyne_project::clip::Fade {
                length_ticks: 0,
                ..fade
            },
            fade,
        ) else {
            panic!("the fades were refused");
        };
        project
            .commit(gesture, 6)
            .expect("commits")
            .expect("applies");
        let worker = Playback::new(48_000);
        let Some(held) = project.clip(clip) else {
            panic!("the clip is gone");
        };
        let piece = worker.piece_of(&project, held, 0).expect("a piece");
        // The last beat is at 60 BPM: one second.
        assert_eq!(
            piece.fade_out_frames, 48_000,
            "the fade-out over the last beat was measured at the first beat's tempo"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⛔ **A slot handed to a new track does not play the old one's leftovers.**
    ///
    /// ⚠ Slots are reused — `reproject` mints `max + 1` — so deleting the
    /// highest track and adding another gave the new one a ring still holding up
    /// to 680 ms of the deleted track's audio, which played first, on the new
    /// track's strip, and made the new track that late.
    #[test]
    fn a_reused_slot_does_not_play_the_old_tracks_leftovers() {
        let (mut project, first, _, path) = placed("slot-a", 48_000, 1_920, |_| 0.25);
        // A second track, whose stream gets the second slot.
        let second = Track::new(TrackKind::Audio, "Gone");
        let second_id = second.id;
        project
            .commit(ops::add_track(second), 3)
            .expect("commits")
            .expect("applies");
        let source = |value_path: &std::path::Path| AudioSource {
            id: AudioSourceId::new(),
            name: "leftover".to_owned(),
            path: Some(value_path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 48_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        let gone_path = std::env::temp_dir().join(format!(
            "wavelyne-playback-slot-b-{}.wav",
            std::process::id()
        ));
        wav(&gone_path, 48_000, |_| 0.75);
        project
            .commit(
                ops::import_audio(source(&gone_path), second_id, 0, 1_920, "gone"),
                4,
            )
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        let wanted = worker.plan(&project, &bank, 0);
        worker.render(&wanted, &bank);
        let reused = worker.slot_of(second_id).expect("has a slot");

        // The second track goes, and a new one arrives in its slot.
        let remove = ops::remove_track(&project, second_id);
        project
            .commit(remove, 5)
            .expect("commits")
            .expect("applies");
        worker.reproject(&project);
        let fresh = Track::new(TrackKind::Audio, "New");
        let fresh_id = fresh.id;
        project
            .commit(ops::add_track(fresh), 6)
            .expect("commits")
            .expect("applies");
        let fresh_path = std::env::temp_dir().join(format!(
            "wavelyne-playback-slot-c-{}.wav",
            std::process::id()
        ));
        wav(&fresh_path, 48_000, |_| 0.5);
        project
            .commit(
                ops::import_audio(source(&fresh_path), fresh_id, 0, 1_920, "fresh"),
                7,
            )
            .expect("commits")
            .expect("applies");
        worker.reproject(&project);
        assert_eq!(
            worker.slot_of(fresh_id),
            Some(reused),
            "the fixture expects the slot reused"
        );
        let _ = first;

        let out = heard(&mut worker, &project, &bank, reused as usize, 64);
        assert!(
            (out[0] - 0.5).abs() < 1e-4,
            "the new track's slot played {} — the deleted track's leftovers",
            out[0]
        );
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&gone_path);
        let _ = std::fs::remove_file(&fresh_path);
    }

    /// ⚠ **The bound is not decoration.** `read_resampled` asks for
    /// `run * rate` source frames in one pass, so an unclamped ratio -- which a
    /// warp mark dragged beside its neighbour produces -- is an unbounded read
    /// on the worker.
    #[test]
    fn the_repitch_range_is_two_octaves_either_way() {
        assert!((*REPITCH_RANGE.start() - 0.25).abs() < f64::EPSILON);
        assert!((*REPITCH_RANGE.end() - 4.0).abs() < f64::EPSILON);
        // ⚠ A ratio outside it clamps rather than reaching the read.
        assert!((100.0_f64).clamp(*REPITCH_RANGE.start(), *REPITCH_RANGE.end()) <= 4.0);
        assert!((0.0001_f64).clamp(*REPITCH_RANGE.start(), *REPITCH_RANGE.end()) >= 0.25);
    }

    /// ⛔ **CRAPP8 — THE PLAYHEAD'S FRAME KEEPS ITS SUB-TICK FRACTION.** The
    /// worker used to divide the published subticks down to whole ticks before
    /// converting, so it placed the playhead up to a tick — 25 frames at 120 BPM
    /// — early, and a stamped seek to it landed that early.
    #[test]
    fn the_playhead_frame_keeps_the_fraction_of_a_tick() {
        const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
        let project = Project::new(AuthorId::nil(), "Fraction", 0);
        // At 120 BPM a tick is 25 frames; three-quarters of the way through
        // tick 960 is frame 24 000 + 18.75.
        assert_eq!(
            frame_of_subtick(&project, 960 * PER + PER * 3 / 4, 48_000),
            24_018
        );
        assert_eq!(frame_of_subtick(&project, 960 * PER, 48_000), 24_000);
    }
}

/// ⛔⛔ **TASK-437T — A NOTE'S SLIDE, GLIDE, MODS AND RELEASE ARE PLAYED.** The scheduler's half
/// of FL Studio's piano roll's note properties, heard on the track's wheels.
#[cfg(test)]
mod expression_plays {
    use super::*;
    use wavelyne_audio::midi::Message;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AuthorId};

    const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;

    /// A part of `notes` placed at bar one on a MIDI track; its events over the bar, planned
    /// in one window or a beat at a time.
    fn played(notes: Vec<wavelyne_project::source::Note>, by_beat: bool) -> Vec<NoteEvent> {
        played_on(None, notes, by_beat)
    }

    /// The same, on a track whose instrument is the stock device `instrument`.
    fn played_on(
        instrument: Option<&str>,
        notes: Vec<wavelyne_project::source::Note>,
        by_beat: bool,
    ) -> Vec<NoteEvent> {
        let mut project = Project::new(AuthorId::nil(), "Slides", 0);
        let mut track = Track::new(TrackKind::Midi, "Bass");
        if let Some(type_id) = instrument {
            track
                .chain
                .devices
                .push(crate::plugins::stock_device(type_id).expect("a stock instrument"));
        }
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let mut source = wavelyne_project::source::MidiSource::empty("Line", 3_840);
        for note in notes {
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(id, source_id, 0, 3_840, "Line"), 3)
            .expect("commits")
            .expect("applies");

        let mut worker = Playback::new(48_000);
        worker.reproject(&project);
        let bank = NoteBank::new(worker.slots_needed());
        worker.seek_notes(&bank, 0);
        if by_beat {
            for beat in 0..4 {
                worker.plan_notes(&project, &bank, beat * 960 * PER, (beat + 1) * 960 * PER);
            }
        } else {
            worker.plan_notes(&project, &bank, 0, 3_840 * PER);
        }
        let slot = worker.slot_of(id).expect("has a slot") as usize;
        let ring = bank.ring(slot).expect("has a ring");
        let mut events = [NoteEvent::off(0, 0); 256];
        let taken = ring.drain_until(u64::MAX, &mut events);
        events[..taken].to_vec()
    }

    fn bends(events: &[NoteEvent]) -> Vec<(u64, f32)> {
        events
            .iter()
            .filter_map(|event| match event.message {
                Message::PitchBend { semitones, .. } => Some((event.at_subtick / PER, semitones)),
                _ => None,
            })
            .collect()
    }

    fn line() -> Vec<wavelyne_project::source::Note> {
        let author = AuthorId::nil();
        let held = ops::note(author, 0, 1_440, 60, 100);
        // ⚠ Across the second beat's line, so a beat-at-a-time plan splits its ramp.
        let mut slide = ops::note(author, 840, 240, 64, 100);
        slide.expression.slide = true;
        let mut glide = ops::note(author, 1_920, 480, 67, 100);
        glide.expression.portamento = true;
        let mut last = ops::note(author, 2_880, 240, 62, 100);
        last.release_velocity = 20;
        last.expression.mod_x = 100;
        last.expression.mod_y = 40;
        vec![held, slide, glide, last]
    }

    #[test]
    fn a_slide_strikes_nothing_and_bends_the_note_under_it() {
        let events = played(line(), false);
        assert!(
            !events.iter().any(|event| matches!(
                event.message,
                Message::NoteOn { note: 64, .. } | Message::NoteOff { note: 64, .. }
            )),
            "⛔ a slide note was struck: {events:?}"
        );
        let bent = bends(&events);
        // ⚠ Home at the slide's start, a major third up at its end, home again when the note
        // under it lets go.
        // ⚠ Near, not equal: a bend crosses the ring as MIDI's fourteen bits.
        let at = |tick: u64| {
            bent.iter()
                .find(|(when, _)| *when == tick)
                .map_or(f32::NAN, |&(_, semitones)| semitones)
        };
        assert!(at(840).abs() < 0.01, "{bent:?}");
        assert!(
            (at(1_080) - 4.0).abs() < 0.01,
            "the slide did not reach its pitch: {bent:?}"
        );
        assert!(
            at(1_440).abs() < 0.01,
            "the wheel was not put home: {bent:?}"
        );
        let rising: Vec<f32> = bent
            .iter()
            .filter(|(at, _)| (840..=1_080).contains(at))
            .map(|&(_, semitones)| semitones)
            .collect();
        assert!(
            rising.windows(2).all(|pair| pair[0] <= pair[1]) && rising.len() > 2,
            "⛔ a slide is a ramp, not a jump: {rising:?}"
        );
    }

    #[test]
    fn a_portamento_note_is_struck_where_the_last_note_was_and_glides_home() {
        let events = played(line(), false);
        let strike = events
            .iter()
            .position(|event| matches!(event.message, Message::NoteOn { note: 67, .. }))
            .expect("the glide is struck");
        // ⚠ The last bend before the strike, on its subtick: a fifth below, where the note
        // before it was.
        let struck_bent = events[..strike]
            .iter()
            .rev()
            .take_while(|event| event.at_subtick == 1_920 * PER)
            .find_map(|event| match event.message {
                Message::PitchBend { semitones, .. } => Some(semitones),
                _ => None,
            });
        assert!(
            struck_bent.is_some_and(|semitones| (semitones + 7.0).abs() < 0.01),
            "⛔ the glide was not struck bent to the note before it: {struck_bent:?}"
        );
        assert!(
            bends(&events)
                .iter()
                .any(|&(at, semitones)| at == 1_920 + GLIDE_TICKS && semitones.abs() < 0.01),
            "the glide never came home"
        );
    }

    #[test]
    fn the_mods_go_out_on_each_strike_and_the_release_on_its_off() {
        let events = played(line(), false);
        let strike = events
            .iter()
            .position(|event| matches!(event.message, Message::NoteOn { note: 62, .. }))
            .expect("the last note is struck");
        let before: Vec<Message> = events[..strike]
            .iter()
            .filter(|event| event.at_subtick == 2_880 * PER)
            .map(|event| event.message)
            .collect();
        assert!(
            before.contains(&Message::Control {
                controller: wavelyne_audio::live::MOD_WHEEL,
                value: 100
            }),
            "⛔ Mod X did not reach the mod wheel: {before:?}"
        );
        assert!(
            before.contains(&Message::ChannelPressure { value: 40 }),
            "⛔ Mod Y did not reach channel pressure: {before:?}"
        );
        // ⚠ Every note of the clip says its own: the first is struck at rest.
        assert!(events.contains(&NoteEvent {
            at_subtick: 0,
            message: Message::Control {
                controller: wavelyne_audio::live::MOD_WHEEL,
                value: 0
            },
            tag: wavelyne_audio::notes::NO_TAG,
        }));
        assert!(
            events.contains(&NoteEvent {
                at_subtick: 3_120 * PER,
                message: Message::NoteOff {
                    note: 62,
                    velocity: 20
                },
                tag: wavelyne_audio::notes::NO_TAG,
            }),
            "⛔ the release velocity did not go out: {events:?}"
        );
        // ⚠ A note at MIDI's 64 lets go as it always did.
        assert!(events.contains(&NoteEvent::off(1_440 * PER, 60)));
    }

    /// ⛔⛔ **TASK-437T: A NOTE'S OWN MOD X AND MOD Y, TO AN INSTRUMENT THAT TAKES THEM** — as the
    /// note's own timbre and pressure just after its strike (`wavelyne_dsp::registry::
    /// note_axes`), and never the channel's wheels as well; an axis it does not take goes out
    /// channel-wide as before.
    #[test]
    fn a_notes_own_mods_go_to_an_instrument_that_takes_them_and_the_wheels_to_the_rest() {
        let own_after_strike = |events: &[NoteEvent], pitch: u8| -> Vec<Message> {
            let strike = events
                .iter()
                .position(
                    |event| matches!(event.message, Message::NoteOn { note, .. } if note == pitch),
                )
                .expect("struck");
            let at = events[strike].at_subtick;
            events[strike + 1..]
                .iter()
                .take_while(|event| event.at_subtick == at)
                .map(|event| event.message)
                .collect()
        };
        let wheel = |events: &[NoteEvent]| {
            events.iter().any(|event| {
                matches!(
                    event.message,
                    Message::Control {
                        controller: wavelyne_audio::live::MOD_WHEEL,
                        ..
                    }
                )
            })
        };
        let channel_pressure = |events: &[NoteEvent]| {
            events
                .iter()
                .any(|event| matches!(event.message, Message::ChannelPressure { .. }))
        };

        // ⛔ Grain Layers takes both: each note its own, the wheels never touched.
        let grains = played_on(Some("grain_layers"), line(), false);
        let after = own_after_strike(&grains, 62);
        assert!(
            after.contains(&Message::NoteTimbre {
                note: 62,
                value: 100
            }) && after.contains(&Message::NotePressure {
                note: 62,
                value: 40
            }),
            "⛔ Mod X and Mod Y did not reach the note as its own: {after:?}"
        );
        assert!(
            own_after_strike(&grains, 60).contains(&Message::NoteTimbre { note: 60, value: 0 }),
            "⚠ every note of the clip says its own: the first at rest"
        );
        assert!(
            !wheel(&grains) && !channel_pressure(&grains),
            "⛔ both ways on one instrument: {grains:?}"
        );

        // ⛔ Siren takes pressure alone: Mod Y its own, Mod X still the mod wheel.
        let siren = played_on(Some("siren"), line(), false);
        assert!(
            own_after_strike(&siren, 62).contains(&Message::NotePressure {
                note: 62,
                value: 40
            })
        );
        assert!(wheel(&siren) && !channel_pressure(&siren), "{siren:?}");
        assert!(
            !siren
                .iter()
                .any(|event| matches!(event.message, Message::NoteTimbre { .. })),
            "a timbre to an instrument with none to move"
        );

        // ⛔ The fallback unchanged: an instrument that takes neither hears exactly what a track
        // with none did. ⚠ The same notes both times: two events of one key on one subtick (a
        // slide's wheel home and the off under it) fall in their notes' id order.
        let notes = line();
        assert_eq!(
            played_on(Some("sampler"), notes.clone(), false),
            played(notes, false)
        );
    }

    #[test]
    fn a_ramp_planned_a_beat_at_a_time_goes_out_once() {
        let whole = played(line(), false);
        let beats = played(line(), true);
        assert!(bends(&whole).len() > 2, "⛔ nothing bent at all");
        assert_eq!(
            bends(&whole),
            bends(&beats),
            "⛔ a ramp across two windows went out twice"
        );
    }

    #[test]
    fn a_plain_pattern_sends_nothing_new() {
        let author = AuthorId::nil();
        let events = played(
            vec![
                ops::note(author, 0, 240, 60, 100),
                ops::note(author, 960, 240, 62, 100),
            ],
            false,
        );
        assert_eq!(
            events,
            vec![
                NoteEvent::on(0, 60, 100),
                NoteEvent::off(240 * PER, 60),
                NoteEvent::on(960 * PER, 62, 100),
                NoteEvent::off(1_200 * PER, 62),
            ]
        );
    }
}
