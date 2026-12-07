//! ⛔⛔ **RENDER THE ARRANGED SONG TO AUDIO — PER TRACK AND SUMMED.**
//!
//! `docs/build-mixsir-prompts.md` prompts 1 and 2, and the foundation every
//! later one stands on. ▶ Owner, 2026-09-02: *"i want to be able to listen to my
//! song arrangement within my DAW on my phone, be able to mix it … and be able
//! to download the mix with a .mp3 or .wav"*.
//!
//! ## ⛔ Why this exists at all
//!
//! `wavelyne_audio::freeze::render_offline` has been in the tree since Phase 3 and
//! **nothing has ever called it.** ⚠ That is the seventh instance in this
//! project of a mechanism that is correct with nothing reaching it, and it is
//! the largest one still open — a whole offline renderer that no gesture, no
//! command and no test ever drove. This module is its first caller.
//!
//! ## ⛔ IT IS NOT A SECOND RENDERER, AND THAT IS THE DESIGN
//!
//! ▶ The spec is explicit: *"reusing `export_stems`' renderer … do not write a
//! second renderer."* The obvious way to bounce a song offline is to write a
//! loop that reads clips and sums them, and it is the wrong way — a bounce that
//! did its own reading would drift from what the transport plays, and the
//! producer would find out by hearing a mix that is not the mix.
//!
//! **So every step below is the live path's own:**
//!
//! | Step | The same call the audio callback makes |
//! |---|---|
//! | Build the graph | [`Mixer::to_graph_carrying`], through a scheduler |
//! | Fill the audio rings | [`Playback::plan`] then [`Playback::render`] |
//! | Push the notes | [`Playback::plan_notes`] |
//! | Sweep automation | [`Projection::automate`] |
//! | Move the playhead | [`Transport::advance`], on the project's own maps |
//! | Tell the plan where it is | `RenderPlan::place` — span, tempo, seconds and metre, per span |
//! | Turn a block into samples | [`RenderPlan::process`], through `render_offline_into` |
//!
//! ⚠ **The only difference is the clock.** The live worker is paced by a real
//! device callback; this one advances its own transport, as fast as the
//! machine allows. Nothing else changes, which is what makes the bounce sound
//! like the session.
//!
//! ⛔⛔ **CRAPP1 — AND UNTIL 2026-09-24 THE TABLE ABOVE WAS HALF TRUE.** The
//! render never moved the plan's playhead: no `set_span`, no `set_tempo`, no
//! `set_seconds`, no `set_time_sig`, no arrangement — so every block was at
//! subtick zero at 120 BPM. A note at tick zero played and never stopped, every
//! other note never played, automation froze, and every export shipped that
//! way. The gates used notes at tick zero, held: the one shape that could not
//! tell.
//!
//! ## ⛔ A stem is a whole arranged track, not a loop
//!
//! The spec's § 8: *"a song is not a longer loop"*. [`stems`] renders each track
//! **over the arrangement's full length**, so a phone that receives them is
//! balancing the song rather than eight bars a listener has to imagine the rest
//! of.
//!
//! ⚠ **One pass per track, each with exactly one track audible.** A cheaper
//! design would render once and tap each track's fader — and it would be wrong
//! the moment a track feeds a group or a send, because the tap would miss the
//! group's own processing. Soloing renders each stem *through the same master
//! chain the mix uses*, so the stems sum to the mix.
//!
//! ## ⛔⛔ The plugins are HANDED IN — TASK-368
//!
//! ▶ Every bounce, every stem and every master used to be rendered with
//! `NoVoices`, because this module runs on a worker thread and owns no plugin
//! sandbox — `src-tauri` does. So every VST 3 and CLAP on the session was left
//! out of every export, and a song the bundled MIDI Master plays live was
//! silent in its own bounce. ⚠ [`render_hosted`] takes a [`Plugins`] from its
//! caller; `src-tauri`'s `hosting::OfflineVoices` is the one the product hands
//! it — an instance of each plugin of the export's OWN, never the session's.

use std::sync::Arc;
use wavelyne_audio::freeze::{render_offline_into, FreezeError};
use wavelyne_audio::graph::{RenderPlan, MAX_BLOCK_FRAMES};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::midi::Message;
use wavelyne_audio::mixer::{Mixer, NoVoices, SoloMode, Voices};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::transport::{TempoCurve, Transport, SUBTICKS_PER_TICK};
use wavelyne_project::id::TrackId;
use wavelyne_project::project::Project;

use crate::mixer::Projection;
use crate::playback::Playback;

/// ⛔ **Stereo, always.** A phone plays stereo, a WAV writer takes stereo, and
/// the graph's `Emit` nodes are addressed by channel — so a mono bounce would be
/// a second shape for every consumer to handle.
pub const CHANNELS: u16 = 2;

/// ⛔⛔ **THE LONGEST SONG AN EXPORT RENDERS, IN SECONDS — AT ANY RATE.**
///
/// ⚠ **A refusal rather than a truncation.** A bounce that quietly stopped at
/// ten minutes would hand a producer a song with its last verse missing and
/// nothing to say so.
///
/// ▶ **Owner, 2026-09-25: *"10 minutes at any rate"*.** It was `48 000 × 600`
/// FRAMES, which was ten minutes only at 48 kHz: once IA6 made exports render
/// at the chosen rate, the cap was five minutes at 96 kHz and two and a half at
/// 192. ⚠ The render holds the whole song in memory, so ten minutes at 192 kHz
/// is about 0.9 GB — and [`preflight`] refuses up front, naming the minutes and
/// the rate, when the machine cannot set that aside.
pub const MAX_SONG_SECONDS: u32 = 600;

/// ⛔ **The cap in frames, at `sample_rate`** — [`MAX_SONG_SECONDS`] of them.
#[must_use]
pub fn max_song_frames(sample_rate: u32) -> usize {
    usize::try_from(u64::from(sample_rate) * u64::from(MAX_SONG_SECONDS)).unwrap_or(usize::MAX)
}

/// ⛔ **How many frames the offline render advances per block.**
///
/// ⚠ **Shorter than a beat at any tempo the project allows** — 2 048 frames is
/// 43 ms, and a beat at 999 BPM is 60. The note planner treats a playhead that
/// moved more than a beat as a jump and silences what was sounding
/// (`Playback::plan_notes`), so a block longer than a beat cut every held note
/// at every block of a fast song. ⚠ Within the live engine's own range, too.
///
/// ⛔ **And a block never runs across a tempo mark** — see [`tempo_block`].
const BLOCK_FRAMES: usize = 2_048;

/// ⛔⛔ **HOW OFTEN A BOUNCE READS THE STRIP KNOBS' LANES**, in sweeps per
/// second of song — the live playback worker's ~50. CRR-2.
///
/// ▶ A strip knob is a control on a running device, so its lane reaches the
/// plan as one value per sweep (`mixer::automate_strip`), not as a curve the
/// way the fader's does. The bounce swept once a BEAT, so an echo throw a
/// sixteenth long between two beats was missing from the export and a High
/// sweep across a bar came out as four steps — while playback, sweeping fifty
/// times a second, had both. ⚠ Only for a song with a lane on a strip knob
/// (`mixer::has_strip_lanes`): every other song renders in [`BLOCK_FRAMES`]
/// blocks, to the bit what it always did.
const STRIP_SWEEPS_PER_SECOND: u32 = 50;

/// ⛔⛔ **HOW LONG A BLOCK MAY BE INSIDE A TEMPO RAMP** — review item 13.
///
/// ⚠ `Transport::advance` reads the tempo once per block and holds it, which
/// is exact between marks and a first-order step through a ramp: the playhead
/// drifts by about half a block's worth of the ramp's change. At 2 048 frames a
/// 120 → 60 ramp put every note after it ~15 ms early; at 128 it is ~1 ms,
/// inside what the live engine's own blocks do. ⚠ Only inside a ramp, so a song
/// without one renders at full block size.
const RAMP_BLOCK_FRAMES: usize = 128;

/// ⚠ What one frame of a render holds: interleaved stereo `f32`.
const BYTES_PER_FRAME: u64 = CHANNELS as u64 * std::mem::size_of::<f32>() as u64;

/// ⛔ **What an export leaves the rest of the machine**, at least, over what its
/// buffers take — see [`preflight`].
const SPARE_BYTES: u64 = 256 * 1024 * 1024;

/// What went wrong, named.
#[derive(Debug, thiserror::Error)]
pub enum BounceError {
    /// ⛔ **The arrangement is empty**, so there is nothing to render.
    ///
    /// ⚠ Said out loud rather than answering an empty file. A producer who
    /// pressed *Send to phone* on an empty project gets a sentence, not silence.
    #[error("the arrangement is empty — there is nothing to render")]
    Empty,
    /// ⛔ **The song is longer than [`MAX_SONG_SECONDS`]**, tail included.
    ///
    /// ⚠ **In minutes and seconds**, review item 9: it was a frame count — *"the
    /// song is 34608000 frames long"* — which no producer can read.
    #[error(
        "the song runs {minutes} min {seconds:02} s with its tail, and {limit} minutes is the longest export Wavelyne renders at once, at any sample rate"
    )]
    TooLong {
        /// Whole minutes of it.
        minutes: u64,
        /// And the seconds past them.
        seconds: u64,
        /// The cap, in minutes.
        limit: u32,
    },
    /// ⛔⛔ **The machine cannot set aside what the render holds** — review item 9.
    ///
    /// ▶ Owner, 2026-09-25: refuse UP FRONT, naming the minutes and the rate,
    /// rather than start a render the machine cannot finish — an allocation
    /// that fails half-way aborts the whole application, session and all.
    #[error(
        "a {minutes} min {seconds:02} s export at {khz} kHz holds about {megabytes} MB of audio while it renders, and this machine cannot set that much aside right now — close something, or export at a lower sample rate"
    )]
    NoMemory {
        /// Whole minutes of it.
        minutes: u64,
        /// And the seconds past them.
        seconds: u64,
        /// The rate, in kHz — `96`, `44.1`.
        khz: f64,
        /// How much it holds, in megabytes.
        megabytes: u64,
    },
    /// The graph could not be built from the project's mixer.
    #[error("the mixer does not build a graph: {0}")]
    Graph(String),
    /// The offline renderer refused.
    #[error("the renderer refused: {0}")]
    Render(#[from] FreezeError),
    /// ⛔ **Where a streamed render was going refused it** — TASK-422: the file
    /// being written as it renders could not take the next block (a full disk,
    /// a cancelled export).
    #[error("{0}")]
    Write(String),
}

/// ⛔ **One rendered part**, ready to be written or sent.
#[derive(Clone, Debug)]
pub struct Stem {
    /// Which track it is, or `None` for the summed mix.
    ///
    /// ⚠ **`None` rather than a separate type.** The mix and a stem are the same
    /// object to everything downstream — the WAV writer, the encoder, the phone's
    /// mixer strip — and giving the sum its own type would make every one of
    /// them handle two shapes.
    pub track: Option<TrackId>,
    /// What to call it. ⚠ Carries the track's own name, so a file is still
    /// identifiable a week later on a phone (§ 9).
    pub name: String,
    /// Interleaved stereo, `CHANNELS` per frame.
    pub samples: Vec<f32>,
    /// The rate it was rendered at.
    pub sample_rate: u32,
}

impl Stem {
    /// How many frames it holds.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(CHANNELS)
    }

    /// Its loudest sample, for a gate that wants to know it is not silence.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.samples
            .iter()
            .fold(0.0_f32, |worst, sample| worst.max(sample.abs()))
    }
}

/// ⛔ **How long the arrangement is**, in frames at `sample_rate`.
///
/// ⚠ **The project's own length, converted through its tempo map** — not a
/// bar count times a constant. A song with a tempo change is a different number
/// of frames than the same song at a fixed tempo, and this is the one place that
/// arithmetic happens.
#[must_use]
pub fn song_frames(project: &Project, sample_rate: u32) -> usize {
    // ⚠ **`content_end_tick`, not `timeline_end_tick`.** The timeline runs to
    // wherever the producer dragged the end marker, which is routinely far past
    // the last clip — rendering to it would put minutes of silence on the end of
    // every download. What the phone wants is the song.
    let end = project.content_end_tick();
    if end == 0 {
        return 0;
    }
    let frames = crate::clipwindow::frames_between(project, 0, end, sample_rate);
    usize::try_from(frames).unwrap_or(usize::MAX)
}

/// ⛔ **Every track whose channel can be heard through this mixer.**
///
/// ⛔⛔ **The AUDIBLE set, not "the soloed track".** Soloing a track inside a
/// group leaves the group audible too — `Mixer::audible_with` says so, and a
/// group can carry clips of its own. A filter that kept only the soloed track
/// would drop audio that is genuinely in the mix, in silence.
#[must_use]
pub fn audible_tracks(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
) -> std::collections::BTreeSet<TrackId> {
    // ⚠ Hoisted out of the loop — see `Mixer::audible_with`'s own note.
    let any_solo = mixer.any_solo();
    project
        .tracks()
        .iter()
        .map(|track| track.id)
        .filter(|track| {
            projection
                .channel_of(*track)
                .is_some_and(|channel| mixer.audible_with(channel, any_solo))
        })
        .collect()
}

/// ⛔⛔ **EVERY TRACK A RENDER MUST READ** — the audible ones, and every track
/// whose notes an audible one plays or whose audio keys its plugins.
///
/// ▶ Review item 16, 2026-09-25: a track can take its notes from another
/// (`TrackInput::notes_from`), and live that works whatever the source's mute
/// says — the source's instrument node runs and publishes its notes; only its
/// own fader is at zero. ⛔ The export read only the AUDIBLE set, so a muted
/// source was never read, its notes were never pushed, and the track playing
/// them rendered silence — in the mix, and in that track's own stem, where the
/// source is not soloed either.
///
/// ▶ `/code-review`, Phase M2 (A2-2): **and the same for a sidechain key**
/// (`InputRouting::key_from`, TASK-361H). Live, the key is tapped before its
/// source's fader, so a muted beat still keys the vocal's plugin; the walk
/// followed the note route only, and a keyed plugin heard silence in every
/// export, stem and drag-out its key was not audible in.
///
/// ⚠ **Both edges, followed to the end of the chain**: a key's source can play
/// another track's notes, or be keyed itself. A cycle — which the graph
/// refuses anyway — cannot loop here: a track is added once.
#[must_use]
pub fn tracks_to_read(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
) -> std::collections::BTreeSet<TrackId> {
    let mut read = audible_tracks(project, mixer, projection);
    let mut walking: Vec<TrackId> = read.iter().copied().collect();
    while let Some(track) = walking.pop() {
        let Some(input) = project.track(track).map(|track| &track.input) else {
            continue;
        };
        for source in [input.notes_from, input.key_from].into_iter().flatten() {
            if read.insert(source) {
                walking.push(source);
            }
        }
    }
    read
}

/// Minutes and the seconds past them, of `frames` at `sample_rate`.
fn clock(frames: usize, sample_rate: u32) -> (u64, u64) {
    let seconds = (frames as u64).div_ceil(u64::from(sample_rate.max(1)));
    (seconds / 60, seconds % 60)
}

/// ⛔ **Refuses a length past [`MAX_SONG_SECONDS`]**, in minutes.
fn check_length(frames: usize, sample_rate: u32) -> Result<(), BounceError> {
    if frames > max_song_frames(sample_rate) {
        let (minutes, seconds) = clock(frames, sample_rate);
        return Err(BounceError::TooLong {
            minutes,
            seconds,
            limit: MAX_SONG_SECONDS / 60,
        });
    }
    Ok(())
}

/// ⛔⛔ **CAN THE MACHINE SET ASIDE `buffers` RENDERS OF `frames`?**
///
/// ⚠ **Two questions, both safe code** — the owner's choice, 2026-09-25, over a
/// new `unsafe` site:
///
/// 1. **Linux**: `/proc/meminfo`'s `MemAvailable`, which is the kernel's own
///    estimate of what can be had without swapping. ⚠ The one platform where
///    that figure is a file.
/// 2. **Everywhere**: ask the allocator for all of it, with `try_reserve_exact`,
///    and hand it straight back. ⚠ On Windows and macOS that checks COMMIT —
///    physical memory plus the page file — not physical memory, so a machine
///    that would have to page can still pass. What it does guarantee is the
///    thing that matters most: an export that cannot get its memory says so,
///    instead of aborting the application half-way through the song.
///
/// ⚠ **With room to spare**: a quarter again, and never less than
/// [`SPARE_BYTES`], so the export does not take the last of the machine from
/// the session it came from.
fn can_hold(frames: usize, sample_rate: u32, buffers: usize) -> Result<(), BounceError> {
    let needed = (frames as u64)
        .saturating_mul(BYTES_PER_FRAME)
        .saturating_mul(buffers.max(1) as u64);
    let asked = needed.saturating_add(SPARE_BYTES.max(needed / 4));
    let refusal = || no_memory(frames, sample_rate, buffers);
    if available_memory().is_some_and(|available| available < asked) {
        return Err(refusal());
    }
    let Ok(bytes) = usize::try_from(asked) else {
        return Err(refusal());
    };
    let mut probe: Vec<u8> = Vec::new();
    if probe.try_reserve_exact(bytes).is_err() {
        return Err(refusal());
    }
    Ok(())
}

/// ⛔ **The refusal [`can_hold`] makes**, in minutes and kHz.
fn no_memory(frames: usize, sample_rate: u32, buffers: usize) -> BounceError {
    let (minutes, seconds) = clock(frames, sample_rate);
    let needed = (frames as u64)
        .saturating_mul(BYTES_PER_FRAME)
        .saturating_mul(buffers.max(1) as u64);
    BounceError::NoMemory {
        minutes,
        seconds,
        khz: f64::from(sample_rate) / 1_000.0,
        megabytes: needed.div_ceil(1_000_000),
    }
}

/// ⚠ What the machine can give without swapping, where the platform says so
/// safely — see [`can_hold`].
#[cfg(target_os = "linux")]
fn available_memory() -> Option<u64> {
    mem_available(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// ⚠ No safe way to ask on this platform — see [`can_hold`].
#[cfg(not(target_os = "linux"))]
const fn available_memory() -> Option<u64> {
    None
}

/// `MemAvailable` out of a `/proc/meminfo`, in bytes.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn mem_available(meminfo: &str) -> Option<u64> {
    meminfo.lines().find_map(|line| {
        let kib: u64 = line
            .strip_prefix("MemAvailable:")?
            .trim()
            .strip_suffix("kB")?
            .trim()
            .parse()
            .ok()?;
        kib.checked_mul(1_024)
    })
}

/// ⛔⛔ **CAN THIS EXPORT BE RENDERED AT ALL — ASKED BEFORE ANYTHING IS.**
///
/// ▶ Review item 9, 2026-09-25. The companion export made its folder, rendered
/// file after file, and only the render itself said the song was too long —
/// in frames. ⚠ This is the same two refusals `render` makes, asked once, up
/// front: past [`MAX_SONG_SECONDS`], and more than the machine can set aside.
///
/// `buffers` is how many copies of one render the export holds at its peak —
/// the render itself, plus what its caller makes beside it; see `dragout`, the
/// one export left that holds its renders (the companion export streams since
/// TASK-422: [`preflight_streaming`]). ⚠ The graph's output latency is not
/// known before a plan is built, so the most compensation a plan may carry is
/// allowed for.
///
/// Answers the song's length in frames, tail included.
///
/// # Errors
/// [`BounceError::Empty`], [`BounceError::TooLong`] or [`BounceError::NoMemory`].
pub fn preflight(
    project: &Project,
    sample_rate: u32,
    tail_frames: usize,
    buffers: usize,
) -> Result<usize, BounceError> {
    let frames = preflight_streaming(project, sample_rate, tail_frames)?;
    check_length(frames, sample_rate)?;
    let latency = wavelyne_audio::pdc::MAX_COMPENSATION_FRAMES as usize;
    can_hold(frames.saturating_add(latency), sample_rate, buffers)?;
    Ok(frames)
}

/// ⛔⛔ **WHAT A STREAMED EXPORT CAN STILL REFUSE, BEFORE ANYTHING IS WRITTEN**
/// — TASK-422. Written to disk as it renders ([`render_streaming`]), an export
/// holds a block, so neither of [`preflight`]'s other refusals applies: no song
/// is too long and no song needs its length in memory. ⚠ An empty arrangement
/// is still nothing to export.
///
/// Answers the song's length in frames, tail included.
///
/// # Errors
/// [`BounceError::Empty`].
pub fn preflight_streaming(
    project: &Project,
    sample_rate: u32,
    tail_frames: usize,
) -> Result<usize, BounceError> {
    let song = song_frames(project, sample_rate);
    if song == 0 {
        return Err(BounceError::Empty);
    }
    Ok(song.saturating_add(tail_frames))
}

/// ⛔⛔ **HOW MANY FRAMES THE NEXT BLOCK MAY RUN** — review item 13.
///
/// ▶ The transport reads the tempo once per block, so a 2 048-frame block that
/// crossed a 120 → 60 step ran all of it at 120: every note after the step
/// played up to a block — 43 ms — early, while the audio clips, placed by
/// frame, stayed where they were. ⚠ So a block ends AT the next tempo mark,
/// rounded up to the frame that reaches it, and inside a ramp it is
/// [`RAMP_BLOCK_FRAMES`] long. The transport itself is untouched: this is the
/// offline caller choosing its blocks, as a device callback cannot.
fn tempo_block(transport: &Transport, sample_rate: u32, wanted: usize) -> usize {
    let tempo = transport.tempo();
    let tick = transport.tick();
    let points = tempo.points();
    let next = points.partition_point(|point| point.tick <= tick);
    let Some(mark) = points.get(next) else {
        return wanted;
    };
    let ramping = next
        .checked_sub(1)
        .and_then(|current| points.get(current))
        .is_some_and(|point| point.curve == TempoCurve::Linear);
    let wanted = if ramping {
        wanted.min(RAMP_BLOCK_FRAMES)
    } else {
        wanted
    };
    let rate = tempo.subticks_per_sample(tick, sample_rate);
    if rate <= 0.0 {
        return wanted;
    }
    let distance = mark
        .tick
        .saturating_mul(SUBTICKS_PER_TICK)
        .saturating_sub(transport.position());
    #[allow(clippy::cast_precision_loss)]
    let (reach, limit) = ((distance as f64 / rate).ceil(), wanted as f64);
    if reach >= limit {
        return wanted;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = reach as usize;
    frames.max(1)
}

/// ⛔⛔ **HOW MUCH OF THE DISK ONE RENDER IS ALLOWED TO TOUCH.**
///
/// ⛔ **An argument rather than something [`render`] decides for itself**, and
/// that is the whole reason this type exists. ▶ When `render` chose, the test
/// that was supposed to prove the narrowing changes no audio could not take the
/// other branch: both of its renders were narrowed, it compared a filtered
/// result to a filtered result, and it passed over anything. ⚠ That is trap 17
/// — an un-failable gate — and the remedy this project already records is to
/// make the TYPE SYSTEM the gate. A caller must now say which it wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// ⛔ **Every track**, whatever the mixer says. ⚠ What the code did before
    /// the narrowing existed, and what the gate renders a second time so it has
    /// something to compare against.
    Everything,
    /// ✅ **Only the tracks that can be heard.** What every production caller
    /// wants: an offline render's audibility is fixed for its whole length, so a
    /// track that is inaudible at the first block is inaudible at the last, and
    /// reading it decodes a whole file to multiply it by zero.
    Audible,
}

/// ⛔⛔ **THE PLUGINS AN EXPORT RENDERS WITH — HANDED IN, NEVER FOUND** —
/// TASK-368.
///
/// ▶ `bounce` runs on a worker thread and owns no plugin sandbox, so it built
/// every plan with `NoVoices` and every export came out without one VST 3 or
/// CLAP on the session. ⚠ The fix the old comment on `render` named: the caller
/// that owns the plugins hands them in.
///
/// ⛔⛔ **AN EXPORT'S OWN INSTANCES, NEVER THE SESSION'S.** The live
/// `HostedVoices` in `src-tauri` hands out the voices the audio thread is
/// rendering with, and two plans holding one plugin is two blocks racing for
/// one pipe — a stem with the live mix spliced into it, and a live mix with
/// holes where the export took its blocks. `hosting::OfflineVoices` starts a
/// sandbox of its own per plugin, with the state the session's instance holds
/// now (the project's saved one when it cannot answer), told it renders
/// offline, and closes them when the export ends.
///
/// ⚠ **A `Voices` and two questions more**, because an export is several
/// renders through the same instances and a README that has to say what is
/// not in it.
pub trait Plugins: Voices {
    /// ⛔ **Every plugin back where a fresh render starts** — called once by
    /// [`render_hosted`], before its first plan.
    ///
    /// ▶ The companion export renders the mix and then every stem through the
    /// SAME instances. Without this, stem two began with whatever stem one's
    /// reverb and delays were still ringing when it ended — audio from another
    /// part, at the top of a file that is supposed to be one part alone.
    fn rewind(&mut self);

    /// ⛔ **Why the device with this key renders as a missing-plugin
    /// placeholder**, or `None` when it is rendered.
    ///
    /// ⚠ Asked after the renders, so a plugin that stopped answering half-way
    /// through an export is named too. A placeholder leaves its slot out of the
    /// audio path and still costs the latency the file recorded — the export
    /// renders, and this is how it says what it rendered without.
    fn absent(&self, key: [u8; 16]) -> Option<String>;
}

/// ⚠ **Nobody's plugins, said out loud** — for the gates and for MixSir's
/// card, which own no host. Every hosted slot is a placeholder, and
/// [`Plugins::absent`] says so for each one.
impl Plugins for NoVoices {
    fn rewind(&mut self) {}

    fn absent(&self, _key: [u8; 16]) -> Option<String> {
        Some("this render was given no plugin host".to_owned())
    }
}

/// ⛔⛔ **RENDER THE WHOLE ARRANGEMENT ONCE**, with whatever the mixer says is
/// audible.
///
/// ⚠ **`solo` is what makes a stem a stem.** Passing `Some(track)` renders with
/// that track soloed, so it goes through the same group and master chain the mix
/// does — see this module's header for why tapping a fader instead would be
/// wrong.
///
/// ⚠ **`report` is called as blocks land**, in parts per thousand of this
/// render. ⛔ It reaches a producer through the meter snapshot and nothing else
/// — see [`crate::exporting::Permille`] — and a caller that wants no bar passes
/// [`crate::exporting::silent`].
///
/// ⛔⛔ **`tail_frames` KEEPS PROCESSING AFTER THE LAST CLIP HAS ENDED.**
///
/// ▶ `ExportSettings::tail_seconds` — *"how much reverb to let ring past the
/// end"* — was a field with no reader, so every export ended on the song's last
/// frame and **cut every reverb and delay tail off mid-ring**. A producer hears
/// that as the mix stopping dead, and it is the commonest complaint about an
/// export in any DAW.
///
/// ⚠ The players have nothing left to give past the end, so these blocks are
/// silence going INTO the device chains and whatever those chains are still
/// ringing coming out. That is exactly what a tail is.
///
/// ⚠ Added BEFORE the length bound, so a mistyped tail cannot walk past
/// [`MAX_SONG_SECONDS`] — `sanitised` already clamps it to
/// [`crate::exporting::MAX_TAIL_SECONDS`], and this is the second lock.
///
/// ⛔⛔ **THE RESULT STARTS AT THE SONG'S FIRST FRAME, WHATEVER THE GRAPH'S
/// LATENCY** — review item 10, 2026-09-25. ▶ A plan whose devices look ahead
/// (a limiter, a linear-phase EQ, a hosted plugin's declared delay) is late at
/// its output by the latency it compensates to, and this wrote what came out:
/// with a look-ahead limiter on one track, the mix and every stem started up to
/// 250 ms after the companion MIDI and the tempo map said they did, and lost as
/// much off the end. ⚠ So it renders `RenderPlan::output_latency` frames MORE
/// and drops that many from the front — the same length, lined up.
///
/// ⛔⛔ **EVERY VST 3 AND CLAP IS A MISSING-PLUGIN PLACEHOLDER HERE.** This is
/// [`render_hosted`] handed `NoVoices`, for a caller that owns no plugin host:
/// the gates. ⚠ MixSir's render is [`stems_hosted`], with the plugins in it.
/// ⚠ Every export a producer makes goes through [`render_hosted`] — or, since
/// TASK-422, [`render_streaming`] — with the plugins in it (TASK-368);
/// `an_export_carries_its_plugins.rs` reads `companion.rs` to keep it that way.
///
/// # Errors
/// [`BounceError`], every variant of which names what it could not do.
#[allow(clippy::too_many_arguments)]
pub fn render(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    solo: Option<TrackId>,
    reading: Reading,
    tail_frames: usize,
    report: crate::exporting::Permille<'_>,
) -> Result<Vec<f32>, BounceError> {
    render_hosted(
        project,
        mixer,
        projection,
        sample_rate,
        solo,
        reading,
        tail_frames,
        &mut NoVoices,
        report,
    )
}

/// ⛔⛔ **[`render`], WITH THE PRODUCER'S PLUGINS IN IT** — TASK-368.
///
/// Everything [`render`] says holds — the first frame is the song's, the
/// length is the song's plus its tail, the producer's solo state is not
/// touched, ten minutes at any rate — and every plan this render builds takes
/// its hosted devices from `plugins`.
///
/// ⚠ **`plugins` is rewound before the first plan** ([`Plugins::rewind`]), so
/// a file rendered after another through the same instances starts from a
/// plugin with nothing ringing in it.
///
/// ⚠ **A plugin's latency is counted like any device's**: the plan asks each
/// instance for its delay when it is built, and the frames the graph takes to
/// deliver its first one are dropped from the front. An export's instance runs
/// in step with the render — no block behind, see `hosting::OfflineVoices` —
/// so it declares the plugin's own delay and nothing else.
///
/// # Errors
/// [`BounceError`], every variant of which names what it could not do.
#[allow(clippy::too_many_arguments)]
pub fn render_hosted(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    solo: Option<TrackId>,
    reading: Reading,
    tail_frames: usize,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
) -> Result<Vec<f32>, BounceError> {
    // ⚠ The song's own length decides `Empty`, not the length plus a tail: a
    // project with no clips and a four-second tail is still an empty project,
    // and four seconds of silence is not an export worth writing
    // ([`preflight_streaming`]).
    let frames = preflight_streaming(project, sample_rate, tail_frames)?;
    // ⛔ Review item 9: ten minutes at ANY rate — see `MAX_SONG_SECONDS`. ⚠ A
    // render HELD in memory keeps the cap; one written as it renders
    // ([`render_streaming`], TASK-422) has none.
    check_length(frames, sample_rate)?;
    let mut held = Held(Vec::new());
    render_into(
        project,
        mixer,
        projection,
        sample_rate,
        solo,
        reading,
        tail_frames,
        plugins,
        report,
        None,
        &mut held,
    )?;
    Ok(held.0)
}

/// ⛔⛔ **[`render_hosted`], HANDED OUT A BLOCK AT A TIME AND NEVER HELD** —
/// TASK-422, FR-129 (*"exports past ten minutes: the cap lifted, the writer
/// streaming to disk"*).
///
/// ▶ Every export rendered the whole song into one buffer and then wrote it,
/// which is the whole reason a song could not be longer than ten minutes: at
/// 192 kHz that buffer was 0.9 GB before a byte reached the disk. ⛔ **This
/// hands `sink` each block as it is rendered** — the very samples
/// [`render_hosted`] collects, in order, its latency dropped from the front —
/// so a writer streaming to disk holds a block, whatever the song's length.
/// ⚠ No length cap and no memory check: nothing here grows with the song.
///
/// Answers how many frames were handed out: the song and its tail.
///
/// # Errors
/// [`BounceError`] — `Empty`, the graph's, the renderer's, or whatever `sink`
/// refused with (a disk that filled, a cancel).
#[allow(clippy::too_many_arguments)]
pub fn render_streaming(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    solo: Option<TrackId>,
    reading: Reading,
    tail_frames: usize,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
    sink: BlockSink<'_>,
) -> Result<usize, BounceError> {
    render_into(
        project,
        mixer,
        projection,
        sample_rate,
        solo,
        reading,
        tail_frames,
        plugins,
        report,
        None,
        &mut Streamed(sink),
    )
}

/// ⛔⛔ **[`render_streaming`], ITS TRACKS RENDERED ACROSS `pool`'S CORES** —
/// TASK-424 (PRD § 7: *"masters made at ≥ 4× real time"*).
///
/// ▶ Every export rendered on one thread (TASK-384A kept bounce and freeze
/// there), so a session the live pool plays at 70 % of the period exported
/// at under half real time: the busiest studio's three masters took longer
/// than the song four times over. ⚠ **The same bits**: the plan renders its
/// lanes on `pool` exactly as the live stream renders them on its own —
/// `wavelyne-audio`'s `tracks_render_across_cores.rs` holds a pooled render
/// to the one pass at every block length, and
/// `the_busiest_studio.rs` holds this one to [`render_streaming`]. ⚠ A pool of
/// the export's own, never the live stream's: two renderers on one pool would
/// take turns.
///
/// # Errors
/// As [`render_streaming`].
#[allow(clippy::too_many_arguments)]
pub fn render_streaming_on(
    pool: &std::sync::Arc<wavelyne_audio::pool::RenderPool>,
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    solo: Option<TrackId>,
    reading: Reading,
    tail_frames: usize,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
    sink: BlockSink<'_>,
) -> Result<usize, BounceError> {
    render_into(
        project,
        mixer,
        projection,
        sample_rate,
        solo,
        reading,
        tail_frames,
        plugins,
        report,
        Some(pool),
        &mut Streamed(sink),
    )
}

/// ⛔ **What a streamed render hands each block to** — TASK-422: interleaved
/// stereo, in order; an error stops the render.
pub type BlockSink<'a> = &'a mut dyn FnMut(&[f32]) -> Result<(), BounceError>;

/// ⛔ **Where a render's samples go** — held whole ([`render_hosted`]) or handed
/// on block by block ([`render_streaming`]). One render, two destinations.
trait Sink {
    /// Told, once the first plan says how late the output is, how many frames
    /// the render will produce (its latency included): a held render asks the
    /// machine for them here. A streamed one needs nothing.
    fn room(&mut self, _total: usize, _sample_rate: u32) -> Result<(), BounceError> {
        Ok(())
    }
    /// The next samples of the song, interleaved stereo.
    fn take(&mut self, samples: &[f32]) -> Result<(), BounceError>;
}

/// The whole render, in memory.
struct Held(Vec<f32>);

impl Sink for Held {
    fn room(&mut self, total: usize, sample_rate: u32) -> Result<(), BounceError> {
        // ⛔⛔ **THE BUFFER, ASKED FOR — NOT ASSUMED** — review item 9. An
        // infallible allocation that the machine cannot grant aborts the whole
        // application, session and all; this says so in minutes and kHz instead.
        // [`preflight`] asks the same question before an export's first render.
        can_hold(total, sample_rate, 1)?;
        self.0
            .try_reserve_exact(total.saturating_mul(usize::from(CHANNELS)))
            .map_err(|_| no_memory(total, sample_rate, 1))
    }

    fn take(&mut self, samples: &[f32]) -> Result<(), BounceError> {
        self.0.extend_from_slice(samples);
        Ok(())
    }
}

/// Each block handed on as it comes.
struct Streamed<'a>(BlockSink<'a>);

impl Sink for Streamed<'_> {
    fn take(&mut self, samples: &[f32]) -> Result<(), BounceError> {
        (self.0)(samples)
    }
}

/// The render itself, into `sink` — see [`render_hosted`] and
/// [`render_streaming`]. Answers the frames handed out.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn render_into(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    solo: Option<TrackId>,
    reading: Reading,
    tail_frames: usize,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
    pool: Option<&Arc<wavelyne_audio::pool::RenderPool>>,
    sink: &mut dyn Sink,
) -> Result<usize, BounceError> {
    let frames = preflight_streaming(project, sample_rate, tail_frames)?;

    // ⛔ **A copy of the mixer, because soloing is a change to it.** The
    // producer's own solo state is theirs and a bounce must not move it — a
    // stem export that left one track soloed when it finished is a session that
    // plays wrong afterwards, and nothing would say why.
    let mut mixer = mixer.clone();
    // ⛔⛔ **IA6 — THE DEVICES RUN AT THE RATE BEING RENDERED.** A plan built
    // from the session's mixer carries the session's rate, so a 96 kHz export
    // would have run every filter, delay and oscillator as though it were at
    // 48 — an octave off in every tuned device. ⚠ The worker below opens its
    // files at this rate too, through the resampler playback already uses.
    mixer.set_sample_rate(f64::from(sample_rate));
    // ⛔⛔ **EVERY SAMPLER'S FILE, DECODED BEFORE THE FIRST BLOCK** — R4-1's
    // second round, M3's closeout. ▶ The session's mixer holds a file the
    // sample worker has not reached yet as nothing, and this copy was taken
    // from it: an export or a drag made in the seconds after a project opened,
    // an undo brought a file back or a peer's snapshot landed wrote that
    // sampler as silence. ⚠ Here, on the render's own thread, with no lock of
    // the session's held — see `mixer::hear_every_file`.
    crate::mixer::hear_every_file(project, projection, &mut mixer);
    // ⛔⛔ **EVERY MOVED OR STRETCHED CLIP'S RENDITION, MADE BEFORE THE FIRST
    // BLOCK** — TASK-412, TASK-413. Live playback plays a clip whose rendition
    // is still being made as it was before the edit; an export must not — it
    // would write the unmoved take into a file the producer sends away. Here,
    // on the render's own thread, with no lock of the session's held.
    crate::rendition::ready_every_clip(project);
    if let Some(track) = solo {
        mixer.clear_solos();
        // ⚠ **The projection is the one thing that knows which channel a track
        // is.** A second lookup here would be a second answer to that question,
        // and the two would disagree the first time a track was added mid-render.
        if let Some(channel) = projection.channel_of(track) {
            mixer.press_solo(channel, SoloMode::Exclusive);
        }
    }

    // ⛔⛔ **A WORKER, AND STREAMS, OF THE RENDER'S OWN** — CRAPP3, CRAPP4 /
    // CRT3.
    //
    // ▶ The export used to be handed the session's LIVE banks — single-producer,
    // single-consumer rings the playback worker pushes into fifty times a second
    // — so stems had live audio spliced into them, the live streams were moved
    // by the export, and the notes it queued burst out on the next Play. ⛔ And
    // the fresh worker its caller built numbered its streams from zero while the
    // mixer it cloned still named the live worker's slots: after a delete or a
    // reorder, parts played on each other's channels and the last one rendered
    // silence.
    //
    // ⚠ **So nothing a caller holds can reach this render — the signature
    // enforces it.** The worker is made here, the banks are sized to it, and the
    // mixer copy is told its slots by the same `wire_streams` the live path uses.
    let mut playback = Playback::new(sample_rate);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    let slots = playback.slots_needed().max(1);
    let players = Arc::new(PlayerBank::new(slots));
    let notes = Arc::new(NoteBank::new(slots));

    // ⛔⛔ **READ ONLY WHAT CAN BE HEARD** — the fix for a disk read that grew
    // as the SQUARE of the track count.
    //
    // ▶ `companion::export` calls this once per track, and every call planned
    // every stream: a 32-track export did 32 x 32 track passes, decoding every
    // file 32 times to multiply 31 of them by zero. ⚠ Measured as a real cost,
    // not a theoretical one — it is the whole of a long export's disk time.
    //
    // ⛔ **The AUDIBLE set, not "the soloed track".** Soloing a track inside a
    // group leaves the group audible, and a group can carry clips of its own; a
    // filter that kept only the soloed track would drop real audio in silence.
    // `Mixer::audible` is the one answer to that question, and this asks it.
    //
    // ⛔ **And every track an audible one takes its notes or its key from** —
    // review item 16 and A2-2; see `tracks_to_read`.
    playback.only_read(match reading {
        Reading::Everything => None,
        Reading::Audible => Some(tracks_to_read(project, &mixer, projection)),
    });
    // ⚠ From the top. A fresh worker and fresh banks start there already; the
    // seek says so rather than relying on it.
    playback.seek(&players, 0);
    playback.seek_notes(&notes, 0);

    // ⛔⛔ **THE TRANSPORT THE RENDER PLAYS, EXACTLY AS THE ENGINE HOLDS IT** —
    // CRAPP1. The maps `retime` hands the audio thread, advanced by the same
    // `Transport::advance`, so every span, tempo and bar the plan is told is the
    // one the live callback would have told it. ⛔ **Never the loop brace:** an
    // export plays the song through once.
    let timing = crate::timing::timing_of(project);
    let mut transport = Transport::new(sample_rate);
    transport.set_tempo(timing.tempo);
    transport.set_signatures(timing.signatures);
    transport.play();

    // ⛔ **The lookahead the devices read** — `Wavelyne Smart Gate`, `Wavelyne Range Avoid`, `Wavelyne MIDI Modulator` — from
    // the same builder the live path uses, over THIS copy of the mixer: the
    // index is in its channel order.
    let arrangement = Arc::new(crate::mixer::arrangement_index(project, projection, &mixer));

    // ⛔⛔ **PLANS GO THROUGH A HANDOVER OF THE RENDER'S OWN, AS THEY DO LIVE.**
    //
    // ▶ Automation reaches a plan as a curve baked in when it is built, so a
    // curve that moves needs a new plan — and a new plan built from nothing
    // would rebuild every device and cut every reverb tail and held voice at
    // each rebuild. ⚠ The live path solves that with the scheduler's CARRY: a
    // plan built `to_graph_carrying` takes over the running devices at the
    // swap. This is that same mechanism, on a channel only this render holds.
    // ⛔ **Every plugin back where a fresh render starts, before the first
    // plan** — see `Plugins::rewind`: the file before this one went through
    // the same instances.
    plugins.rewind();
    let (scheduler, mut audio) = wavelyne_audio::schedule::channel::<RenderPlan>();
    let mut build = |mixer: &Mixer| -> Result<RenderPlan, BounceError> {
        let mut plan = mixer
            // ⛔⛔ **THE VOICES A BOUNCE IS GIVEN — THE CALLER'S** — TASK-368.
            //
            // ▶ **This line silently exported without the producer's plugins,
            // twice.** It read `.to_graph(MAX_BLOCK_FRAMES)` against an entry
            // point that defaulted the supplier (found by `/simplify`), and then
            // `&mut NoVoices` out loud: `bounce` runs on a worker thread and owns
            // no sandbox, so every bounce, stem and master came out missing every
            // VST 3 and CLAP on the session — the defect TASK-088D fixed for
            // playback, alive in the export path. ⚠ The caller hands them in
            // now; see `Plugins`.
            .to_graph_carrying(MAX_BLOCK_FRAMES, &mut *plugins, scheduler.carry())
            .map_err(|error| BounceError::Graph(format!("{error:?}")))?;
        // ⛔⛔ **THE SAME STEPS `publish_plan` MAKES.** A plan that reached the
        // renderer without its player bank, note bank or arrangement would
        // render silence for every clip and turn three devices into ordinary
        // ones — which is exactly what happened once when the recipe was
        // written twice.
        plan.set_sample_rate(f64::from(sample_rate));
        plan.set_players(Arc::clone(&players));
        plan.set_notes(Arc::clone(&notes));
        plan.set_arrangement(Arc::clone(&arrangement));
        // ⛔ **Rolling.** A player renders silence when the transport is
        // stopped, and an offline bounce has no transport to roll — so it is
        // told. Without this line every stem is silence and every gate that
        // only checks length passes.
        plan.set_rolling(true);
        plan.set_writing(false);
        plan.set_loop_span(None, None);
        // ⛔ TASK-424: across the export's own pool, when it brought one.
        plan.set_pool(pool.cloned());
        Ok(plan)
    };

    // ⚠ **Meters the bounce throws away.** `process` writes into them and
    // nothing offline reads them, but the argument is not optional — and a
    // shared set would let a silent bounce move the meters a producer is
    // watching.
    let meters = Meters::new(usize::from(CHANNELS));
    let beat = u64::from(project.ppq()) * SUBTICKS_PER_TICK;
    // ⛔ CRR-2: a song with a lane on a strip knob renders in blocks no longer
    // than the live worker's sweep, and sweeps the knobs every block — see
    // `STRIP_SWEEPS_PER_SECOND`. Every other song keeps `BLOCK_FRAMES`.
    let strip_lanes = crate::mixer::has_strip_lanes(project);
    let longest = if strip_lanes {
        usize::try_from(sample_rate / STRIP_SWEEPS_PER_SECOND)
            .unwrap_or(BLOCK_FRAMES)
            .clamp(1, BLOCK_FRAMES)
    } else {
        BLOCK_FRAMES
    };

    // ⛔ **The first sweep and the first plan come before the first block**,
    // because the plan is what says how late the output is — and so how much
    // this render holds. ⚠ A beat of curve, as every later sweep takes.
    // ⚠ The end of the window the curves were last swept over, in subticks.
    let mut automated_to = beat;
    let _ = projection.automate(project, &mut mixer, 0, beat);
    scheduler.publish(Box::new(build(&mixer)?));
    audio.take_pending();
    let latency = audio
        .current()
        .map_or(0, |plan| plan.output_latency() as usize);
    // ⛔ Review item 10 — the song, plus the frames the graph takes to deliver
    // its first one. They are dropped from the front below.
    //
    // ⚠ KNOWN LIMIT — final review of 2026-09-25 (item 5): the trim is the
    // FIRST plan's latency. A later plan built mid-render (a device whose
    // reported delay changes as automation reaches it, a lane that switches a
    // latent device in) can deliver later or earlier than this, and the rest
    // of the file then sits that many frames off the grid. Rare — delays are
    // reported once at load — and not refused; if it bites, compare each new
    // plan's `output_latency` with this one and refuse the export on a change.
    let total = frames.saturating_add(latency);

    // ⚠ A held render asks the machine for all of it here — see `Held`.
    sink.room(total, sample_rate)?;
    // ⛔ **One block's samples, reused** — TASK-422: what the render holds,
    // whatever the song's length.
    let mut block: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES * usize::from(CHANNELS));
    // ⛔⛔ **REVIEW ITEM 10 — THE GRAPH'S LATENCY, DROPPED FROM THE FRONT.** What
    // comes out first is the compensation filling, not the song; without this
    // every export started late by it and the MIDI beside it did not line up.
    let mut to_skip = latency.saturating_mul(usize::from(CHANNELS));
    let mut handed = 0usize;
    let mut done = 0usize;

    // ⛔ **The last quarter-second changes the pedal** (Freally MIDI Master's
    // review, 2026-10-12): a piano that rings a released note out
    // (`NoteMessage::ChangePedal`) was still sounding when the tail ran out,
    // and the file stopped on it. ⚠ Never before the song's end, so it goes
    // into each ring behind every note there, in order.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let quarter = (f64::from(sample_rate) * 0.25) as usize;
    let damp_at = total
        .saturating_sub(quarter)
        .max(frames.saturating_sub(tail_frames));
    let mut damped = false;

    // ⛔ **Flush-to-zero for the whole offline loop** — CRD20, as the device
    // callback runs. A reverb tail decaying into denormals costs a hundred
    // times a normal multiply on x86, and an export is nothing but tails at the
    // end. ⚠ Restored on drop; `!Send`, so it stays on this thread.
    let _flush = wavelyne_audio::denormal::Guard::new();
    while done < total {
        // ⛔ Review item 13 — never across a tempo mark; short inside a ramp.
        let wanted = tempo_block(&transport, sample_rate, longest.min(total - done));

        // ⛔⛔ **PER BLOCK, WHAT THE ENGINE DOES PER BLOCK** — CRAPP1.
        //
        // ▶ The render never called `set_span`, `set_tempo`, `set_seconds` or
        // `set_time_sig`, so every block believed it was at subtick zero at 120
        // BPM in 4/4: a note at tick zero played and never stopped, every other
        // note in the song never played, automation froze, and every synced
        // device ran at 120. ⚠ Mirrors `engine::render_block`: each span the
        // transport advanced through is told where it is by `RenderPlan::place`,
        // the engine's own door — tempo, metre and seconds at the span's start.
        let from = transport.position();
        let timeline = transport.advance(wanted);
        let to = transport.position();
        let ahead = to.saturating_add(beat);

        // ⛔ **Fill the rings and push the notes for this window before
        // rendering it**, in the order the live worker does. Reversing them
        // renders a block whose notes have not arrived yet, which is a bounce
        // that drops the first note of every clip. ⚠ To a beat past the block,
        // like the live worker, so a note-off on the boundary is not missed.
        playback.plan_notes(project, &notes, from, ahead);
        // ⛔⛔ **IA1 — AS MUCH AUDIO AS THE BLOCK WILL TAKE.** See
        // `Playback::fill_ahead`: one pass per block filled half of each one.
        playback.fill_ahead(project, &players, done as u64, wanted);
        // ⚠ The pedal lifted, as the MIDI door passes it on: the graph turns it
        // into `NoteMessage::ChangePedal` for every track's instrument.
        if !damped && done.saturating_add(wanted) > damp_at {
            damped = true;
            let lifted = [NoteEvent {
                at_subtick: from,
                message: Message::Control {
                    controller: 64,
                    value: 0,
                },
                tag: wavelyne_audio::notes::NO_TAG,
            }];
            for slot in 0..notes.len() {
                if let Some(ring) = notes.ring(slot) {
                    let _ = ring.push(&lifted);
                }
            }
        }

        // ⛔⛔ **THE FADER'S AUTOMATION, FOR THIS BLOCK** — CRAPP1. ▶ Nothing
        // swept automation for a bounce, so the copy carried whatever curve the
        // live worker had last built around the LIVE playhead, and the plan
        // read it at subtick zero. ⚠ `Projection::automate` is the live
        // worker's own sweep, over the same beat-ahead window, and a new plan
        // is built only when a curve actually moved — see `build` above.
        //
        // ⚠ **Swept a beat ahead, and again only when a block would run past
        // what was swept** — not every block. A curve that moves means a new
        // plan, and a plan per block would be a rebuild every 40 ms of song.
        let swept = if to > automated_to {
            automated_to = ahead;
            projection.automate(project, &mut mixer, from, ahead)
        } else {
            false
        };
        // ⛔⛔ **AND THE STRIP'S KNOBS EVERY BLOCK, WHEN ANY HAS A LANE** —
        // CRR-2. ⚠ A knob is one value per sweep, not a curve, so the beat-long
        // window above would hold it for a whole beat; `longest` keeps these
        // blocks to the live worker's sweep. A plan is built only when a knob
        // actually moved.
        let knobs_moved = strip_lanes && projection.automate_strips(project, &mut mixer, from);
        if swept || knobs_moved {
            scheduler.publish(Box::new(build(&mixer)?));
            audio.take_pending();
            // ⚠ The plan it replaced, freed here: there is no audio thread to
            // be careful of, and a ten-minute render would otherwise hold every
            // retired plan until it finished.
            scheduler.collect();
        }
        let Some(plan) = audio.current() else {
            break;
        };

        block.clear();
        let spans = timeline.spans();
        for (at, span) in spans.iter().enumerate() {
            // ⛔ **Per SPAN, and the end of each is the start of the next** —
            // the engine's rule, see `render_block`. ⛔ The metre too, per span
            // (TASK-361): it was set once per block, from the block's start.
            let end = spans.get(at + 1).map_or(to, |next| next.start_subtick);
            plan.place(&transport, span.start_subtick, end);
            // ⚠ **`render_offline_into`**, a span at a time into the block.
            render_offline_into(plan, span.frames, CHANNELS, &meters, &mut block)?;
        }
        let produced = block.len() / usize::from(CHANNELS);
        if produced == 0 {
            // ⛔ A plan that renders nothing would loop for ever. Stopping and
            // returning what there is beats a bounce that never finishes.
            break;
        }
        // ⚠ The latency's frames dropped from the front, then the rest on.
        let skipping = to_skip.min(block.len());
        to_skip -= skipping;
        if skipping < block.len() {
            sink.take(&block[skipping..])?;
            handed += (block.len() - skipping) / usize::from(CHANNELS);
        }
        done += produced;
        // ⚠ **Per block, not per sample.** A block at 48 kHz is tens of
        // milliseconds; a figure per sample would be forty-eight thousand
        // writes a second to a courier read at sixty.
        #[allow(clippy::cast_possible_truncation)]
        report(((done as u64 * 1_000) / total.max(1) as u64) as u32);
    }
    Ok(handed)
}

/// ⛔⛔ **THE ARRANGED SONG, PER TRACK AND SUMMED** — [`stems_hosted`] with
/// nobody's plugins, for the gates: every VST 3 and CLAP is a placeholder.
///
/// ⚠ `report` is each render's own parts per thousand, as it always was.
///
/// # Errors
/// [`BounceError`].
pub fn stems(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    report: crate::exporting::Permille<'_>,
) -> Result<Vec<Stem>, BounceError> {
    stems_hosted(
        project,
        mixer,
        projection,
        sample_rate,
        &mut NoVoices,
        &|progress| report(progress.permille),
    )
}

/// ⛔ **How many parts [`stems_hosted`] renders**: the mix, and one per track
/// with anything on it — asked before a render, so a song a phone cannot take
/// is refused before a minute is spent on it.
#[must_use]
pub fn stem_count(project: &Project) -> usize {
    1 + stem_tracks(project).len()
}

/// ⚠ **Only tracks with something on them.** A stem of an empty track is a
/// silent file on somebody's phone and a strip on the mixer that does nothing —
/// and the spec's § 1 says the strip count is *discovered*.
fn stem_tracks(project: &Project) -> Vec<(TrackId, String)> {
    project
        .tracks()
        .into_iter()
        .filter(|track| !project.clips_on(track.id).is_empty())
        .map(|track| (track.id, track.name.clone()))
        .collect()
}

/// ⛔⛔ **THE ARRANGED SONG, PER TRACK AND SUMMED, WITH THE PRODUCER'S
/// PLUGINS IN IT — WHAT A PHONE IS SENT** (MixSir, TASK-437).
///
/// The mix is first, then one stem per track that has anything on it. ▶ Its
/// production caller is `src-tauri`'s `phone_pair`, which hands it
/// `hosting::OfflineVoices` — an instance of each plugin of the render's own,
/// started from what the session's holds now (TASK-368's rule), at the phone's
/// 48 kHz. ⚠ The plugins are rewound before every part ([`render_hosted`]), so
/// a reverb from the mix never rings into the top of a stem.
///
/// ⚠ **`report` says *file N of M*** ([`crate::exporting::Bouncing`]), the
/// numbers the export bar draws — M is [`stem_count`].
///
/// ⚠ `companion::export` is the export a producer actually has, and its header
/// says why it cannot reuse this: this skips empty tracks and renders a muted
/// one as silence. **The two are not substitutes.**
///
/// ⚠ **The mix is sent even when a producer only wants the stems, and the stems
/// even when they only want the mix** — the spec's § 7: *"send stems even when
/// the producer only wants the mix. The mix is then just the stems at unity, and
/// the difference costs one download instead of two."*
///
/// # Errors
/// [`BounceError`].
pub fn stems_hosted(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    sample_rate: u32,
    plugins: &mut dyn Plugins,
    report: &dyn Fn(crate::exporting::Bouncing),
) -> Result<Vec<Stem>, BounceError> {
    let tracks = stem_tracks(project);
    let files = u32::try_from(tracks.len() + 1).unwrap_or(u32::MAX);
    // ⛔ **The mix first**, because it is the object the phone opens on (§ 6:
    // *"the mix is the default object"*); then each track soloed through the
    // same master chain, so the stems sum to the mix.
    let parts = std::iter::once((None, project.name().to_owned()))
        .chain(tracks.into_iter().map(|(id, name)| (Some(id), name)));

    let mut out = Vec::new();
    for (file, (track, name)) in (1..).zip(parts) {
        let progress = |permille: u32| {
            report(crate::exporting::Bouncing {
                file,
                files,
                permille,
            });
        };
        let samples = render_hosted(
            project,
            mixer,
            projection,
            sample_rate,
            track,
            Reading::Audible,
            // ⚠ **No tail here.** What the phone receives is the song, and a
            // part that ran on past it would pad every stem with silence. The
            // companion export is where `ExportSettings::tail_seconds` applies.
            0,
            plugins,
            &progress,
        )?;
        out.push(Stem {
            track,
            name,
            samples,
            sample_rate,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_audio::transport::{TempoMap, TempoPoint};

    /// ⛔⛔ **Review item 9 — TEN MINUTES AT EVERY RATE THE PRODUCT OFFERS**, and
    /// one second past it is refused in minutes and seconds.
    #[test]
    fn the_cap_is_ten_minutes_at_every_offered_rate() {
        for rate in wavelyne_audio::device::PREFERRED_RATES {
            let cap = max_song_frames(rate);
            assert_eq!(cap, rate as usize * 600, "at {rate} Hz");
            assert!(check_length(cap, rate).is_ok(), "ten minutes at {rate} Hz");
            match check_length(cap + usize::try_from(rate).unwrap_or(0), rate) {
                Err(BounceError::TooLong {
                    minutes: 10,
                    seconds: 1,
                    limit: 10,
                }) => {}
                other => panic!("ten minutes and a second at {rate} Hz: {other:?}"),
            }
        }
    }

    /// ⛔ **The memory refusal names the minutes and the rate** — the owner's
    /// words, 2026-09-25.
    #[test]
    fn a_memory_refusal_names_the_minutes_and_the_rate() {
        let said = no_memory(580 * 192_000, 192_000, 1).to_string();
        assert!(said.contains("9 min 40 s"), "{said}");
        assert!(said.contains("192 kHz"), "{said}");
        let said = no_memory(90 * 44_100, 44_100, 2).to_string();
        assert!(said.contains("1 min 30 s"), "{said}");
        assert!(said.contains("44.1 kHz"), "{said}");
    }

    /// ⚠ The one platform whose figure is a file.
    #[test]
    fn mem_available_is_read_out_of_meminfo() {
        let meminfo = "MemTotal:       16318340 kB\nMemFree:         1234567 kB\nMemAvailable:    8000000 kB\nBuffers:          123 kB\n";
        assert_eq!(mem_available(meminfo), Some(8_000_000 * 1_024));
        assert_eq!(
            mem_available("MemTotal: 1 kB\n"),
            None,
            "no MemAvailable line"
        );
        assert_eq!(mem_available("MemAvailable: lots\n"), None);
    }

    /// ⛔ **More than any machine has is refused up front** — a petabyte, which
    /// no allocator grants — and what every machine has is not.
    #[test]
    fn what_no_machine_has_is_refused_and_what_every_machine_has_is_not() {
        assert!(
            matches!(
                can_hold(1_usize << 47, 48_000, 1),
                Err(BounceError::NoMemory { .. })
            ),
            "a petabyte render was not refused"
        );
        assert!(
            can_hold(48_000, 48_000, 3).is_ok(),
            "one second was refused"
        );
    }

    /// A rolling transport at 48 kHz with `points` for a tempo map.
    fn rolling(points: &[TempoPoint]) -> Transport {
        let mut map = TempoMap::new(120.0);
        for point in points {
            map.set(*point);
        }
        let mut transport = Transport::new(48_000);
        transport.set_tempo(map);
        transport.play();
        transport
    }

    /// ⛔⛔ **Review item 13 — A BLOCK ENDS AT THE NEXT TEMPO MARK.**
    #[test]
    fn a_block_ends_at_the_next_tempo_mark() {
        let mark = 100;
        let mut transport = rolling(&[TempoPoint {
            tick: mark,
            bpm: 60.0,
            curve: TempoCurve::Instant,
        }]);
        let mut blocks = 0;
        while transport.tick() < mark {
            let frames = tempo_block(&transport, 48_000, BLOCK_FRAMES);
            let before = transport.tick();
            let _ = transport.advance(frames);
            if transport.tick() >= mark {
                // ⛔ The block that reached the mark stopped AT it: within one
                // frame's worth of ticks, not a block's.
                let rate = transport.tempo().subticks_per_sample(before, 48_000);
                let over = transport
                    .position()
                    .saturating_sub(mark * SUBTICKS_PER_TICK);
                #[allow(clippy::cast_precision_loss)]
                let frames_over = over as f64 / rate;
                assert!(
                    frames_over < 1.0,
                    "the block ran {frames_over} frames past the mark"
                );
            }
            blocks += 1;
            assert!(blocks < 1_000, "the render never reached the mark");
        }
        // ⚠ And past the last mark, full blocks again.
        assert_eq!(tempo_block(&transport, 48_000, BLOCK_FRAMES), BLOCK_FRAMES);
    }

    /// ⛔ **Review item 13 — inside a ramp a block is short**, and outside one
    /// it is not.
    #[test]
    fn a_block_inside_a_ramp_is_short() {
        let ramp = rolling(&[
            TempoPoint {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: 100_000,
                bpm: 60.0,
                curve: TempoCurve::Instant,
            },
        ]);
        assert_eq!(tempo_block(&ramp, 48_000, BLOCK_FRAMES), RAMP_BLOCK_FRAMES);
        let flat = rolling(&[]);
        assert_eq!(tempo_block(&flat, 48_000, BLOCK_FRAMES), BLOCK_FRAMES);
    }

    /// ⛔⛔ **A KEY'S SOURCE IS READ BY AN EXPORT, HEARD OR NOT** — `/code-review`,
    /// Phase M2 (A2-2).
    ///
    /// ▶ Live, a sidechain key is tapped before its source's fader, so a muted
    /// beat still keys the vocal's plugin. The export read the audible tracks
    /// and their note sources only — so a muted key, or one left out of a stem
    /// export's solo, was never read, and the keyed plugin heard silence in
    /// every export it heard the beat in live. ⚠ Both edges, to the end: the
    /// muted Beat is a MIDI track playing a muted Arp's notes, so the beat the
    /// key needs is the arp's too.
    #[test]
    fn an_export_reads_the_tracks_a_key_hears_muted_or_not_soloed() {
        use wavelyne_project::id::AuthorId;
        use wavelyne_project::ops;
        use wavelyne_project::track::{Track, TrackKind};

        let mut project = Project::new(AuthorId::new(), "Keyed", 0);
        let mut vocal = Track::new(TrackKind::Audio, "Vocal");
        let mut beat = Track::new(TrackKind::Midi, "Beat");
        let mut arp = Track::new(TrackKind::Midi, "Arp");
        let other = Track::new(TrackKind::Audio, "Guitar");
        let ids = [vocal.id, beat.id, arp.id, other.id];
        vocal.input.key_from = Some(beat.id);
        beat.input.notes_from = Some(arp.id);
        beat.muted = true;
        arp.muted = true;
        for (at, track) in [vocal, beat, arp, other].into_iter().enumerate() {
            project
                .commit(ops::add_track(track), i64::try_from(at).unwrap_or(0))
                .expect("the track is valid")
                .expect("and it changed something");
        }
        let [vocal, beat, arp, guitar] = ids;

        let mut mixer = Mixer::new();
        let mut projection = Projection::default();
        projection.apply(&project, &mut mixer);
        let read = tracks_to_read(&project, &mixer, &projection);
        assert!(
            read.contains(&beat),
            "⛔ the muted Beat the Vocal is keyed from was not read: the keyed plugin hears \
             silence in the export and the beat live"
        );
        assert!(
            read.contains(&arp),
            "⛔ the Arp whose notes the key plays was not read: the walk does not go on past \
             a key"
        );
        assert!(read.contains(&vocal) && read.contains(&guitar));

        // ⚠ And a stem: the Vocal soloed alone, the Beat unmuted and not soloed.
        let mut unmuted = project.track(beat).expect("the beat is there").clone();
        unmuted.muted = false;
        project
            .commit(ops::replace_track(unmuted), 9)
            .expect("valid")
            .expect("changed");
        projection.apply(&project, &mut mixer);
        let channel = projection.channel_of(vocal).expect("the vocal has a strip");
        mixer.press_solo(channel, SoloMode::Exclusive);
        let read = tracks_to_read(&project, &mixer, &projection);
        assert!(
            read.contains(&beat),
            "⛔ the Vocal's stem did not read the Beat it is keyed from"
        );
        assert!(
            !read.contains(&guitar),
            "the solo let through a track nothing in the stem hears"
        );
    }
}
