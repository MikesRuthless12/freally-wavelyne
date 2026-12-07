//! The render graph: what the audio thread walks, and how it is built.
//!
//! ⛔ **A plan is built once, off the audio thread, and is never edited.** There
//! is no `add_node` on a [`RenderPlan`] and there never will be. Adding a track
//! builds a *new* plan and hands it over ([`crate::schedule`]); the audio thread
//! reads the one it has and swaps to the new one at a block boundary. That is
//! the whole architecture, and every other property below falls out of it.
//!
//! ⛔ **`process` allocates nothing, and the shape is what guarantees it rather
//! than a rule somebody follows.** The plan carries its own scratch — sized when
//! it was built, on the thread that is allowed to allocate — so there is nothing
//! for the audio thread to reach for. `crates/wavelyne-audio/tests/audio_thread.rs`
//! is the gate that proves it, and it was written against this module before the
//! graph got complicated.
//!
//! ## Why the buffers live in the plan
//!
//! The obvious layout is an `Arc<RenderPlan>` shared between the two threads,
//! with the audio thread keeping its scratch beside it. It does not work, for
//! two reasons that both end in an allocator call on the wrong thread:
//!
//! 1. A new plan may need **more** buffers than the old one, and growing the
//!    scratch is an allocation — on the audio thread, at the moment a user adds
//!    a track, which is exactly when they are listening.
//! 2. Dropping the last `Arc` **deallocates**, and with a shared `Arc` there is
//!    no way to be sure the audio thread is not the one holding it.
//!
//! Transferring **ownership** removes both. The scheduler allocates the plan and
//! its scratch together; the audio thread takes the whole thing and hands the
//! old one back to be freed by the thread that made it. It also means `process`
//! can take `&mut self` honestly — the audio thread really does have the plan to
//! itself — instead of threading interior mutability through a shared object.
//!
//! ## Buffer reuse, and where it does not help
//!
//! [`GraphBuilder::build`] runs a linear-scan allocation over the topological
//! order: a buffer returns to the free list after its last consumer. A **chain**
//! of sixty-four devices therefore costs three buffers rather than sixty-five.
//! ⚠ It is also the reason a node's output buffer is never one of its own live
//! inputs, which `process` relies on.
//!
//! ⛔ **It does nothing for a wide bus, and that is arithmetic rather than a
//! bug.** A thousand tracks summed into one master are all live at the instant
//! the sum runs — none of them can be released until their only consumer has
//! read them — so the plan holds a thousand and one buffers. This module's
//! comment claimed "a hundred tracks into a bus needs a handful" until
//! 2026-08-25, when `a_thousand_tracks_build_and_render` was written and
//! reported 1 001. The chain test had been passing all along and was measuring a
//! different shape.
//!
//! ⚠ **The cost is bounded and it is small**: scratch is `buffers × max_frames
//! × 4` bytes, so a thousand tracks at a 512-frame block is about 2 MB and two
//! thousand is about 4 MB. That is why this is recorded rather than fixed.
//!
//! ⚠ **If it ever does matter, the fix is a fused sum**, not a cleverer
//! allocator: render each contributor, add it into an accumulator and release
//! its buffer immediately, so a bus of any width costs two. It changes the
//! scheduler rather than the allocation pass, so it is a real piece of work and
//! it needs a measurement asking for it first.
//!
//! ## ⛔⛔ Lanes: tracks rendered across cores (TASK-384A)
//!
//! ▶ **One thread rendered every track.** Twenty-four instrument tracks took
//! 137 % of the block on a quiet machine and over 300 % on a busy one
//! (`tests/the_busiest_project.rs`), and 99 % of that is inside the
//! instruments, which do not read one another.
//!
//! ⛔ **A LANE is one channel's nodes, rendered on another thread for one
//! block.** [`GraphBuilder::set_lane`] tags what `Mixer::to_graph` builds for
//! each channel; [`GraphBuilder::build`] keeps a channel as a lane only when it
//! is CLOSED (every input of every node is inside it) and holds a stock device
//! — see [`GraphBuilder::lanes`] for what keeps one on the calling thread.
//! Everything else is the TRUNK: the one-pass order, where each node a lane
//! hands outward becomes an import.
//!
//! ```text
//!  per block   lend     the plan's devices and delay lines move INTO each lane (swaps)
//!              send     every lane onto the pool's queue; wake the workers —
//!                       only for a heavy block (`PoolOptions::engage`)
//!              help     the calling thread takes lanes off the same queue too
//!              trunk    in order; an import waits for ITS lane only, then copies
//!              home     every lane back; the devices and lines move back out
//! ```
//!
//! ⚠ **Lent for one block, never owned by a worker.** Between two blocks the
//! plan is whole, so the swap that hands a new plan the running devices (ST1,
//! `crate::rack`) and the compensation lines (R1, [`RenderPlan::take_over`]) is
//! exactly what it was. ⛔ **And the output is the one-pass output, bit for
//! bit**: a lane is the same step code over the same data, the trunk sums the
//! imports in the same input order, and a worker renders in its dispatcher's
//! float mode (`crate::denormal`). `tests/tracks_render_across_cores.rs` holds
//! it at every block length. With no pool the lanes render inline — the
//! one-thread path is the same code, not a second implementation.
//!
//! ## ⛔⛔ Waves: a lane that reads lanes (TASK-424)
//!
//! ▶ **A keyed track and every bus rendered on the calling thread**, one after
//! another, because each reads another channel. The busiest studio (a ducker
//! keyed by the drums on eight strips, two returns, a master chain) had three
//! lanes of twenty channels and took 530 % of the period on the pool.
//!
//! ⛔ **A channel whose every outside input is an export of a lane found
//! before it is a lane too** ([`GraphBuilder::lanes`], found in passes): it
//! IMPORTS those exports, copied into its own buffers before its first step.
//! It waits for the lanes it reads — the block starts with the lanes that
//! wait for none on the queue, and as each comes home the calling thread
//! releases the lanes waiting for it ([`release`]: their imports gathered,
//! then out) — so a bus renders once its children are home, and a track
//! keyed by the kick once the kick is. ⚠ **A keyed device splits its track**
//! ([`GraphBuilder::add_stock_device`]): what comes before it is a lane
//! beside the key's, only the device and after it wait. A channel that reads
//! the trunk stays on the trunk, as before. ⛔ **The same bits**: an import is
//! the export's block, copied; `tests/tracks_render_across_cores.rs` holds the
//! keyed halves and the buses to the one pass.

use std::collections::VecDeque;
// ⛔ **The crate's one door to the registry** (`one_door_to_a_stock_device`): a stock device is
// built here, and an old project's moved defaults are read here — the rack takes `moved_default`
// from this module rather than asking the registry itself.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
pub(crate) use wavelyne_dsp::registry;

/// Which node, within one plan.
///
/// ⚠ A plain index. Ids are not stable across plans and are not meant to be —
/// the mixer's own [`crate::mixer`] ids are what survives a rebuild.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

/// ⛔⛔ **A TRACK'S KEY, OFFERED TO A STOCK DEVICE'S SIDE CHAIN** — TASK-416.
///
/// ⚠ What [`GraphBuilder::add_stock_device`] needs to level the key with the
/// signal: both arrival times, measured the same way — how many frames after
/// the moment they were played each reaches the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sidechain {
    /// ⛔ The key: the source track's strip after its devices and before its
    /// fader (`Channel::key_from`), already rendered.
    pub node: NodeId,
    /// How late the key arrives, in frames — the source's own latency.
    pub late: u32,
    /// How late the signal arrives at the device, in frames — what reaches the
    /// strip's sum and the devices before this one.
    pub signal_late: u32,
}

/// Which scratch buffer a step reads or writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BufferId(pub u32);

/// The most nodes one plan may hold.
///
/// ⛔ **A guard against untrusted input, NOT a product limit.** A plan is built
/// from a project file and a project file is untrusted (HANDOFF trap 3):
/// without a bound, a corrupt or hostile file is a topological sort over an
/// arbitrary node count and an allocation to match. The bound has to exist. What
/// it must never do is decide how big a session a producer may build.
///
/// ⚠ **Raised from 8 192 on 2026-08-25, and the reason is worth keeping.**
/// `prd.md` FR-013 and FR-033 both say *unlimited* tracks and channels, and the
/// owner confirmed it. 8 192 was comfortable for Phase 2, where a track is two
/// nodes — but from Phase 6 every hosted plugin and every stock device is a node
/// too, so a chain of six puts a track at roughly eight. That is 1 000 tracks,
/// which is a ceiling a real session could reach, and it would have arrived as a
/// mystifying "too many nodes" four phases after the number was chosen.
///
/// ⚠ 65 536 `Step`s is a few megabytes, so this is still a real guard: a file
/// claiming four billion nodes is refused before anything is allocated, which is
/// the only thing the bound was ever for.
pub const MAX_NODES: usize = 65_536;

/// About how many nodes a track costs once Phase 6 gives it a device chain.
const NODES_PER_TRACK_WITH_A_FULL_CHAIN: usize = 8;

/// A session size that is large but not absurd, and that must keep working.
const TRACKS_A_REAL_SESSION_MIGHT_HAVE: usize = 2_000;

/// ⛔ **The ceiling must never become a product limit** — checked at compile
/// time, not in a test.
///
/// ⚠ This started as a `#[test]` and clippy was right to reject it: both sides
/// are constants, so it could only ever have one answer, and a test is the wrong
/// tool for a claim the compiler can settle. As a `const` assertion, lowering
/// `MAX_NODES` for a memory saving **fails the build** with this message rather
/// than passing CI and reaching a producer at track 900.
const _: () = assert!(
    MAX_NODES >= NODES_PER_TRACK_WITH_A_FULL_CHAIN * TRACKS_A_REAL_SESSION_MIGHT_HAVE,
    "MAX_NODES is a guard against a corrupt file, not a product limit: it has been \
     lowered far enough to cap a session a real producer could build. FR-013 and \
     FR-033 both say unlimited tracks."
);

/// The largest block a plan is prepared to render.
///
/// ⛔ Scratch is allocated for this, once, when the plan is built. A callback
/// that arrives with more frames than this is clamped rather than served, and
/// [`RenderPlan::process`] says so — growing here would be an allocation on the
/// audio thread, which is the one thing this module exists to prevent.
pub const MAX_BLOCK_FRAMES: usize = 8_192;

/// ⛔ **The most buffers a lane may use inside itself** — TASK-384A.
///
/// ⚠ A worker's scratch is sized for this, once, when the pool starts: a lane
/// cannot grow it, because growing is an allocation on the thread the audio
/// thread is waiting for. A track needs three or four (its inputs, its sum,
/// its chain); one that needs more stays on the trunk, where the plan's own
/// scratch was sized for it.
///
/// ⛔ **Sixteen since TASK-424**, when a bus became a lane: a return fed by
/// nine strips sums nine imports at once, and keeps a buffer or two for its
/// chain. ⚠ A worker's scratch is 16 × 2 × 8,192 `f32`s, a megabyte, once.
pub const LANE_BUFFERS: usize = 16;

/// ⛔ **The lane tags a keyed device's split takes** — TASK-424, see
/// [`GraphBuilder::add_stock_device`]: above every channel index a mixer gives.
const SPLIT_TAGS: u32 = 1 << 31;

/// What one node does with its inputs.
///
/// ⚠ Deliberately small at Phase 2. Instruments, effects and plugin nodes are
/// Phases 6 and 7; what is here is the set needed to open a device, pass a
/// signal through a fader and hear it, which is what this phase is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodeKind {
    /// Fills its buffer with zeroes. The root of a track with nothing on it.
    Silence,
    /// Copies one channel of the device's input block.
    ///
    /// ⚠ A channel index that the open stream does not have renders silence
    /// rather than failing. An interface reconnecting with fewer inputs is
    /// ordinary (TASK-035) and must not stop the transport.
    Capture {
        /// Which channel of the incoming interleaved block.
        channel: u16,
    },
    /// Sums its inputs and multiplies by a linear gain.
    ///
    /// ⚠ **Linear, not decibels.** The conversion happens once, where a human
    /// typed the number; a `powf` per block per channel is a real cost and a
    /// real rounding difference from the value the fader is drawing.
    Gain {
        /// Multiplier. `1.0` is unity.
        gain: f32,
        /// ⛔ **Where this channel sits in the image**, `-1.0` to `1.0` — and
        /// there was nowhere to put it until the graph had two lanes.
        ///
        /// ▶ `mixer.rs` applied the pan law once, at the master, under a
        /// comment saying per-channel panning "arrives with the stereo graph in
        /// Phase 4". It did not arrive, so every strip's pan control moved a
        /// number that reached nothing.
        ///
        /// ⚠ Two laws in the product — [`crate::mixer::pan_gains`] and
        /// [`crate::mixer::balance_gains`] — and the `Gain` arm of
        /// [`RenderPlan::process`] is the only place either is applied.
        pan: f32,
        /// Which of the two laws [`Self::Gain::pan`] obeys. See [`PanLaw`].
        pan_law: PanLaw,
        /// ⛔ **Which curve moves it**, as an index into the plan's own table
        /// — TASK-058.
        ///
        /// ⛔ **An INDEX, not the curve.** A `Curve` is a fixed-size array of
        /// 64 breakpoints — about a kilobyte — and `NodeKind` is `Copy` and read
        /// out of the step list once per node per block. Inlining it here made
        /// every node in the graph a kilobyte and copied all of it per block,
        /// automated or not. Clippy said so, and it was right.
        ///
        /// ⚠ `None` is the ordinary case — a fader nobody has automated — and
        /// it takes the cheap path: one multiply by a constant.
        automation: Option<u32>,
        /// ⛔⛔ **Which side of the Audio ↔ MIDI balance this node carries** —
        /// TASK-393B: set on a track's balance stage alone, where its signal
        /// leaves its devices (`Mixer::to_graph`), and `None` for every fader
        /// and send. ⚠ The block's glide for that side ([`Moment::balance`])
        /// multiplies it, sample by sample while it moves; a plan nobody
        /// attached a [`crate::balance::Balance`] to — every export — plays it
        /// at unity.
        balance: Option<crate::balance::Side>,
    },
    /// Sums its inputs. A bus.
    Sum,
    /// Sums its inputs into one channel of the device's output block.
    Emit {
        /// Which channel of the outgoing interleaved block.
        channel: u16,
    },
    /// ⛔ **Plays one track's clips**, from the ring a worker fills.
    ///
    /// ⛔ **The whole reason an arrangement can be heard.** Until this node
    /// existed `Mixer::to_graph` built the render plan from channels alone —
    /// nothing read a clip into the audio graph at all, so a clip a producer had
    /// recorded, placed, drawn, saved and undone was **silent by construction**.
    /// The transport rolled, the playhead moved, the meters worked, and the
    /// arrangement was a picture of a session nobody could hear.
    ///
    /// ⚠ It reads a ring and does nothing else: no file, no seek, no decode,
    /// no gain. See [`crate::player`] — a file read in the callback is the single
    /// worst thing that could be added to this codebase.
    ///
    /// ⚠ A slot the bank does not have renders silence rather than panicking:
    /// a project can shrink between a publish and the block that plays it.
    Player {
        /// Which of [`crate::player::PlayerBank`]'s streams to drain.
        slot: u32,
    },
    /// ⛔ **The MIDI note stream's end** — the half of TASK-053A that was
    /// carried.
    ///
    /// ⛔ **AND SINCE PHASE 7 IT MAKES A SOUND.** TASK-053A split audio from
    /// MIDI and said so: *"a MIDI clip cannot sound without an instrument, and
    /// the stock instruments are TASK-076–TASK-079 in Phase 7. So this task
    /// builds the note stream … and Phase 7 puts something at the end of it."*
    /// This is the end of it, and [`Self::Instrument::device`] is the something:
    /// the node drains its track's events for the span being rendered, hands
    /// them to a stock instrument at their own frame, and writes what it
    /// renders.
    ///
    /// ⚠ **Draining is not a no-op.** The ring keeps the count of notes that
    /// are sounding from the events taken out of it, which is what an
    /// instrument will voice and the only thing that can prove the stream is
    /// alive. A ring nobody drains is trap 10 with a lock-free queue in front
    /// of it.
    ///
    /// ⚠ A slot the bank does not have renders silence rather than panicking,
    /// exactly as [`NodeKind::Player`] does.
    Instrument {
        /// Which of [`crate::notes::NoteBank`]'s streams to drain.
        slot: u32,
        /// ⛔ **The note devices that run BEFORE the instrument**, as a range
        /// into [`RenderPlan::note_chain`].
        ///
        /// ▶ **A range rather than a `Vec` per node**, because a node is copied
        /// into the plan and a `Vec` in it would be an allocation the audio
        /// thread could reach. The chain itself is one flat array built with
        /// the plan.
        ///
        /// ⚠ An empty range is a track with no note devices, which is most of
        /// them: the instrument hears exactly what the arrangement holds.
        note_chain: (u32, u32),
        /// ⛔⛔ **THE AUDIO EFFECTS ON THIS TRACK THAT HEAR ITS NOTES** — a range into
        /// [`RenderPlan::note_chain`], after the note devices', of the rack slots this node hands
        /// what left the note chain, every block ([`crate::rack::DeviceRack::hand_notes`]),
        /// before any of them runs.
        ///
        /// ▶ An instrument was the only device the graph handed notes to, so an effect that
        /// answers MIDI — a compressor's note trigger, a filter's MIDI source, a voice changer
        /// played from the keys — ran every block with none, and its controls were dead in the
        /// app. ⚠ Empty for nearly every track: only a device that says it hears notes
        /// (`StockDevice::takes_notes`, `ForeignDevice::takes_notes`) is in it, put there by
        /// [`GraphBuilder::add_stock_device`] and [`GraphBuilder::add_foreign_device`].
        listeners: (u32, u32),
        /// ⛔ **Which of the plan's rack slots turns those notes into sound** —
        /// Phase 7, and the thing this variant's own comment has been waiting
        /// for since Phase 5.
        ///
        /// ⚠ `None` is a track with notes and no instrument on it, which is an
        /// ordinary state — a producer draws a part before choosing a sound.
        /// It renders silence and still DRAINS, so the stream stays alive and
        /// the notes are not replayed the moment an instrument is added.
        device: Option<u32>,
        /// ⛔ **Which channel's future the note chain and the instrument are
        /// told about** — see [`NodeKind::Device::channel`].
        ///
        /// ⚠ It matters here as much as on an effect: `Wavelyne Smart Gate`'s key source is a
        /// note-on read ahead, and a note device that will one day follow the
        /// chord track needs to know whose chord track.
        channel: u32,
        /// ⛔⛔ **WHERE THIS TRACK'S PLUGIN OUTPUT IS PUBLISHED** — TASK-088C.
        ///
        /// ⚠ **`None` for nearly every track**, because a bus costs
        /// `MAX_BLOCK_NOTES` notes and is only worth having when somebody is
        /// listening. `Mixer::to_graph` allocates one only for a channel
        /// another channel names.
        ///
        /// ▶ What is published is what leaves the note chain **and** what the
        /// instrument emitted — which together are what a producer means by
        /// "that track's output", and what Live's *"Plug-in Output"* gives them.
        emits_to: Option<u32>,
        /// ⛔⛔ **WHOSE PLUGIN OUTPUT THIS TRACK ALSO PLAYS** — TASK-088C.
        ///
        /// ⚠ **Additive**: these notes arrive alongside the track's own clips,
        /// not instead of them. ⛔ The source channel is guaranteed to have
        /// rendered already — `Mixer::build_order` makes the route an ordering
        /// edge — so the bus holds THIS block's notes rather than last one's.
        notes_from: Option<u32>,
        /// ⛔⛔ **IS THIS THE ARMED TRACK?** — TASK-089.
        ///
        /// ▶ **The last stage of a pipeline that had none.** A plugin's notes
        /// could be emitted, carried across the pipe and routed to a track, and
        /// still not be **kept** — a producer could hear an arpeggiator through
        /// their own instrument and have nothing to edit afterwards.
        ///
        /// ⚠ **A flag on the node, set when the plan is built**, because arming
        /// commits an `Operation` and rebuilds the plan anyway. Reading a shared
        /// atomic per block would be the same answer at more cost.
        capture: bool,
    },
    /// ⛔ **Holds its input back by a whole number of frames** — TASK-072.
    ///
    /// ⛔ **This is what plugin-delay compensation actually IS.** The
    /// arithmetic in [`crate::pdc`] decides how much; this node is where it
    /// happens. A host that computed the numbers and never inserted the lines
    /// would be a host whose PDC is a readout — which is the exact shape
    /// Phase Gate 5 kept finding, and why the null test drives the real plan
    /// rather than the arithmetic.
    ///
    /// ⚠ **An INDEX, not the line**, for the same reason `Gain::automation` is:
    /// a line is a buffer of up to ten seconds and `NodeKind` is `Copy` and
    /// read out of the step list once per node per block.
    ///
    /// ⚠ A line the plan does not have passes its input through unchanged
    /// rather than panicking — the same rule every other slot-holding node
    /// follows.
    Delay {
        /// Which of the plan's delay lines to run this through.
        line: u32,
    },
    /// ⛔ **Runs one of Wavelyne's own devices** — Phase 7.
    ///
    /// ⛔ **This is the node whose absence would have made all of `wavelyne-dsp`
    /// a mechanism with no caller.** Seventy-five devices, a registry, a
    /// parameter model and a gate suite are worth nothing in the shipped
    /// application until a block of audio goes through one, and this is where
    /// it does. See [`crate::rack`].
    ///
    /// ⚠ **An INDEX, not the device**, for the same reason `Gain::automation`
    /// and `Delay::line` are: `NodeKind` is `Copy` and read out of the step
    /// list once per node per block, and a device is a great deal larger than
    /// a `u32`.
    ///
    /// ⚠ A slot the rack does not have passes its input through unchanged
    /// rather than panicking — the rule every other slot-holding node here
    /// already follows.
    Device {
        /// Which of the plan's [`crate::rack::DeviceRack`] slots to run.
        slot: u32,
        /// ⛔ **Which channel's future this device is told about**, as an index
        /// into [`crate::arrangement::ArrangementIndex::tracks`].
        ///
        /// ▶ **This field is what makes `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay`
        /// real.** They read `Context::lookahead`, and the graph filled it with
        /// `Lookahead::default()` — all `None` — because a node knew its rack
        /// slot and nothing else. A device cannot be told what is coming on its
        /// track without knowing which track it is on.
        ///
        /// ⚠ [`u32::MAX`] for a node the projection could not place, which
        /// sees an empty lookahead rather than channel zero's.
        channel: u32,
    },
}

/// ⛔ **The most note events one span may deliver.**
///
/// ⚠ A block is a few milliseconds. Sixty-four events in one is a chord and
/// its release many times over; more than that in three milliseconds is a
/// pattern nobody wrote. The rest wait for the next span rather than being
/// dropped — the ring keeps them and the cursor does not move past them.
pub const MAX_BLOCK_NOTES: usize = 64;

/// ⛔ **Two note bounds, and they are not the same number on purpose.**
///
/// [`MAX_BLOCK_NOTES`] is how many events one block can *drain from the ring* —
/// what the arrangement holds. `wavelyne_dsp::device::MAX_BLOCK_NOTES` is how many
/// a note *device* may emit, which is larger because a note chain multiplies:
/// four held notes into an arpeggiator at a thirty-second is a great many more
/// than four.
///
/// ⚠ The device's bound must never be the smaller of the two, or a chain with
/// no devices in it could overflow on pass-through alone.
const _: () = assert!(MAX_BLOCK_NOTES <= wavelyne_dsp::device::MAX_BLOCK_NOTES);

/// ⛔⛔ **AND THE SCRATCH A NOTE CHAIN WRITES INTO IS THE LARGER ONE.**
///
/// ▶ **This relationship was violated and it panicked the audio thread.**
/// `timed_scratch` was sized by [`MAX_BLOCK_NOTES`] (64) while `NoteStream`
/// bounds emission by `note_pair`'s half (`wavelyne_dsp`'s 256) — so an arpeggiator
/// that doubled a full block indexed past the end inside the callback. ⚠ Found
/// by `/code-review`.
const _: () = assert!(wavelyne_dsp::device::MAX_BLOCK_NOTES >= MAX_BLOCK_NOTES);

/// ⛔ **Which law a node's pan control obeys.**
///
/// ▶ See [`crate::mixer::balance_gains`] for the difference and for the bug
/// that made it necessary: a pan *places* a mono source and a balance *tilts*
/// a stereo one, and applying the placing law at every summing point costs a
/// mix 3 dB per bus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanLaw {
    /// ⚠ **The default, and the safe one.** Unity at centre, so a node that
    /// does not mean to move anything does not. Every hand-built node, every
    /// send and every bus.
    #[default]
    Balance,
    /// Constant power, −3.01 dB at centre. ⚠ For a strip whose source is mono
    /// — which is what `Capture` and the player rings produce — and nothing
    /// else, because placing a signal twice is placing it wrongly.
    Position,
}

/// ⛔ **How many channels every buffer in the graph carries.**
///
/// ▶ **This was one until Phase 7's stereo pass, and it was load-bearing.**
/// Every node had a single buffer, so: a stereo audio clip was summed to mono
/// by the worker before it ever reached the graph, there was no per-channel pan
/// anywhere in the product — the pan law was applied once, at the master — and
/// six stock devices could not be written at all. `player.rs` and `mixer.rs`
/// both carried comments saying a stereo path "is worth doing" and naming Phase
/// 4 as when it would happen.
///
/// ⚠ **The buffers are PLANAR**: a buffer holds its whole left channel and then
/// its whole right one. Interleaving would make every per-channel loop in the
/// graph and in `wavelyne-dsp` step by two, for nothing.
///
/// ⚠ A constant rather than a two spread through the arithmetic, so surround —
/// a later phase — widens in one place instead of in eighty.
pub const CHANNELS: usize = 2;

/// A node as it is described to the builder.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeSpec {
    /// What it does.
    pub kind: NodeKind,
    /// The nodes whose output it reads, in order.
    pub inputs: Vec<NodeId>,
    /// Which meter slot this node's output feeds, if any.
    ///
    /// ⛔ **Metering belongs in the plan, and Phase Gate 2 is where that was
    /// learned.** The engine used to meter the *device output buffer* instead —
    /// which has two lanes, so only the master could ever be given a slot and
    /// every mixer strip rendered a meter that could not move. A tap here can
    /// meter anything the graph computes, which is what a channel strip needs.
    pub meter: Option<u32>,
}

/// Why a graph could not be turned into a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// A node named an input that does not exist.
    UnknownInput {
        /// The node that named it.
        node: NodeId,
        /// What it named.
        input: NodeId,
    },
    /// The graph has a cycle, and these nodes are in it.
    ///
    /// ⛔ **Reported with the nodes, not as a bare "cycle".** A feedback loop in
    /// a mixer is something a user built — a send routed back into its own
    /// source — and "your graph has a cycle" gives them nothing to go and fix.
    Cycle(Vec<NodeId>),
    /// More nodes than [`MAX_NODES`].
    TooManyNodes(usize),
    /// Nothing in the graph reaches an [`NodeKind::Emit`].
    ///
    /// ⚠ A plan with no output is not an error the *engine* has; it is silence,
    /// which is a legitimate state. It is an error to *build* one, because the
    /// only way to get here is a bug upstream in whatever assembled it.
    NoOutput,
}

/// Builds a plan. ⛔ Off the audio thread, always.
///
/// ⚠ **Not `Clone` since Phase 7.** It holds the device rack, and a device is
/// not `Clone` and must not be: two copies of a reverb are two different tails
/// and only one of them is the one the producer heard.
#[derive(Debug, Default)]
pub struct GraphBuilder {
    nodes: Vec<NodeSpec>,
    /// ⛔ **The automation curves this plan will carry** — TASK-058.
    ///
    /// ⚠ A table beside the nodes rather than a field inside them: a `Curve`
    /// is about a kilobyte, and `NodeKind` is `Copy` and read out once per node
    /// per block. See `NodeKind::Gain::automation`.
    curves: Vec<crate::automation::Curve>,
    /// ⛔ **How long each delay line is**, indexed by `NodeKind::Delay::line`.
    ///
    /// ⚠ A table beside the nodes, exactly as `curves` is, and for the same
    /// reason: the lines are allocated once, at build, on the thread that is
    /// allowed to allocate.
    delays: Vec<u32>,
    /// ⛔ **What each delay line delays**, as a number a rebuild reproduces —
    /// R1 (review item 4). See [`GraphBuilder::line_key`].
    delay_keys: Vec<u64>,
    /// ⛔ **Which delay lines are stand-ins rather than compensation** —
    /// TASK-368B. See [`GraphBuilder::add_standin`].
    standins: Vec<bool>,
    /// ⛔ **The stock devices this plan will run**, indexed by
    /// `NodeKind::Device::slot`. Built here, off the audio thread.
    rack: crate::rack::DeviceRack,
    /// ⛔ **Every note device, flat**, with each instrument naming a range —
    /// see `NodeKind::Instrument::note_chain`.
    note_chain: Vec<u32>,
    /// ⛔⛔ **HOW MANY NOTE BUSES THIS PLAN CARRIES** — TASK-088C.
    ///
    /// ⚠ **One per channel that another channel actually reads**, not one per
    /// channel. A bus is `MAX_BLOCK_NOTES` notes, the mixer is deliberately
    /// unbounded (FR-013), and in nearly every session the answer here is zero.
    note_buses: usize,
    /// ⛔⛔ **HOW LATE EACH BUS'S NOTES ARE, BY THE PLAN** — TASK-361, indexed
    /// by bus.
    ///
    /// ▶ What the source's note chain holds its part back by — a hosted
    /// generator answers a block behind, and its latency says so. ⚠ A track
    /// that plays those notes is that late too, and
    /// [`Self::add_instrument_routed`] says so for it, so the compensation
    /// lines it up with every other track instead of leaving it one block
    /// behind them.
    bus_latency: Vec<u32>,
    /// ⛔⛔ **WHAT THIS PLAN MAY TAKE OVER FROM THE ONE PLAYING** — ST1. Empty
    /// for every builder but the seam's, so a bounce or a test builds fresh.
    carry: crate::rack::Carry,
    /// ⚠ Keys already placed in this plan. A second device with the same key is
    /// a corrupt file, and it is built fresh and never carried.
    claimed: std::collections::HashSet<crate::rack::DeviceKey>,
    /// ⛔ **Which channel each node was built for**, one per node — TASK-384A.
    /// See [`Self::set_lane`].
    lane_of: Vec<Option<u32>>,
    /// The channel the next node belongs to.
    lane: Option<u32>,
    /// ⛔ How many channels a keyed device has split in two — TASK-424; see
    /// [`Self::add_stock_device`].
    splits: u32,
    /// ⛔ **Each strip's rack slot and its channel's meter slot** — TASK-423:
    /// the strip compressor's reduction is read after every block and folded
    /// into the strip's meter (`Meters::reduce`), its light.
    strip_meters: Vec<(u32, u32)>,
    /// ⛔⛔ **The instrument node of the channel being built, if it has one** — where an effect
    /// that hears notes ([`Self::listen`]) is handed them from. Set by
    /// [`Self::add_instrument_routed`]; cleared by [`Self::set_lane`], so one channel's effects
    /// never hear another's notes and a channel with no note stream (a bus, the master) hands
    /// its effects none.
    notes_source: Option<NodeId>,
    /// ⛔ **The tag [`Self::set_lane`] gave the channel being built**, and its first node — what
    /// [`Self::listen`] puts back over a keyed device's split.
    channel_tag: Option<u32>,
    /// See [`Self::channel_tag`].
    channel_from: usize,
    /// ⛔ **An effect on the channel being built hears its notes** — so a keyed device after it
    /// does not split the channel. See [`Self::listen`].
    listening: bool,
}

/// ⛔⛔ **HOW THIS BLOCK MAPS ONTO THE TIMELINE, IN ONE PLACE.**
///
/// ▶ **The conversion was written twice, in opposite directions, 145 lines
/// apart** — subtick→frame where the arrangement's notes arrive, frame→subtick
/// where a take is captured — each with its own `as f64` casts and its own
/// `#[allow(clippy::cast_*)]`. ⚠ One arithmetic identity, two spellings, and a
/// change to the span convention would have had to be made twice with the
/// divide inverted. ⛔ Found by `/simplify`.
///
/// ⚠ **Built once per block**, from values the block already holds.
#[derive(Clone, Copy, Debug)]
struct Span {
    /// Where the block starts, in subticks.
    from: u64,
    /// How many subticks it covers. ⚠ Zero when the transport is stopped.
    width: f64,
    /// How many frames it covers.
    length: f64,
}

impl Span {
    /// The span this block covers.
    fn new(from: u64, to: u64, frames: usize) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self {
            from,
            width: to.saturating_sub(from) as f64,
            length: frames as f64,
        }
    }

    /// ⛔ **Where a subtick falls in this block**, as a frame.
    ///
    /// ⚠ Clamped to the block: a note whose position rounds past the end would
    /// otherwise be written one sample outside it.
    fn frame_of(self, at_subtick: u64) -> u32 {
        if self.width <= 0.0 || self.length <= 0.0 {
            return 0;
        }
        #[allow(clippy::cast_precision_loss)]
        let into = at_subtick.saturating_sub(self.from) as f64;
        let frame = (into / self.width * self.length).clamp(0.0, self.length - 1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            frame as u32
        }
    }

    /// ⛔ **Where a subtick falls, past this block if it is** — TASK-446, a note read ahead
    /// for a device that holds it until it is due. ⚠ Clamped only below: the block's own notes
    /// land where [`Self::frame_of`] puts them, and one past the end keeps its distance.
    fn frame_past(self, at_subtick: u64) -> u32 {
        if self.width <= 0.0 || self.length <= 0.0 {
            return 0;
        }
        #[allow(clippy::cast_precision_loss)]
        let into = at_subtick.saturating_sub(self.from) as f64;
        let frame = (into / self.width * self.length).max(0.0);
        if frame < self.length {
            return self.frame_of(at_subtick);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            frame.min(f64::from(u32::MAX)) as u32
        }
    }

    /// ⛔ **Where a frame falls on the timeline**, as a subtick. The inverse.
    fn subtick_of(self, frame: u32) -> u64 {
        if self.length <= 0.0 {
            return self.from;
        }
        let into = f64::from(frame) / self.length * self.width;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.from.saturating_add(into as u64)
        }
    }

    /// ⛔ **How many subticks `frames` frames cover at this block's rate** —
    /// TASK-361, what a late note is owed. ⚠ `subtick_of`'s own arithmetic
    /// from zero, so taking it back off lands exactly where `subtick_of` would
    /// have put the note had it come in the block it was made for.
    fn subticks_in(self, frames: u32) -> u64 {
        Self { from: 0, ..self }.subtick_of(frames)
    }
}

/// ⛔ **A velocity as every engine in `wavelyne-dsp` wants it**: `0.0 ..= 1.0`.
///
/// ⚠ The wire and the file both carry 0–127. Converted at each seam, exactly
/// once — and this is the seam.
fn velocity_of(wire: u8) -> f32 {
    f32::from(wire) / 127.0
}

/// ⛔ **A release velocity as the devices take it** — TASK-437T, the last hop. ⚠ MIDI's 0 is
/// nobody saying (most keyboards sense no release, and the arrangement sends a note left at 64
/// as 0 — `wavelyne_app::playback::released`), so it is the devices' one neutral,
/// [`wavelyne_dsp::device::NoteMessage::DEFAULT_RELEASE`]; 64 lands on the same number.
fn release_of(wire: u8) -> f32 {
    if wire == 0 {
        wavelyne_dsp::device::NoteMessage::DEFAULT_RELEASE
    } else {
        velocity_of(wire.min(127))
    }
}

/// ⛔ **A MIDI message as a device hears it**, or `None` for one no device can
/// act on — the one conversion both the arrangement's notes and the ones played
/// by hand go through.
///
/// ⚠ Velocity is 0–127 on the wire and 0.0..=1.0 in every engine in
/// `wavelyne-dsp` — see [`velocity_of`].
///
/// ⛔⛔ **THE TRACK'S WHEELS REACH EVERY DEVICE** — TASK-381, and until it a
/// known gap: pitch bend, the mod wheel (CC 1) and channel pressure were
/// dropped here, so nothing a keyboard's wheels did was ever heard. They are
/// [`wavelyne_dsp::device::NoteMessage::Channel`] now — see
/// [`wavelyne_dsp::device::Expression`] for why channel-wide rather than per
/// note. ⚠ The sustain pedal's lift is
/// [`wavelyne_dsp::device::NoteMessage::ChangePedal`]; CC 11 and CC 74 pass as
/// [`wavelyne_dsp::device::Expression::Controller`] (TASK-468, Wavelyne Storm's rain and
/// wind); and every other controller is still DROPPED rather than mapped onto something.
///
/// ⛔ **A note-on keeps its own pan and fine pitch** — TASK-398C, the Pattern
/// Rack's graph: percent and cents here, `Place` on the device's side
/// (`Place::from_note`, the one conversion).
///
/// ⛔ **A note-off keeps its release velocity, and a note its own timbre and pressure** —
/// TASK-437T: see [`release_of`], and the arms below.
fn note_message(message: crate::midi::Message) -> Option<wavelyne_dsp::device::NoteMessage> {
    match message {
        crate::midi::Message::NoteOn {
            note,
            velocity,
            pan,
            fine,
        } => Some(wavelyne_dsp::device::NoteMessage::on_with(
            note,
            velocity_of(velocity),
            pan,
            fine,
        )),
        // ⛔ TASK-437T: let go as fast as it says — see `release_of`.
        crate::midi::Message::NoteOff { note, velocity } => Some(
            wavelyne_dsp::device::NoteMessage::off_with(note, release_of(velocity)),
        ),
        // ⛔⛔ TASK-437T: **a note's own timbre and pressure** — the roll's Mod X and Mod Y, which
        // the scheduler sends this way only to an instrument that takes them per note
        // (`wavelyne_dsp::registry::note_axes`), just after the note's strike.
        crate::midi::Message::NoteTimbre { note, value } => {
            Some(wavelyne_dsp::device::NoteMessage::Timbre {
                note,
                amount: velocity_of(value.min(127)),
            })
        }
        crate::midi::Message::NotePressure { note, value } => {
            Some(wavelyne_dsp::device::NoteMessage::Pressure {
                note,
                amount: velocity_of(value.min(127)),
            })
        }
        crate::midi::Message::AllNotesOff => Some(wavelyne_dsp::device::NoteMessage::AllOff),
        // ⛔ **The sustain pedal lifted is a pedal change** — the one
        // controller that reaches a device. A piano that rings a released note
        // out is damped by it; the pedal going down is held at the door.
        crate::midi::Message::Control {
            controller: 64,
            value: 0..=63,
        } => Some(wavelyne_dsp::device::NoteMessage::ChangePedal),
        // ⛔ **The pitch wheel, in the semitones the door scaled it to** —
        // and where the wheel IS, for a hosted plugin, which bends by its own
        // range (`Expression::Bend::position`).
        crate::midi::Message::PitchBend { semitones, range } => Some(
            wavelyne_dsp::device::NoteMessage::Channel(wavelyne_dsp::device::Expression::Bend {
                semitones,
                position: if range == 0 {
                    0.0
                } else {
                    (semitones / f32::from(range)).clamp(-1.0, 1.0)
                },
            }),
        ),
        crate::midi::Message::Control {
            controller: crate::live::MOD_WHEEL,
            value,
        } => Some(wavelyne_dsp::device::NoteMessage::Channel(
            wavelyne_dsp::device::Expression::Modulation {
                amount: velocity_of(value),
            },
        )),
        crate::midi::Message::ChannelPressure { value } => {
            Some(wavelyne_dsp::device::NoteMessage::Channel(
                wavelyne_dsp::device::Expression::Pressure {
                    amount: velocity_of(value),
                },
            ))
        }
        // ⛔ TASK-468: **the expression pedal (CC 11) and the brightness controller (CC 74)** —
        // Wavelyne Storm's rain and wind — as MIDI's own seven bits. ⚠ An instrument that does
        // not read them hears nothing; a hosted plugin hears the controllers they are.
        crate::midi::Message::Control {
            controller: controller @ (11 | 74),
            value,
        } => Some(wavelyne_dsp::device::NoteMessage::Channel(
            wavelyne_dsp::device::Expression::Controller { controller, value },
        )),
        crate::midi::Message::Control { .. } => None,
    }
}

/// ⛔ **The inverse**, for a take on its way into a clip. ⚠ Clamped, because a
/// device may answer outside the range and a `u8` cast would wrap.
fn wire_velocity(unit: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (unit * 127.0).clamp(0.0, 127.0) as u8
    }
}

/// ⛔ **A note the armed track heard, as its take keeps it** — `None` for anything that is not a
/// note (`NoteCapture::push` would refuse it, and a refusal counted as a drop would report a
/// loss that never happened).
fn captured_message(message: wavelyne_dsp::device::NoteMessage) -> Option<crate::midi::Message> {
    match message {
        // ⚠ Back to 0–127, which is what a clip stores — see `wire_velocity`. A take records a
        // key as it was played: centred and in tune.
        wavelyne_dsp::device::NoteMessage::On { note, velocity, .. } => {
            Some(crate::midi::Message::note_on(note, wire_velocity(velocity)))
        }
        // ⛔ R6-7 (488.2): let go as it was heard — see `wire_release`. It wrote 0, so a take's
        // release lane read 0 and a release a routed part gave was lost.
        wavelyne_dsp::device::NoteMessage::Off { note, velocity } => {
            Some(crate::midi::Message::NoteOff {
                note,
                velocity: wire_release(velocity),
            })
        }
        _ => None,
    }
}

/// ⛔ **A release velocity as a clip keeps it** — R6-7 (488.2), [`release_of`]'s inverse: the
/// release nobody gave as MIDI's 64 (what a drawn note holds, and what the door reads as the
/// one neutral), anything else its nearest seven bits — ⚠ never 0, which the door reads as
/// nobody saying.
fn wire_release(unit: f32) -> u8 {
    if !unit.is_finite() || unit == wavelyne_dsp::device::NoteMessage::DEFAULT_RELEASE {
        return 64;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (unit.clamp(0.0, 1.0) * 127.0).round().max(1.0) as u8
    }
}

/// ⛔ **One device to put in the rack**, of either kind.
///
/// ▶ **Why an argument type and not two functions.** A strip's chain is an
/// ORDERED list and a hosted plugin can sit anywhere in it — a hosted reverb
/// before a stock EQ is not the same sound as after it. Two parallel lists, or
/// two builder functions the caller chooses between, lose that order, which is
/// the shape of defect this project keeps finding: every piece correct and the
/// arrangement of them wrong.
///
/// ⚠ **The stock arm borrows and the foreign arm owns**, because a stock device
/// is *named* (the registry builds it here) and a foreign one *is* a device
/// somebody else already built and is handing over. That asymmetry is the truth
/// about where each comes from, so it is in the type rather than hidden.
pub enum Built<'a> {
    /// One of Wavelyne's own, by `wavelyne_dsp::registry` id and its controls.
    Stock {
        /// Which device.
        type_id: &'a str,
        /// Its controls, in `DeviceSpec::params` order.
        params: &'a [f64],
        /// ⛔ Its own data (TASK-378) — see `StockDevice::load_state`.
        state: &'a [u8],
        /// ⛔ The files it plays, by slot, decoded off the audio thread
        /// (TASK-380D) — see `StockDevice::load_sample`.
        samples: &'a [Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>],
        /// ⛔ Which device it is across plans — ST1. `None` is built fresh.
        key: Option<crate::rack::DeviceKey>,
    },
    /// ⛔ Something this crate cannot build — see [`crate::rack::ForeignDevice`].
    Foreign(Box<dyn crate::rack::ForeignDevice>),
}

impl GraphBuilder {
    /// A builder with nothing in it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔⛔ **A builder that takes over the running devices** — ST1.
    ///
    /// ⚠ `carry` is `Scheduler::carry()` of the scheduler this plan will be
    /// published into. A device it lists, of the same type at the same rate and
    /// block, is not built: the plan's slot is resolved to the running device at
    /// publish and handed it at the swap. See `crate::rack`.
    #[must_use]
    pub fn carrying(carry: crate::rack::Carry) -> Self {
        Self {
            carry,
            ..Self::default()
        }
    }

    /// ⛔ **Adds an automation curve** and answers its index — TASK-058.
    ///
    /// ⚠ Off the audio thread, like everything else about a plan.
    pub fn add_curve(&mut self, curve: crate::automation::Curve) -> u32 {
        let at = u32::try_from(self.curves.len()).unwrap_or(u32::MAX);
        self.curves.push(curve);
        at
    }

    /// ⛔ **Adds a delay of `frames` in front of `input`** — TASK-072's other
    /// half.
    ///
    /// ⚠ **A delay of zero still adds a node.** Refusing to would make the
    /// graph's shape depend on the compensation, so a plugin whose reported
    /// latency changed from 0 to 512 would need a different graph rather than a
    /// different number — and rebuilding the graph mid-session is the thing
    /// this architecture is arranged to make rare.
    pub fn add_delay(&mut self, input: NodeId, frames: u32) -> NodeId {
        self.add_line(input, frames, false)
    }

    /// ⚠ **`input` held back by `frames`, or `input` itself at zero** — what
    /// every levelling point in `Mixer::to_graph` wants. ⚠ Not
    /// [`Self::add_delay`]'s rule, on purpose: `to_graph` rebuilds the whole
    /// plan on every change anyway, so a zero line per input would be paid for
    /// nothing.
    pub fn delayed(&mut self, input: NodeId, frames: u32) -> NodeId {
        if frames == 0 {
            input
        } else {
            self.add_delay(input, frames)
        }
    }

    /// ⛔⛔ **A DELAY THAT STANDS IN FOR SOMETHING THE PLAN DOES NOT RUN** —
    /// TASK-368B.
    ///
    /// ▶ **A missing plugin's recorded latency was counted and never played.**
    /// `Mixer::to_graph` added a placeholder's figure to its channel's lateness
    /// and levelled every other track to it, and the placeholder's own track
    /// went through untouched — early by exactly the figure, live and in every
    /// export (TASK-368 measured it at 480 frames). A switched-off device's
    /// latency, counted on purpose so a bypass does not move its track, was the
    /// same defect by another door.
    ///
    /// ⛔ **This line is the plugin's delay, played where the plugin is.** It is
    /// a `Delay` node like any compensation line — allocated at build, carried
    /// across a rebuild by its key (R1) — and it is told apart from one, so
    /// [`RenderPlan::total_delay_frames`] still means the levelling: the same
    /// with the plugin and without it, which is the whole point of having one.
    ///
    /// ⚠ **Nothing to stand in for at zero**: `input` comes back as it is.
    pub fn add_standin(&mut self, input: NodeId, frames: u32) -> NodeId {
        if frames == 0 {
            return input;
        }
        self.add_line(input, frames, true)
    }

    /// The one place a delay line is made — see [`Self::add_delay`] and
    /// [`Self::add_standin`].
    fn add_line(&mut self, input: NodeId, frames: u32, standin: bool) -> NodeId {
        let line = u32::try_from(self.delays.len()).unwrap_or(u32::MAX);
        self.delays.push(frames);
        let key = self.line_key(input, frames);
        self.delay_keys.push(key);
        self.standins.push(standin);
        self.add(NodeKind::Delay { line }, &[input])
    }

    /// ⛔⛔ **WHAT A DELAY LINE DELAYS, AS A NUMBER A REBUILD REPRODUCES** — R1
    /// (review item 4).
    ///
    /// ▶ A rebuilt plan hands the audio thread new compensation lines, and
    /// `RenderPlan::take_over` carries over the audio the old ones were
    /// holding — but only into the line that delays the same thing by the same
    /// amount. Node ids are positions and move whenever a track is added, so
    /// the key is what feeds the line instead: its length, and up to eight
    /// nodes up its first-input chain, each by what identifies it across a
    /// rebuild (a stream slot, a channel, a meter slot) — never a gain or a
    /// rack slot, which a fader move or a new device shifts. ⚠ Two lines with
    /// the same key (one input levelled into two sums) are told apart by
    /// their order among themselves.
    fn line_key(&self, input: NodeId, frames: u32) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        frames.hash(&mut hasher);
        let mut at = Some(input);
        for _ in 0..8 {
            let Some(node) = at.and_then(|id| self.nodes.get(id.0 as usize)) else {
                break;
            };
            node.meter.hash(&mut hasher);
            match node.kind {
                NodeKind::Silence => 0_u8.hash(&mut hasher),
                NodeKind::Capture { channel } => (1_u8, channel).hash(&mut hasher),
                NodeKind::Gain { .. } => 2_u8.hash(&mut hasher),
                NodeKind::Sum => 3_u8.hash(&mut hasher),
                NodeKind::Emit { channel } => (4_u8, channel).hash(&mut hasher),
                NodeKind::Player { slot } => (5_u8, slot).hash(&mut hasher),
                NodeKind::Instrument { slot, channel, .. } => {
                    (6_u8, slot, channel).hash(&mut hasher)
                }
                NodeKind::Delay { .. } => 7_u8.hash(&mut hasher),
                NodeKind::Device { channel, .. } => (8_u8, channel).hash(&mut hasher),
            }
            at = node.inputs.first().copied();
        }
        let base = hasher.finish();
        let before = self
            .delay_keys
            .iter()
            .filter(|key| **key >> 8 == base >> 8)
            .count() as u64;
        // ⚠ The low byte is the order among lines that share the rest.
        (base & !0xFF) | (before & 0xFF)
    }

    /// ⛔ **Reserve `count` note buses** — TASK-088C. Off the audio thread.
    ///
    /// ⚠ Called once, before the channels are walked, because a bus index has to
    /// be known when the *reader* is built and the reader may come first in the
    /// source order even though it comes second in the render order.
    pub fn reserve_note_buses(&mut self, count: usize) {
        self.note_buses = count;
        self.bus_latency = vec![0; count];
    }

    /// ⛔⛔ **THE ONE DOOR TO A STOCK DEVICE IN THE GRAPH.**
    ///
    /// Builds the device named by `type_id`, sets its controls, puts it in the
    /// rack and adds the node that runs it — and answers **the latency it
    /// declared**, so the caller can write that back where the compensation
    /// reads it.
    ///
    /// ▶ **Why one function and not three.** Phase Gate 6 found that
    /// plugin-delay compensation had never once happened: every piece was
    /// right, `chain::set_latency` was the write-back, and it had no callers.
    /// The fix that generalises is a door — a single place that loads a device
    /// AND reports its latency in the same breath, so the two cannot come
    /// apart. `tests/one_door_to_a_stock_device.rs` asserts that `rack_device`,
    /// behind this door, is the only place in THIS crate that calls
    /// `wavelyne_dsp::registry::build`. ⚠ Not the only one in the product: the
    /// application builds devices of its own — previews, conversions, panels,
    /// recipes — and none of them comes through here.
    ///
    /// ⚠ `None` when the device is not in this build — a `Declared` one, or a
    /// name from a later version. The caller leaves the chain's audio path
    /// alone, which is the missing-device placeholder behaviour a hosted
    /// plugin already has.
    ///
    /// ⛔ `key` is ST1's: with one, a device the running plan already has is
    /// carried rather than built — see [`Self::carrying`].
    ///
    /// ⛔⛔ **`sidechain` is the track's key** — TASK-416, `Wavelyne Ducker`:
    /// another track's audio, routed to the device only if it HAS a side-chain
    /// input (`StockDevice::takes_key`, which the rack read as it built it),
    /// and **levelled here by the one rule** (`pdc::level`) — a late key holds
    /// the signal back, a late signal holds the key back. ⚠ What the signal is
    /// held back by is real delay on this strip, so it is in the latency this
    /// answers, and every other track is levelled to it in turn. A device with
    /// no side-chain input is placed as if no key were named: nothing routed,
    /// nothing held back.
    #[allow(clippy::too_many_arguments)]
    pub fn add_stock_device(
        &mut self,
        input: NodeId,
        type_id: &str,
        params: &[f64],
        state: &[u8],
        samples: &[Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>],
        sample_rate: f64,
        max_block: usize,
        channel: u32,
        key: Option<crate::rack::DeviceKey>,
        sidechain: Option<Sidechain>,
    ) -> Option<(NodeId, u32)> {
        let (slot, latency) =
            self.rack_device(type_id, params, state, samples, sample_rate, max_block, key)?;
        let kind = NodeKind::Device { slot, channel };
        // ⛔⛔ **Its track's notes, if it hears them** — before the key decides whether to split
        // the channel, which a device that hears notes must not be split from.
        self.listen(slot);
        let keyed = sidechain.filter(|_| self.rack.takes_key(slot as usize));
        let Some(sidechain) = keyed else {
            return Some((self.add(kind, &[input]), latency));
        };
        // ⛔⛔ TASK-424: **the keyed device and what follows it are a lane of
        // their own.** Everything the strip does before its key is needed —
        // its instrument, its devices up to this one — reads nothing of
        // another track's, so it renders beside the key's track rather than
        // after it; only this device on waits for the key. ⚠ A tag of its
        // own, past every channel's index, from here to the next channel's
        // `set_lane`: the delays that level the two (below) are on this side.
        // ⛔ **Not on a channel whose effects hear its notes**: the node that hands them over
        // and every device it hands them to render together (see `listen`).
        // ⛔ **Once a channel, at its first keyed device** (review of M12–M14's gates): a channel
        // has one key (`Channel::key_from`), so everything after the first keyed device already
        // waits for it. Since M12 most of the dynamics take a key — a Bus Compressor, a Ducker
        // and a De-Esser on one strip split it into four lanes that each waited on the one
        // before, hand-offs and nothing beside them.
        if self.lane.is_some() && !self.listening && self.lane == self.channel_tag {
            self.splits = self.splits.saturating_add(1);
            self.lane = Some(SPLIT_TAGS | self.splits);
        }
        let mut owed = [sidechain.signal_late, sidechain.late];
        crate::pdc::level(&mut owed);
        let [signal_owed, key_owed] = owed;
        let signal = self.delayed(input, signal_owed);
        let key = self.delayed(sidechain.node, key_owed);
        Some((
            self.add(kind, &[signal, key]),
            latency.saturating_add(signal_owed),
        ))
    }

    /// ⛔⛔ **A HOSTED PLUGIN, IN THE SIGNAL PATH.**
    ///
    /// ▶ **The line whose absence meant no hosted plugin had ever processed a
    /// block of audio in this product.** A VST 3 or a CLAP loaded, activated,
    /// reported its latency and opened its editor, and `DeviceRack` could hold
    /// nothing but one of Wavelyne's own seventy-five — so the signal went past it.
    /// `tests/a_hosted_plugin_is_audible.rs` is what stops that quietly coming
    /// back.
    ///
    /// ⚠ **The same shape as [`Self::add_stock_device`]**: the node AND the
    /// latency together, so a caller cannot take the device without being handed
    /// the number it has to compensate for. That is the rule
    /// `tests/one_door_to_a_stock_device.rs` states, and it is the fix that
    /// generalises past the defect it was written for.
    ///
    /// ⛔⛔ **`key` is another track on its sidechain** — TASK-361H: the node's
    /// SECOND input, which the `Device` arm of [`RenderPlan::process`] hands the
    /// device beside its block. ⛔ Both inputs must already be level:
    /// `Mixer::to_graph` delays whichever arrives first, so the key and the
    /// signal are the same moment.
    pub fn add_foreign_device(
        &mut self,
        input: NodeId,
        key: Option<NodeId>,
        device: Box<dyn crate::rack::ForeignDevice>,
        channel: u32,
    ) -> (NodeId, u32) {
        let latency = device.latency_samples();
        let slot = self.rack.push_foreign(device);
        // ⛔ Its track's notes, when it has a note input — see `listen`.
        self.listen(slot);
        let kind = NodeKind::Device { slot, channel };
        let node = match key {
            Some(key) => self.add(kind, &[input, key]),
            None => self.add(kind, &[input]),
        };
        (node, latency)
    }

    /// ⛔⛔ **THE EFFECT IN `slot` HEARS THIS CHANNEL'S NOTES** — when it says it does
    /// (`DeviceRack::takes_notes`) and the channel has an instrument node to hand them from
    /// ([`Self::notes_source`]). Off the audio thread.
    ///
    /// ▶ The node names it among its listeners ([`NodeKind::Instrument::listeners`]) and hands
    /// it, every block, what left the note chain — the track's clips, its keyboard and a part
    /// routed in, after the note devices — on their frames. The rack makes room for a block's
    /// notes in the slot here, so the audio thread never does.
    ///
    /// ⛔⛔ **And the channel renders as one.** The node writes into the device's slot, so the
    /// two must be in the same lane or both on the trunk: a lane is lent the slots its nodes
    /// name, and a slot lent to two lanes is a device one of them runs vacant. TASK-424 splits a
    /// keyed device and what follows it into a lane of their own; a channel whose effects hear
    /// its notes is put back together ([`Self::channel_tag`] over every node it has built), and a
    /// keyed device after one does not split it ([`Self::listening`]). ⚠ What that costs: such a
    /// channel waits for its key from its first node rather than from the keyed device's.
    fn listen(&mut self, slot: u32) {
        if !self.rack.takes_notes(slot as usize) {
            return;
        }
        let Some(source) = self.notes_source else {
            return;
        };
        let end = u32::try_from(self.note_chain.len()).unwrap_or(u32::MAX);
        let Some(NodeSpec {
            kind: NodeKind::Instrument { listeners, .. },
            ..
        }) = self.nodes.get_mut(source.0 as usize)
        else {
            return;
        };
        // ⚠ The range is this channel's alone, so it ends where the flat list does. A list
        // somebody else wrote to since is not one this node can name: no notes, rather than
        // another device's.
        let contiguous = listeners.0.saturating_add(listeners.1) == end;
        debug_assert!(
            contiguous,
            "a channel's listeners are not where its node expects them"
        );
        if !contiguous {
            return;
        }
        listeners.1 += 1;
        self.note_chain.push(slot);
        self.rack.open_notes(slot as usize);
        self.listening = true;
        if self.lane != self.channel_tag {
            let tag = self.channel_tag;
            for at in self.lane_of.iter_mut().skip(self.channel_from) {
                if at.is_some() {
                    *at = tag;
                }
            }
            self.lane = tag;
        }
    }

    /// ⛔ **Either kind, into the rack, with the latency it declared.**
    ///
    /// ⚠ The stock arm goes through [`Self::rack_device`] — the one door — so
    /// `registry::build` still appears exactly once in this crate.
    fn rack_built(
        &mut self,
        built: Built<'_>,
        sample_rate: f64,
        max_block: usize,
    ) -> Option<(u32, u32)> {
        match built {
            Built::Stock {
                type_id,
                params,
                state,
                samples,
                key,
            } => self.rack_device(type_id, params, state, samples, sample_rate, max_block, key),
            Built::Foreign(device) => {
                let latency = device.latency_samples();
                Some((self.rack.push_foreign(device), latency))
            }
        }
    }

    /// ⛔⛔ **THE ONE PLACE A STOCK DEVICE IS CONSTRUCTED.**
    ///
    /// ▶ **There are two node SHAPES and one door.** An audio effect becomes a
    /// [`NodeKind::Device`] with an input; an instrument becomes a
    /// [`NodeKind::Instrument`] with a note stream. Both need a built device
    /// and both need its latency, so both come through here — and
    /// `tests/one_door_to_a_stock_device.rs` asserts this is the only call to
    /// `registry::build` in the crate. ⚠ It caught the second door the day it
    /// was added, which is the whole reason it exists.
    ///
    /// ⛔⛔ **AND IT BUILDS NOTHING FOR A DEVICE THAT IS ALREADY RUNNING** — ST1.
    /// ▶ Every plan rebuild went through here and built every device from
    /// scratch — every fader move, every knob, fifty times a second while
    /// automation rolled — so every tail and every held voice in the session
    /// was reset, and the factory instrument took over a second each time. A
    /// keyed device the running plan has is now a slot that takes the running
    /// one over at the swap, with the latency it last declared; see
    /// `crate::rack`. ⚠ The door still reports that latency in the same breath.
    #[allow(clippy::too_many_arguments)]
    fn rack_device(
        &mut self,
        type_id: &str,
        params: &[f64],
        state: &[u8],
        samples: &[Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>],
        sample_rate: f64,
        max_block: usize,
        key: Option<crate::rack::DeviceKey>,
    ) -> Option<(u32, u32)> {
        self.rack_keyed(
            type_id,
            params,
            state,
            samples,
            sample_rate,
            max_block,
            key,
            true,
            || registry::build(type_id, sample_rate, max_block),
        )
    }

    /// ⛔⛔ **THE STRIP'S OWN SEVEN EFFECTS, BETWEEN ITS DEVICES AND ITS FADER**
    /// — Flipcopy's knob grid, and the reason it is not decorative.
    ///
    /// ⚠ **Through the same rack, the same carry and the same latency write-back
    /// as every stock device** — [`Self::rack_keyed`], which [`Self::rack_device`]
    /// is built on — so a plan rebuilt for a fader move hands the RUNNING strip
    /// on, room tail and echoes intact, and a knob moved on it glides on the
    /// audio thread. ⛔ It is not built through `wavelyne_dsp::registry`: the
    /// strip's section is not a device on the roster — see
    /// `wavelyne_dsp::strip::TYPE_ID` for why.
    ///
    /// Answers the node and the latency the strip declared, which the caller
    /// adds where the compensation reads it, exactly as for a device.
    ///
    /// ⛔⛔ **A STRIP BUILT FRESH WHILE THE STREAM IS HEARD GLIDES IN FROM
    /// ZERO** — B-2 of the 2026-10 review. ▶ CRD16 settles a device built here
    /// at its controls because *"a device built here has never been heard"*.
    /// That is not true of a strip: its zero WAS being heard, as bypass, so a
    /// lane or an undo stepping a knob from 0 to +12 dB switched the shelf in
    /// at full on one sample, and Heat at 1.0 jumped the waveform. ⚠ So once a
    /// plan has been published ([`crate::rack::Carry::has_published`]) a fresh
    /// strip is built at zero and its knobs glide to their values over the
    /// strip's own ~30 ms. ⛔ The FIRST plan — an offline render's, a test's,
    /// a stream's — still settles it, so an export of a session whose knobs
    /// are simply set renders the bits it always did.
    pub fn add_strip(
        &mut self,
        input: NodeId,
        knobs: &[f64],
        sample_rate: f64,
        max_block: usize,
        channel: u32,
        key: crate::rack::DeviceKey,
    ) -> Option<(NodeId, u32)> {
        let settle = !self.carry.has_published();
        let (slot, latency) = self.rack_keyed(
            wavelyne_dsp::strip::TYPE_ID,
            knobs,
            &[],
            &[],
            sample_rate,
            max_block,
            Some(key),
            settle,
            // ⛔ TASK-423: the channel salts the strip's Granular, so two strips
            // scatter their grains their own ways, as Handscore's did.
            || {
                Some(wavelyne_dsp::strip::StripFx::boxed_for(
                    sample_rate,
                    max_block,
                    u64::from(channel),
                ))
            },
        )?;
        // ⛔ TASK-423: the strip's light reads its compressor after each block.
        self.strip_meters.push((slot, channel));
        Some((
            self.add(NodeKind::Device { slot, channel }, &[input]),
            latency,
        ))
    }

    /// ⛔ **Was the strip keyed `key` in the plan that was last published?** —
    /// for [`crate::mixer::Mixer::to_graph_carrying`], which keeps it in the
    /// plan while its tail rings out (CRR-1).
    pub(crate) fn strip_was_placed(&self, key: crate::rack::DeviceKey) -> bool {
        self.carry.holds(key, wavelyne_dsp::strip::TYPE_ID)
    }

    /// ⛔ **A keyed device into the rack: carried if the running plan has it,
    /// built by `build` otherwise** — and its latency, in the same breath.
    ///
    /// ⚠ The one body behind [`Self::rack_device`] (the roster's door) and
    /// [`Self::add_strip`] (the strip's), so the carry, the duplicate-key rule,
    /// the settling and the latency report are written once for both.
    /// ⚠ `settle` is `false` only for a strip that glides in — see
    /// [`Self::add_strip`].
    #[allow(clippy::too_many_arguments)]
    fn rack_keyed(
        &mut self,
        type_id: &str,
        params: &[f64],
        state: &[u8],
        samples: &[Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>],
        sample_rate: f64,
        max_block: usize,
        key: Option<crate::rack::DeviceKey>,
        settle: bool,
        build: impl FnOnce() -> Option<Box<dyn wavelyne_dsp::device::StockDevice>>,
    ) -> Option<(u32, u32)> {
        // ⚠ A key this plan has already placed is a corrupt file's duplicate:
        // built fresh, and never carried, so two slots cannot claim one device.
        let key = key.filter(|key| self.claimed.insert(*key));
        // ⛔ TASK-380D: the files it plays are part of what it was handed, so a
        // file changed is built fresh, as a drawn shape changed is.
        let state_print = crate::rack::state_print(state) ^ crate::rack::samples_print(samples);
        if let Some(key) = key {
            if let Some(carried) =
                self.carry
                    .carries(key, type_id, params, state_print, sample_rate, max_block)
            {
                return Some(self.rack.push_wanted(key, carried, params));
            }
        }
        let mut device = build()?;
        // ⛔ M12's TASK-629: **who it is**, before its controls — the project's
        // `DeviceId`, so a device seeded per instance (the Channel Strip's
        // console channel at its Auto) is a different one on every track and
        // the same one on every run. A strip's own section has no `DeviceId`.
        if let Some(crate::rack::DeviceKey::Device(identity)) = key {
            device.set_identity(identity);
        }
        for (index, value) in params.iter().enumerate() {
            device.set_param(index, *value);
        }
        // ⛔ A list from before a control whose default has since moved: the old value
        // (`registry::MOVED_DEFAULTS`), so an old project still sounds as it did.
        let spec = device.spec();
        for index in params.len()..spec.params.len() {
            if let Some(before) = registry::moved_default(spec, index) {
                device.set_param(index, before);
            }
        }
        // ⛔ TASK-378: its own data, here, off the audio thread — a block it
        // cannot read is refused by the device, which keeps its starting
        // shapes, and the plan still places it.
        if !state.is_empty() {
            let _ = device.load_state(state);
        }
        // ⛔⛔ TASK-380D: **the files it plays, here, off the audio thread** —
        // decoded once by the app and shared by `Arc`, so handing one over is a
        // count, never a copy; a carried device keeps the ones it was handed.
        for (slot, sample) in samples.iter().enumerate() {
            if sample.is_some() {
                device.load_sample(slot, sample.clone());
            }
        }
        // ⛔ CRD16: a device built here has never been heard, so its smoothed
        // controls START where its saved controls are — a +12 dB makeup is
        // +12 dB from the first block, not a climb from the default. ⚠ The
        // same as `registry::build_with`; spelled out so the one door stays one
        // `registry::build(` call. A CARRIED device is never settled: its knob
        // moves glide, as a knob being dragged must. ⚠ Nor a strip placed
        // while the stream is heard — see `add_strip`.
        if settle {
            device.settle();
        }
        let latency = device.latency_samples();
        Some((
            self.rack.push_built(
                device,
                key,
                params,
                state_print,
                sample_rate,
                max_block,
                latency,
                !settle,
            ),
            latency,
        ))
    }

    /// ⛔ **An instrument node, with the device that voices it and a chain of
    /// NOTE devices in front of it.**
    ///
    /// Answers the node and the instrument's declared latency, exactly as
    /// [`Self::add_stock_device`] does and for the same reason — see that
    /// function's note about the door.
    ///
    /// ⚠ An instrument this build does not have gives a node with no device: the
    /// stream is still drained, so a producer who adds the instrument a moment
    /// later does not hear the last two seconds of notes all at once.
    ///
    /// ▶ **The seam sixteen devices were waiting for.** `Domain::Note` devices
    /// were dropped when a strip was built — the arpeggiators, the chord
    /// builders, the humanisers had nowhere to run. They run here, in order,
    /// between the arrangement's notes and the instrument that voices them.
    ///
    /// ⚠ **Through the same one door** as every other stock device — see
    /// `rack_device`. A note device that is not built, or is not in this
    /// version, is skipped rather than making the whole chain fail: a `.wavelyne`
    /// file from a later build must still open and still play.
    ///
    /// ⛔⛔ **A note device's DECLARED latency IS added to the instrument's** —
    /// CRD3. ▶ This said the opposite ("a note moved in time is the effect"),
    /// and the number was dropped on the floor — so `Wavelyne Groove Extract`, which holds every
    /// note back by its maximum shift and declares exactly that so the graph
    /// can pull the track forward again, made its whole part play up to 250 ms
    /// late. ⚠ The trait's own contract is *"what the graph has to delay
    /// everything else by, exactly"*; a device whose movement IS the effect
    /// declares zero, and every other note device on the roster does.
    ///
    /// ⛔⛔ **And its note routing** — TASK-088C. `emits_to` publishes this
    /// track's plugin output on a bus; `notes_from` plays another track's. ▶ See
    /// [`NodeKind::Instrument::emits_to`]. ⚠ `plays_own_notes` is whether the
    /// track puts notes of its own on that bus — see
    /// [`crate::mixer::Channel::plays_own_notes`].
    #[allow(clippy::too_many_arguments)]
    pub fn add_instrument_routed(
        &mut self,
        slot: u32,
        instrument: Option<Built<'_>>,
        notes: Vec<Built<'_>>,
        sample_rate: f64,
        max_block: usize,
        channel: u32,
        emits_to: Option<u32>,
        notes_from: Option<u32>,
        capture: bool,
        plays_own_notes: bool,
    ) -> (NodeId, u32) {
        #[allow(clippy::cast_possible_truncation)]
        let start = self.note_chain.len() as u32;
        // ⛔ CRD3: what the note chain holds the part back by, summed — the
        // chain runs in series, so each device's delay adds to the last.
        let mut chain_latency = 0_u32;
        for note in notes {
            // ⛔ The same door again, and it takes a hosted arpeggiator now.
            if let Some((device, latency)) = self.rack_built(note, sample_rate, max_block) {
                self.note_chain.push(device);
                chain_latency = chain_latency.saturating_add(latency);
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        let length = self.note_chain.len() as u32 - start;

        // ⛔ B-1: how late the notes the instrument makes arrive, if it can
        // make any — asked before the rack takes it.
        let emitted = match &instrument {
            Some(Built::Foreign(device)) => device.emitted_notes_late_by(),
            _ => None,
        };
        // ⛔ Through the same door — see `rack_device`. ⚠ A hosted INSTRUMENT
        // arrives here too: a VSTi is the commonest hosted plugin there is, and
        // before this it was the one thing a producer could load and never hear.
        let built =
            instrument.and_then(|instrument| self.rack_built(instrument, sample_rate, max_block));
        let (device, latency) = match built {
            Some((slot, latency)) => (Some(slot), latency),
            None => (None, 0),
        };
        // ⛔ CRD3: the node's output is late by the chain AND the instrument.
        let mut latency = latency.saturating_add(chain_latency);
        // ⛔⛔ **AND BY HOW LATE THE NOTES IT PLAYS FROM ANOTHER TRACK ARE** —
        // TASK-361. ▶ A hosted generator on that track answers a block behind,
        // its own track's figure says so (`chain_latency` there), and a track
        // playing the same notes heard them just as late while claiming to be
        // on time — so the compensation lined every other track up with the
        // generator's own sound and left this one a block behind them all.
        // ⚠ `build_order` puts the source first, so its figure is written.
        let routed = notes_from
            .and_then(|bus| self.bus_latency.get(bus as usize).copied())
            .unwrap_or(0);
        latency = latency.saturating_add(routed);
        // ⚠ What this track publishes left its note chain that late — and a
        // routed part passed through it is later still by its own source's.
        //
        // ⛔⛔ **AND WHERE THE INSTRUMENT IS THE BUS'S ONLY SOURCE, AS LATE AS
        // ITS NOTES** — B-1 of the M2 closeout review, and its review. ▶ A
        // note-emitting plugin loaded as the instrument answers a block behind,
        // and this said its notes were only as late as the chain's: the track
        // playing them claimed to be on time, and the compensation held it back
        // ANOTHER block to meet this track — the take already put them back
        // (`BusLate::emitted`), the playback did not.
        //
        // ⛔ **The notes' lateness, never the plugin's audio delay** —
        // [`crate::rack::ForeignDevice::emitted_notes_late_by`]: the block a
        // live voice runs behind, nothing for an export's instance; a
        // lookahead delays the sound and not what the plugin emits.
        //
        // ⛔⛔ **And only where nothing else is on the bus**: no notes of the
        // track's own (`plays_own_notes` — its clips, a keyboard), no note
        // chain, nothing routed in. ▶ The bus also carries those, on time, and
        // one figure covers both halves (see `BusLate`): declared late, a track
        // doubling a VSTi track's part played a block EARLY against it — and
        // Kontakt, Superior Drummer and every JUCE synth with
        // `ProducesMidiOutput` declare a note output and make no notes at all.
        // ⚠ The trade-off, kept on purpose: a track that plays its own notes
        // into an instrument that also makes some publishes the made ones a
        // block late. Holding the passed notes back to match would mean notes
        // in flight across plan rebuilds — fifty a second while automation
        // plays — and a note-off lost in one is a stuck note.
        if let Some(late) = emits_to.and_then(|bus| self.bus_latency.get_mut(bus as usize)) {
            let passed = chain_latency.saturating_add(routed);
            let alone = !plays_own_notes && length == 0 && notes_from.is_none();
            *late = match emitted {
                Some(lag) if alone => lag,
                _ => passed,
            };
        }
        // ⛔⛔ The effects on this channel that hear its notes are named after its note devices,
        // each as it is added (`listen`) — from here, and from this node.
        #[allow(clippy::cast_possible_truncation)]
        let heard_from = self.note_chain.len() as u32;
        let node = self.add(
            NodeKind::Instrument {
                slot,
                device,
                note_chain: (start, length),
                listeners: (heard_from, 0),
                channel,
                emits_to,
                notes_from,
                capture,
            },
            &[],
        );
        self.notes_source = Some(node);
        (node, latency)
    }

    /// Adds a node and returns its id.
    ///
    /// ⚠ Inputs must already have been added. That makes a *backward* reference
    /// the only kind that can be written, which does not by itself prevent a
    /// cycle — a caller can rewrite an earlier node's inputs — but it makes the
    /// ordinary construction order the acyclic one.
    pub fn add(&mut self, kind: NodeKind, inputs: &[NodeId]) -> NodeId {
        self.add_metered(kind, inputs, None)
    }

    /// Adds a node whose output is also written to a meter slot.
    ///
    /// ⚠ The slot is the caller's numbering — `Mixer::to_graph` uses the
    /// channel's own index, so a strip and its meter cannot get out of step.
    pub fn add_metered(&mut self, kind: NodeKind, inputs: &[NodeId], meter: Option<u32>) -> NodeId {
        let id = NodeId(u32::try_from(self.nodes.len()).unwrap_or(u32::MAX));
        self.nodes.push(NodeSpec {
            kind,
            inputs: inputs.to_vec(),
            meter,
        });
        self.lane_of.push(self.lane);
        id
    }

    /// ⛔⛔ **THE NODES ADDED FROM HERE ON ARE CHANNEL `lane`'S** — TASK-384A.
    ///
    /// ▶ `Mixer::to_graph` says so before each channel and `None` after the
    /// last. ⚠ A tag is an offer, not a promise: [`Self::build`] keeps a
    /// channel as a lane only when it can render apart — see [`Self::lanes`].
    /// A builder nobody tags renders in one pass, exactly as before.
    ///
    /// ⚠ **A new channel**, too: its effects hear its own notes and nobody else's (see
    /// [`Self::listen`]).
    pub fn set_lane(&mut self, lane: Option<u32>) {
        self.lane = lane;
        self.channel_tag = lane;
        self.channel_from = self.nodes.len();
        self.notes_source = None;
        self.listening = false;
    }

    /// How many nodes have been added.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Is the builder empty?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Sorts, allocates buffers, and produces a plan ready to hand over.
    ///
    /// # Errors
    /// See [`BuildError`]. Every one of them is a bug in the caller or a corrupt
    /// project file, and none of them can reach the audio thread — which is the
    /// point of doing all of this here.
    #[allow(clippy::too_many_lines)]
    /// ⚠ **`&mut self` since Phase 7**, because the plan takes ownership of the
    /// device rack. A device is not `Clone` and must not be: two copies of a
    /// reverb are two different tails.
    pub fn build(&mut self, max_frames: usize) -> Result<RenderPlan, BuildError> {
        if self.nodes.len() > MAX_NODES {
            return Err(BuildError::TooManyNodes(self.nodes.len()));
        }

        let count = self.nodes.len();
        for (index, node) in self.nodes.iter().enumerate() {
            for input in &node.inputs {
                if input.0 as usize >= count {
                    return Err(BuildError::UnknownInput {
                        node: NodeId(u32::try_from(index).unwrap_or(u32::MAX)),
                        input: *input,
                    });
                }
            }
        }

        if !self
            .nodes
            .iter()
            .any(|node| matches!(node.kind, NodeKind::Emit { .. }))
        {
            return Err(BuildError::NoOutput);
        }

        let order = self.topological_order()?;

        // ── Buffer allocation ────────────────────────────────────────────
        // ⚠ Linear scan over the topological order — see [`scan`]. ⚠ This is
        // the ONE-PASS numbering, the one [`RenderPlan::steps`] describes; the
        // trunk and each lane number their own below, by the same rule.
        let everything = vec![true; count];
        let (assigned, _) = scan(&self.nodes, &order, &everything, &[]);
        let steps: Vec<Step> = order
            .iter()
            .map(|&node| self.step(node, &assigned))
            .collect();

        // ⚠ `clamp` is safe here and clippy is right to ask: the bounds are
        // two constants, so the max < min case it warns about cannot arise.
        let frames = max_frames.clamp(1, MAX_BLOCK_FRAMES);
        // ⚠ The two node shapes a device `Context` is built for. Anything else
        // renders without ever being told what is sounding.
        let reads_ahead = steps.iter().any(|step: &Step| {
            matches!(
                step.kind,
                NodeKind::Device { .. } | NodeKind::Instrument { .. }
            )
        });
        // ⚠ A device node with a second input is a keyed one — TASK-361H.
        let keyed = steps.iter().any(|step: &Step| {
            matches!(step.kind, NodeKind::Device { .. }) && step.inputs.len() > 1
        });

        // ── Lanes and the trunk ── TASK-384A ─────────────────────────────
        // ⛔ Which channels render apart, and what each hands outward — see
        // [`Self::lanes`]. ⚠ `(lane, export)` per node: `None` for a node of no
        // lane, `Some((lane, None))` for one only its lane reads.
        let laned = self.lanes(&order);
        let mut in_lane: Vec<Option<(u32, Option<u32>)>> = vec![None; count];
        for (at, lane) in laned.iter().enumerate() {
            let at = u32::try_from(at).unwrap_or(u32::MAX);
            for node in &lane.members {
                in_lane[node.0 as usize] = Some((at, None));
            }
            for (export, node) in lane.exports.iter().enumerate() {
                let export = u32::try_from(export).unwrap_or(u32::MAX);
                in_lane[node.0 as usize] = Some((at, Some(export)));
            }
        }
        // ⛔ **The trunk is the one-pass order with each lane folded into its
        // imports**, numbered by the same scan: an import is a node with no
        // inputs here, because its inputs are its lane's.
        // ⛔ TASK-424: **an export only another lane reads is not imported**
        // — the trunk imports what it reads or meters.
        let mut trunk_reads = vec![false; count];
        for (index, node) in self.nodes.iter().enumerate() {
            if in_lane[index].is_none() {
                for input in &node.inputs {
                    trunk_reads[input.0 as usize] = true;
                }
            }
        }
        let on_trunk: Vec<bool> = in_lane
            .iter()
            .enumerate()
            .map(|(index, at)| {
                at.is_none_or(|(_, export)| {
                    export.is_some() && (self.nodes[index].meter.is_some() || trunk_reads[index])
                })
            })
            .collect();
        let trunk_order: Vec<NodeId> = order
            .iter()
            .copied()
            .filter(|node| on_trunk[node.0 as usize])
            .collect();
        let (on_trunk_buffer, buffer_count) = scan(&self.nodes, &trunk_order, &on_trunk, &[]);
        let trunk: Vec<Work> = trunk_order
            .iter()
            .map(|&node| match in_lane[node.0 as usize] {
                Some((lane, Some(export))) => Work::Import {
                    lane,
                    export,
                    output: on_trunk_buffer[node.0 as usize],
                    meter: self.nodes[node.0 as usize].meter,
                },
                _ => Work::Run(self.step(node, &on_trunk_buffer)),
            })
            .collect();
        // ⚠ Shared with every lane rather than copied into each: read-only,
        // and a kilobyte a curve.
        let curves: Arc<[crate::automation::Curve]> = Arc::from(self.curves.as_slice());
        // ⛔⛔ TASK-638: **the words the timing writes, one per node, sized
        // here** — and what each timed node is, named while the rack is still
        // the builder's to read. See [`crate::profile`].
        let times = Arc::new(crate::profile::StepTimes::new(count));
        let timed: Arc<[crate::profile::Timed]> = steps
            .iter()
            .filter_map(|step| {
                let (channel, device) = match step.kind {
                    NodeKind::Device { slot, channel } => (channel, Some(slot)),
                    NodeKind::Instrument {
                        device, channel, ..
                    } => (channel, device),
                    _ => return None,
                };
                Some(crate::profile::Timed {
                    node: step.node.0,
                    channel,
                    device: device.and_then(|slot| self.rack.label(slot as usize)),
                })
            })
            .collect();
        let widest = laned.iter().map(|laned| laned.buffers).max().unwrap_or(0);
        let lanes: Vec<Option<Box<Lane>>> = laned
            .iter()
            .enumerate()
            .map(|(at, one)| {
                Some(Box::new(
                    self.lane(at, one, &laned, &curves, &times, frames),
                ))
            })
            .collect();
        // ⛔ TASK-424: how many lanes each waits for, and which wait for it.
        let mut lane_waits: Vec<u32> = Vec::with_capacity(laned.len());
        let mut lane_dependents: Vec<Vec<u32>> = vec![Vec::new(); laned.len()];
        for (at, one) in laned.iter().enumerate() {
            let mut before: Vec<u32> = one.imports.iter().map(|(lane, _)| *lane).collect();
            before.sort_unstable();
            before.dedup();
            lane_waits.push(u32::try_from(before.len()).unwrap_or(u32::MAX));
            for lane in before {
                if let Some(waiting) = lane_dependents.get_mut(lane as usize) {
                    waiting.push(u32::try_from(at).unwrap_or(u32::MAX));
                }
            }
        }

        Ok(RenderPlan {
            strip_meters: std::mem::take(&mut self.strip_meters).into_boxed_slice(),
            steps: steps.into_boxed_slice(),
            trunk: trunk.into_boxed_slice(),
            lanes: lanes.into_boxed_slice(),
            lane_pending: vec![0; lane_waits.len()].into_boxed_slice(),
            lane_waits: lane_waits.into_boxed_slice(),
            lane_dependents: lane_dependents
                .into_iter()
                .map(Vec::into_boxed_slice)
                .collect(),
            buffer_count,
            max_frames: frames,
            // ⚠ Given to the plan after it is built, by whoever owns the
            // streams — see `RenderPlan::set_players`. A plan with none renders
            // its players as silence, which is what a session whose worker has
            // not started actually sounds like.
            banks: Banks::default(),
            // ⛔ TASK-384A: none until whoever publishes the plan attaches one —
            // see `RenderPlan::set_pool`. A plan with none renders its lanes on
            // the calling thread.
            pool: None,
            lane_ns_per_frame: 0.0,
            // ⚠ Empty until an arrangement is published, which is what a
            // device should read when there is no project: nothing sounding.
            span_ahead: Arc::new(SpanAhead::default()),
            reads_ahead,
            // ⛔ **The working memory, sized here**, on the thread that is
            // allowed to allocate — see `Kit`.
            kit: Kit::new(frames, keyed),
            // ⛔ Where a lane renders when it renders here: as many buffers as
            // the widest lane uses.
            lane_scratch: vec![0.0_f32; widest * CHANNELS * frames].into_boxed_slice(),
            // ⛔ **Both sized here**, on the thread that is allowed to allocate.
            note_bus: vec![
                wavelyne_dsp::device::TimedNote {
                    frame: 0,
                    message: wavelyne_dsp::device::NoteMessage::AllOff,
                };
                self.note_buses * MAX_BLOCK_NOTES
            ],
            note_bus_len: vec![0; self.note_buses],
            note_bus_late: vec![BusLate::default(); self.note_buses],
            writing: false,
            note_chain: core::mem::take(&mut self.note_chain).into_boxed_slice(),
            note_overflows: AtomicU64::new(0),
            // ⛔ Moved into the plan, not cloned: a device is not `Clone` and
            // must not be — two copies of a reverb are two different tails.
            rack: core::mem::take(&mut self.rack),
            // ⚠ 48 kHz and 120 bpm until told otherwise, and the engine tells
            // it on the first block — see `set_sample_rate` and `set_tempo`.
            sample_rate: 48_000.0,
            tempo_bpm: 120.0,
            // ⛔ TASK-393B: no balance until the live publish attaches one, and
            // both sides at full — what an export plays.
            balance: None,
            balance_now: [1.0, 1.0],
            // ⛔ TASK-868: no listening correction until the live publish attaches
            // one, and an export never does.
            correction: None,
            // ⚠ Stopped until the callback says otherwise, which is the safe
            // direction — see `RenderPlan::set_rolling`.
            rolling: false,
            stop_notes: false,
            release_notes: false,
            lap: 0,
            span_wraps: false,
            // ⚠ No loop and four-four until the callback says otherwise — the
            // same safe direction as `rolling`, and set from the same place.
            loop_span: None,
            loop_seconds: None,
            time_sig: (4, 4),
            seconds: 0.0,
            span_from: 0,
            span_to: 0,
            curves,
            // ⛔ **Allocated here, on the thread that is allowed to.** Ten
            // seconds at 192 kHz is the ceiling `pdc` clamps to, so a hostile
            // reported latency costs a bounded amount and not a crash.
            // ⛔ **`CHANNELS` lines per `Delay` node**, laid out
            // `[node0 left, node0 right, node1 left, …]` — the index the arm
            // computes as `line * CHANNELS + lane`. ⚠ A delay line is memory,
            // and one shared by two channels would put each channel's history
            // into the other's output, which is a mono sum with extra steps.
            delays: self
                .delays
                .iter()
                .flat_map(|frames| {
                    core::iter::repeat_with(move || crate::pdc::DelayLine::new(*frames))
                        .take(CHANNELS)
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            delay_keys: self.delay_keys.clone().into_boxed_slice(),
            standins: self.standins.clone().into_boxed_slice(),
            // ⛔ **The one allocation, here, on the thread that is allowed to
            // make it.** One flat block rather than a `Vec<Vec<f32>>`: a vector
            // of vectors is `buffer_count` separate allocations, `buffer_count`
            // pointer chases per block, and — the part that matters — it makes
            // reading one buffer while writing another a borrow-checker problem
            // that is usually "solved" with unsafe. Flat and indexed, it is
            // neither.
            // ⛔ `CHANNELS` lanes per buffer, planar — see `CHANNELS`.
            scratch: vec![0.0_f32; buffer_count * CHANNELS * frames].into_boxed_slice(),
            // ⚠ Told by the mixer, which is where the levelling happens — see
            // `RenderPlan::output_latency`.
            output_latency: 0,
            // ⛔ TASK-638: off until the engine reads the flag on a block; the
            // channels named by the mixer that built the plan.
            profiling: false,
            times,
            timed,
            channel_names: Arc::from(Vec::new()),
        })
    }

    /// ⛔ **One node as a step**, numbered by `assigned`.
    fn step(&self, node: NodeId, assigned: &[BufferId]) -> Step {
        let spec = &self.nodes[node.0 as usize];
        Step {
            node,
            kind: spec.kind,
            inputs: spec
                .inputs
                .iter()
                .map(|input| assigned[input.0 as usize])
                .collect(),
            output: assigned[node.0 as usize],
            meter: spec.meter,
        }
    }

    /// ⛔⛔ **WHICH CHANNELS RENDER APART** — TASK-384A.
    ///
    /// A channel [`Self::set_lane`] tagged is a lane when all of these hold, and
    /// renders on the trunk, in the one pass, when any does not:
    ///
    /// - **It reads nothing of the trunk's**: every input of every one of its
    ///   nodes is its own — or, ⛔ since TASK-424, **an export of a lane
    ///   before it**. A bus reads its children and a keyed device another
    ///   track's strip: when those are lanes, so is the reader, rendered once
    ///   they are home (its IMPORTS, copied into its own buffers). Lanes are
    ///   found in the one-pass order, so a lane's imports are always lanes
    ///   with a smaller index.
    /// - **It holds a stock device** — an instrument with a device, or an
    ///   effect. A hand-off is not free, and a track of a player and a fader
    ///   costs less than one.
    /// - **Nothing in it reaches outside the plan's own state**: no `Capture`
    ///   (it reads the callback's input block), no `Emit`, no note bus
    ///   (`emits_to`, `notes_from` — the source and the reader share the
    ///   plan's buffer), and no hosted device (`crate::rack::ForeignDevice`:
    ///   its pipe to the sandbox is the audio thread's).
    /// - **Its buffers fit a worker's scratch** — [`LANE_BUFFERS`].
    ///
    /// ⚠ What it hands outward — a node read outside it, or metered — is an
    /// EXPORT: the trunk imports it where the node stood in the one pass, and
    /// meters it there.
    fn lanes(&self, order: &[NodeId]) -> Vec<Laned> {
        let count = self.nodes.len();
        // ⚠ Grouped in the order each channel's first node runs.
        let mut groups: Vec<Vec<NodeId>> = Vec::new();
        let mut group_of: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
        for &node in order {
            if let Some(Some(tag)) = self.lane_of.get(node.0 as usize) {
                let at = *group_of.entry(*tag).or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
                groups[at].push(node);
            }
        }
        let mut consumers: Vec<Vec<u32>> = vec![Vec::new(); count];
        for (index, node) in self.nodes.iter().enumerate() {
            for input in &node.inputs {
                consumers[input.0 as usize].push(u32::try_from(index).unwrap_or(u32::MAX));
            }
        }
        let mut member = vec![false; count];
        // ⛔ TASK-424: which lane each node already found is in, so a later
        // channel may read it.
        let mut lane_of: Vec<Option<u32>> = vec![None; count];
        let mut lanes: Vec<Laned> = Vec::new();
        // ⛔ TASK-424: **passes until one finds nothing new.** A channel is
        // grouped where its first node runs, which can be before a channel
        // it reads (a return's input runs first; the sends it sums come off
        // the strips' faders): it is offered again once they are lanes.
        let mut waiting = groups;
        loop {
            let found = lanes.len();
            let mut again: Vec<Vec<NodeId>> = Vec::new();
            for members in waiting {
                for node in &members {
                    member[node.0 as usize] = true;
                }
                let fits = if self.renders_apart(&members, &member, &lane_of) {
                    let exports: Vec<NodeId> = members
                        .iter()
                        .copied()
                        .filter(|node| {
                            let at = node.0 as usize;
                            self.nodes[at].meter.is_some()
                                || consumers[at].iter().any(|&reader| !member[reader as usize])
                        })
                        .collect();
                    // ⛔ What it reads of the lanes before it, each once, in the
                    // order it first reads them.
                    let mut imports: Vec<NodeId> = Vec::new();
                    for node in &members {
                        for input in &self.nodes[node.0 as usize].inputs {
                            if !member[input.0 as usize] && !imports.contains(input) {
                                imports.push(*input);
                            }
                        }
                    }
                    let mut kept = vec![false; count];
                    for node in &exports {
                        kept[node.0 as usize] = true;
                    }
                    // ⚠ Numbered with its imports first, as nodes with nothing to
                    // run: each holds a buffer from the top of the lane until its
                    // last reader in it. ⚠ Inside the scan's world only while it
                    // scans — an import is never a member, so it is let go again
                    // at once.
                    for node in &imports {
                        member[node.0 as usize] = true;
                    }
                    let order: Vec<NodeId> =
                        imports.iter().chain(members.iter()).copied().collect();
                    let (assigned, buffers) = scan(&self.nodes, &order, &member, &kept);
                    for node in &imports {
                        member[node.0 as usize] = false;
                    }
                    (buffers <= LANE_BUFFERS).then_some((exports, imports, assigned, buffers))
                } else {
                    None
                };
                for node in &members {
                    member[node.0 as usize] = false;
                }
                let Some((exports, imports, assigned, buffers)) = fits else {
                    again.push(members);
                    continue;
                };
                let at = u32::try_from(lanes.len()).unwrap_or(u32::MAX);
                let imports = imports
                    .iter()
                    .map(|node| (lane_of[node.0 as usize].unwrap_or(u32::MAX), *node))
                    .collect();
                for node in &members {
                    lane_of[node.0 as usize] = Some(at);
                }
                lanes.push(Laned {
                    members,
                    exports,
                    imports,
                    assigned,
                    buffers,
                });
            }
            waiting = again;
            if lanes.len() == found || waiting.is_empty() {
                break;
            }
        }
        lanes
    }

    /// ⚠ The rules [`Self::lanes`] lists, over one channel's nodes.
    fn renders_apart(&self, members: &[NodeId], member: &[bool], lane_of: &[Option<u32>]) -> bool {
        let foreign = |slot: u32| self.rack.is_foreign(slot as usize);
        let mut heavy = false;
        for node in members {
            let spec = &self.nodes[node.0 as usize];
            // ⛔ Its own, or a lane's before it (TASK-424) — never the trunk's.
            if spec
                .inputs
                .iter()
                .any(|input| !member[input.0 as usize] && lane_of[input.0 as usize].is_none())
            {
                return false;
            }
            match spec.kind {
                NodeKind::Capture { .. } | NodeKind::Emit { .. } => return false,
                NodeKind::Device { slot, .. } => {
                    // ⚠ One input, or two for a stock device with a side chain
                    // (TASK-424): its key, from a lane before it.
                    let keyed = spec.inputs.len() == 2 && self.rack.takes_key(slot as usize);
                    if !(spec.inputs.len() == 1 || keyed) || foreign(slot) {
                        return false;
                    }
                    heavy = true;
                }
                NodeKind::Instrument {
                    device,
                    note_chain: (start, length),
                    listeners: (from, count),
                    emits_to,
                    notes_from,
                    ..
                } => {
                    let hosted_note_device = (start..start.saturating_add(length)).any(|at| {
                        self.note_chain
                            .get(at as usize)
                            .is_some_and(|&slot| foreign(slot))
                    });
                    // ⚠ Every effect it hands notes to renders with it — `listen` makes it so;
                    // one that somehow did not would be a slot lent twice.
                    let heard_apart = (from..from.saturating_add(count)).any(|at| {
                        self.note_chain.get(at as usize).is_some_and(|&slot| {
                            !members.iter().any(|node| {
                                matches!(
                                    self.nodes[node.0 as usize].kind,
                                    NodeKind::Device { slot: own, .. } if own == slot
                                )
                            })
                        })
                    });
                    if emits_to.is_some()
                        || notes_from.is_some()
                        || device.is_some_and(foreign)
                        || hosted_note_device
                        || heard_apart
                    {
                        return false;
                    }
                    heavy |= device.is_some();
                }
                NodeKind::Silence
                | NodeKind::Player { .. }
                | NodeKind::Sum
                | NodeKind::Gain { .. }
                | NodeKind::Delay { .. } => {}
            }
        }
        heavy
    }

    /// ⛔ **One lane, built** — its steps renumbered into its own buffers, its
    /// devices, note devices and delay lines into its own slots, which stay
    /// vacant until a block lends it the plan's. Off the audio thread.
    fn lane(
        &self,
        index: usize,
        laned: &Laned,
        every: &[Laned],
        curves: &Arc<[crate::automation::Curve]>,
        times: &Arc<crate::profile::StepTimes>,
        frames: usize,
    ) -> Lane {
        let Laned {
            members,
            exports,
            imports,
            assigned,
            buffers,
        } = laned;
        // ⛔ TASK-424: each import, as the lane before it numbers it and as
        // this one does.
        let imports: Box<[LaneImport]> = imports
            .iter()
            .map(|&(lane, node)| LaneImport {
                lane,
                export: every
                    .get(lane as usize)
                    .and_then(|from| from.exports.iter().position(|export| *export == node))
                    .and_then(|export| u32::try_from(export).ok())
                    .unwrap_or(u32::MAX),
                buffer: assigned[node.0 as usize],
            })
            .collect();
        // ⚠ Each rack slot once, however many nodes name it.
        let mut lent: Vec<u32> = Vec::new();
        let mut local_of: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        let mut local = |global: u32, lent: &mut Vec<u32>| -> u32 {
            *local_of.entry(global).or_insert_with(|| {
                lent.push(global);
                u32::try_from(lent.len() - 1).unwrap_or(u32::MAX)
            })
        };
        let mut lent_lines: Vec<u32> = Vec::new();
        let mut note_chain: Vec<u32> = Vec::new();
        let mut steps = Vec::with_capacity(members.len());
        for &node in members {
            let mut step = self.step(node, assigned);
            // ⚠ A lane meters nothing: the trunk meters its exports.
            step.meter = None;
            step.kind = match step.kind {
                NodeKind::Device { slot, channel } => NodeKind::Device {
                    slot: local(slot, &mut lent),
                    channel,
                },
                NodeKind::Instrument {
                    slot,
                    device,
                    note_chain: (start, length),
                    listeners: (from, count),
                    channel,
                    emits_to,
                    notes_from,
                    capture,
                } => {
                    let first = note_chain.len();
                    for at in start..start.saturating_add(length) {
                        if let Some(&global) = self.note_chain.get(at as usize) {
                            note_chain.push(local(global, &mut lent));
                        }
                    }
                    let chain = (
                        u32::try_from(first).unwrap_or(u32::MAX),
                        u32::try_from(note_chain.len() - first).unwrap_or(0),
                    );
                    // ⛔ The effects it hands notes to, as this lane numbers them — the same
                    // local slots their own `Device` steps run.
                    let heard_from = note_chain.len();
                    for at in from..from.saturating_add(count) {
                        if let Some(&global) = self.note_chain.get(at as usize) {
                            note_chain.push(local(global, &mut lent));
                        }
                    }
                    NodeKind::Instrument {
                        slot,
                        device: device.map(|device| local(device, &mut lent)),
                        note_chain: chain,
                        listeners: (
                            u32::try_from(heard_from).unwrap_or(u32::MAX),
                            u32::try_from(note_chain.len() - heard_from).unwrap_or(0),
                        ),
                        channel,
                        emits_to,
                        notes_from,
                        capture,
                    }
                }
                NodeKind::Delay { line } => {
                    lent_lines.push(line);
                    NodeKind::Delay {
                        line: u32::try_from(lent_lines.len() - 1).unwrap_or(u32::MAX),
                    }
                }
                other => other,
            };
            steps.push(step);
        }
        let exports: Box<[BufferId]> = exports
            .iter()
            .map(|node| assigned[node.0 as usize])
            .collect();
        Lane {
            index: u32::try_from(index).unwrap_or(u32::MAX),
            steps: steps.into_boxed_slice(),
            buffers: *buffers,
            rack: crate::rack::DeviceRack::vacant(lent.len()),
            lent: lent.into_boxed_slice(),
            delays: (0..lent_lines.len() * CHANNELS)
                .map(|_| crate::pdc::DelayLine::new(0))
                .collect(),
            lent_lines: lent_lines.into_boxed_slice(),
            note_chain: note_chain.into_boxed_slice(),
            curves: Arc::clone(curves),
            banks: Banks::default(),
            storage: vec![0.0_f32; exports.len() * CHANNELS * frames].into_boxed_slice(),
            exports,
            inbox: vec![0.0_f32; imports.len() * CHANNELS * frames].into_boxed_slice(),
            imports,
            max_frames: frames,
            moment: Moment::default(),
            frames: 0,
            span: None,
            flush: false,
            overflows: AtomicU64::new(0),
            panic: None,
            rendered: true,
            cost: 0,
            times: Arc::clone(times),
        }
    }

    /// Kahn's algorithm, and it names the nodes in a cycle rather than shrugging.
    fn topological_order(&self) -> Result<Vec<NodeId>, BuildError> {
        let count = self.nodes.len();
        let mut indegree = vec![0_u32; count];
        // `consumers[n]` — who reads node `n`.
        let mut consumers: Vec<Vec<u32>> = vec![Vec::new(); count];

        for (index, node) in self.nodes.iter().enumerate() {
            for input in &node.inputs {
                indegree[index] += 1;
                consumers[input.0 as usize].push(u32::try_from(index).unwrap_or(u32::MAX));
            }
        }

        let mut ready: VecDeque<u32> = (0..count)
            .filter(|&index| indegree[index] == 0)
            .map(|index| u32::try_from(index).unwrap_or(u32::MAX))
            .collect();

        let mut order = Vec::with_capacity(count);
        while let Some(index) = ready.pop_front() {
            order.push(NodeId(index));
            for &consumer in &consumers[index as usize] {
                let slot = &mut indegree[consumer as usize];
                *slot -= 1;
                if *slot == 0 {
                    ready.push_back(consumer);
                }
            }
        }

        if order.len() != count {
            // ⛔ Whatever is left with a non-zero indegree is in a cycle or
            // downstream of one. Reporting the whole set is what lets the caller
            // say "this send feeds back into its own channel" rather than
            // "invalid graph".
            let stuck: Vec<NodeId> = (0..count)
                .filter(|&index| indegree[index] > 0)
                .map(|index| NodeId(u32::try_from(index).unwrap_or(u32::MAX)))
                .collect();
            return Err(BuildError::Cycle(stuck));
        }

        Ok(order)
    }
}

/// One entry in the plan: a node, where it reads, and where it writes.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Which node this was.
    pub node: NodeId,
    /// What it does.
    pub kind: NodeKind,
    /// The buffers it reads, in the order its inputs were declared.
    pub inputs: Box<[BufferId]>,
    /// The buffer it writes.
    pub output: BufferId,
    /// Which meter slot its output feeds, if any.
    pub meter: Option<u32>,
}

/// ⛔ **The linear scan** — which buffer each node in `order` writes.
///
/// ⚠ A buffer returns to the free list after its last consumer in `order`;
/// only inputs inside `world` are counted, so a scan over the trunk ignores
/// what an import's lane read, and a scan over a lane ignores nothing (a lane
/// is closed). ⚠ A node in `kept` is never released — a lane's export, which
/// the trunk reads after the lane has finished. Answers the numbering, indexed
/// by node, and how many buffers it took.
///
/// ⛔ **The output buffer is taken BEFORE the inputs are released.** Releasing
/// first would let a node be handed one of its own live input buffers as its
/// output — and a step reads every input before writing, so it would read what
/// it had just written. It is a one-line ordering choice and it is the
/// difference between a mixer and a feedback howl.
fn scan(
    nodes: &[NodeSpec],
    order: &[NodeId],
    world: &[bool],
    kept: &[bool],
) -> (Vec<BufferId>, usize) {
    let count = nodes.len();
    let inside = |at: usize| world.get(at).copied().unwrap_or(false);
    let mut remaining = vec![0_u32; count];
    for &node in order {
        for input in &nodes[node.0 as usize].inputs {
            if inside(input.0 as usize) {
                remaining[input.0 as usize] += 1;
            }
        }
    }
    let mut free: Vec<BufferId> = Vec::new();
    let mut assigned = vec![BufferId(u32::MAX); count];
    let mut next_buffer = 0_u32;
    for &node in order {
        let index = node.0 as usize;
        let output = free.pop().unwrap_or_else(|| {
            let id = BufferId(next_buffer);
            next_buffer += 1;
            id
        });
        assigned[index] = output;
        for input in &nodes[index].inputs {
            let at = input.0 as usize;
            if !inside(at) {
                continue;
            }
            let slot = &mut remaining[at];
            *slot -= 1;
            if *slot == 0 && !kept.get(at).copied().unwrap_or(false) {
                let buffer = assigned[at];
                // ⚠ Never return the buffer we have just taken as the
                // output. A node whose only consumer is itself cannot
                // happen — that is a cycle — but a node reading the same
                // input twice can, and it would push the buffer twice.
                if buffer != output && !free.contains(&buffer) {
                    free.push(buffer);
                }
            }
        }
    }
    (assigned, next_buffer as usize)
}

/// ⚠ One channel's nodes as [`GraphBuilder::lanes`] found them, in order, the
/// ones it hands outward, and the [`scan`] that numbered them into its own
/// buffers — once, for both the [`LANE_BUFFERS`] check and the lane's steps.
struct Laned {
    members: Vec<NodeId>,
    exports: Vec<NodeId>,
    /// ⛔ TASK-424: what it reads of the lanes before it — each lane's index
    /// and the node, an export of that lane.
    imports: Vec<(u32, NodeId)>,
    assigned: Vec<BufferId>,
    buffers: usize,
}

/// ⛔ **One thing the trunk does** — TASK-384A.
#[derive(Debug)]
enum Work {
    /// Run a node here, as the one pass would.
    Run(Step),
    /// ⛔ Copy one of a lane's exports into [`Self::Import::output`], waiting
    /// for that lane — and only that lane — if it is still on a worker.
    Import {
        /// Which lane.
        lane: u32,
        /// Which of its exports.
        export: u32,
        /// The trunk buffer it lands in.
        output: BufferId,
        /// The meter slot it feeds, which the lane itself never writes.
        meter: Option<u32>,
    },
}

/// ⛔ **One block a lane reads of a lane before it** — TASK-424: that lane's
/// export, copied into the inbox and from there into the buffer this lane
/// numbered it, before its first step.
#[derive(Clone, Copy, Debug)]
struct LaneImport {
    /// Which lane it comes from — always one with a smaller index.
    lane: u32,
    /// Which of that lane's exports.
    export: u32,
    /// The buffer it is read from here.
    buffer: BufferId,
}

/// ⛔⛔ **WHERE ONE BLOCK IS, AS EVERY STEP READS IT** — TASK-384A.
///
/// ▶ The plan's per-block fields, copied once per block into a value a lane
/// can carry to another thread. ⚠ Copied, never shared: a worker reads its
/// lane's own copy, so nothing the calling thread sets for the next block can
/// reach a lane still rendering this one.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Moment {
    span_from: u64,
    span_to: u64,
    span_wraps: bool,
    lap: u64,
    rolling: bool,
    writing: bool,
    stop_notes: bool,
    release_notes: bool,
    loop_span: Option<(u64, u64)>,
    loop_seconds: Option<(f64, f64)>,
    time_sig: (u16, u16),
    seconds: f64,
    sample_rate: f64,
    tempo_bpm: f64,
    /// ⛔ **This block's Audio ↔ MIDI glide** — TASK-393B, `[audio, midi]`,
    /// each `(from, to)`. See [`crate::balance::glide`]. ⚠ Worked out once per
    /// block on the calling thread and copied to every lane with the rest.
    balance: crate::balance::Glide,
    /// ⛔⛔ **The live device faces' bank, or none** — TASK-414. The live
    /// stream's taps carry it (`Taps::with_faces`); every other render's do
    /// not. ⚠ A `'static` reference, so a lane carries it to a worker as it
    /// carries the rest of the moment: copied, never counted.
    faces: Option<&'static crate::faces::FaceBank>,
    /// ⛔⛔ **Whether this block's devices are timed** — TASK-638: the
    /// performance meter's detail is open. ⚠ Read from the engine's flag once
    /// a block and copied to every lane with the rest, so the trunk and the
    /// lanes time one block or none of it. See [`crate::profile`].
    profiling: bool,
}

/// ⛔ **The plan's note buses, as one step borrows them** — TASK-088C. A lane's
/// are empty: a channel that routes notes is never a lane.
struct NoteBuses<'a> {
    notes: &'a mut [wavelyne_dsp::device::TimedNote],
    len: &'a mut [usize],
    late: &'a mut [BusLate],
}

/// ⛔⛔ **EVERYTHING ONE STEP MAY TOUCH**, borrowed for a run of steps —
/// TASK-384A.
///
/// ▶ **One step runner for the trunk and every lane.** The trunk borrows the
/// plan's own scratch, kit, rack and lines; a lane borrows its worker's kit and
/// scratch and its own lent devices and lines. ⚠ Two runners would be two
/// renders that agree until somebody edits one of them — and the identity test
/// exists because "the same code" is the only honest way to promise the same
/// bits.
struct Stage<'a> {
    /// Every buffer this run numbers, `CHANNELS` planar lanes of `cap` each.
    buffers: &'a mut [f32],
    /// The lane stride of [`Self::buffers`].
    cap: usize,
    kit: &'a mut Kit,
    rack: &'a mut crate::rack::DeviceRack,
    delays: &'a mut [crate::pdc::DelayLine],
    curves: &'a [crate::automation::Curve],
    note_chain: &'a [u32],
    moment: &'a Moment,
    banks: &'a Banks,
    span: &'a SpanAhead,
    buses: NoteBuses<'a>,
    overflows: &'a AtomicU64,
    /// The callback's interleaved input — empty in a lane, which has no
    /// `Capture`.
    input: &'a [f32],
    input_channels: u16,
    /// The callback's interleaved output — empty in a lane, which has no
    /// `Emit`.
    output: &'a mut [f32],
    output_channels: u16,
    /// ⛔ TASK-638: where a timed step's time goes — the plan's words, shared
    /// with every lane. See [`crate::profile`].
    times: &'a crate::profile::StepTimes,
    /// ⛔ TASK-638: **when the timed step just before this one ended**, or
    /// `None` when the step before was not timed — see [`Self::step`].
    clock: Option<std::time::Instant>,
}

/// ⛔⛔ **ONE CHANNEL, RENDERED ON WHICHEVER THREAD TAKES IT** — TASK-384A.
///
/// ⚠ **Built with the plan, off the audio thread, and owned by it.** For one
/// block at a time it holds the plan's devices and delay lines for its nodes
/// (lent by [`Self::trade`]) and a copy of the block's [`Moment`]; it renders
/// into a borrowed [`Kit`] and scratch and copies what it hands outward into
/// its own storage, which the trunk imports. Between blocks it is home and
/// holds nothing of the plan's.
pub(crate) struct Lane {
    /// Its place in [`RenderPlan::lanes`].
    index: u32,
    /// Its nodes, in the one-pass order, numbered into its own buffers.
    steps: Box<[Step]>,
    /// How many buffers it numbers.
    buffers: usize,
    /// ⛔ Vacant slots between blocks; the plan's devices during one.
    rack: crate::rack::DeviceRack,
    /// The plan's rack slot behind each of [`Self::rack`]'s.
    lent: Box<[u32]>,
    /// ⛔ Placeholders between blocks; the plan's delay lines during one,
    /// `CHANNELS` per line exactly as the plan lays them out.
    delays: Box<[crate::pdc::DelayLine]>,
    /// The plan's line behind each of [`Self::delays`]'s.
    lent_lines: Box<[u32]>,
    /// Its instruments' note devices, as slots of [`Self::rack`].
    note_chain: Box<[u32]>,
    curves: Arc<[crate::automation::Curve]>,
    banks: Banks,
    /// Which of its buffers each export is.
    exports: Box<[BufferId]>,
    /// ⛔ Each export's block, `CHANNELS` planar lanes of `max_frames`.
    storage: Box<[f32]>,
    /// ⛔ TASK-424: what it reads of the lanes before it — see
    /// [`LaneImport`].
    imports: Box<[LaneImport]>,
    /// ⛔ Each import's block, `CHANNELS` planar lanes of `max_frames`, copied
    /// in on the calling thread ([`gather`]) once every lane it reads is home,
    /// before it is sent.
    inbox: Box<[f32]>,
    max_frames: usize,
    /// ⚠ This block's, stamped by the plan before it is sent.
    moment: Moment,
    frames: usize,
    span: Option<Arc<SpanAhead>>,
    /// ⛔ Whether the thread that sent it flushes denormals, so the thread
    /// that renders it does too — see `crate::denormal`.
    flush: bool,
    /// Note-chain overflows, handed to the plan's count when it comes home.
    overflows: AtomicU64,
    /// ⚠ A panic caught on a worker, raised again on the thread that sent it.
    panic: Option<Box<dyn std::any::Any + Send>>,
    /// Whether it has rendered the block it was stamped for.
    rendered: bool,
    /// ⛔ What its last block cost, in nanoseconds, wherever it rendered —
    /// what the plan weighs before waking the pool (`PoolOptions::engage`).
    cost: u64,
    /// ⛔ TASK-638: the plan's per-node times, which its timed steps add to
    /// while the detail is open. ⚠ A clone of the plan's `Arc`, made at build
    /// and let go with the plan — never on the audio thread.
    times: Arc<crate::profile::StepTimes>,
}

impl core::fmt::Debug for Lane {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Lane")
            .field("index", &self.index)
            .field("steps", &self.steps.len())
            .field("buffers", &self.buffers)
            .field("rack", &self.rack)
            .field("exports", &self.exports.len())
            .finish_non_exhaustive()
    }
}

impl Lane {
    /// ⛔⛔ **THE PLAN'S DEVICES AND LINES CHANGE PLACES WITH THE LANE'S** —
    /// out at the top of a block, back at its end; the same call both ways.
    /// ⚠ The calling thread, between steps: moves, no allocation, no free.
    fn trade(&mut self, rack: &mut crate::rack::DeviceRack, delays: &mut [crate::pdc::DelayLine]) {
        for (local, &global) in self.lent.iter().enumerate() {
            rack.swap_slot(global as usize, &mut self.rack, local);
        }
        for (local, &global) in self.lent_lines.iter().enumerate() {
            for lane in 0..CHANNELS {
                if let (Some(plan), Some(own)) = (
                    delays.get_mut(global as usize * CHANNELS + lane),
                    self.delays.get_mut(local * CHANNELS + lane),
                ) {
                    core::mem::swap(plan, own);
                }
            }
        }
    }

    /// Whether the thread that sent it flushes denormals — see
    /// [`Self::flush`].
    pub(crate) fn flushes(&self) -> bool {
        self.flush
    }

    /// ⛔ **Keeps a panic caught while rendering it**, for the thread that
    /// sent it to raise.
    pub(crate) fn keep_panic(&mut self, payload: Box<dyn std::any::Any + Send>) {
        self.panic = Some(payload);
        self.rendered = true;
    }

    /// ⛔⛔ **RENDERS THE BLOCK IT WAS STAMPED FOR** into `kit` and `scratch`
    /// (`CHANNELS` planar lanes of `cap` per buffer), then copies its exports
    /// out. ⚠ Any thread: the audio thread or a pool worker. Allocates nothing.
    pub(crate) fn render(&mut self, kit: &mut Kit, scratch: &mut [f32], cap: usize) {
        static NOTHING_SOUNDING: SpanAhead = SpanAhead {
            sounding: Vec::new(),
            soon: Vec::new(),
            ahead: Vec::new(),
            pulse: Vec::new(),
        };
        let started = std::time::Instant::now();
        let frames = self.frames;
        let Self {
            steps,
            rack,
            delays,
            note_chain,
            curves,
            banks,
            moment,
            span,
            overflows,
            exports,
            storage,
            imports,
            inbox,
            max_frames,
            rendered,
            cost,
            times,
            ..
        } = self;
        let mut stage = Stage {
            buffers: scratch,
            cap,
            kit,
            rack,
            delays: &mut delays[..],
            curves: &curves[..],
            note_chain: &note_chain[..],
            moment: &*moment,
            banks: &*banks,
            span: span.as_deref().unwrap_or(&NOTHING_SOUNDING),
            buses: NoteBuses {
                notes: &mut [],
                len: &mut [],
                late: &mut [],
            },
            overflows: &*overflows,
            input: &[],
            input_channels: 0,
            output: &mut [],
            output_channels: 0,
            times,
            clock: None,
        };
        // ⛔ TASK-424: what it reads of the lanes before it, from its inbox
        // into the buffers it numbered them.
        for (at, import) in imports.iter().enumerate() {
            for lane in 0..CHANNELS {
                let to = import.buffer.0 as usize * cap * CHANNELS + lane * cap;
                let from = (at * CHANNELS + lane) * *max_frames;
                stage.buffers[to..to + frames].copy_from_slice(&inbox[from..from + frames]);
            }
        }
        for step in steps.iter() {
            stage.step(step, frames);
        }
        // ⛔ What it hands outward, out of the scratch it borrowed and into its
        // own, so the scratch can go back to whoever lent it.
        for (at, buffer) in exports.iter().enumerate() {
            for lane in 0..CHANNELS {
                let from = buffer.0 as usize * cap * CHANNELS + lane * cap;
                let to = (at * CHANNELS + lane) * *max_frames;
                storage[to..to + frames].copy_from_slice(&stage.buffers[from..from + frames]);
            }
        }
        *rendered = true;
        *cost = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
    }

    /// ⚠ This block's `frames` of export `export`'s lane `side`, as
    /// [`Self::render`] stored it — or `None` for an export it does not have.
    /// What the trunk ([`Self::export_into`]) and a later lane ([`gather`])
    /// both read.
    fn exported(&self, export: usize, side: usize, frames: usize) -> Option<&[f32]> {
        let from = (export * CHANNELS + side) * self.max_frames;
        self.storage.get(from..from + frames)
    }

    /// ⚠ Export `export` into the trunk's `buffers` at `output` — the import.
    fn export_into(
        &self,
        export: usize,
        buffers: &mut [f32],
        output: BufferId,
        cap: usize,
        frames: usize,
    ) {
        for lane in 0..CHANNELS {
            let to = output.0 as usize * cap * CHANNELS + lane * cap;
            match self.exported(export, lane, frames) {
                Some(block) => buffers[to..to + frames].copy_from_slice(block),
                None => buffers[to..to + frames].fill(0.0),
            }
        }
    }
}

/// ⛔⛔ **HOW LATE THE NOTES ON ONE BUS ARE, THIS BLOCK** — TASK-361.
///
/// ▶ **A hosted plugin answers one block behind**, so what it emits belongs to
/// the block BEFORE the one it arrives in. Played, that is a block of latency
/// the compensation already counts; **recorded**, it put every note of a part
/// a block late in the clip — Freally MIDI Master's part recorded on an armed
/// track came back about 21 ticks behind the beat it was written on.
///
/// ⚠ **Two figures, because a bus holds two kinds of note**: what left the
/// source's note chain (`[0, split)`) and what its instrument emitted after
/// them. Each is as late as the devices that made it said they were —
/// [`crate::rack::ForeignDevice::notes_late_by`], asked after each block.
#[derive(Clone, Copy, Debug, Default)]
struct BusLate {
    /// How many of the bus's notes left the note chain; the rest the
    /// instrument emitted.
    split: usize,
    /// How late the note chain's are, in frames.
    chain: u32,
    /// How late the instrument's are, in frames.
    emitted: u32,
}

impl BusLate {
    /// ⚠ How late the bus's `index`th note is.
    fn of(self, index: usize) -> u32 {
        if index < self.split {
            self.chain
        } else {
            self.emitted
        }
    }
}

/// ⚠ **One buffer of the plan's `f32` scratch, widened into a device's planar
/// `f64`** — `frames` per lane, the shape `wavelyne_dsp::device::Block::split`
/// takes. The signal and a sidechain key (TASK-361H) both cross this way. The
/// audio thread: slices, no allocation.
fn widen(scratch: &[f32], base: usize, lane_stride: usize, frames: usize, out: &mut [f64]) {
    for lane in 0..CHANNELS {
        let from = &scratch[base + lane * lane_stride..][..frames];
        let to = &mut out[lane * frames..][..frames];
        for (to, &from) in to.iter_mut().zip(from) {
            *to = f64::from(from);
        }
    }
}

/// ⛔⛔ **WHAT EVERY TRACK IS SOUNDING, THIS SPAN** — the four per-span
/// answers a device's `Context` borrows.
///
/// ▶ **A per-block answer needs somewhere to live that is not the `Arc`.** The
/// arrangement index is shared and immutable; which pitches are sounding depends
/// on the playhead, so it is recomputed once at the top of every span and every
/// device on every channel reads the same slices.
///
/// ⚠ **Sized in `set_arrangement`, off the audio thread.** The fill only ever
/// writes into what is already there.
///
/// ⚠ **Once per span, not once per device.** Seventy-five devices asking the
/// index the same question would be seventy-five binary searches for one
/// answer.
///
/// ⚠ **One field rather than four**, so a context is built from
/// `&self.span_ahead` in one line: borrowing that one field, rather than the
/// whole plan, is what lets the context live across every `&mut self.rack`.
#[derive(Debug, Default)]
struct SpanAhead {
    /// Sounding at the playhead. See `Context::sounding`.
    sounding: Vec<wavelyne_dsp::device::PitchSet>,
    /// ⛔ The same, across the next beat. See `Context::sounding_soon`.
    soon: Vec<wavelyne_dsp::device::PitchSet>,
    /// ⛔ And across the next two. See `Context::sounding_ahead`.
    ahead: Vec<wavelyne_dsp::device::PitchSet>,
    /// ⛔ How hard and how busy each track is. See `Context::pulse`.
    pulse: Vec<wavelyne_dsp::device::TrackPulse>,
}

/// ⛔⛔ **THE WORKING MEMORY A STEP BORROWS** — every scratch buffer and note
/// list the render needs that is not a node's own output. TASK-384A.
///
/// ▶ **One per thread that renders**, which is why it is a type: the plan has
/// one for its trunk and its inline lanes, and each pool worker has its own,
/// sized once for [`MAX_BLOCK_FRAMES`] when the pool starts. ⚠ Nothing in it
/// carries from one step to the next — every step fills what it reads — so
/// which kit a lane borrows changes nothing it renders.
#[derive(Debug)]
pub(crate) struct Kit {
    /// ⛔ **One block widened to `f64`, for the devices.**
    ///
    /// ⚠ Allocated at build. The graph's buffers are `f32` and every device in
    /// `wavelyne-dsp` runs in `f64` — see `crate::rack` for why — so a block is
    /// widened on the way in and narrowed on the way out through this.
    device: Box<[f64]>,
    /// ⛔ **One block of a sidechain, widened for a keyed device** — TASK-361H.
    ///
    /// ⚠ Allocated at build, and only for a plan that has a keyed device: the
    /// audio thread allocates nothing, and nearly every plan keys nothing.
    key: Box<[f64]>,
    /// ⛔ One block of scratch the player nodes de-interleave through.
    ///
    /// ⚠ `CHANNELS` lanes wide, because a ring is interleaved and the graph is
    /// planar — see [`crate::player`]. Allocated here, once, at build: the
    /// audio thread does not allocate.
    player: Box<[f32]>,
    /// One block of scratch the delay nodes read through — see the
    /// `NodeKind::Delay` arm of `Stage::run`.
    ///
    /// ⚠ One LANE wide, because a delay node processes one lane at a time.
    delay: Box<[f32]>,
    /// ⛔ **Where the drained events go.** ⚠ Allocated when the plan is built,
    /// because the audio thread allocates nothing (Build Philosophy §3).
    notes: Vec<crate::notes::NoteEvent>,
    /// ⛔ **The same events, converted for the instrument.** Allocated here for
    /// the same reason, and separate because the two types are deliberately not
    /// shared — see `wavelyne_dsp::device::NoteMessage`.
    ///
    /// ⛔⛔ **`wavelyne_dsp`'s 256, NOT this module's 64 — AND THE WRONG ONE
    /// PANICKED THE AUDIO THREAD.** ▶ A note chain can emit more notes than it
    /// was given — that is what an arpeggiator IS — and `NoteStream` bounds
    /// emission by `pair`'s half, which is `wavelyne_dsp`'s 256. The copy back
    /// out of the chain ran `[..256]` against a **64**-element `Vec`, inside the
    /// cpal callback. ⛔ Reachable with no plugin at all: a stock arpeggiator
    /// fed a full block and doubling it gets there. Found by `/code-review`.
    timed: Vec<wavelyne_dsp::device::TimedNote>,
    /// ⛔ **Where a note device writes what it wants heard**, and the buffer the
    /// next one in the chain reads — TWO buffers, in one allocation.
    ///
    /// ▶ **Why they are one field split in half rather than two fields.** A
    /// chain of three devices needs the second to read what the first wrote
    /// while writing somewhere else, so two buffers swapped between stages is
    /// the shape. Two *fields* would then have to be borrowed one immutably and
    /// one mutably through an index the borrow checker cannot follow — the first
    /// version copied the read half into a `Vec` every stage to get round it,
    /// which is **an allocation on the audio thread** and the one thing Build
    /// Philosophy § 3 forbids outright. `split_at_mut` on one field gives two
    /// disjoint slices and the compiler can see it.
    ///
    /// ⚠ `2 · MAX_BLOCK_NOTES`, allocated once, at build.
    pair: Vec<wavelyne_dsp::device::TimedNote>,
    /// ⛔ **Where an instrument's own emitted notes land**, before they are
    /// published to a bus.
    ///
    /// ⛔⛔ **Reserved to `wavelyne_dsp::device::MAX_BLOCK_NOTES`, which is 256 —
    /// NOT this module's `MAX_BLOCK_NOTES`, which is 64.**
    ///
    /// ▶ **Two constants with one name, and the wrong one was used.** This
    /// module's is how many events a block drains *from the ring* — what the
    /// arrangement holds. `wavelyne_dsp`'s is how many a **device** can be handed
    /// or can produce. A buffer sized by the first and filled by the second
    /// reallocates on the audio thread, and the note under [`MAX_BLOCK_NOTES`]
    /// already spells the distinction out.
    ///
    /// ⚠ Found by `/simplify`. The gate could not have caught it: the stub in
    /// `rack.rs` emits exactly `MAX_BLOCK_NOTES` and never 512.
    emitted: Vec<wavelyne_dsp::device::TimedNote>,
    /// ⛔ **Where the drained live notes go.** Allocated with the plan, because
    /// the audio thread allocates nothing.
    live: Vec<crate::midi::Message>,
}

impl Kit {
    /// A kit for blocks of up to `frames`. ⚠ `keyed`: whether a device will be
    /// handed a sidechain, which only a trunk can do. Off the audio thread.
    pub(crate) fn new(frames: usize, keyed: bool) -> Self {
        let timed = wavelyne_dsp::device::TimedNote {
            frame: 0,
            message: wavelyne_dsp::device::NoteMessage::AllOff,
        };
        Self {
            device: vec![0.0; frames * CHANNELS].into_boxed_slice(),
            // ⚠ One block, and only when a device has a key to read — see
            // `Kit::key`.
            key: if keyed {
                vec![0.0; frames * CHANNELS].into_boxed_slice()
            } else {
                Box::default()
            },
            player: vec![0.0_f32; frames * CHANNELS].into_boxed_slice(),
            delay: vec![0.0_f32; frames].into_boxed_slice(),
            // ⚠ One block of a busy pattern is a handful of events; this is
            // what a drain can take at once, and the rest waits for the next
            // span rather than being dropped.
            notes: vec![crate::notes::NoteEvent::all_off(0); MAX_BLOCK_NOTES],
            // ⛔⛔ **`wavelyne_dsp`'s 256, NOT this module's 64 — AND THE WRONG
            // ONE PANICKED THE AUDIO THREAD.** See `Kit::timed`.
            timed: vec![timed; wavelyne_dsp::device::MAX_BLOCK_NOTES],
            pair: vec![timed; wavelyne_dsp::device::MAX_BLOCK_NOTES * 2],
            emitted: Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES),
            // ⚠ One block's worth. A chord larger than this waits for the next
            // block rather than being lost — `LiveNotes::drain` says so.
            live: vec![
                crate::midi::Message::NoteOff {
                    note: 0,
                    velocity: 0
                };
                MAX_BLOCK_NOTES
            ],
        }
    }
}

/// ⛔ **The streams a plan shares with the threads that fill them**, and with
/// its lanes — TASK-384A gathered them into one place, so a lane is handed the
/// same five `Arc`s as the plan, once, when they are attached.
#[derive(Debug, Default, Clone)]
pub(crate) struct Banks {
    /// The clip streams [`NodeKind::Player`] drains.
    ///
    /// ⛔ **Held by `Arc` because it OUTLIVES the plan.** A fader move rebuilds
    /// the plan, and throwing the read-ahead away with it would make every
    /// gesture in the mixer a dropout. ⚠ The audio thread never drops a plan —
    /// `schedule` hands the old one back to the scheduler — so the `Arc`'s
    /// release never happens in the callback.
    players: Option<std::sync::Arc<crate::player::PlayerBank>>,
    /// ⛔ The note streams [`NodeKind::Instrument`] drains — TASK-053A's other
    /// half. ⚠ A plan with none drains nothing, which is what a session whose
    /// worker has not started should do.
    notes: Option<std::sync::Arc<crate::notes::NoteBank>>,
    /// ⛔⛔ **NOTES PLAYED BY HAND**, or `None` before anything can send one.
    ///
    /// ▶ **This is what lets Wavelyne sound a note at all.** The virtual keyboard
    /// and a hardware MIDI port both push into it — see [`crate::live`] for why
    /// it is one queue rather than two. ⚠ Drained **whether or not the transport
    /// is rolling**, which is the whole difference between it and
    /// [`Self::notes`]: pressing a key is how a producer auditions a sound
    /// before they record anything.
    live: Option<std::sync::Arc<crate::live::LiveNotes>>,
    /// ⛔⛔ **WHERE AN ARMED TRACK'S NOTES GO ON THEIR WAY TO A CLIP** —
    /// TASK-089.
    ///
    /// ⚠ **`None` for every plan built by a bounce, a test, or an application
    /// with nothing armed.** ⛔ Held by `Arc` because it OUTLIVES the plan: a
    /// fader moved mid-take rebuilds the plan, and a capture thrown away with it
    /// would lose the take up to that point.
    capture: Option<std::sync::Arc<crate::capture::NoteCapture>>,
    /// ⛔⛔ **WHAT IS AHEAD OF THE PLAYHEAD**, or `None` before the worker has
    /// built one.
    ///
    /// ▶ **Phase 7's headline advantage, finally connected.** `Context` was
    /// built with `..Context::default()` here, so every device that reads
    /// `Lookahead` read all-`None` for ever and the three that exist to read it
    /// were an ordinary compressor, gate and delay. See
    /// [`crate::arrangement`].
    ///
    /// ⚠ **`Arc`, like [`Self::players`] and [`Self::notes`]**, and for the
    /// same reason: it outlives the plan, so a fader move does not throw the
    /// arrangement away — and the audio thread never drops one.
    arrangement: Option<crate::arrangement::SharedArrangement>,
}

/// An immutable plan, plus the scratch it needs. ⛔ Owned by one thread at a time.
///
/// ⚠ `process` takes `&mut self` and that is not a smell: the audio thread
/// genuinely owns this while it is rendering, because [`crate::schedule`] hands
/// ownership over rather than sharing a reference. Interior mutability would be
/// the workaround for a design that shared it, and sharing it is what forces the
/// allocation this whole module is arranged to avoid.
#[derive(Debug)]
pub struct RenderPlan {
    steps: Box<[Step]>,
    buffer_count: usize,
    max_frames: usize,
    scratch: Box<[f32]>,
    /// ⛔⛔ **WHAT THE CALLING THREAD RUNS, IN ORDER** — TASK-384A: every node
    /// of no lane, and an import where each node a lane hands outward stood.
    /// ⚠ Numbered into [`Self::scratch`] by its own scan.
    trunk: Box<[Work]>,
    /// ⛔⛔ **THE LANES** — TASK-384A, see the module header. ⚠ `None` only
    /// while a lane is on a worker, inside [`Self::process`]: between blocks
    /// every one is home.
    lanes: Box<[Option<Box<Lane>>]>,
    /// ⛔ TASK-424: **how many lanes each lane imports from** — the lanes that
    /// must be home before it can go.
    lane_waits: Box<[u32]>,
    /// ⛔ TASK-424: **the lanes that import from each lane**, released as it
    /// comes home.
    lane_dependents: Box<[Box<[u32]>]>,
    /// ⛔ TASK-424: this block's count of lanes each lane still waits for —
    /// set from [`Self::lane_waits`] at the top of every block.
    lane_pending: Box<[u32]>,
    /// ⛔ **Where a lane renders when it renders here** — the one-thread path,
    /// and the calling thread helping the pool. As many buffers as the widest
    /// lane uses.
    lane_scratch: Box<[f32]>,
    /// ⛔ **The working memory every step borrows** — see [`Kit`]. The trunk's
    /// and, one at a time, an inline lane's.
    kit: Kit,
    /// ⛔ **The shared streams** — see [`Banks`].
    banks: Banks,
    /// ⛔⛔ **THE THREADS THIS PLAN'S LANES RENDER ON**, or `None` to render them
    /// here — TASK-384A, see [`Self::set_pool`].
    pool: Option<Arc<crate::pool::RenderPool>>,
    /// ⛔ **What the lanes cost last block, PER FRAME**, in nanoseconds,
    /// together — the weight `PoolOptions::engage` is held against. ⚠ Handed
    /// on at a swap, so a heavy session's rebuilt plan does not render its
    /// first block here.
    ///
    /// ⛔⛔ **Per frame, not per block** — R3-4, the M3 review of 2026-10-31.
    /// ▶ It was the last block's total, held against a share of THIS block;
    /// a loop wrap splits a callback into two spans anywhere, so a one-frame
    /// span's lanes cost next to nothing and the long span after it read as
    /// light — one thread, late, in a session that needs the pool, at about a
    /// third of a loop's wraps. A span is weighed by what its frames cost.
    lane_ns_per_frame: f64,
    /// ⛔ **Is the transport rolling?** A player renders silence when it is not.
    ///
    /// ⛔ **Without this the clips played with the transport STOPPED.** The node
    /// drained its ring every block whatever the transport was doing, so a
    /// session sat there playing itself at full speed while the playhead did not
    /// move — and the read-ahead ran on, so pressing Play then started from an
    /// arbitrary point. Found by the Phase Gate review.
    ///
    /// ⚠ **Silence, not a skipped pop.** Draining the ring while stopped would
    /// throw away the read-ahead the worker built at this position, and Play
    /// would begin with a dropout.
    rolling: bool,
    /// ⛔⛔ **EVERY INSTRUMENT HEARS ALL-NOTES-OFF AT FRAME 0 OF THIS SPAN** —
    /// CRPA4.
    ///
    /// ▶ Set on the rolling → stopped edge and on a jump while rolling (a
    /// locate, a loop wrap). Nothing sent an all-off on either, so a note that
    /// was sounding when the transport stopped or the playhead moved had no *off*
    /// coming — and with instruments now surviving a rebuild (ST1), it would
    /// have sounded for ever. ⚠ Cleared at the end of every `process`.
    stop_notes: bool,
    /// ⛔⛔ **EVERY NOTE RING RELEASES WHAT IT HAS DOWN, BY PITCH, AT FRAME 0
    /// OF THIS SPAN** — R1 (review item 8).
    ///
    /// ▶ Set on a loop wrap and on a jump while rolling, which used to set
    /// `stop_notes`: an all-off on those cut every key the producer was holding
    /// by hand, on every wrap of a loop. Only what the ARRANGEMENT started lost
    /// its off, so only that is released — see `notes::NoteRing::release`.
    /// ⚠ Cleared at the end of every `process`.
    release_notes: bool,
    /// ⛔ **Which pass of the loop this span is in** — R1 (review item 1), set
    /// per span by the engine from `transport::Span::lap`. The note rings
    /// drain only this pass's events. ⚠ Zero for a plan nobody tells, which is
    /// what the worker stamps when it has not followed a transport.
    lap: u64,
    /// ⛔ **This span ends where a loop wraps** — see `set_span`. The note
    /// ring is drained up to, but not including, the loop's end: what starts
    /// there belongs to the pass that is not happening, and what ends there is
    /// released by the wrap.
    span_wraps: bool,
    /// ⛔ **Each strip's rack slot and its meter slot** — TASK-423. See
    /// [`GraphBuilder::add_strip`].
    strip_meters: Box<[(u32, u32)]>,
    /// ⛔ The automation curves, indexed by `NodeKind::Gain::automation`.
    ///
    /// ⚠ Shared with every lane — read-only, and a kilobyte a curve.
    curves: Arc<[crate::automation::Curve]>,
    /// ⛔ The delay lines, indexed by `NodeKind::Delay::line` — TASK-072.
    ///
    /// ⚠ Allocated here, once, at build. A plan that had to make one on the
    /// audio thread would allocate at exactly the moment a producer added the
    /// plugin whose latency asked for it.
    delays: Box<[crate::pdc::DelayLine]>,
    /// ⛔ **What each delay NODE delays**, one key per node — R1 (review item
    /// 4). See `GraphBuilder::line_key` and [`RenderPlan::take_over`].
    delay_keys: Box<[u64]>,
    /// ⛔ **Which delay NODES are stand-ins**, one per node — TASK-368B. See
    /// [`GraphBuilder::add_standin`]. ⚠ Read by the two gates' accessors and
    /// nothing on the audio thread: a stand-in delays exactly as a line does.
    standins: Box<[bool]>,
    /// ⛔⛔ **HOW LATE THIS PLAN'S OUTPUT IS**, in frames — the latency that
    /// reaches the master after every sum has been levelled (TASK-072).
    ///
    /// ▶ Review item 10, 2026-09-25: an offline render wrote what came out, so
    /// with a look-ahead limiter on a track every export started that late and
    /// lost as much off its end. ⚠ Set by `Mixer::to_graph_carrying`, the one
    /// place the levelling happens; `0` for a plan built any other way.
    output_latency: u32,
    /// ⛔ Where this block starts on the timeline, in subticks — TASK-058.
    span_from: u64,
    /// Where it ends. ⚠ Equal to `span_from` when the transport is stopped.
    span_to: u64,
    /// ⛔ **The note devices, flat** — and after each instrument's, the effects it hands its
    /// notes to. See `NodeKind::Instrument::note_chain` and `NodeKind::Instrument::listeners`.
    note_chain: Box<[u32]>,
    /// ⛔ How many notes a note chain has had to drop for want of room, ever.
    ///
    /// ⚠ Counted rather than hidden, exactly as an underrun is: an arpeggiator
    /// that quietly loses a chord is a defect a producer finds a week later.
    note_overflows: std::sync::atomic::AtomicU64,
    /// ⛔⛔ **THE NOTE BUSES — one track's plugin output, for another to
    /// play.** TASK-088C.
    ///
    /// ▶ **The consumer a four-stage pipeline was missing.** A note-emitting
    /// plugin's output was drained, encoded, sent across the pipe and decoded,
    /// and then dropped, because there was nowhere in the engine for it to go.
    /// This is that somewhere.
    ///
    /// ⚠ **Flat**, `MAX_BLOCK_NOTES` per bus, one allocation. ⛔ **One bus per
    /// channel somebody actually READS**, never one per channel: the mixer is
    /// deliberately unbounded and in nearly every session this is empty.
    note_bus: Vec<wavelyne_dsp::device::TimedNote>,
    /// How much of each bus is filled this block. ⛔ Zeroed at the top of every
    /// [`Self::process`], so a route that stopped feeding goes quiet rather than
    /// repeating its last block for ever.
    note_bus_len: Vec<usize>,
    /// ⛔⛔ **HOW LATE THIS BLOCK'S NOTES ON EACH BUS ARE** — TASK-361, one per
    /// bus, written by the source beside its notes. See [`BusLate`].
    note_bus_late: Vec<BusLate>,
    /// ⛔ **The loop region in ticks**, or `None` when looping is off.
    loop_span: Option<(u64, u64)>,
    /// ⛔ **The meter at the playhead**, numerator over denominator.
    time_sig: (u16, u16),
    /// ⛔ **The playhead in seconds**, off the tempo map.
    seconds: f64,
    /// ⛔ **The loop in seconds**, off the same map as `loop_span` is off ticks.
    loop_seconds: Option<(f64, f64)>,
    /// ⛔ **Is the transport WRITING?** — TASK-089.
    ///
    /// ⚠ **Separate from `rolling`**, because a producer auditions with the
    /// transport rolling far more often than they record. Capturing while merely
    /// rolling would fill the ring with notes belonging to no take.
    writing: bool,
    /// ⛔⛔ **WHAT EVERY TRACK IS SOUNDING, THIS SPAN** — see [`SpanAhead`].
    ///
    /// ⛔ TASK-384A: **an `Arc` so a lane can read it on another thread.** Each
    /// lane is handed a clone for the block and gives it back with itself, so
    /// when the next span fills it the plan holds the only one again —
    /// `Arc::get_mut`, no lock and no copy.
    span_ahead: Arc<SpanAhead>,
    /// ⛔ **Whether any node in this plan is handed a device `Context`** — a
    /// [`NodeKind::Device`] or a [`NodeKind::Instrument`]. Fixed at build,
    /// because the steps are.
    ///
    /// ⚠ **Nothing else reads [`Self::span_ahead`]**, so a plan with neither —
    /// a session of audio tracks and faders, which is most of them — skips the
    /// per-span fill rather than answering four questions per track that no
    /// device will ever ask.
    reads_ahead: bool,

    /// ⛔ The stock devices [`NodeKind::Device`] runs — Phase 7.
    rack: crate::rack::DeviceRack,
    /// ⛔ **What the devices are told about the session.**
    ///
    /// ⚠ The rate is fixed for the plan's life — a rate change reopens the
    /// stream and rebuilds — but the tempo is not, so it is set per block by
    /// whoever sets the span. A device that cached a tempo would be the second
    /// opinion `Wavelyne Delay`'s sync control exists to avoid.
    sample_rate: f64,
    /// The session tempo at the start of this block.
    tempo_bpm: f64,
    /// ⛔⛔ **WHERE THE PRODUCER HAS THE AUDIO ↔ MIDI SLIDER** — TASK-393B, or
    /// `None`: every plan but the live stream's, which plays every side at
    /// unity. See [`Self::set_balance`].
    balance: Option<Arc<crate::balance::Balance>>,
    /// ⛔ **Where each side's multiplier stands**, `[audio, midi]`, gliding
    /// toward the slider a block at a time. ⚠ Handed on at a swap
    /// ([`crate::schedule::Handover::take_over`]), so a rebuild mid-glide goes
    /// on from where it was rather than jumping.
    balance_now: [f32; 2],
    /// ⛔⛔ **THE LISTENING CORRECTION** — TASK-868 (a headphone's curve on
    /// what the producer hears), or `None`: every plan but the live stream's.
    /// See [`Self::set_correction`].
    correction: Option<crate::correction::Correction>,
    /// ⛔⛔ **WHETHER THE DEVICES ARE TIMED THIS BLOCK** — TASK-638, set per
    /// block by the engine from `Controls::profiling`. See [`crate::profile`].
    profiling: bool,
    /// ⛔ TASK-638: **the plan's per-node times**, one word per node, sized at
    /// build and shared with every lane.
    times: Arc<crate::profile::StepTimes>,
    /// ⛔ TASK-638: what each timed node is — its channel and its device's
    /// name. ⚠ Read by the reader only, never the audio thread.
    timed: Arc<[crate::profile::Timed]>,
    /// ⛔ TASK-638: what the mixer that built this plan calls each channel,
    /// by its place — see [`Self::set_channel_names`].
    channel_names: Arc<[String]>,
}

impl RenderPlan {
    /// The steps, in the order they run.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// How many scratch buffers it allocated.
    #[must_use]
    pub fn buffer_count(&self) -> usize {
        self.buffer_count
    }

    /// The largest block it can render without clamping.
    #[must_use]
    pub fn max_frames(&self) -> usize {
        self.max_frames
    }

    /// Gives the plan the streams its [`NodeKind::Player`] nodes drain.
    ///
    /// ⛔ Off the audio thread, before the plan is published. A plan with no
    /// bank renders its players as silence, which is the honest answer for a
    /// session whose worker has not started.
    pub fn set_players(&mut self, players: std::sync::Arc<crate::player::PlayerBank>) {
        self.banks.players = Some(players);
        self.share_banks();
    }

    /// ⛔ **Gives the plan the note streams its [`NodeKind::Instrument`] nodes
    /// drain** — TASK-053A's other half.
    ///
    /// ⚠ Shared and outliving the plan, exactly as the players are: a fader
    /// move rebuilds the plan, and a note that is sounding must not be
    /// forgotten by the rebuild.
    pub fn set_notes(&mut self, notes: std::sync::Arc<crate::notes::NoteBank>) {
        self.banks.notes = Some(notes);
        self.share_banks();
    }

    /// ⛔ **Every lane gets the plan's streams** — TASK-384A. Off the audio
    /// thread, from each setter: five `Arc` clones a lane, once, rather than a
    /// count moved up and down every block.
    fn share_banks(&mut self) {
        for lane in self.lanes.iter_mut().flatten() {
            lane.banks = self.banks.clone();
        }
    }

    /// ⛔⛔ **GIVES THE PLAN THE NOTES A PRODUCER IS PLAYING BY HAND.**
    ///
    /// ▶ Without a call to this, `Wavelyne` cannot sound a note from the virtual
    /// keyboard or from a MIDI port — which is exactly what shipped, because
    /// `wavelyne_audio::midi` had no caller anywhere in the product.
    ///
    /// ⚠ Shared and outliving the plan, exactly as the players, the notes and
    /// the arrangement are: a fader move rebuilds the plan, and a key that is
    /// down must not be forgotten by the rebuild.
    pub fn set_live(&mut self, live: std::sync::Arc<crate::live::LiveNotes>) {
        self.banks.live = Some(live);
        self.share_banks();
    }

    /// ⛔⛔ **GIVES THE PLAN WHAT IS AHEAD OF THE PLAYHEAD** — the other half of
    /// Phase 7's structural advantage.
    ///
    /// ▶ Without a call to this, `Context::lookahead` is `Lookahead::default()`
    /// and `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay` are ordinary devices with a dead
    /// control. `tests/the_lookahead_reaches_a_device.rs` drives the built plan
    /// rather than a hand-made `Context`, because every gate that hand-made one
    /// was green while this was never called.
    ///
    /// ⚠ Shared and outliving the plan, exactly as the players and the notes
    /// are: an arrangement edit rebuilds the index, a fader move does not.
    pub fn set_arrangement(&mut self, arrangement: crate::arrangement::SharedArrangement) {
        // ⛔ **Sized HERE, off the audio thread.** `fill_span` only writes;
        // growing the buffer in the render callback would be an allocation on
        // the audio thread, which is the rule this crate breaks first.
        let tracks = arrangement.tracks_len();
        let empty = wavelyne_dsp::device::PitchSet::new();
        // ⚠ Every lane is home off the audio thread, so the plan holds the
        // only `Arc` — see `RenderPlan::span_ahead`. ⛔ S3-2: loud in a debug
        // build if one is still out (see `home`).
        let span = Arc::get_mut(&mut self.span_ahead);
        debug_assert!(
            span.is_some(),
            "the span table is still shared off the audio thread — a lane never came home"
        );
        if let Some(span) = span {
            span.sounding.resize(tracks, empty);
            span.soon.resize(tracks, empty);
            span.ahead.resize(tracks, empty);
            span.pulse
                .resize(tracks, wavelyne_dsp::device::TrackPulse::default());
        }
        self.banks.arrangement = Some(arrangement);
        self.share_banks();
    }

    /// ⛔ **Tell the devices what rate they are running at.**
    ///
    /// ⚠ Called by the engine when the stream opens. A plan that was never told
    /// runs its devices at 48 kHz, which is right on most machines and wrong on
    /// the rest — so `engine` calls it rather than leaving the default to be
    /// right by luck.
    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
    }

    /// The rate the devices are being told.
    #[must_use]
    pub const fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// ⛔ **Tell the devices the session's tempo**, so a synced delay follows
    /// it rather than a number somebody typed twice.
    pub fn set_tempo(&mut self, tempo_bpm: f64) {
        self.tempo_bpm = tempo_bpm;
    }

    /// ⛔⛔ **GIVES THE PLAN THE AUDIO ↔ MIDI SLIDER** — TASK-393B. Off the
    /// audio thread, by the live publish alone, beside the streams.
    ///
    /// ⚠ Shared and outliving the plan, as the streams are: the seam moves it
    /// and the next block hears it, with no rebuild. ⛔ **An export never calls
    /// this**, so a bounce, a stem or a freeze plays every side at unity — the
    /// slider is a listening aid (see [`crate::balance`]).
    pub fn set_balance(&mut self, balance: Arc<crate::balance::Balance>) {
        self.balance = Some(balance);
    }

    /// ⛔⛔ **GIVES THE PLAN THE LISTENING CORRECTION** — TASK-868. Off the audio
    /// thread, by the live publish alone, beside the balance.
    ///
    /// ⚠ The correction is built by the caller, off the thread, for this plan
    /// ([`crate::correction::Correction::build`]); at the swap it takes over the
    /// one the plan before was playing. ⛔ **An export never calls this**, so a
    /// bounce, a stem or a freeze is the mix and never what it was being
    /// listened to with (see [`crate::correction`]).
    pub fn set_correction(&mut self, correction: Option<crate::correction::Correction>) {
        self.correction = correction;
    }

    /// Whether a listening correction is attached — for the tests that hold
    /// *an export never has one*.
    #[must_use]
    pub const fn has_correction(&self) -> bool {
        self.correction.is_some()
    }

    /// What is in the rack, in slot order. ⚠ For a gate, not the audio thread.
    #[must_use]
    pub fn device_type_ids(&self) -> Vec<&'static str> {
        self.rack.type_ids()
    }

    /// ⛔⛔ **Whether this plan runs a device the engine could not have built.**
    ///
    /// ⚠ **For the gate, and it is a structural claim on purpose.**
    /// `a_hosted_plugin_is_audible.rs` asserts the *sound* changes; this says
    /// the change came through a hosted plugin rather than through something
    /// that happened to produce the same numbers.
    #[must_use]
    pub fn has_foreign_device(&self) -> bool {
        (0..self.rack.len()).any(|slot| self.rack.is_foreign(slot))
    }

    /// ⛔ **How many instrument nodes are capturing** — TASK-089.
    ///
    /// ⚠ **For the gate, and the claim is exactly one.** `arm_gesture` disarms
    /// every other track so a producer cannot arm two — but a `.wavelyne` file is
    /// untrusted input and can carry it, and every armed node pushing into the
    /// one `NoteCapture` merges two performances into one clip on the wrong
    /// track.
    #[must_use]
    pub fn capturing_nodes(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| matches!(step.kind, NodeKind::Instrument { capture: true, .. }))
            .count()
    }

    /// ⛔ **How many note buses this plan carries** — TASK-088C.
    ///
    /// ⚠ **For the gate**, and the claim it makes is about cost: a bus is
    /// `MAX_BLOCK_NOTES` notes, so a session nobody has routed must carry none.
    #[must_use]
    pub fn note_bus_count(&self) -> usize {
        self.note_bus_len.len()
    }

    /// ⛔ **How late this plan's output is behind its timeline**, in frames —
    /// the latency arriving at the master once every sum is levelled. ⚠ Not
    /// [`Self::total_delay_frames`], which sums the lines that DO the levelling.
    /// An offline render renders this much extra and drops it from the front.
    #[must_use]
    pub const fn output_latency(&self) -> u32 {
        self.output_latency
    }

    /// ⛔ **Says how late this plan's output is** — see
    /// [`Self::output_latency`]. Off the audio thread, by whoever levelled it.
    pub fn set_output_latency(&mut self, frames: u32) {
        self.output_latency = frames;
    }

    /// ⛔ **The total delay this plan compensates with**, in frames.
    ///
    /// ⚠ The sum of every `Delay` line rather than the count: a missing plugin
    /// and a present one must produce the same *amount* of compensation, and a
    /// count would be equal while the alignment silently changed.
    ///
    /// ⛔ **Compensation only — never a stand-in** (TASK-368B). A missing
    /// plugin's own delay, played by [`GraphBuilder::add_standin`], is the
    /// plugin's and not the levelling's: it is what the plugin would have done
    /// to its track, and it is why the levelling CAN be the same either way.
    /// See [`Self::standin_delay_frames`].
    #[must_use]
    pub fn total_delay_frames(&self) -> u64 {
        self.lines()
            .filter(|&(_, standin)| !standin)
            .map(|(frames, _)| u64::from(frames) * CHANNELS as u64)
            .sum()
    }

    /// ⛔ **How long each compensation node delays**, one per `Delay` node (a
    /// node's lanes all delay by the same amount). ⚠ For a gate that has to
    /// know the amounts, not their sum — a line compensating twice what a
    /// device declared adds up to the same total as two lines compensating it
    /// once. ⚠ Stand-ins are not compensation and are not listed.
    pub fn delay_lines(&self) -> impl Iterator<Item = u32> + '_ {
        self.lines()
            .filter(|&(_, standin)| !standin)
            .map(|(frames, _)| frames)
    }

    /// ⛔⛔ **HOW LONG EACH STAND-IN DELAYS** — TASK-368B: one per latency the
    /// plan COUNTS for something it does not run (a missing plugin, a
    /// switched-off device), in the order they were placed.
    ///
    /// ⚠ For a gate that has to see the delay a missing plugin's track really
    /// gets — the number the defect hid, because the compensation around it
    /// was all there. See [`GraphBuilder::add_standin`].
    pub fn standin_delay_frames(&self) -> impl Iterator<Item = u32> + '_ {
        self.lines()
            .filter(|&(_, standin)| standin)
            .map(|(frames, _)| frames)
    }

    /// Every `Delay` node's length, and whether it is a stand-in.
    fn lines(&self) -> impl Iterator<Item = (u32, bool)> + '_ {
        self.delays
            .iter()
            .step_by(CHANNELS)
            .map(crate::pdc::DelayLine::delay_frames)
            .zip(self.standins.iter().copied())
    }

    /// ⛔ **How many times a note chain has run out of room**, ever.
    ///
    /// ⚠ **Never smoothed and never hidden**, exactly as an underrun is not:
    /// an arpeggiator that quietly loses a chord is a defect a producer finds a
    /// week later and cannot describe. A number that only appears when it is
    /// bad is one nobody trusts when it is zero.
    #[must_use]
    pub fn note_overflows(&self) -> u64 {
        self.note_overflows
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// ⛔⛔ **HAND THE PLAN SOMEWHERE TO KEEP AN ARMED TRACK'S NOTES** —
    /// TASK-089. Off the audio thread.
    pub fn set_capture(&mut self, capture: std::sync::Arc<crate::capture::NoteCapture>) {
        self.banks.capture = Some(capture);
        self.share_banks();
    }

    /// ⛔ **Which pass of the loop the span about to render is in** — R1
    /// (review item 1). Set per span beside [`Self::set_span`], from
    /// `transport::Span::lap`.
    pub fn set_lap(&mut self, lap: u64) {
        self.lap = lap;
    }

    /// ⛔ **Is the transport writing?** — TASK-089, and the gate on capture.
    ///
    /// ⚠ Set per block beside [`Self::set_rolling`], from
    /// `Transport::state().is_writing()`, so the two cannot drift.
    pub fn set_writing(&mut self, writing: bool) {
        self.writing = writing;
    }

    /// Tells the plan whether the transport is rolling.
    ///
    /// ⛔ **Set every block, from the transport the callback is holding** — see
    /// `engine::render_block`. A plan that was never told renders its players as
    /// silence, which is the safe direction: a session that will not play is a
    /// bug somebody reports, and one that plays when it should be stopped is a
    /// producer wondering what they are hearing.
    ///
    /// ⚠ **Rolling is not RECORDING** — see [`Self::set_writing`].
    ///
    /// ⛔ **The rolling → stopped edge silences every instrument** — CRPA4. See
    /// `stop_notes`. ⚠ Judged against the plan that was playing, which a new
    /// plan inherits at the swap — see the `Handover` impl — so a rebuild on the
    /// very block Stop is pressed does not lose the edge.
    pub fn set_rolling(&mut self, rolling: bool) {
        if self.rolling && !rolling {
            self.stop_notes = true;
        }
        self.rolling = rolling;
    }

    /// ⛔⛔ **WHETHER THIS BLOCK'S DEVICES ARE TIMED** — TASK-638. ⛔ The
    /// audio thread, once a block, from `Controls::profiling` — a store, nothing
    /// else. See [`crate::profile`].
    pub fn set_profiling(&mut self, on: bool) {
        self.profiling = on;
    }

    /// ⛔ **What the mixer calls each channel**, by its place in its list —
    /// TASK-638, for the detail's heaviest tracks. Off the audio thread, by the
    /// mixer that built the plan.
    pub fn set_channel_names(&mut self, names: Vec<String>) {
        self.channel_names = Arc::from(names);
    }

    /// ⛔⛔ **THIS PLAN'S TIMING, FOR WHOEVER PUBLISHES IT** — TASK-638. Off the
    /// audio thread, before the plan is handed over: its words, what each timed
    /// node is, its channels' names and its output's latency. See
    /// [`crate::profile::Profile`].
    #[must_use]
    pub fn profile(&self) -> crate::profile::Profile {
        crate::profile::Profile::new(
            Arc::clone(&self.times),
            Arc::clone(&self.timed),
            Arc::clone(&self.channel_names),
            self.output_latency,
        )
    }

    /// ⛔ **The loop region, in TICKS** — `None` when looping is switched off.
    ///
    /// ⚠ Pushed in per block beside [`Self::set_rolling`], from the transport
    /// the callback is holding, so the two cannot drift.
    /// ⚠ **Both units in ONE call, so they cannot drift.** The ticks and the
    /// seconds describe the same loop; two setters would let a caller update one
    /// and forget the other, which is how `position_seconds` came to be a block
    /// behind `playhead_ticks`.
    pub fn set_loop_span(&mut self, ticks: Option<(u64, u64)>, seconds: Option<(f64, f64)>) {
        self.loop_span = ticks;
        self.loop_seconds = seconds;
    }

    /// ⛔ **The meter at the playhead.** Set per block for the same reason: a
    /// session can change meter mid-song, and a plugin that bar-syncs has to be
    /// told which bar it is actually in.
    pub fn set_time_sig(&mut self, numerator: u16, denominator: u16) {
        self.time_sig = (numerator, denominator);
    }

    /// ⚠ **What the plan was last told the tempo is**, for a gate to read back.
    ///
    /// ⛔ Written because the setter was being handed the wrong UNIT and nothing
    /// could see it: `bpm_at` takes ticks and was given subticks, so every device
    /// was told the end of the tempo map from the first block. A value pushed in
    /// per block with no way to read it back is a value no gate can check.
    #[must_use]
    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    /// ⚠ **And the meter the devices were last told**, numerator over
    /// denominator — TASK-361, for the same reason: a hosted plugin is handed
    /// it every block, and a value with no way to read it back is a value no
    /// gate can check.
    #[must_use]
    pub const fn time_sig(&self) -> (u16, u16) {
        self.time_sig
    }

    /// ⚠ **And the playhead in seconds**, for the same reason — it has to
    /// describe the same moment as `playhead_ticks`, and a gate has to be able to
    /// ask both.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    /// ⛔ **The playhead in seconds**, computed by the transport's tempo map.
    ///
    /// ⚠ Pushed in rather than derived here, for the reason the whole group is:
    /// the plan has no tempo map, and a second one would be a second answer.
    pub fn set_seconds(&mut self, seconds: f64) {
        self.seconds = seconds;
    }

    /// ⛔⛔ **WHERE ONE SPAN IS, TOLD AT ONCE** — the span in subticks, and the
    /// tempo, the meter and the seconds at its start, all from ONE tick.
    ///
    /// ▶ The live engine and the offline bounce each wrote these four out, and
    /// they drifted: the engine set the meter per span (TASK-361, a loop wrap
    /// from a 7/8 bar back to a 4/4 one) while the bounce still set it once per
    /// block. ⛔ **Ticks, not subticks**: `bpm_at`, `seconds_at` and `at` all
    /// take ticks, and `bpm_at` handed `from` raw once told every device the
    /// end of the tempo map from the downbeat. ⚠ The audio thread: binary
    /// searches and stores, nothing else.
    pub fn place(&mut self, transport: &crate::transport::Transport, from: u64, to: u64) {
        self.set_span(from, to);
        let tick = from / crate::transport::SUBTICKS_PER_TICK;
        self.set_tempo(transport.tempo().bpm_at(tick));
        let signature = transport.signatures().at(tick);
        self.set_time_sig(
            u16::from(signature.numerator),
            u16::from(signature.denominator),
        );
        self.set_seconds(transport.tempo().seconds_at(tick));
    }

    /// ⛔ **Where this block sits on the timeline, in SUBTICKS** — TASK-058.
    ///
    /// ⛔ **Pushed in per block by the engine**, exactly as `set_rolling` is —
    /// the transport belongs to the audio thread and the plan does not. It is
    /// what makes an automation curve sample-accurate: without it the plan can
    /// only know *a* block, not *which* one, and a curve published for twenty
    /// milliseconds would be replayed from its start in every block it covers.
    ///
    /// ⚠ `from == to` is a stopped transport, and every sample of the block
    /// reads the same point of the curve — which is what a stopped transport
    /// should sound like.
    pub fn set_span(&mut self, from: u64, to: u64) {
        // ⛔ **A jump clears the compensation lines** — TASK-072. Without it, a
        // seek backwards plays the tail of wherever the playhead used to be
        // through every compensated track: the lines hold up to ten seconds of
        // audio from a part of the song the producer has left.
        //
        // ⚠ **A jump, not a step.** The ordinary case is `from == self.span_to`
        // — this block starting where the last one ended — and clearing then
        // would be clearing on every block, which is a delay line that delays
        // nothing.
        let jumped = from != self.span_to;
        // ⛔⛔ **A LOOP WRAP IS NOT A LOCATE** — R1. The span before it ended
        // at the loop's end (`span_wraps`), and this one starts back inside the
        // loop. ▶ The wrap cleared the compensation lines too, and the players
        // read straight across a wrap while a latent plugin carries its own tail
        // across it — so every track levelled against that plugin went silent
        // for the length of the compensation, at every repeat.
        let wrapped = jumped
            && self.span_wraps
            && self.loop_span.is_some_and(|(start, end)| {
                let per = crate::transport::SUBTICKS_PER_TICK;
                (start.saturating_mul(per)..end.saturating_mul(per)).contains(&from)
            });
        if !self.delays.is_empty() && jumped && !wrapped {
            for line in self.delays.iter_mut() {
                line.reset();
            }
        }
        // ⛔⛔ **A jump while rolling releases what the arrangement had
        // sounding** — CRPA4. A locate or a loop wrap leaves every note the
        // ARRANGEMENT started without its *off*: the events that carried it are
        // for a bar the playhead has left. ⚠ Only while rolling: a stopped
        // transport has already sent its all-off (see `set_rolling`), and a key
        // held on the keyboard while the producer drags a stopped playhead must
        // keep sounding.
        // ⛔ R1 (review item 8): RELEASED BY PITCH, not all-off. The all-off
        // also cut every key held by hand — a chord held while a loop cycled
        // was cut at every wrap. See `release_notes`.
        if jumped && self.rolling {
            self.release_notes = true;
        }
        self.span_from = from;
        // ⛔⛔ **A SPAN THAT WRAPS A LOOP ENDS AT THE LOOP'S END** — CRPA4.
        //
        // ▶ The engine hands the pre-wrap span the NEXT span's start as its
        // end, which is the loop's START — behind `from`. `to.max(from)` made
        // that a zero-width span, so every note-off between the playhead and
        // the loop's end was never drained: the notes stuck, and an automation
        // curve read one value across the whole span. ⚠ The loop region is set
        // per block before the spans (`set_loop_span`), so it is the loop this
        // span actually wrapped.
        self.span_wraps = to < from;
        self.span_to = if self.span_wraps {
            self.loop_span.map_or(from, |(_, end)| {
                end.saturating_mul(crate::transport::SUBTICKS_PER_TICK)
                    .max(from)
            })
        } else {
            to
        };

        // ⛔⛔ **WHAT EVERY TRACK IS SOUNDING, ONCE PER SPAN.**
        //
        // ▶ **Here rather than in `Stage::context`**, because that runs
        // once per device per channel and the answer is the same for all of
        // them — seventy-five binary searches for one result. ⚠ And here rather
        // than in `render`, because this is where the playhead is decided; a
        // fill that ran anywhere else would be answering about the previous
        // span, which is the class of bug that made `playhead_ticks` 65 536
        // times too large and went unnoticed for a phase.
        //
        // ⚠ Writes only — `span_ahead` was sized in `set_arrangement`.
        //
        // ⚠ **And only when something will read it** — see `reads_ahead`. A
        // plan with no device on it has no `Context` to hand the answer to.
        if !self.reads_ahead {
            return;
        }
        let Some(index) = &self.banks.arrangement else {
            return;
        };
        // ⚠ `get_mut` answers only while the plan holds the one `Arc`, which
        // it does between blocks: every lane gave its clone back with itself.
        // ⛔ S3-2: and a lane that could not has given it back before it was
        // lost (`home`) — so a clone still out here is a bug, loud in a debug
        // build rather than a sounding table that silently stops moving.
        let span = Arc::get_mut(&mut self.span_ahead);
        debug_assert!(
            span.is_some(),
            "the span table is still shared between blocks — a lane never came home"
        );
        if let Some(span) = span {
            let playhead = self.span_from / crate::transport::SUBTICKS_PER_TICK;
            // ⚠ A beat is `PPQ` ticks by definition — the same constant
            // `Context::ppq` hands the devices, so nothing derives it twice.
            let beat = u64::from(crate::transport::PPQ);
            index.fill_span(
                playhead,
                beat,
                &mut span.sounding,
                &mut span.soon,
                &mut span.ahead,
                &mut span.pulse,
            );
        }
    }

    /// Renders one block. ⛔ **The audio thread. Allocates nothing.**
    ///
    /// `input` and `output` are interleaved device blocks. Returns how many
    /// frames were actually rendered, which is `frames` clamped to what the plan
    /// was built for.
    ///
    /// ⚠ **It returns the clamp rather than hiding it.** A callback arriving
    /// with a bigger block than the plan expects means the device changed shape
    /// under us; rendering part of it and saying so lets TASK-035's handler
    /// rebuild, where silently rendering a short block would be a glitch nobody
    /// could trace.
    /// ⛔ **`taps` is REQUIRED, not an `Option` and not defaulted** — TASK-123.
    ///
    /// ⚠ The radar's samples leave the audio thread here and nowhere else, and
    /// making this a parameter every caller must name is the type-system guard
    /// that keeps it that way: a new render path cannot forget the tap, because
    /// it will not compile. ⛔ An `Option` with a `None` default would have made
    /// forgetting free, and *"a mechanism nobody calls"* is this project's most
    /// recorded defect. ⛔ Pass `&Taps::none()` where there is genuinely
    /// nothing to watch — a bounce, a freeze, a test — which allocates nothing
    /// and costs one relaxed atomic load. ⚠ **NOT `Taps::default()`**, which
    /// routes through `Taps::new()` and allocates the whole 1 MiB bank; this
    /// sentence said `default()` until `/simplify` caught it, and every real
    /// call site had correctly ignored the advice.
    ///
    /// ⛔⛔ **AND IT RENDERS THE LANES ACROSS CORES** — TASK-384A, see the
    /// module header: lent, sent, helped with, imported, home again before it
    /// returns. With no pool ([`Self::set_pool`]) every lane renders here, in
    /// order — the one-thread path. ⚠ The only waiting it adds is for a lane
    /// still on a worker, and only where the trunk imports it.
    pub fn process(
        &mut self,
        input: &[f32],
        input_channels: u16,
        output: &mut [f32],
        output_channels: u16,
        frames: usize,
        meters: &crate::meter::Meters,
        taps: &crate::taps::Taps,
    ) -> usize {
        let frames = frames.min(self.max_frames).min(if output_channels == 0 {
            0
        } else {
            output.len() / output_channels as usize
        });
        if frames == 0 {
            return 0;
        }

        // ⛔ **The note buses start empty every block** — TASK-088C. A bus that
        // kept last block's notes would make a route that stopped feeding
        // repeat its final chord for ever, which is the stuck-note failure
        // `NoteMessage::AllOff` exists to prevent, arriving by another door.
        //
        // ⚠ Lengths only; the notes themselves are overwritten in place, so
        // this is a memset of one `usize` per bus and usually of nothing.
        self.note_bus_len.fill(0);

        // ⛔⛔ TASK-393B: **the Audio ↔ MIDI glide for this block** — each side
        // moved toward the slider by at most a block's share of the glide.
        // ⚠ One atomic load and a few multiplies; nothing allocated. A plan
        // with no balance keeps both at full and costs nothing.
        let balance = match self.balance.as_deref() {
            Some(balance) => crate::balance::glide(
                &mut self.balance_now,
                crate::balance::gains(balance.get()),
                frames,
                self.sample_rate,
            ),
            None => crate::balance::UNITY,
        };
        let mut moment = self.moment();
        moment.balance = balance;
        // ⛔ TASK-414: the shown faces, for this block and every lane in it.
        moment.faces = taps.faces();
        let Self {
            trunk,
            lanes,
            lane_waits,
            lane_dependents,
            lane_pending,
            scratch,
            lane_scratch,
            kit,
            rack,
            delays,
            curves,
            note_chain,
            banks,
            span_ahead,
            note_bus,
            note_bus_len,
            note_bus_late,
            note_overflows,
            pool,
            max_frames,
            lane_ns_per_frame,
            strip_meters,
            times,
            ..
        } = self;
        let cap = *max_frames;
        // ⛔⛔ TASK-384A: **the pool, if this plan has one, the block is heavy
        // enough to wake it, and nobody else is dispatching to it.** ⚠ Light —
        // this block's frames, at what the lanes cost a frame last time, come
        // to less than `PoolOptions::engage` of it — and they render here and
        // nobody wakes: a stopped transport keeps no worker spinning. A second
        // renderer on the same pool (a bounce beside the live stream) renders
        // its lanes here too. Slower or not, the same bits. ⛔ R3-4: per
        // frame, so a loop wrap's short span cannot make the next one light.
        #[allow(clippy::cast_precision_loss)]
        let block_ns = frames as f64 / moment.sample_rate.max(1.0) * 1e9;
        let pool = pool.as_deref().filter(|pool| {
            if lanes.is_empty() {
                return false;
            }
            #[allow(clippy::cast_precision_loss)]
            let heavy = *lane_ns_per_frame * frames as f64 >= pool.engage() * block_ns;
            if !heavy {
                pool.note_here();
            }
            heavy && pool.claim()
        });

        // ── The lanes go out ─────────────────────────────────────────────
        // ⛔ Each borrows its devices and lines from the plan and is stamped
        // with this block — then onto the pool's queue, or rendered here.
        let flush = crate::denormal::flushing();
        for lane in lanes.iter_mut().flatten() {
            lane.trade(rack, delays);
            lane.moment = moment;
            lane.frames = frames;
            lane.flush = flush;
            lane.span = Some(Arc::clone(span_ahead));
            lane.rendered = false;
        }
        // ⛔ TASK-424: each lane waits for the lanes it imports from.
        lane_pending.copy_from_slice(&lane_waits[..]);
        let mut away = 0_usize;
        // ⛔⛔ **EVERYTHING BETWEEN THE CLAIM AND THE LANES COMING HOME RUNS
        // CAUGHT** — S3-1, the M3 review of 2026-10-31.
        //
        // ▶ A panic on this thread — a lane it rendered, or the trunk — unwound
        // straight out of here with the pool still claimed, the lanes on the
        // workers' done queue and the plan's rack slots vacant. The pool is
        // shared by every plan the stream publishes, so every later block
        // failed its claim and rendered on one thread with no lanes at all:
        // their tracks silent for good. ⚠ Caught, the block still brings every
        // lane home and frees the pool below, and only then is the panic
        // raised again — the same promise a worker's panic gets. A lane this
        // thread renders keeps its own panic as a worker's does
        // ([`render_here`]). `catch_unwind` costs nothing on the way through
        // and allocates nothing (`tests/audio_thread.rs`).
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut waves = Waves {
                dependents: &lane_dependents[..],
                pending: &mut lane_pending[..],
                frames,
            };
            if let Some(pool) = pool {
                // ⛔ TASK-679D: how many lanes are held back for a later wave,
                // said before the first goes out — a worker with nothing to take
                // spins for those, and only for those (`RenderPool::expect`).
                pool.expect(
                    waves
                        .pending
                        .iter()
                        .filter(|&&pending| pending != 0)
                        .count(),
                );
                // ⛔ TASK-424: only the lanes that wait for none go out now;
                // each of the rest goes as the last lane it reads comes home.
                for (at, slot) in lanes.iter_mut().enumerate() {
                    if waves.pending.get(at).is_some_and(|&pending| pending != 0) {
                        continue;
                    }
                    if let Some(lane) = slot.take() {
                        match pool.send(lane) {
                            Ok(()) => away += 1,
                            // ⚠ The queue is full: this one renders here.
                            Err(lane) => *slot = Some(lane),
                        }
                    }
                }
                pool.wake(away);
                // ⛔⛔ **THE CALLING THREAD IS A WORKER TOO**, until the queue
                // is empty — so a worker that is late to wake, or descheduled,
                // only ever holds the one lane it is rendering.
                drive(
                    lanes,
                    &mut waves,
                    pool,
                    &mut away,
                    Want::Queue,
                    kit,
                    lane_scratch,
                    cap,
                );
            } else {
                // ⛔ **The one-thread path**: every lane renders here, in
                // order — each after the lanes it reads (TASK-424: always
                // before it), its imports gathered first.
                for at in 0..lanes.len() {
                    gather(lanes, at, frames);
                    if let Some(lane) = lanes.get_mut(at).and_then(Option::as_mut) {
                        if !lane.rendered {
                            render_here(lane, kit, lane_scratch, cap);
                        }
                    }
                }
            }

            // ── The trunk ────────────────────────────────────────────────
            let mut stage = Stage {
                buffers: scratch,
                cap,
                kit,
                rack,
                delays: &mut delays[..],
                curves: &curves[..],
                note_chain: &note_chain[..],
                moment: &moment,
                banks: &*banks,
                span: span_ahead,
                buses: NoteBuses {
                    notes: &mut note_bus[..],
                    len: &mut note_bus_len[..],
                    late: &mut note_bus_late[..],
                },
                overflows: &*note_overflows,
                input,
                input_channels,
                output,
                output_channels,
                times,
                clock: None,
            };
            for work in trunk.iter() {
                let (written, meter_slot) = match work {
                    Work::Run(step) => {
                        stage.step(step, frames);
                        (step.output, step.meter)
                    }
                    Work::Import {
                        lane,
                        export,
                        output,
                        meter,
                    } => {
                        // ⛔ TASK-638: an import — and any wait for its lane —
                        // is no device's time.
                        stage.clock = None;
                        let at = *lane as usize;
                        // ⛔ **A bus waits for its own inputs, never for the
                        // rest**: this lane, until it is home and rendered —
                        // helping the pool while it waits (TASK-424).
                        if let Some(pool) = pool {
                            drive(
                                lanes,
                                &mut waves,
                                pool,
                                &mut away,
                                Want::Lane(at),
                                &mut *stage.kit,
                                lane_scratch,
                                cap,
                            );
                        }
                        match lanes.get(at).and_then(Option::as_ref) {
                            Some(lane) => lane.export_into(
                                *export as usize,
                                stage.buffers,
                                *output,
                                cap,
                                frames,
                            ),
                            None => stage.silence(*output, frames),
                        }
                        (*output, *meter)
                    }
                };

                // ⛔ **Metered from the buffer this step just produced**, which
                // is the only place a per-channel level exists. §5: the number
                // drawn is the number produced. ⚠ A lane's export is metered
                // here, where it stood in the one pass — a lane meters nothing.
                if let Some(slot) = meter_slot {
                    // ⛔ TASK-638: the metering is no device's time either.
                    stage.clock = None;
                    // ⚠ Contiguous runs of this step's scratch, so no stride and
                    // no temporary — the buffer is already de-interleaved here,
                    // which is the other reason metering belongs in the plan
                    // rather than in the device callback.
                    //
                    // ⛔⛔ **BOTH LANES** — IPA3. ▶ Only lane 0 was metered and
                    // tapped, so a track panned hard right read −∞, the master
                    // meter was a left-channel meter, and the radar and the
                    // loudness meter never heard the right side of anything.
                    let left = written.0 as usize * cap * CHANNELS;
                    let right = left + (CHANNELS - 1) * cap;
                    meters.write_stereo(
                        slot as usize,
                        &stage.buffers[left..left + frames],
                        &stage.buffers[right..right + frames],
                    );
                    // ⛔ **The radar's samples, TASK-123.** The same runs of
                    // scratch the meter just reduced to two numbers — a peak and
                    // an RMS — handed over whole, because a third-octave FFT
                    // needs the audio and not a summary of it. ⚠ Costs one
                    // relaxed atomic load while the radar is off, which is the
                    // default.
                    taps.push_stereo(
                        slot as usize,
                        &stage.buffers[left..left + frames],
                        &stage.buffers[right..right + frames],
                    );
                }
            }
        }));

        // ── The lanes come home ──────────────────────────────────────────
        // ⛔ Every one, before the plan can be swapped or read — then the
        // devices and lines go back where the plan keeps them. ⚠ After a panic
        // too (S3-1): a lane still on the queue comes back as it went, and the
        // wait collects every lane a worker holds.
        if let Some(pool) = pool {
            let mut waves = Waves {
                dependents: &lane_dependents[..],
                pending: &mut lane_pending[..],
                frames,
            };
            if ran.is_err() {
                while let Some(lane) = pool.take_job() {
                    away = away.saturating_sub(1);
                    home(lanes, lane);
                }
                // ⚠ Only home: a lane still waiting stays unrendered.
                drive(
                    lanes,
                    &mut waves,
                    pool,
                    &mut away,
                    Want::Home,
                    kit,
                    lane_scratch,
                    cap,
                );
            } else {
                // ⛔ TASK-424: and rendered — a lane nothing on the trunk
                // imports still renders this block.
                drive(
                    lanes,
                    &mut waves,
                    pool,
                    &mut away,
                    Want::All,
                    kit,
                    lane_scratch,
                    cap,
                );
            }
        }
        let mut panicked = None;
        let mut lane_ns = 0_u64;
        for lane in lanes.iter_mut().flatten() {
            lane_ns = lane_ns.saturating_add(lane.cost);
            lane.trade(rack, delays);
            // ⚠ Not the last `Arc`: the plan holds one. A count, not a free.
            lane.span = None;
            note_overflows.fetch_add(lane.overflows.swap(0, Ordering::Relaxed), Ordering::Relaxed);
            if let Some(payload) = lane.panic.take() {
                panicked.get_or_insert(payload);
            }
        }
        // ⛔⛔ TASK-423: **each strip compressor's reduction, onto its strip's
        // meter** — every device is home in the rack now. ⚠ A read of a
        // number the device kept and one relaxed `fetch_max`; a strip whose
        // compressor is off answers `None` and lights nothing.
        for &(slot, meter) in strip_meters.iter() {
            if let Some(reduction) = rack.reduction_db(slot as usize) {
                #[allow(clippy::cast_possible_truncation)]
                meters.reduce(meter as usize, (-reduction) as f32);
            }
        }
        // ⛔ R3-4: per frame — `frames` is at least one here.
        #[allow(clippy::cast_precision_loss)]
        {
            *lane_ns_per_frame = lane_ns as f64 / frames as f64;
        }
        // ⛔ TASK-638: and the frames the timed steps were timed over, so the
        // reader can say what each took a frame — whatever block size a span
        // or a loop wrap cut. One relaxed add while the detail is open.
        if moment.profiling {
            times.rendered(frames);
        }
        if let Some(pool) = pool {
            pool.release();
        }

        // ⛔ CRPA4: every instrument in this span has heard the all-off, and
        // every ring has been told to release (R1).
        self.stop_notes = false;
        self.release_notes = false;

        // ⚠ A panic on this thread (S3-1), or a lane's on a worker, is raised
        // here, on the thread that sent it, exactly as it would have rendering
        // here — with the plan whole again and the pool free first.
        if let Err(payload) = ran {
            std::panic::resume_unwind(payload);
        }
        if let Some(payload) = panicked {
            std::panic::resume_unwind(payload);
        }
        // ⛔⛔ TASK-868: **the listening correction, last of all** — on the
        // finished mix as it leaves for the device, after the master and every
        // meter, so nothing that reads the mix reads the correction. ⚠ Only a
        // plan the live publish gave one has it; allocates nothing.
        if let Some(correction) = self.correction.as_mut() {
            correction.process(output, output_channels, frames);
        }
        frames
    }

    /// ⛔ **This block, as every step reads it** — see [`Moment`].
    fn moment(&self) -> Moment {
        Moment {
            span_from: self.span_from,
            span_to: self.span_to,
            span_wraps: self.span_wraps,
            lap: self.lap,
            rolling: self.rolling,
            writing: self.writing,
            stop_notes: self.stop_notes,
            release_notes: self.release_notes,
            loop_span: self.loop_span,
            loop_seconds: self.loop_seconds,
            time_sig: self.time_sig,
            seconds: self.seconds,
            sample_rate: self.sample_rate,
            tempo_bpm: self.tempo_bpm,
            // ⚠ Unity until `process` works out this block's glide.
            balance: crate::balance::UNITY,
            // ⚠ None until `process` reads this block's taps.
            faces: None,
            profiling: self.profiling,
        }
    }

    /// ⛔⛔ **THE THREADS THIS PLAN'S LANES RENDER ON** — TASK-384A. Off the
    /// audio thread, before the plan is published, beside the streams.
    ///
    /// ⚠ `None` — every plan a bounce, a freeze or a test builds — renders the
    /// lanes on the calling thread: the one-thread path, the same bits.
    pub fn set_pool(&mut self, pool: Option<Arc<crate::pool::RenderPool>>) {
        self.pool = pool;
    }

    /// ⛔ **How many lanes this plan renders apart** — TASK-384A. ⚠ For a gate:
    /// a session whose tracks all stayed on the trunk would pass every
    /// identity test with no lane in it.
    #[must_use]
    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }
}

/// ⚠ A lane back from wherever it rendered, into its own place. ⛔ Never over
/// another lane — dropping one would be a free on the audio thread — and a
/// place that is somehow taken keeps what it has: the lane is lost to this
/// plan rather than freed here.
///
/// ⛔⛔ **A LOST LANE GIVES ITS SPAN BACK FIRST** — S3-2, the M3 review of
/// 2026-10-31. ▶ A lane forgotten here kept its clone of
/// `RenderPlan::span_ahead`, after which `Arc::get_mut` failed in `set_span`
/// and `set_arrangement` for ever, silently: the sounding table froze and no
/// device was told what was ahead again. ⚠ Made impossible — the clone is
/// dropped before the lane is forgotten (a count, not a free: the plan holds
/// another) — and loud in a debug build, where a lane with no place to go is
/// a bug in this file and stops the test that found it.
fn home(lanes: &mut [Option<Box<Lane>>], mut lane: Box<Lane>) {
    let at = lane.index as usize;
    debug_assert!(
        lanes.get(at).is_some_and(Option::is_none),
        "lane {at} came home to a place that is taken or not there"
    );
    if let Some(slot @ None) = lanes.get_mut(at) {
        *slot = Some(lane);
    } else {
        lane.span = None;
        core::mem::forget(lane);
    }
}

/// ⛔ **A lane rendered on the calling thread, its panic kept as a worker
/// keeps one** — S3-1: raised again by `RenderPlan::process` once every lane
/// is home and the pool is free, never on the way through.
fn render_here(lane: &mut Lane, kit: &mut Kit, scratch: &mut [f32], cap: usize) {
    let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lane.render(kit, scratch, cap);
    }));
    if let Err(payload) = rendered {
        lane.keep_panic(payload);
    }
}

/// ⛔ **The waves of one block** — TASK-424: which lanes wait for which, and
/// how many each still waits for.
struct Waves<'a> {
    dependents: &'a [Box<[u32]>],
    pending: &'a mut [u32],
    /// The block's frames.
    frames: usize,
}

/// ⛔ **What [`drive`] waits for.**
#[derive(Clone, Copy, Debug)]
enum Want {
    /// The queue empty — the calling thread helps until nothing is waiting
    /// to be taken.
    Queue,
    /// This lane home and rendered — an import.
    Lane(usize),
    /// Every lane home and rendered — the end of a block.
    All,
    /// Every lane home, rendered or not — after a panic (S3-1).
    Home,
}

/// ⛔⛔ **THE CALLING THREAD, DRIVING THE POOL UNTIL `want`** — TASK-384A's
/// wait, and since TASK-424 the waves'.
///
/// - A lane a worker finished comes home, and the lanes waiting for it are
///   released ([`release`]): their imports gathered, then onto the queue.
/// - A lane on the queue that no worker has taken yet is taken and rendered
///   here — the calling thread is a worker too.
/// - A lane released while the queue was full renders here.
///
/// ▶ **A bounded spin, then a yield, never a sleep.** A lane comes back in
/// microseconds; parking the audio thread would put a wake-up's latency on the
/// end of every block. ⚠ A worker descheduled while it holds a lane makes this
/// a yield loop until it comes back: the block finishes late, as one thread
/// over its budget does, and never short — a block that left a lane out would
/// play its track a block behind for ever after. Counted, see
/// [`crate::pool::RenderPool::late_waits`].
#[allow(clippy::too_many_arguments)]
fn drive(
    lanes: &mut [Option<Box<Lane>>],
    waves: &mut Waves<'_>,
    pool: &crate::pool::RenderPool,
    away: &mut usize,
    want: Want,
    kit: &mut Kit,
    scratch: &mut [f32],
    cap: usize,
) {
    /// About 20–50 µs of `spin_loop` before the first yield.
    const SPINS: u32 = 1 << 11;
    let mut spins = 0_u32;
    let mut late = false;
    let rendered = |slot: &Option<Box<Lane>>| slot.as_ref().is_some_and(|lane| lane.rendered);
    loop {
        let met = match want {
            Want::Queue => false,
            // ⚠ A lane this plan has no place for is never coming.
            Want::Lane(at) => lanes.get(at).is_none_or(rendered),
            Want::All => *away == 0 && lanes.iter().all(rendered),
            Want::Home => *away == 0,
        };
        if met {
            break;
        }
        if let Some(lane) = pool.take_done() {
            *away = away.saturating_sub(1);
            let at = lane.index as usize;
            home(lanes, lane);
            if !matches!(want, Want::Home) {
                release(lanes, waves, at, pool, away);
            }
            spins = 0;
            continue;
        }
        if !matches!(want, Want::Home) {
            if let Some(mut lane) = pool.take_job() {
                render_here(&mut lane, kit, scratch, cap);
                *away = away.saturating_sub(1);
                let at = lane.index as usize;
                home(lanes, lane);
                release(lanes, waves, at, pool, away);
                spins = 0;
                continue;
            }
            if matches!(want, Want::Queue) {
                break;
            }
            // ⚠ A lane released while the queue was full.
            let ready = (0..lanes.len()).find(|&at| {
                waves.pending.get(at).is_some_and(|&pending| pending == 0)
                    && lanes[at].as_ref().is_some_and(|lane| !lane.rendered)
            });
            if let Some(at) = ready {
                if let Some(lane) = lanes.get_mut(at).and_then(Option::as_mut) {
                    render_here(lane, kit, scratch, cap);
                }
                release(lanes, waves, at, pool, away);
                spins = 0;
                continue;
            }
            // ⚠ Nothing away and nothing ready: nothing more is coming.
            if *away == 0 {
                break;
            }
        }
        if spins < SPINS {
            spins += 1;
            core::hint::spin_loop();
        } else {
            late = true;
            std::thread::yield_now();
        }
    }
    if late {
        pool.note_late();
    }
}

/// ⛔ **Lane `at` is home and rendered** — TASK-424: each lane that reads it
/// waits for one lane fewer, and one that waits for none now gathers its
/// imports and goes onto the queue (or stays to render here, the queue full).
fn release(
    lanes: &mut [Option<Box<Lane>>],
    waves: &mut Waves<'_>,
    at: usize,
    pool: &crate::pool::RenderPool,
    away: &mut usize,
) {
    let Some(waiting) = waves.dependents.get(at) else {
        return;
    };
    for &next in waiting.iter() {
        let next = next as usize;
        let Some(pending) = waves.pending.get_mut(next) else {
            continue;
        };
        *pending = pending.saturating_sub(1);
        if *pending != 0 {
            continue;
        }
        gather(lanes, next, waves.frames);
        if let Some(slot) = lanes.get_mut(next) {
            if let Some(lane) = slot.take() {
                match pool.send(lane) {
                    Ok(()) => {
                        *away += 1;
                        pool.wake(1);
                    }
                    Err(lane) => *slot = Some(lane),
                }
            }
        }
        // ⛔ TASK-679D: one lane fewer held back, wherever it renders — said
        // once it is on the queue, so a worker spinning for it finds it there.
        pool.expect_one_fewer();
    }
}

/// ⛔ **Lane `at`'s imports, copied into its inbox** from the lanes before it
/// — TASK-424. ⚠ Every lane it reads is home and has rendered this block, so
/// their exports are this block's. On the calling thread; copies only.
fn gather(lanes: &mut [Option<Box<Lane>>], at: usize, frames: usize) {
    if at >= lanes.len() {
        return;
    }
    let (before, rest) = lanes.split_at_mut(at);
    let Some(Some(lane)) = rest.first_mut() else {
        return;
    };
    let Lane {
        imports,
        inbox,
        max_frames,
        ..
    } = &mut **lane;
    for (slot, import) in imports.iter().enumerate() {
        let from = before.get(import.lane as usize).and_then(Option::as_ref);
        for side in 0..CHANNELS {
            let to = (slot * CHANNELS + side) * *max_frames;
            match from.and_then(|source| source.exported(import.export as usize, side, frames)) {
                Some(block) => inbox[to..to + frames].copy_from_slice(block),
                None => inbox[to..to + frames].fill(0.0),
            }
        }
    }
}

impl<'a> Stage<'a> {
    /// ⛔⛔ **WHAT A DEVICE ON `channel` IS TOLD ABOUT THE SESSION.**
    ///
    /// ▶ **One place, and it was two.** The instrument arm and the device arm
    /// each built a `Context` with `..Context::default()` — so both filled
    /// `lookahead` with all-`None` and both passed **subticks** into a field
    /// documented as ticks. Two copies of a thing that is wrong is two places
    /// to fix it and one to forget.
    ///
    /// ⚠ Allocation-free: three binary searches over sorted slices.
    ///
    /// ⚠ **The context borrows the span table for `'a`, never the stage**, so
    /// it can live across every `&mut self.rack` in the step.
    fn context(&self, channel: u32) -> wavelyne_dsp::device::Context<'a> {
        let span: &'a SpanAhead = self.span;
        let moment: &'a Moment = self.moment;
        let banks: &'a Banks = self.banks;
        wavelyne_dsp::device::Context {
            sounding: &span.sounding,
            sounding_soon: &span.soon,
            sounding_ahead: &span.ahead,
            pulse: &span.pulse,
            sample_rate: moment.sample_rate,
            tempo_bpm: moment.tempo_bpm,
            // ⛔ **TICKS, and `span_from` is in SUBTICKS.** The field is
            // documented as *"where the playhead is, in the project's ticks"*
            // and was handed the raw span, which is 65 536 times too large.
            // ⚠ Nothing read it yet, which is exactly why it survived: a unit
            // error in a field with no consumers is invisible until the first
            // device indexes a bar by it.
            playhead_ticks: moment.span_from / crate::transport::SUBTICKS_PER_TICK,
            // ⛔⛔ **THE REST OF THE TIMELINE, WHICH A HOSTED PLUGIN NEEDS.** A
            // VST 3 or CLAP is handed a transport every block; before these
            // three it was handed a hardcoded `4/4`, no loop and
            // `recording: false` — while both formats **declared those fields
            // valid**. A plugin that bar-syncs was wrong in 3/4 and a plugin
            // that read the cycle got a zero-length loop marked good.
            loop_span: moment.loop_span,
            time_sig: moment.time_sig,
            recording: moment.writing,
            position_seconds: moment.seconds,
            loop_seconds: moment.loop_seconds,
            // ⚠ The project's, so a device that syncs does not carry a second
            // constant — see `Context::ppq`.
            ppq: crate::transport::PPQ,
            rolling: moment.rolling,
            // ⛔ **The project's seed, from the same `Arc` as the lookahead.**
            // Zero when no index has been published, which is what a seeded
            // device saw for the whole of Phase 7.
            seed: banks.arrangement.as_ref().map_or(0, |index| index.seed),
            // ⛔ **The arrangement, or nothing at all.** A plan whose worker has
            // not built an index yet answers `Lookahead::default()`, which is
            // what a device should see when the future is genuinely unknown —
            // and is exactly what EVERY plan answered before this existed.
            lookahead: banks.arrangement.as_ref().map_or_else(
                wavelyne_dsp::device::Lookahead::default,
                |index| {
                    index.lookahead_at(
                        channel as usize,
                        moment.span_from / crate::transport::SUBTICKS_PER_TICK,
                    )
                },
            ),
        }
    }

    /// ⚠ The first `frames` of every lane of buffer `output`, zeroed.
    fn silence(&mut self, output: BufferId, frames: usize) {
        let base = output.0 as usize * self.cap * CHANNELS;
        for lane in 0..CHANNELS {
            let at = base + lane * self.cap;
            self.buffers[at..at + frames].fill(0.0);
        }
    }

    /// ⚠ The block a device just rendered in [`Kit::device`], narrowed back
    /// into buffer `output` — the other half of [`widen`].
    fn narrow_device(&mut self, output: BufferId, frames: usize) {
        let base = output.0 as usize * self.cap * CHANNELS;
        for lane in 0..CHANNELS {
            for frame in 0..frames {
                #[allow(clippy::cast_possible_truncation)]
                let narrowed = self.kit.device[lane * frames + frame] as f32;
                self.buffers[base + lane * self.cap + frame] = narrowed;
            }
        }
    }

    /// ⛔⛔ **ONE STEP OF THE PLAN, TIMED WHILE THE DETAIL IS OPEN** — TASK-638.
    /// The trunk's and every lane's. ⛔ **Allocates nothing.**
    ///
    /// ⚠ Off — the ordinary case — one test of the block's flag and nothing
    /// else. On, a step that runs a device reads the clock after it and adds
    /// what it took to its node's word ([`crate::profile`]); a copy is never
    /// timed.
    ///
    /// ⚠ **One clock read per device in a chain, not two**: a device straight
    /// after a timed one starts when that one ended ([`Self::clock`]), and
    /// anything else between them — a copy, an import — lets the chain go.
    /// ▶ Measured on the development machine, a read of the clock is about 70 ns
    /// (`tests/the_track_timing_within_its_budget.rs`), so a strip of four
    /// devices reads it five times rather than eight.
    fn step(&mut self, step: &Step, frames: usize) {
        if self.moment.profiling && crate::profile::is_timed(step.kind) {
            let started = self.clock.take().unwrap_or_else(std::time::Instant::now);
            self.run(step.kind, &step.inputs, step.output, frames);
            let ended = std::time::Instant::now();
            self.times
                .add(step.node, ended.saturating_duration_since(started));
            self.clock = Some(ended);
        } else {
            self.clock = None;
            self.run(step.kind, &step.inputs, step.output, frames);
        }
    }

    /// ⛔⛔ **ONE STEP** — the trunk's and every lane's. ⛔ **Allocates nothing.**
    ///
    /// ⚠ Reads every input before it writes `output`, which the scan never
    /// makes one of its inputs.
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, kind: NodeKind, inputs: &[BufferId], output: BufferId, frames: usize) {
        // ⛔ **One buffer is `CHANNELS` lanes of `cap`**, planar. The base of
        // buffer `b`'s lane `c` is `b * stride + c * cap`.
        let lane_stride = self.cap;
        let stride = lane_stride * CHANNELS;
        let out_base = output.0 as usize * stride;
        match kind {
            NodeKind::Silence => self.silence(output, frames),
            NodeKind::Capture { channel } => {
                let channels = self.input_channels as usize;
                let source_lane = channel as usize;
                // ⛔ **One input lane, written to BOTH of this buffer's.**
                // A track captures one channel of the interface — that is
                // what `Channel::input` is — so it is a mono source, and a
                // mono source is centred. Where it ends up in the image is
                // the strip's pan, which `NodeKind::Gain` applies.
                for frame in 0..frames {
                    // ⚠ A channel the open stream does not have is silence,
                    // not a panic and not a wrap. An interface that comes
                    // back with fewer inputs than it left with is ordinary.
                    let source = frame * channels + source_lane;
                    let value = if source_lane < channels && source < self.input.len() {
                        self.input[source]
                    } else {
                        0.0
                    };
                    for lane in 0..CHANNELS {
                        self.buffers[out_base + lane * lane_stride + frame] = value;
                    }
                }
            }
            NodeKind::Player { slot } => {
                // ⛔ **Zeroed first, then filled with whatever the ring
                // had.** `pop` leaves the tail alone, so an underrun renders
                // silence rather than the previous block again — which is
                // the difference between a gap and a stutter.
                self.silence(output, frames);
                // ⛔ **Only while the transport is rolling.** See
                // `RenderPlan::rolling`: without this the arrangement played
                // itself with the playhead standing still.
                if self.moment.rolling {
                    if let Some(bank) = self.banks.players.as_deref() {
                        if let Some(ring) = bank.ring(slot as usize) {
                            // ⛔ **A ring is INTERLEAVED and this buffer is
                            // PLANAR** — see `crate::player` for why each is
                            // the shape it is. This is the one place in the
                            // product that converts between them.
                            //
                            // ⚠ **The tail of the scratch is zeroed first,
                            // not just the part `pop` fills.** `pop` leaves
                            // what it could not supply alone, so an underrun
                            // that read stale scratch would play the
                            // previous block again — a stutter where the
                            // producer should hear a gap.
                            let wanted = frames * CHANNELS;
                            self.kit.player[..wanted].fill(0.0);
                            ring.pop(&mut self.kit.player[..wanted]);
                            for lane in 0..CHANNELS {
                                let base = out_base + lane * lane_stride;
                                for frame in 0..frames {
                                    self.buffers[base + frame] =
                                        self.kit.player[frame * CHANNELS + lane];
                                }
                            }
                        }
                    }
                }
            }
            NodeKind::Instrument {
                slot,
                device,
                note_chain,
                listeners,
                channel,
                emits_to,
                notes_from,
                capture,
            } => {
                // ⛔⛔ **THIS IS WHERE A MIDI CLIP MAKES A SOUND** — Phase 7,
                // and the half of TASK-053A that was carried.
                self.silence(output, frames);
                // ⛔⛔ **HOW THIS BLOCK MAPS ONTO THE TIMELINE**, built once
                // and used in both directions — the arrangement's notes come
                // in through `frame_of` and a take goes out through
                // `subtick_of`. ⚠ See `Span`: the two used to be separate
                // arithmetic 145 lines apart.
                let span = Span::new(self.moment.span_from, self.moment.span_to, frames);

                // ⛔ **Only while the transport is rolling**, exactly as a
                // player is: a stopped transport that drained its notes
                // would play a pattern the playhead is not moving through.
                // ⚠ The all-off Stop sends takes the merge's first slot —
                // see below — so the drain is bounded to what is left.
                let lead = usize::from(self.moment.stop_notes);
                let mut taken = 0;
                // ⛔⛔ **HOW FAR AHEAD THE CHAIN'S FIRST DEVICE WANTS THE CLIPS** — TASK-446,
                // Wavelyne Groove moving a clip's note early with no latency. ⚠ Zero for
                // every other chain, which drains exactly as it always did.
                let read_ahead = if note_chain.1 > 0 {
                    self.note_chain
                        .get(note_chain.0 as usize)
                        .map_or(0, |&first| self.rack.reads_ahead(first as usize))
                } else {
                    0
                };
                if self.moment.rolling {
                    if let Some(bank) = self.banks.notes.as_deref() {
                        if let Some(ring) = bank.ring(slot as usize) {
                            // ⛔ R1 (review item 8): a wrap or a rolling
                            // locate lets go of what the ARRANGEMENT has
                            // down, by pitch — the drain below writes the
                            // offs first, at frame 0.
                            if self.moment.release_notes {
                                ring.release();
                            }
                            // ⚠ **Up to the END of this span**, which is
                            // what puts a note on its beat rather than at
                            // the top of whatever block it fell in. The
                            // events are dropped into a fixed scratch — an
                            // allocation here is the one thing the audio
                            // thread may never do.
                            // ⛔ CRPA4: a span that wraps a loop stops just
                            // short of the loop's end — see `span_wraps`.
                            // ⛔ TASK-446: and on past it by the read-ahead — never across a
                            // wrap, whose next pass is not this one's (`drain_lap` keeps the
                            // laps apart).
                            let until = if self.moment.span_wraps {
                                self.moment.span_to.saturating_sub(1)
                            } else if read_ahead > 0 {
                                self.moment
                                    .span_to
                                    .saturating_add(span.subticks_in(read_ahead))
                            } else {
                                self.moment.span_to
                            };
                            // ⛔ R1 (review item 16): never more than the
                            // merge below has room for. An event drained is
                            // consumed; one the merge then had no slot for
                            // was lost for good.
                            let room = self
                                .kit
                                .notes
                                .len()
                                .min(self.kit.timed.len().saturating_sub(lead));
                            // ⛔ R1 (review item 1): only this pass's
                            // events — see `NoteRing::drain_lap`.
                            taken =
                                ring.drain_lap(until, self.moment.lap, &mut self.kit.notes[..room]);
                        }
                    }
                }

                // ⛔⛔ **AND THE NOTES A PRODUCER IS PLAYING BY HAND**,
                // whether or not the transport is rolling.
                //
                // ▶ **That condition is the whole difference.** A stopped
                // transport must not drain its CLIPS — it would play a
                // pattern the playhead is not moving through — but it must
                // sound a key, because pressing one is how a producer
                // auditions a sound before recording anything.
                //
                // ⚠ **At frame zero**, because a live note has no scheduled
                // position: it happened *now*. That is up to one block of
                // latency, which is what every DAW's soft-thru costs.
                let mut live_taken = 0;
                if let Some(live) = self.banks.live.as_deref() {
                    let room = self.kit.live.len();
                    live_taken = live.drain(channel as usize, &mut self.kit.live[..room]);
                }

                // ⛔ **A subtick becomes a frame HERE, once.** The span the
                // block covers is known and the block's length is known, so
                // the conversion is one line — and doing it in the device
                // would make every instrument re-derive it, with the eighth
                // one getting it wrong.
                //
                // ⚠ Built above, where the block's own span is first
                // needed — see `Span`.
                //
                // ⛔⛔ **AND AN ALL-OFF LEADS, when the transport stopped**
                // — CRPA4, see `stop_notes`. At frame 0 and FIRST, so a
                // note the new position starts at frame 0 is not cut by it.
                // ⚠ A jump or a wrap releases by pitch instead — R1; the
                // offs are already at the head of the drain above.
                let mut merged = 0;
                if self.moment.stop_notes {
                    self.kit.timed[0] = wavelyne_dsp::device::TimedNote {
                        frame: 0,
                        message: wavelyne_dsp::device::NoteMessage::AllOff,
                    };
                    merged = 1;
                }
                // ⚠ **Compacted**: an event no device can act on is skipped
                // without leaving a hole. The index used to be the drain's
                // own, so a skipped one left last block's note in the slot
                // to be played again.
                for index in 0..taken {
                    if merged >= self.kit.timed.len() {
                        break;
                    }
                    let event = self.kit.notes[index];
                    let Some(message) = note_message(event.message) else {
                        continue;
                    };
                    // ⚠ A note read ahead keeps its own frame, past the block (TASK-446).
                    let frame = if read_ahead > 0 {
                        span.frame_past(event.at_subtick)
                    } else {
                        span.frame_of(event.at_subtick)
                    };
                    self.kit.timed[merged] = wavelyne_dsp::device::TimedNote { frame, message };
                    merged += 1;
                }

                // ⛔⛔ **THE LIVE NOTES JOIN THE SCHEDULED ONES HERE**, at
                // frame zero, after them.
                //
                // ⚠ **Appended rather than merged in time order**, and that
                // is correct: a live note happened *now*, so frame zero is
                // the earliest this block can put it, and everything
                // scheduled is at or after that. ⛔ A note device may still
                // re-order what it emits — `NoteStream::sort` is what the
                // trait asks of one — so nothing downstream depends on the
                // order this loop wrote.
                // ⛔⛔ **WHERE THIS TRACK'S OWN PLAYBACK ENDS AND ITS INPUT
                // BEGINS** — and recording must start here, not at zero.
                //
                // ▶ **Capturing from zero made every overdub double the
                // part.** `[0, from_input)` is what this track's CLIPS are
                // playing; everything after it is what is arriving — the
                // producer's keyboard and the routed bus. An armed track
                // with an existing eight-bar clip recorded that clip again
                // alongside the new performance, so the take came back with
                // everything twice. ⚠ Found by `/code-review`.
                let from_input = merged;
                for index in 0..live_taken {
                    if merged >= self.kit.timed.len() {
                        break;
                    }
                    // ⚠ The same one conversion the scheduled notes make
                    // above. `LiveNotes` refuses anything else at `push`,
                    // so only an on, an off, the pedal's lift or one of
                    // the track's wheels (TASK-381) can arrive here.
                    let Some(message) = note_message(self.kit.live[index]) else {
                        continue;
                    };
                    self.kit.timed[merged] = wavelyne_dsp::device::TimedNote { frame: 0, message };
                    merged += 1;
                }

                // ⛔⛔ **AND ANOTHER TRACK'S PLUGIN OUTPUT** — TASK-088C,
                // and what Live calls *"MIDI From → track → Plug-in
                // Output"*.
                //
                // ▶ **This is the line that gives a hosted note plugin
                // somewhere to send its notes.** Before it, they were
                // drained from the plugin, encoded, sent across the pipe,
                // decoded, pushed into `events_out` — and dropped, because
                // nothing in the engine read them.
                //
                // ⛔ **The source has ALREADY RENDERED**, because
                // `Mixer::build_order` makes a note route an ordering edge
                // — so this bus holds THIS block's notes rather than the
                // previous block's. ⚠ Without that edge the whole feature
                // would still work and be one block late for ever, which is
                // the kind of wrong nobody can hear and everybody can feel.
                //
                // ⚠ **Appended, not substituted.** The track still plays
                // its own clips: a producer layering an arpeggio over a
                // written part is the ordinary case, and a routing choice
                // that silently muted a part would be a bug report nobody
                // could describe.
                // ⛔ TASK-361: where the routed notes start in the merge,
                // and how late each is — see `BusLate`.
                let from_bus = merged;
                let mut bus_late = BusLate::default();
                if let Some(bus) = notes_from {
                    let bus = bus as usize;
                    let filled = self.buses.len.get(bus).copied().unwrap_or(0);
                    bus_late = self.buses.late.get(bus).copied().unwrap_or_default();
                    let base = bus * MAX_BLOCK_NOTES;
                    for index in 0..filled {
                        if merged >= self.kit.timed.len() {
                            // ⛔ Counted, never hidden — the same rule a
                            // note chain's overflow follows.
                            self.overflows
                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            break;
                        }
                        self.kit.timed[merged] = self.buses.notes[base + index];
                        merged += 1;
                    }
                }

                // ⛔⛔ **AND THE ARMED TRACK KEEPS WHAT IT HEARD** —
                // TASK-089, the last stage of a pipeline that had none.
                //
                // ▶ **Here, and the position in the block is the whole
                // design.** This is AFTER the routed notes have joined and
                // BEFORE the track's own note chain runs, which is what
                // every DAW records: the input, not the post-effect result.
                // ⚠ Capturing after the chain would BAKE THE ARPEGGIATOR
                // IN — and then playing the clip back through the still-
                // present arpeggiator would arpeggiate the arpeggio.
                //
                // ⛔ **`writing`, not `rolling`.** A producer auditions with
                // the transport rolling far more often than they record, and
                // capturing then would fill the ring with notes belonging to
                // no take.
                if capture && self.moment.writing {
                    if let Some(keep) = self.banks.capture.as_deref() {
                        // ⚠ **Frame back to subtick**, the inverse of the
                        // conversion below — done here rather than in the
                        // seam because only this block knows the span it
                        // covers.
                        // ⛔ **From `from_input`, not from zero** — see the
                        // note where it is computed. A DAW records what
                        // arrives, and this track's own clips are not
                        // arriving, they are already in the arrangement.
                        for index in from_input..merged {
                            let note = self.kit.timed[index];
                            // ⚠ See `captured_message`: anything not a note is skipped.
                            let Some(message) = captured_message(note.message) else {
                                continue;
                            };
                            // ⛔⛔ TASK-361: **a routed note is put back on
                            // the block it was MADE for.** A hosted plugin
                            // answers a block behind, so its frame counts
                            // from that earlier block's start — and a take
                            // that read it against this one recorded the
                            // whole part a block late. ⚠ Zero for every
                            // note that is not the bus's.
                            let late = if index >= from_bus {
                                bus_late.of(index - from_bus)
                            } else {
                                0
                            };
                            keep.push(crate::capture::CapturedNote {
                                // ⚠ The inverse of the conversion the
                                // arrangement's notes made on the way in —
                                // one identity, one place. See `Span`.
                                at_subtick: span
                                    .subtick_of(note.frame)
                                    .saturating_sub(span.subticks_in(late)),
                                message,
                            });
                        }
                    }
                }

                taken = merged;

                // ⚠ The context borrows the span table, never the stage, so
                // it lives across the rack calls below — see
                // `Stage::context`.
                let context = self.context(channel);

                // ⛔⛔ **THE NOTE CHAIN RUNS HERE** — Phase 7, and the seam
                // sixteen devices on the roster were waiting for.
                //
                // ▶ Before it, `Domain::Note` devices were dropped when a
                // strip was built: the arpeggiators, the chord builders and
                // the humanisers had nowhere to run. They run between the
                // arrangement's notes and the instrument that voices them.
                //
                // ⚠ **Ping-pong between two pre-allocated buffers**, so a
                // device reads what the one before it wrote without either
                // owning a buffer and without an allocation on this thread.
                let mut note_count = taken.min(self.kit.timed.len());
                let (start, length) = (note_chain.0 as usize, note_chain.1 as usize);
                // ⛔ TASK-361: how late what leaves the chain is — each
                // hosted device in it answers a block behind the one
                // before, so their figures add, exactly as the chain's
                // latencies do in `add_instrument_routed`.
                let mut chain_late = 0_u32;
                if length > 0 {
                    // ⛔ Two disjoint halves of one allocation — see
                    // `Kit::pair`.
                    let (mut carried, mut writing) = self
                        .kit
                        .pair
                        .split_at_mut(wavelyne_dsp::device::MAX_BLOCK_NOTES);
                    carried[..note_count].copy_from_slice(&self.kit.timed[..note_count]);
                    for step in 0..length {
                        let Some(which) = self.note_chain.get(start + step).copied() else {
                            continue;
                        };
                        // ⛔ B-2: each device is handed its notes inside
                        // its block — a stock one plays a block's notes
                        // inside it and drops the rest. ⚠ The take has
                        // already read its copy, so a routed note keeps
                        // the frame it was made at there.
                        // ⛔ TASK-446: but not the first, when it read ahead: its clip
                        // notes keep their frames past the block, and it holds them.
                        let ahead = step == 0 && read_ahead > 0;
                        if !ahead {
                            for note in &mut carried[..note_count] {
                                *note = crate::rack::inside(*note, frames);
                            }
                        }
                        let mut stream = wavelyne_dsp::device::NoteStream::new(
                            &carried[..note_count],
                            writing,
                            frames,
                            context,
                        );
                        if ahead {
                            stream.ahead = wavelyne_dsp::device::ReadAhead {
                                scheduled: from_input.min(note_count),
                                frames: read_ahead,
                            };
                        }
                        // ⚠ `device_scratch` is free until the instrument
                        // below runs — the silence a hosted note device is
                        // run on, for the block's own length.
                        self.rack.process_note_chain(
                            which as usize,
                            &mut stream,
                            &mut self.kit.device,
                        );
                        chain_late =
                            chain_late.saturating_add(self.rack.notes_late_by(which as usize));
                        note_count = stream.len();
                        if stream.overflowed() {
                            // ⛔ Counted, never hidden. See
                            // `RenderPlan::note_overflows`.
                            self.overflows
                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                        // ⚠ What was just written is what the next stage
                        // reads. Swapping the two references costs nothing
                        // and moves no notes.
                        core::mem::swap(&mut carried, &mut writing);
                    }
                    // ⚠ After the swap, `carried` is what the last stage
                    // wrote — which is what the instrument hears.
                    //
                    // ⛔ **Clamped, as well as sized correctly.** The buffer
                    // is now `wavelyne_dsp::device::MAX_BLOCK_NOTES` long and
                    // `NoteStream` cannot exceed that — but this line ran
                    // unguarded against a buffer four times too small and
                    // panicked the audio thread, so it says the bound out
                    // loud rather than relying on two constants agreeing.
                    note_count = note_count.min(self.kit.timed.len());
                    self.kit.timed[..note_count].copy_from_slice(&carried[..note_count]);
                }

                // ⛔⛔ **PUBLISH WHAT LEFT THE NOTE CHAIN** — TASK-088C,
                // the first half of this track's plugin output.
                //
                // ▶ **Written BEFORE the instrument runs**, so an
                // arpeggiator's notes reach the other track even when this
                // one has no instrument on it at all — which is exactly how
                // a producer uses a MIDI-effect track in Live: a chord
                // device with nothing to voice it, pointed at three tracks
                // that do the voicing.
                //
                // ⚠ The instrument's own emissions are appended below.
                if let Some(bus) = emits_to {
                    let bus = bus as usize;
                    if bus < self.buses.len.len() {
                        let base = bus * MAX_BLOCK_NOTES;
                        let room = note_count.min(MAX_BLOCK_NOTES);
                        self.buses.notes[base..base + room]
                            .copy_from_slice(&self.kit.timed[..room]);
                        self.buses.len[bus] = room;
                        // ⛔ TASK-361: and how late they are — see
                        // `BusLate`. ⚠ One figure for all of them: a part
                        // routed in from a third track and passed straight
                        // through is counted as this chain's, the one case
                        // a figure per bus cannot tell apart.
                        if let Some(late) = self.buses.late.get_mut(bus) {
                            *late = BusLate {
                                split: room,
                                chain: chain_late,
                                emitted: 0,
                            };
                        }
                    }
                }

                // ⛔⛔ **AND THE EFFECTS ON THIS TRACK THAT HEAR ITS NOTES** — what left the
                // note chain: the clips, the keyboard and a routed part, after the note devices,
                // each moved inside the block and in time order. ▶ Until this, the instrument was
                // the only device handed a note, and every effect that answers MIDI ran deaf.
                // ⚠ Handed before any of them runs: each is a step after this one, on this
                // track (`GraphBuilder::listen`). An empty range — nearly every track — is a loop
                // that runs no times.
                let (from, count) = (listeners.0 as usize, listeners.1 as usize);
                for at in from..from.saturating_add(count) {
                    if let Some(&listener) = self.note_chain.get(at) {
                        self.rack.hand_notes(
                            listener as usize,
                            &self.kit.timed[..note_count],
                            frames,
                        );
                    }
                }

                if let Some(device) = device {
                    // ⚠ **Planar and both lanes**, because an instrument
                    // generates a stereo pair — see `devices::instrument`.
                    // Only the frames this block holds are handed over, so
                    // a short final block is short rather than padded with
                    // whatever the last one left behind.
                    let wanted = frames * CHANNELS;
                    self.kit.device[..wanted].fill(0.0);
                    // ⛔⛔ **AND WHAT THE INSTRUMENT ITSELF EMITTED.**
                    //
                    // ▶ **`process_notes_out`, not `process_notes`.** A
                    // hosted plugin that generates notes — Freally MIDI
                    // Master is the one this product ships, but any of them
                    // works — writes them during `process`, and until this
                    // call took a buffer they went straight into a
                    // discarded `Vec`.
                    //
                    // ⚠ `self.kit.emitted` is reserved at build; the audio
                    // thread does not allocate.
                    // ⛔ B-2: the instrument's own copy, moved inside
                    // the block by the rack — the bus above already has
                    // what left the chain, at the frames it was made at.
                    // ⛔⛔ And its face, when its card is shown — the M12–M14 probe:
                    // an instrument's face was never drawn live, because this door
                    // copied nothing for it. ⚠ A hidden card costs a load.
                    self.rack.process_notes_out_shown(
                        device as usize,
                        &mut self.kit.device[..wanted],
                        &mut self.kit.timed[..note_count],
                        &mut self.kit.emitted,
                        context,
                        self.moment.faces,
                    );
                    // ⛔ Appended to the bus AFTER the chain's own output —
                    // see `emits_to`. ⚠ A device that emitted more than a
                    // block can hold is truncated and counted, never
                    // silently dropped.
                    if let Some(bus) = emits_to {
                        let bus = bus as usize;
                        if bus < self.buses.len.len() {
                            let base = bus * MAX_BLOCK_NOTES;
                            let mut at = self.buses.len[bus];
                            for note in &self.kit.emitted {
                                if at >= MAX_BLOCK_NOTES {
                                    self.overflows
                                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                    break;
                                }
                                self.buses.notes[base + at] = *note;
                                at += 1;
                            }
                            self.buses.len[bus] = at;
                            // ⛔ TASK-361: what the instrument emitted is as
                            // late as the instrument said.
                            let emitted = self.rack.notes_late_by(device as usize);
                            if let Some(late) = self.buses.late.get_mut(bus) {
                                late.emitted = emitted;
                            }
                        }
                    }
                    self.narrow_device(output, frames);
                }
            }
            NodeKind::Delay { line } => {
                // ⛔ **Plugin-delay compensation, applied.** One input, one
                // line, no allocation.
                //
                // ⚠ The input is copied into the plan's own one-block
                // scratch first. A delay line reads its input and writes
                // its output, and the two live in the same flat `scratch`
                // array — so handing it two ranges of that array would be a
                // borrow of the same field twice. The copy is one block of
                // memcpy and it removes the only reason this node would
                // have needed `unsafe`.
                let in_base = inputs.first().map(|buffer| buffer.0 as usize * stride);
                match in_base {
                    Some(in_base) => {
                        // ⛔ **One line PER LANE.** A delay line is memory,
                        // and one line shared by two channels would put each
                        // channel's history into the other's output —
                        // which is a mono sum with extra steps. The lines
                        // are allocated `CHANNELS` at a time in `build`.
                        for lane in 0..CHANNELS {
                            let from = in_base + lane * lane_stride;
                            let to = out_base + lane * lane_stride;
                            self.kit.delay[..frames]
                                .copy_from_slice(&self.buffers[from..from + frames]);
                            let which = line as usize * CHANNELS + lane;
                            match self.delays.get_mut(which) {
                                Some(delay) => delay.process(
                                    &self.kit.delay,
                                    &mut self.buffers[to..to + frames],
                                    frames,
                                ),
                                // ⚠ A line the plan does not have passes its
                                // input through — the same rule every other
                                // slot-holding node follows.
                                None => self.buffers[to..to + frames]
                                    .copy_from_slice(&self.kit.delay[..frames]),
                            }
                        }
                    }
                    None => self.silence(output, frames),
                }
            }
            NodeKind::Device { slot, channel } => {
                // ⛔⛔ **THIS IS WHERE A STOCK DEVICE MAKES A SOUND.**
                //
                // ⚠ The input is copied into the plan's own scratch first,
                // for the reason `NodeKind::Delay` gives at length: input
                // and output live in the same flat array, and handing a
                // device two ranges of it would be borrowing one field
                // twice. Here the copy also does the `f32` to `f64`
                // widening the devices need, so it costs nothing extra.
                let context = self.context(channel);
                let in_base = inputs.first().map(|buffer| buffer.0 as usize * stride);
                match in_base {
                    Some(in_base) => {
                        widen(
                            self.buffers,
                            in_base,
                            lane_stride,
                            frames,
                            &mut self.kit.device,
                        );
                        // ⛔⛔ TASK-361H: **a second input is the side
                        // chain**, widened beside the signal into its own
                        // scratch — `Mixer::to_graph` levelled the two, so
                        // the key is the same moment as the block.
                        let key_base = inputs.get(1).map(|buffer| buffer.0 as usize * stride);
                        match key_base {
                            Some(key_base) if self.kit.key.len() >= frames * CHANNELS => {
                                widen(
                                    self.buffers,
                                    key_base,
                                    lane_stride,
                                    frames,
                                    &mut self.kit.key,
                                );
                                self.rack.process_keyed(
                                    slot as usize,
                                    &mut self.kit.device[..frames * CHANNELS],
                                    &self.kit.key[..frames * CHANNELS],
                                    context,
                                    self.moment.faces,
                                );
                            }
                            // ⛔ TASK-414: a shown card's sound is copied
                            // around its device; a hidden one costs a load.
                            _ => self.rack.process_shown(
                                slot as usize,
                                &mut self.kit.device[..frames * CHANNELS],
                                context,
                                self.moment.faces,
                            ),
                        }
                        self.narrow_device(output, frames);
                    }
                    None => self.silence(output, frames),
                }
            }
            NodeKind::Sum | NodeKind::Gain { .. } => {
                for lane in 0..CHANNELS {
                    let to = out_base + lane * lane_stride;
                    self.buffers[to..to + frames].fill(0.0);
                    for input in inputs {
                        let from = input.0 as usize * stride + lane * lane_stride;
                        for frame in 0..frames {
                            let value = self.buffers[from + frame];
                            self.buffers[to + frame] += value;
                        }
                    }
                }
                if let NodeKind::Gain {
                    gain,
                    pan,
                    pan_law,
                    automation,
                    balance,
                } = kind
                {
                    // ⛔ **PER-CHANNEL PAN, and it did not exist until the
                    // graph had two lanes.** `mixer.rs` applied the pan law
                    // once, at the master, under a comment saying
                    // per-channel panning "arrives with the stereo graph in
                    // Phase 4". It did not, so until now a strip's pan
                    // control moved nothing.
                    //
                    // ⚠ One pan law in the product — `mixer::pan_gains` —
                    // and this is the only place it is applied.
                    let (left, right) = match pan_law {
                        PanLaw::Position => crate::mixer::pan_gains(pan),
                        PanLaw::Balance => crate::mixer::balance_gains(pan),
                    };
                    let sides = [f64::from(left), f64::from(right)];
                    // ⚠ The fader and the pan, per lane — the part of the
                    // multiplier that does not move within a block.
                    let mut held = [0.0_f32; CHANNELS];
                    // ⛔⛔ TASK-393B: **the Audio ↔ MIDI balance on this side**.
                    // ⚠ Still, it folds into the held multiplier and costs
                    // nothing; moving, it is a second pass below — a ramp
                    // sample by sample, so a drag never clicks.
                    let (from, to) =
                        balance.map_or((1.0, 1.0), |side| self.moment.balance[side.index()]);
                    let still = (to - from).abs() <= f32::EPSILON;
                    for (lane, slot) in held.iter_mut().enumerate() {
                        #[allow(clippy::cast_possible_truncation)]
                        let side = sides[lane.min(sides.len() - 1)] as f32;
                        *slot = gain * side * if still { to } else { 1.0 };
                    }
                    // ⛔⛔ R5, the M4 code review (398.2, 2026-11-02): **a
                    // multiplier of exactly 1.0 on every lane is no pass at
                    // all.** ▶ The Audio ↔ MIDI balance stage sits on every
                    // track, and at the slider's centre — where it nearly
                    // always is — it multiplied every sample of every block
                    // by 1.0; so does a 0 dB fader at centre on the balance
                    // law. ⚠ The sum above is already the answer, to the bit
                    // (`x * 1.0 == x`). A balance gliding still makes its one
                    // pass below.
                    let unity = held.iter().all(|held| held.to_bits() == 1.0_f32.to_bits());
                    match automation.and_then(|at| self.curves.get(at as usize)) {
                        None if unity => {}
                        // ⚠ The ordinary path: one multiply per sample by a
                        // number that is not moving.
                        None => {
                            tally_gain_pass();
                            for (lane, held) in held.iter().enumerate() {
                                let to = out_base + lane * lane_stride;
                                for sample in &mut self.buffers[to..to + frames] {
                                    *sample *= held;
                                }
                            }
                        }
                        Some(curve) if curve.is_flat() => {
                            tally_gain_pass();
                            let value = curve.at(0);
                            for (lane, held) in held.iter().enumerate() {
                                let to = out_base + lane * lane_stride;
                                let held = held * value;
                                for sample in &mut self.buffers[to..to + frames] {
                                    *sample *= held;
                                }
                            }
                        }
                        // ⛔ **Per SAMPLE**, which is what "sample-accurate"
                        // means and the whole reason the curve crosses the
                        // seam as breakpoints rather than as one number.
                        //
                        // ⚠ The sample's position is interpolated across the
                        // block's own span. That is exact: the tempo cannot
                        // change inside one block, so subticks advance
                        // linearly through it.
                        //
                        // ⚠ **Read once per FRAME and applied to every
                        // lane**, walking on from where the last frame's
                        // read stopped — see `Curve::at_from`. Reading it per
                        // lane from the first breakpoint was the same answer
                        // twice, with a division and a walk each time.
                        Some(curve) => {
                            tally_gain_pass();
                            let span = self.moment.span_to.saturating_sub(self.moment.span_from);
                            let mut cursor = 0;
                            for frame in 0..frames {
                                let at = self.moment.span_from
                                    + span.saturating_mul(frame as u64) / (frames.max(1) as u64);
                                let value = curve.at_from(at, &mut cursor);
                                for (lane, held) in held.iter().enumerate() {
                                    self.buffers[out_base + lane * lane_stride + frame] *=
                                        held * value;
                                }
                            }
                        }
                    }
                    // ⛔ TASK-393B: the glide, frame by frame — the last frame
                    // lands on `to`, where the next block starts from.
                    if !still {
                        tally_gain_pass();
                        #[allow(clippy::cast_precision_loss)]
                        let step = (to - from) / frames.max(1) as f32;
                        for lane in 0..CHANNELS {
                            let at = out_base + lane * lane_stride;
                            for (frame, sample) in
                                self.buffers[at..at + frames].iter_mut().enumerate()
                            {
                                #[allow(clippy::cast_precision_loss)]
                                let along = step.mul_add((frame + 1) as f32, from);
                                *sample *= along;
                            }
                        }
                    }
                }
            }
            NodeKind::Emit { channel } => {
                // ⛔ **An emit takes ITS OWN lane of each input**, which is
                // what makes the graph stereo rather than two mono graphs:
                // `Emit { channel: 1 }` sums the right lanes of everything
                // that reaches it. Before there were lanes it summed the one
                // buffer and the pan law separated the two afterwards.
                let lane = (channel as usize).min(CHANNELS - 1);
                let to = out_base + lane * lane_stride;
                self.buffers[to..to + frames].fill(0.0);
                for input in inputs {
                    let from = input.0 as usize * stride + lane * lane_stride;
                    for frame in 0..frames {
                        let value = self.buffers[from + frame];
                        self.buffers[to + frame] += value;
                    }
                }
                let channels = self.output_channels as usize;
                let out_lane = channel as usize;
                if out_lane < channels {
                    for frame in 0..frames {
                        let value = self.buffers[to + frame];
                        let destination = frame * channels + out_lane;
                        if destination < self.output.len() {
                            self.output[destination] = value;
                        }
                    }
                }
            }
        }
    }
}

/// ⛔⛔ **HOW A PLAN TAKES OVER FROM THE ONE IT REPLACES** — ST1 and CRPA4.
///
/// See `crate::rack` for the device protocol. ⚠ The transport's EDGES travel
/// too: `rolling` and the last span decide the stop edge and a jump, and a
/// fresh plan that started from `rolling: false` and `span_to: 0` would miss a
/// Stop pressed on the block it arrived — or call its own arrival a jump and
/// silence every carried instrument on every rebuild.
impl crate::schedule::Handover for RenderPlan {
    type Memory = crate::rack::Carry;

    fn before_publish(&mut self, displaced: Option<&mut Self>, memory: &mut Self::Memory) {
        let misses = self
            .rack
            .resolve(displaced.map(|plan| &mut plan.rack), memory);
        self.rack.record(memory, misses);
    }

    fn take_over(&mut self, old: &mut Self) {
        self.rack.take_over(&mut old.rack);
        self.rolling = old.rolling;
        self.span_from = old.span_from;
        self.span_to = old.span_to;
        self.stop_notes = old.stop_notes;
        self.release_notes = old.release_notes;
        self.span_wraps = old.span_wraps;
        self.lap = old.lap;
        // ⛔ TASK-638: whether the devices are timed, as the engine last said —
        // a plan swapped in mid-detail goes on timing from its first span.
        self.profiling = old.profiling;
        // ⛔ TASK-384A: how heavy the lanes were, so the first block of a
        // rebuilt plan is weighed like the last block of the one it replaces —
        // per frame (R3-4), so it holds whatever length that block was.
        self.lane_ns_per_frame = old.lane_ns_per_frame;
        // ⛔ TASK-393B: the Audio ↔ MIDI glide goes on from where it stood, so a
        // rebuild in the middle of a slider drag never jumps.
        self.balance_now = old.balance_now;
        // ⛔ TASK-868: the listening correction takes over the equaliser the
        // plan before was playing — pointers swapped, nothing built or freed.
        if let (Some(mine), Some(theirs)) = (self.correction.as_mut(), old.correction.as_mut()) {
            mine.take_over(theirs);
        }
        // ⛔⛔ **AND THE COMPENSATION LINES TAKE OVER WHAT THEY WERE HOLDING**
        // — R1 (review item 4). ▶ ST1 carried the devices and not the `Delay`
        // lines levelled against them, so every swap started the lines empty:
        // the latent device kept its tail and every path compensated against it
        // went silent for the length of the compensation — at every rebuild,
        // and automation rebuilds many times a second (export too, which swaps
        // through the same scheduler). ⚠ A line is carried into the one that
        // delays the same thing by the same amount — see
        // `GraphBuilder::line_key`. A swap of two `Vec`s moves pointers:
        // nothing is allocated or freed here, and the old plan takes the new
        // plan's empty lines back to the scheduler.
        for (at, &key) in self.delay_keys.iter().enumerate() {
            // ⚠ The same position first — an unchanged graph is the ordinary
            // rebuild — and a search only when something moved.
            let from = if old.delay_keys.get(at) == Some(&key) {
                Some(at)
            } else {
                old.delay_keys.iter().position(|held| *held == key)
            };
            let Some(from) = from else {
                continue;
            };
            for lane in 0..CHANNELS {
                if let (Some(line), Some(held)) = (
                    self.delays.get_mut(at * CHANNELS + lane),
                    old.delays.get_mut(from * CHANNELS + lane),
                ) {
                    if line.delay_frames() == held.delay_frames() {
                        core::mem::swap(line, held);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// ⚠ **Every multiply pass a `Gain` makes over its buffer, counted** — R5's
    /// gate (`tests::a_still_unity_stage_makes_no_multiply_pass`). Nothing
    /// outside this crate's own tests.
    static GAIN_PASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts one multiply pass of a `Gain` — nothing outside this crate's tests.
#[inline]
fn tally_gain_pass() {
    #[cfg(test)]
    GAIN_PASSES.with(|passes| passes.set(passes.get() + 1));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The pedal's lift is a pedal change, the mod wheel is the track's
    /// modulation, and nothing else a controller says reaches a device.** A
    /// piano that rings a released note out is damped by the lift
    /// (`NoteMessage::ChangePedal`); the pedal going down is held at the door
    /// (`midiin`), and every other controller is still dropped (CC 11 and CC 74 are
    /// Wavelyne Storm's, TASK-468: the test below).
    #[test]
    fn the_pedal_lifted_is_a_pedal_change_and_no_other_controller_reaches_a_device() {
        use wavelyne_dsp::device::{Expression, NoteMessage};
        let control = |controller, value| crate::midi::Message::Control { controller, value };
        assert_eq!(note_message(control(64, 0)), Some(NoteMessage::ChangePedal));
        assert_eq!(
            note_message(control(64, 63)),
            Some(NoteMessage::ChangePedal)
        );
        assert_eq!(note_message(control(64, 64)), None);
        assert_eq!(note_message(control(64, 127)), None);
        assert_eq!(note_message(control(10, 0)), None);
        assert_eq!(
            note_message(control(1, 127)),
            Some(NoteMessage::Channel(Expression::Modulation { amount: 1.0 }))
        );
    }

    /// ⛔⛔ **CC 11 AND CC 74 REACH A DEVICE AS THEMSELVES** — TASK-468: Wavelyne Storm plays
    /// its rain on the expression pedal (CC 11) and its wind on the brightness controller (CC 74),
    /// so the door passes the two on as MIDI's own seven bits; a hosted plugin hears them as the
    /// controllers they are. ⚠ Every other controller is still dropped.
    #[test]
    fn the_expression_and_brightness_controllers_reach_a_device_as_themselves() {
        use wavelyne_dsp::device::{Expression, NoteMessage};
        let control = |controller, value| crate::midi::Message::Control { controller, value };
        for (controller, value) in [(11, 0), (11, 127), (74, 64), (74, 3)] {
            assert_eq!(
                note_message(control(controller, value)),
                Some(NoteMessage::Channel(Expression::Controller {
                    controller,
                    value
                })),
                "CC {controller} at {value}"
            );
        }
        for controller in [7, 10, 71, 91] {
            assert_eq!(
                note_message(control(controller, 90)),
                None,
                "CC {controller}"
            );
        }
    }

    /// ⛔⛔ **A NOTE-OFF'S VELOCITY REACHES A DEVICE** — TASK-437T, the last hop: `0.0 ..= 1.0`,
    /// once, and MIDI's 0 (nobody said) and 64 both the one neutral the instruments ring
    /// exactly as before at.
    #[test]
    fn a_note_offs_velocity_reaches_a_device_and_nobody_saying_is_the_default() {
        use wavelyne_dsp::device::NoteMessage;
        let off = |velocity| crate::midi::Message::NoteOff { note: 62, velocity };
        assert_eq!(
            note_message(off(20)),
            Some(NoteMessage::off_with(62, 20.0 / 127.0)),
            "⛔ the release velocity was dropped at the device seam"
        );
        assert_eq!(note_message(off(127)), Some(NoteMessage::off_with(62, 1.0)));
        assert_eq!(
            note_message(off(1)),
            Some(NoteMessage::off_with(62, 1.0 / 127.0))
        );
        for unsaid in [0, 64] {
            assert_eq!(
                note_message(off(unsaid)),
                Some(NoteMessage::off(62)),
                "MIDI's {unsaid} is the release nobody gave"
            );
        }
    }

    /// ⛔⛔ **R6-7 (488.2): A TAKE KEEPS THE RELEASE IT HEARD** — the inverse of the door above.
    /// ▶ The armed track's capture wrote every note-off at velocity 0, so a recorded note's
    /// release lane read 0 (a note held to the take's end read 64, the default), and a release a
    /// routed part or a note device gave was thrown away. ⚠ The release nobody gave is MIDI's
    /// 64, what a drawn note holds; a real lift at 0.0 is the slowest the wire says, never 0.
    #[test]
    fn a_take_keeps_the_release_velocity_it_heard() {
        use wavelyne_dsp::device::NoteMessage;
        let off = |velocity| Some(crate::midi::Message::NoteOff { note: 62, velocity });
        assert_eq!(
            captured_message(NoteMessage::off(62)),
            off(64),
            "⛔ the release nobody gave was kept as 0, not MIDI's 64"
        );
        assert_eq!(
            captured_message(NoteMessage::off_with(62, 20.0 / 127.0)),
            off(20),
            "⛔ the release velocity heard was dropped from the take"
        );
        assert_eq!(captured_message(NoteMessage::off_with(62, 1.0)), off(127));
        assert_eq!(captured_message(NoteMessage::off_with(62, 0.0)), off(1));
        assert_eq!(
            captured_message(NoteMessage::off_with(62, f32::NAN)),
            off(64)
        );
        // ⚠ And it is the door's inverse, every 7-bit value but the two that mean nobody.
        for wire in (1..=127_u8).filter(|wire| *wire != 64) {
            let heard = note_message(crate::midi::Message::NoteOff {
                note: 62,
                velocity: wire,
            })
            .expect("a note-off reaches a device");
            assert_eq!(captured_message(heard), off(wire), "MIDI's {wire}");
        }
        assert_eq!(
            captured_message(NoteMessage::on(62, 100.0 / 127.0)),
            Some(crate::midi::Message::note_on(62, 100))
        );
        assert_eq!(captured_message(NoteMessage::AllOff), None);
    }

    /// ⛔⛔ **A NOTE'S OWN TIMBRE AND PRESSURE REACH ITS OWN VOICE** — TASK-437T: the roll's
    /// per-note Mod X and Mod Y, for an instrument that takes them, as that note's
    /// `NoteMessage::Timbre` and `NoteMessage::Pressure` — never the track's wheels.
    #[test]
    fn a_notes_own_timbre_and_pressure_reach_a_device_as_that_notes() {
        use wavelyne_dsp::device::NoteMessage;
        assert_eq!(
            note_message(crate::midi::Message::NoteTimbre {
                note: 61,
                value: 127
            }),
            Some(NoteMessage::Timbre {
                note: 61,
                amount: 1.0
            })
        );
        assert_eq!(
            note_message(crate::midi::Message::NoteTimbre { note: 60, value: 0 }),
            Some(NoteMessage::Timbre {
                note: 60,
                amount: 0.0
            }),
            "a note at rest says so, as its own"
        );
        assert_eq!(
            note_message(crate::midi::Message::NotePressure {
                note: 64,
                value: 127
            }),
            Some(NoteMessage::Pressure {
                note: 64,
                amount: 1.0
            })
        );
    }

    /// ⛔⛔ **THE TRACK'S WHEELS BECOME A DEVICE'S EXPRESSION, ONCE** —
    /// TASK-381. A bend arrives in the door's semitones and with the wheel's
    /// place for a plugin; pressure and the mod wheel in `0.0 ..= 1.0`.
    #[test]
    fn the_wheels_become_a_devices_expression() {
        use wavelyne_dsp::device::{Expression, NoteMessage};
        assert_eq!(
            note_message(crate::midi::Message::PitchBend {
                semitones: -6.0,
                range: 12
            }),
            Some(NoteMessage::Channel(Expression::Bend {
                semitones: -6.0,
                position: -0.5
            }))
        );
        assert_eq!(
            note_message(crate::midi::Message::PitchBend {
                semitones: 0.0,
                range: 0
            }),
            Some(NoteMessage::Channel(Expression::Bend {
                semitones: 0.0,
                position: 0.0
            })),
            "a range of zero bends nothing, and is not a division by it"
        );
        assert_eq!(
            note_message(crate::midi::Message::ChannelPressure { value: 127 }),
            Some(NoteMessage::Channel(Expression::Pressure { amount: 1.0 }))
        );
    }

    /// ⛔⛔ **A NOTE'S OWN FINE PITCH AND PAN REACH A DEVICE ON ITS STRIKE** —
    /// TASK-398C. Cents become semitones and percent becomes `-1.0 ..= 1.0`,
    /// once; never the whole track's wheel, and never a message of its own.
    #[test]
    fn a_notes_own_pan_and_fine_pitch_reach_a_device_on_its_strike() {
        use wavelyne_dsp::device::{NoteMessage, Place};
        let struck = |pan: i8, fine: i8| {
            note_message(crate::midi::Message::NoteOn {
                note: 38,
                velocity: 127,
                pan,
                fine,
            })
        };
        let on = |pan: f32, fine: f32| {
            Some(NoteMessage::On {
                note: 38,
                velocity: 1.0,
                place: Place { pan, fine },
            })
        };
        assert_eq!(struck(100, -50), on(1.0, -0.5));
        assert_eq!(
            struck(i8::MIN, 0),
            on(-1.0, 0.0),
            "past hard left is hard left"
        );
        assert_eq!(
            note_message(crate::midi::Message::note_on(38, 127)),
            Some(NoteMessage::on(38, 1.0)),
            "a key is struck centred and in tune"
        );
    }

    /// ⛔⛔ **THE DOOR'S HALF OF A WHEEL'S ROAD TO A PLUGIN** — R3-7, the M3
    /// review of 2026-10-31.
    ///
    /// ▶ The door reads a bend as `(raw − 8192) / 8192` and the host wrote it
    /// back on another scale, so a wheel pushed full up reached a CLAP as
    /// `0x7E 0x7F`. ⛔ The contract between the two crates, which cannot see
    /// each other: the position a device is handed is `(raw − 8192) / 8192`
    /// to well inside half a step, at every range — so the host's inverse,
    /// `8192 + round(position × 8192)` (`wavelyne_host::device::Event::
    /// midi_bytes`, whose own test walks the same 16,384 positions through
    /// this arithmetic), gives back the wheel that was played.
    #[test]
    fn every_wheel_position_reaches_a_device_on_the_wheels_own_scale() {
        use wavelyne_dsp::device::{Expression, NoteMessage};
        let mut parted = Vec::new();
        for range in [2_u8, 12, 48] {
            let filter = crate::midi::Filter {
                bend_range: range,
                ..crate::midi::Filter::default()
            };
            for raw in 0..16_384_u16 {
                let bytes = [
                    0xE0,
                    u8::try_from(raw & 0x7F).unwrap_or(0),
                    u8::try_from(raw >> 7).unwrap_or(0),
                ];
                let Ok(message) = crate::midi::decode(&bytes, &filter) else {
                    panic!("the door refused a bend");
                };
                let Some(NoteMessage::Channel(Expression::Bend { position, .. })) =
                    note_message(message)
                else {
                    panic!("a bend is not a device's bend");
                };
                let step = (f64::from(position) * 8_192.0 + 8_192.0) - f64::from(raw);
                if step.abs() > 1e-3 {
                    parted.push(format!("±{range} at {raw}: {position}"));
                }
            }
        }
        assert!(
            parted.is_empty(),
            "⛔ {} wheel positions reached a device off the wheel's own scale, first {:?}",
            parted.len(),
            parted.iter().take(4).collect::<Vec<_>>()
        );
    }

    /// ⛔⛔ **A SUBTICK SURVIVES THE ROUND TRIP TO A FRAME AND BACK.**
    ///
    /// ▶ **The two directions used to be separate arithmetic 145 lines apart** —
    /// notes in through one, a take out through the other — and nothing checked
    /// that they were inverses. ⚠ A take whose notes came back a fraction of a
    /// beat off would look like sloppy playing, not like a bug.
    #[test]
    fn a_frame_and_a_subtick_are_the_same_place() {
        // A 128-frame block covering one beat at 960 ppq × 32 subticks.
        let span = Span::new(100_000, 100_000 + 960 * 32, 128);

        for frame in [0_u32, 1, 63, 127] {
            let back = span.frame_of(span.subtick_of(frame));
            assert_eq!(
                back,
                frame,
                "frame {frame} became subtick {} and came back as {back}",
                span.subtick_of(frame)
            );
        }
    }

    /// ⛔ **A STOPPED TRANSPORT HAS NO WIDTH, AND THAT IS NOT A DIVISION BY
    /// ZERO.** ⚠ `span_to == span_from` whenever the transport is stopped, which
    /// is most of the time a producer has the application open.
    #[test]
    fn a_stopped_transport_puts_everything_at_the_top_of_the_block() {
        let span = Span::new(100_000, 100_000, 128);
        assert_eq!(span.frame_of(100_000), 0);
        assert_eq!(span.frame_of(999_999), 0);
        assert_eq!(span.subtick_of(64), 100_000);
    }

    /// ⛔ **A note past the end of the block lands INSIDE it.**
    ///
    /// ⚠ One sample outside the block is a write past the end of the scratch.
    #[test]
    fn a_position_past_the_block_is_clamped_into_it() {
        let span = Span::new(0, 1_000, 128);
        assert_eq!(span.frame_of(1_000), 127);
        assert_eq!(span.frame_of(u64::MAX), 127);
        // ⚠ And before it, which a seek backwards can produce.
        assert_eq!(span.frame_of(0), 0);
    }

    /// ⛔ **Velocity converts once at each seam, and comes back.**
    #[test]
    fn a_velocity_survives_the_round_trip() {
        for wire in [1_u8, 64, 100, 127] {
            assert_eq!(wire_velocity(velocity_of(wire)), wire);
        }
        // ⚠ A device answering outside the range is clamped, not wrapped — a
        // `u8` cast of 2.0 × 127 would be 254, which is not a velocity.
        assert_eq!(wire_velocity(2.0), 127);
        assert_eq!(wire_velocity(-1.0), 0);
    }

    /// Capture ch0 → gain → emit ch0. The smallest graph that carries a signal.
    fn passthrough(gain: f32) -> GraphBuilder {
        let mut builder = GraphBuilder::new();
        let capture = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let fader = builder.add(
            NodeKind::Gain {
                gain,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[capture],
        );
        builder.add(NodeKind::Emit { channel: 0 }, &[fader]);
        builder
    }

    #[test]
    fn a_plan_runs_its_nodes_in_dependency_order() {
        let plan = passthrough(1.0).build(128).expect("builds");
        let order: Vec<NodeKind> = plan.steps().iter().map(|step| step.kind).collect();
        assert!(matches!(order[0], NodeKind::Capture { .. }));
        assert!(matches!(order[1], NodeKind::Gain { .. }));
        assert!(matches!(order[2], NodeKind::Emit { .. }));
    }

    /// ⛔⛔ **A SPAN IS TOLD ITS METER AND ITS SECONDS FROM ITS OWN TICK** —
    /// `RenderPlan::place`, the one door the engine and the bounce share.
    /// ⚠ A span at bar 2 is in the 7/8 that starts there, and two seconds in at
    /// 120 bpm — a subtick handed where a tick belongs is 65 536 times further.
    #[test]
    fn a_placed_span_is_told_its_meter_and_seconds_from_its_own_tick() {
        use crate::transport::{TimeSignature, TimeSignatureMap, Transport, SUBTICKS_PER_TICK};
        let mut transport = Transport::new(48_000);
        let bar_two = u64::from(crate::transport::PPQ) * 4;
        let mut signatures = TimeSignatureMap::new(TimeSignature::new(4, 4));
        signatures.set(bar_two, TimeSignature::new(7, 8));
        transport.set_signatures(signatures);
        let mut plan = passthrough(1.0).build(128).expect("builds");

        plan.place(&transport, 0, bar_two * SUBTICKS_PER_TICK);
        assert_eq!(plan.time_sig(), (4, 4), "bar 1 is in 4/4");
        let at = bar_two * SUBTICKS_PER_TICK;
        plan.place(&transport, at, at + SUBTICKS_PER_TICK);
        assert_eq!(
            plan.time_sig(),
            (7, 8),
            "⛔ the span at bar 2 was told bar 1's meter"
        );
        assert!(
            (plan.seconds() - transport.tempo().seconds_at(bar_two)).abs() < 1e-9,
            "⛔ the seconds were not taken at the span's own tick: {}",
            plan.seconds()
        );
        assert!((plan.tempo_bpm() - transport.tempo().bpm_at(bar_two)).abs() < 1e-9);
    }

    #[test]
    fn a_signal_reaches_the_output_at_the_gain_it_was_given() {
        let mut plan = passthrough(0.5).build(4).expect("builds");
        let input = [1.0_f32, 1.0, 1.0, 1.0];
        let mut output = [0.0_f32; 4];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert_eq!(rendered, 4);
        for sample in output {
            assert!((sample - 0.5).abs() < 1e-6, "got {sample}");
        }
    }

    #[test]
    fn unity_gain_is_exactly_unity() {
        // ⛔ Build Philosophy §5: the number drawn is the number produced. A
        // fader at 0 dB that is really at 0.999 is a mixer that quietly loses a
        // fraction of a decibel per stage, and it compounds.
        let mut plan = passthrough(1.0).build(4).expect("builds");
        let input = [0.25_f32, -0.5, 0.75, -1.0];
        let mut output = [0.0_f32; 4];
        plan.process(
            &input,
            1,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert_eq!(output, input);
    }

    /// One block of `[0.25, -0.5, 0.75, -1.0]` through `plan`: how many
    /// multiply passes its `Gain`s made, and what came out.
    fn passes_through(plan: &mut RenderPlan) -> (usize, [f32; 4]) {
        let input = [0.25_f32, -0.5, 0.75, -1.0];
        let mut output = [0.0_f32; 4];
        GAIN_PASSES.with(|passes| passes.set(0));
        plan.process(
            &input,
            1,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        (GAIN_PASSES.with(std::cell::Cell::get), output)
    }

    /// Capture ch0 → a track's Audio ↔ MIDI balance stage → emit ch0.
    fn balance_stage(side: crate::balance::Side) -> RenderPlan {
        let mut builder = GraphBuilder::new();
        let capture = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let stage = builder.add(
            NodeKind::Gain {
                gain: 1.0,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: Some(side),
            },
            &[capture],
        );
        builder.add(NodeKind::Emit { channel: 0 }, &[stage]);
        builder.build(4).expect("builds")
    }

    /// ⛔⛔ **A STILL, UNITY STAGE HANDS ITS SUM ON WITHOUT A MULTIPLY PASS** —
    /// R5, the M4 code review (398.2, 2026-11-02). ▶ The Audio ↔ MIDI balance
    /// stage sits on every track, and at the slider's centre — where it
    /// nearly always is — it multiplied every sample of every block by 1.0;
    /// so did a 0 dB fader at centre on the balance law. ⚠ The bits are the
    /// same either way: what this counts is the pass.
    #[test]
    fn a_still_unity_stage_makes_no_multiply_pass() {
        use crate::balance::{Balance, Side};
        let input = [0.25_f32, -0.5, 0.75, -1.0];
        // No balance attached — every export — and the live slider at centre.
        let mut export = balance_stage(Side::Midi);
        assert_eq!(
            passes_through(&mut export),
            (0, input),
            "⛔⛔ a unity balance stage multiplied every sample by 1.0"
        );
        let mut live = balance_stage(Side::Audio);
        live.set_balance(Arc::new(Balance::new()));
        assert_eq!(passes_through(&mut live), (0, input));
        // A 0 dB fader at centre on the balance law, too.
        let mut fader = passthrough(1.0).build(4).expect("builds");
        assert_eq!(passes_through(&mut fader), (0, input));

        // ⚠ The control: a stage that changes the signal still makes its
        // pass, and the count sees it.
        let mut half = passthrough(0.5).build(4).expect("builds");
        let (passes, output) = passes_through(&mut half);
        assert!(passes >= 1, "the count saw no pass at all");
        assert!((output[0] - 0.125).abs() < 1e-6, "{output:?}");
        // And a slider moved off the centre glides — one pass, never the
        // multiply by 1.0 before it.
        let mut moved = balance_stage(Side::Audio);
        let balance = Arc::new(Balance::new());
        balance.set(0.5);
        moved.set_balance(balance);
        let (passes, output) = passes_through(&mut moved);
        assert_eq!(passes, 1, "the glide is the one pass");
        assert!(output[3] > -1.0 && output[3] < 0.0, "{output:?}");
    }

    #[test]
    fn a_bus_sums_its_inputs() {
        let mut builder = GraphBuilder::new();
        let left = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let right = builder.add(NodeKind::Capture { channel: 1 }, &[]);
        let bus = builder.add(NodeKind::Sum, &[left, right]);
        builder.add(NodeKind::Emit { channel: 0 }, &[bus]);

        let mut plan = builder.build(2).expect("builds");
        // Interleaved stereo: [L0, R0, L1, R1].
        let input = [0.25_f32, 0.5, 0.25, 0.5];
        let mut output = [0.0_f32; 2];
        plan.process(
            &input,
            2,
            &mut output,
            1,
            2,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert!((output[0] - 0.75).abs() < 1e-6);
        assert!((output[1] - 0.75).abs() < 1e-6);
    }

    #[test]
    fn a_node_never_writes_the_buffer_it_is_reading() {
        // ⛔ THE allocator invariant `process` depends on. Watched failing: with
        // the free-list release moved above the output `pop`, the gain node is
        // handed its own input buffer and this goes red — and so does
        // `a_signal_reaches_the_output_at_the_gain_it_was_given`, because the
        // node reads what it has already zeroed.
        let mut builder = GraphBuilder::new();
        let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let a = builder.add(
            NodeKind::Gain {
                gain: 2.0,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[source],
        );
        let b = builder.add(
            NodeKind::Gain {
                gain: 3.0,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[a],
        );
        builder.add(NodeKind::Emit { channel: 0 }, &[b]);

        let plan = builder.build(64).expect("builds");
        for step in plan.steps() {
            assert!(
                !step.inputs.contains(&step.output),
                "{:?} writes a buffer it reads",
                step.node
            );
        }
    }

    #[test]
    fn a_long_chain_reuses_buffers_instead_of_taking_one_each() {
        // ⛔ The whole point of the linear scan. Sixty-four tracks into a bus
        // needs a handful of buffers; one per node would be sixty-six blocks of
        // scratch and sixty-six cache lines walked per sample.
        let mut builder = GraphBuilder::new();
        let mut previous = builder.add(NodeKind::Silence, &[]);
        for _ in 0..64 {
            previous = builder.add(
                NodeKind::Gain {
                    gain: 1.0,
                    pan: 0.0,
                    pan_law: PanLaw::Balance,
                    automation: None,
                    balance: None,
                },
                &[previous],
            );
        }
        builder.add(NodeKind::Emit { channel: 0 }, &[previous]);

        let plan = builder.build(128).expect("builds");
        assert_eq!(plan.steps().len(), 66);
        assert!(
            plan.buffer_count() <= 3,
            "a straight chain took {} buffers",
            plan.buffer_count()
        );
    }

    #[test]
    fn a_cycle_is_refused_and_names_the_nodes_in_it() {
        let mut builder = GraphBuilder::new();
        let a = builder.add(NodeKind::Sum, &[]);
        let b = builder.add(NodeKind::Sum, &[a]);
        builder.add(NodeKind::Emit { channel: 0 }, &[b]);
        // Route b back into a: a send feeding its own source.
        builder.nodes[a.0 as usize].inputs.push(b);

        match builder.build(128) {
            Err(BuildError::Cycle(nodes)) => {
                // ⚠ Named, not a bare "invalid graph". The user built this and
                // has to be able to find it.
                assert!(nodes.contains(&a) && nodes.contains(&b), "{nodes:?}");
            }
            other => panic!("expected a cycle, got {other:?}"),
        }
    }

    #[test]
    fn an_input_that_does_not_exist_is_refused_before_the_sort() {
        let mut builder = GraphBuilder::new();
        builder.add(NodeKind::Emit { channel: 0 }, &[NodeId(99)]);
        // ⚠ `unwrap_err`, not `assert_eq!` on the whole `Result`. Comparing
        // the `Ok` side would need `PartialEq` on `RenderPlan`, and a derived
        // one would compare megabytes of scratch — an equality that is slow,
        // meaningless, and would quietly become part of the public API.
        assert_eq!(
            builder.build(128).unwrap_err(),
            BuildError::UnknownInput {
                node: NodeId(0),
                input: NodeId(99)
            }
        );
    }

    #[test]
    fn a_graph_with_nothing_to_play_through_is_refused() {
        let mut builder = GraphBuilder::new();
        builder.add(NodeKind::Silence, &[]);
        assert_eq!(builder.build(128).unwrap_err(), BuildError::NoOutput);
    }

    #[test]
    fn a_block_larger_than_the_plan_is_clamped_and_reported() {
        // ⛔ Growing the scratch here would be an allocation on the audio
        // thread. The clamp is returned so TASK-035's handler can rebuild rather
        // than a short block being rendered in silence.
        let mut plan = passthrough(1.0).build(64).expect("builds");
        let input = [1.0_f32; 256];
        let mut output = [0.0_f32; 256];
        assert_eq!(
            plan.process(
                &input,
                1,
                &mut output,
                1,
                256,
                &crate::meter::Meters::new(0),
                &crate::taps::Taps::none(),
            ),
            64
        );
    }

    #[test]
    fn a_capture_channel_the_device_does_not_have_is_silence() {
        // An interface that reconnects with two inputs where it had eight.
        let mut builder = GraphBuilder::new();
        let missing = builder.add(NodeKind::Capture { channel: 7 }, &[]);
        builder.add(NodeKind::Emit { channel: 0 }, &[missing]);

        let mut plan = builder.build(4).expect("builds");
        let input = [0.5_f32; 8]; // 4 frames of stereo
        let mut output = [9.0_f32; 4];
        plan.process(
            &input,
            2,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert_eq!(output, [0.0; 4]);
    }

    #[test]
    fn an_emit_channel_the_device_does_not_have_writes_nothing() {
        let mut builder = GraphBuilder::new();
        let source = builder.add(NodeKind::Silence, &[]);
        builder.add(NodeKind::Emit { channel: 5 }, &[source]);

        let mut plan = builder.build(4).expect("builds");
        let mut output = [7.0_f32; 4];
        plan.process(
            &[],
            0,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        // ⚠ Untouched, not zeroed. Writing outside the channels the device has
        // would be writing over somebody else's lane.
        assert_eq!(output, [7.0; 4]);
    }

    #[test]
    fn too_many_nodes_is_refused_with_the_count() {
        let mut builder = GraphBuilder::new();
        for _ in 0..=MAX_NODES {
            builder.add(NodeKind::Silence, &[]);
        }
        assert_eq!(
            builder.build(128).unwrap_err(),
            BuildError::TooManyNodes(MAX_NODES + 1)
        );
    }

    #[test]
    fn a_thousand_tracks_build_and_render() {
        // ⚠ Not a performance test — `tests/audio_thread.rs` owns the budget.
        // This asserts the *shape* holds at scale: the topological sort, the
        // buffer allocator and the free list all still produce a plan that
        // renders, at a size the ceiling above claims to allow.
        let mut builder = GraphBuilder::new();
        let mut faders = Vec::with_capacity(1_000);
        for _ in 0..1_000 {
            let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
            faders.push(builder.add(
                NodeKind::Gain {
                    gain: 0.001,
                    pan: 0.0,
                    pan_law: PanLaw::Balance,
                    automation: None,
                    balance: None,
                },
                &[source],
            ));
        }
        let bus = builder.add(NodeKind::Sum, &faders);
        builder.add(NodeKind::Emit { channel: 0 }, &[bus]);

        let mut plan = builder.build(64).expect("a thousand tracks build");

        // ⛔ **A wide bus costs one buffer per contributor, and this asserts
        // that rather than wishing otherwise.** Every fader feeds the same sum,
        // so every one of them is live when it runs. The first version of this
        // test asserted `< 64` — carried over from the module comment, which was
        // written against a *chain* and was simply wrong about fan-in. It went
        // red immediately, which is the only reason the claim was ever checked.
        //
        // ⚠ The bound that matters is the memory, so that is what is bounded
        // here: at a 512-frame block this plan is about 2 MB of scratch.
        let contributors = 1_000;
        assert!(
            plan.buffer_count() <= contributors + 4,
            "a thousand tracks took {} buffers, which is more than one each",
            plan.buffer_count()
        );
        let scratch_bytes = plan.buffer_count() * 512 * size_of::<f32>();
        assert!(
            scratch_bytes < 4 * 1024 * 1024,
            "a thousand tracks would need {scratch_bytes} bytes of scratch at 512 frames"
        );

        let input = [1.0_f32; 64];
        let mut output = [0.0_f32; 64];
        plan.process(
            &input,
            1,
            &mut output,
            1,
            64,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        // 1 000 sources at 0.001 gain summed into one bus.
        assert!((output[0] - 1.0).abs() < 1e-3, "got {}", output[0]);
    }

    #[test]
    fn a_node_reading_the_same_input_twice_does_not_corrupt_the_free_list() {
        // ⚠ A stereo channel summed into a mono bus twice — a real routing, and
        // the case where a naive free-list push would return one buffer twice
        // and hand two live nodes the same scratch.
        let mut builder = GraphBuilder::new();
        let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let doubled = builder.add(NodeKind::Sum, &[source, source]);
        builder.add(NodeKind::Emit { channel: 0 }, &[doubled]);

        let mut plan = builder.build(4).expect("builds");
        let input = [0.25_f32; 4];
        let mut output = [0.0_f32; 4];
        plan.process(
            &input,
            1,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        for sample in output {
            assert!((sample - 0.5).abs() < 1e-6, "got {sample}");
        }
    }
}
