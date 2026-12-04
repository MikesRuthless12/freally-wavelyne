//! ⛔ **Where a stock device actually runs** — the half of Phase 7 that makes
//! the other half audible.
//!
//! ▶ **This module exists because of what this project keeps finding.** Four
//! times in three phases a whole mechanism has been correct with nothing
//! assembling it: `pdc.rs` did the arithmetic and no `Delay` node was ever
//! built; the mixer edited a project nothing committed; four features had no
//! control. `wavelyne-dsp` could have been the fifth — seventy-five devices, a
//! registry, a gate suite, and not one sample of audio going through any of
//! them in the shipped application.
//!
//! ⛔ **So the rack is built by the same call that builds the render plan**, it
//! lives in the plan, and `Mixer::to_graph` is the only thing that fills it.
//! `tests/one_door_to_a_stock_device.rs` asserts that.
//!
//! ## ⚠ `f32` outside, `f64` inside, and one conversion per block
//!
//! The graph's buffers are `f32` — that is what a device driver hands over and
//! what the scratch is sized for. Every device in `wavelyne-dsp` runs in `f64`,
//! because a resonant filter's integrator state does not survive single
//! precision. So a block is widened on the way in and narrowed on the way out,
//! into a buffer allocated at build. ⛔ Doing it any other way means either an
//! allocation per block or a filter that drifts.
//!
//! ## ⛔⛔ A running device outlives the plan it was built for (ST1 / SPA5 / SP24)
//!
//! ▶ **Every plan rebuild used to build every stock device from scratch.** A
//! plan is rebuilt on every fader move, every knob, every pan — and, while the
//! transport rolls, on every automation pass fifty times a second. So every
//! reverb tail, compressor envelope and held instrument voice in the session was
//! reset constantly during playback, and the factory instrument cost more than a
//! second to rebuild on each of those edits. This comment used to say *"a
//! rebuild therefore resets a device's state … the existing design's
//! behaviour"*; it is not the behaviour any more.
//!
//! ⛔ **The rule: a device is MOVED from the plan being replaced into the plan
//! replacing it, by pointer, at the swap — and nothing is built for it.** Three
//! phases, and only the last is on the audio thread:
//!
//! ```text
//!  1 BUILD    (scheduler thread)  GraphBuilder::rack_device
//!     key in the scheduler's memory, same type / rate / block, and either the
//!     same controls or controls that may move live?  → a WANTED slot, no device
//!     otherwise                                       → registry::build, as ever
//!  2 PUBLISH  (scheduler thread)  Scheduler::publish → DeviceRack::resolve
//!     the plan still sitting untaken in the slot (never heard)  → its OWN
//!         devices are moved across here, off the audio thread, controls applied
//!     otherwise the last published plan IS the one playing     → WANTED becomes
//!         FROM(index into that plan)
//!  3 SWAP     (audio thread)      AudioSide::take_pending → DeviceRack::take_over
//!     FROM(k): `Option::take` the Box out of the old plan's slot k, move only the
//!     controls that differ, read the latency back. The old plan — now holding
//!     empty slots and whatever nobody inherited — retires to the scheduler,
//!     which frees it. ⛔ Pointer moves and `set_param` on an EFFECT; no
//!     allocation, no free, no lock.
//! ```
//!
//! ⚠ **Why FROM is an index fixed at publish rather than a key looked up at the
//! swap**: the index is resolved against the plan the audio thread will
//! actually be holding. `publish` takes back any plan the audio thread never
//! took BEFORE it posts the new one, so the plan in the slot is always relative
//! to the one playing — see `schedule`'s `Handover`. Looking keys up on the
//! audio thread would work too, and would be a hash or a search in the callback
//! for nothing.
//!
//! ⛔ **An INSTRUMENT's controls are never moved on the audio thread.** Four of
//! them (`modelled_synth`, `multisampler`, `section_player`, `instrument_rack`) rebuild an engine, a zone
//! map or a player inside `set_param` and say so — *"off the audio thread"*. So
//! an instrument whose controls changed is built fresh, off the thread, exactly
//! as before; one whose controls did NOT change (a fader move, an automation
//! pass, another device's knob) is carried and keeps its voices. An effect's or
//! a note device's `set_param` is a clamp and a store, and
//! `tests/audio_thread.rs` holds every one of them to zero allocations.
//!
//! ⚠ **A carried device's LATENCY is read back after the swap**, into a
//! [`Report`] the scheduler can see. The plan was compensated with the latency
//! the device had under its OLD controls; if the new ones moved it (a
//! look-ahead knob), [`Carry::latency_moved`] says so and the seam builds one
//! more plan with the right figure. A carry that could not be completed says
//! the same thing through [`Report::rebuild`], and the next plan builds that
//! device fresh — self-healing rather than silently wrong.

use core::fmt;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use wavelyne_dsp::device::{Block, Context, Domain, StockDevice};

/// ⛔ **Which device this is, across plans.**
///
/// ⚠ Per INSTANCE: two reverbs on one strip are two tails. See
/// [`crate::mixer::StockSlot::key`].
///
/// ⛔⛔ **TWO KINDS, AND NEITHER CAN BE SPELLED AS THE OTHER** — SEC-5. ▶ A
/// strip's own section used to be keyed by sixteen bytes made from its
/// channel's id, in the same space as the project's `DeviceId` bytes, on the
/// promise that a v4 UUID's variant bits could never match them. Nothing held
/// a project to v4: a room peer or a crafted file could give a device exactly
/// a strip's key, and the second user of a key is built fresh on every plan —
/// so every fader move cut that strip's room and echo, or reset that device. ⚠
/// A kind in the key makes the collision unrepresentable rather than unlikely,
/// and nothing that is saved or synced carries a key: it lives in memory, for
/// the length of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKey {
    /// A device on a chain: the project's `DeviceId`, as its sixteen bytes.
    Device([u8; 16]),
    /// ⛔ A strip's own seven effects, by its channel — see
    /// `crate::mixer::Channel::strip_key`.
    Strip(crate::mixer::ChannelId),
}

/// ⛔ **What the audio thread tells the scheduler about a carried device.**
///
/// ⚠ Shared by every plan in one device's lineage — built once, with the
/// device, and cloned (an `Arc`, off the audio thread) into each plan that
/// carries it. The audio thread only ever STORES into it.
#[derive(Debug, Default)]
pub struct Report {
    /// The latency the device declared after this plan's controls were applied.
    observed: AtomicU32,
    /// ⛔ **The carry could not be completed** — a control the audio thread
    /// was not allowed to move, or no device where one was expected. The next
    /// plan builds this device fresh rather than carrying a wrong one for ever.
    rebuild: AtomicBool,
}

impl Report {
    fn new(latency: u32) -> Arc<Self> {
        Arc::new(Self {
            observed: AtomicU32::new(latency),
            rebuild: AtomicBool::new(false),
        })
    }

    /// The latency last read back from the device.
    #[must_use]
    pub fn observed(&self) -> u32 {
        self.observed.load(Ordering::Acquire)
    }

    /// Whether the next plan must build this device fresh.
    #[must_use]
    pub fn rebuild(&self) -> bool {
        self.rebuild.load(Ordering::Acquire)
    }
}

/// ⛔ **What one device in the last published plan was**, for the builder to
/// decide whether to carry it.
#[derive(Clone, Debug)]
pub(crate) struct Carried {
    /// Its slot in that plan.
    index: u32,
    type_id: &'static str,
    sample_rate: f64,
    max_block: usize,
    /// The controls that plan asked for.
    params: Arc<[f64]>,
    /// ⛔ TASK-378: the fingerprint of the device's own data that plan asked
    /// for ([`state_print`]) — a drawn envelope changed is built fresh.
    state_print: u64,
    /// Whether its controls may be moved on the audio thread.
    live_params: bool,
    /// ⛔ TASK-679D: the controls that never move on the audio thread
    /// ([`StockDevice::param_is_realtime`]) — see [`Stock::fixed`].
    fixed: Arc<[usize]>,
    /// ⛔ TASK-416: whether it has a side-chain input — see [`Stock::keyed`].
    keyed: bool,
    /// ⛔ Whether it hears its track's notes — see [`Stock::noted`].
    noted: bool,
    /// The latency that plan was compensated with.
    assumed: u32,
    report: Arc<Report>,
}

/// ⛔⛔ **A FINGERPRINT OF A DEVICE'S OWN DATA** — TASK-378 (`Device::state`,
/// `StockDevice::load_state`). FNV-1a over the bytes; the empty block is 0.
///
/// ▶ The carry needs one question answered — *is this the data the running
/// device was handed?* — and keeping a copy of every block in the plan's
/// memory to compare would be a copy per device per rebuild. ⚠ A
/// fingerprint, not the bytes: two different blocks colliding on 64 bits is
/// not a thing a producer drawing shapes will meet.
#[must_use]
pub fn state_print(state: &[u8]) -> u64 {
    if state.is_empty() {
        return 0;
    }
    state.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// ⛔⛔ **A FINGERPRINT OF THE FILES A DEVICE WAS HANDED** — TASK-380D
/// (`StockDevice::load_sample`): each slot's decoded file by its `Arc`'s
/// address, which the app's cache keeps for as long as the file is the same.
/// ⚠ No file anywhere is 0, so every other device's print is unchanged.
#[must_use]
pub fn samples_print(samples: &[Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>]) -> u64 {
    samples
        .iter()
        .enumerate()
        .filter_map(|(slot, sample)| sample.as_ref().map(|data| (slot, data)))
        .fold(0_u64, |hash, (slot, data)| {
            let address = std::sync::Arc::as_ptr(data) as usize as u64;
            (hash ^ address ^ ((slot as u64) << 48)).wrapping_mul(0x0000_0100_0000_01B3)
        })
}

/// ⛔⛔ **THE SCHEDULER'S MEMORY OF THE LAST PLAN IT PUBLISHED** — what the
/// builder may carry, and where each device is.
///
/// ⚠ `Default` is "nothing to carry", which is what a bounce, a freeze, a test
/// and the first plan of every stream want: every device is built fresh.
#[derive(Clone, Debug, Default)]
pub struct Carry {
    devices: HashMap<DeviceKey, Carried>,
    /// ⚠ A plan was published with a device it could not resolve; the next
    /// build must not trust this memory for it — see [`Self::latency_moved`].
    stale: bool,
    /// ⛔ **A plan has been published through the scheduler this memory
    /// belongs to** — see [`Self::has_published`].
    published: bool,
}

impl Carry {
    /// ⛔ **Nothing to carry** — every device is built fresh.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// ⛔⛔ **Is a plan built now joining audio somebody is already hearing?**
    /// True once anything has been published through this memory's scheduler
    /// — the live stream after its first plan, a bounce after ITS first.
    ///
    /// ⚠ `false` for [`Self::none`]: an offline render's first plan, a
    /// freeze, a test — and the first plan of every stream. That is where a
    /// device built fresh is SETTLED at its controls (CRD16): nobody has heard
    /// anything yet. After it, a strip placed for the first time has been heard
    /// all along — as bypass — so it glides in from zero instead; see
    /// `GraphBuilder::add_strip`.
    #[must_use]
    pub fn has_published(&self) -> bool {
        self.published
    }

    /// ⛔ **Did the last published plan place `key` as a `type_id`?** — what
    /// keeps a strip in a live plan after its last knob reaches zero, while
    /// its tail rings out (CRR-1). See `Mixer::to_graph_carrying`.
    pub(crate) fn holds(&self, key: DeviceKey, type_id: &str) -> bool {
        self.devices
            .get(&key)
            .is_some_and(|carried| carried.type_id == type_id)
    }

    /// How many devices the last published plan could hand on.
    #[must_use]
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    /// ⛔⛔ **Does the plan that is playing need rebuilding?** Off the audio
    /// thread; the seam polls it.
    ///
    /// ⚠ True when a carried device's latency moved under its new controls (the
    /// plan's compensation is now wrong), when a carry could not be completed,
    /// or when a plan was published with a device it could not resolve. One
    /// more build fixes all three, because the builder reads the same reports.
    #[must_use]
    pub fn latency_moved(&self) -> bool {
        self.stale
            || self.devices.values().any(|carried| {
                carried.report.observed() != carried.assumed || carried.report.rebuild()
            })
    }

    /// ⛔ **Whether `key` can be carried into a plan asking for this.**
    pub(crate) fn carries(
        &self,
        key: DeviceKey,
        type_id: &str,
        params: &[f64],
        state: u64,
        sample_rate: f64,
        max_block: usize,
    ) -> Option<&Carried> {
        self.devices.get(&key).filter(|carried| {
            carried.type_id == type_id
                && carried.sample_rate.to_bits() == sample_rate.to_bits()
                && carried.max_block == max_block
                && !carried.report.rebuild()
                // ⛔ TASK-378: its own data is never moved on the audio
                // thread — changed, it is built fresh and handed the new.
                && carried.state_print == state
                // ⛔ An instrument's controls never move on the audio thread —
                // see the module header. Changed, it is built fresh.
                && (carried.live_params || same_controls(&carried.params, params))
                // ⛔ TASK-679D: a control that builds or lets go memory (a
                // quality switch) moved — built fresh, here, off the audio thread.
                && same_at(&carried.params, params, &carried.fixed)
        })
    }
}

/// Two control lists, compared bit for bit. ⚠ Bits, so a `-0.0` knob is not
/// the same as a `0.0` one to the one question that matters: must it move?
fn same_controls(had: &[f64], want: &[f64]) -> bool {
    had.len() == want.len()
        && had
            .iter()
            .zip(want)
            .all(|(had, want)| had.to_bits() == want.to_bits())
}

/// The controls at `indices`, compared bit for bit as [`same_controls`] does.
/// ⚠ A control one list has and the other does not counts as moved: the
/// device is built fresh, which is never wrong, only slower.
fn same_at(had: &[f64], want: &[f64], indices: &[usize]) -> bool {
    indices.iter().all(|&index| {
        had.get(index).map(|value| value.to_bits()) == want.get(index).map(|value| value.to_bits())
    })
}

/// ⛔⛔ **MOVES EVERY CONTROL THAT DIFFERS** — and answers whether one it was
/// not `allowed` to move did.
///
/// ⚠ **Allocates nothing**: it reads the spec's static defaults for an index one
/// list has and the other does not (a project writes the controls it knows,
/// and `Empty means the defaults`). Called on the audio thread with `allowed`
/// set from [`Stock::live_params`] and `live` set, and off it with `allowed =
/// true` and `live` clear. ⛔ TASK-679D: with `live` set, a control the device
/// keeps off the audio thread ([`StockDevice::param_is_realtime`]) is refused
/// too — the carry already builds such a device fresh, so this is the guard.
fn move_controls(
    device: &mut dyn StockDevice,
    had: &[f64],
    want: &[f64],
    allowed: bool,
    live: bool,
) -> bool {
    let spec = device.spec();
    let mut refused = false;
    for index in 0..had.len().max(want.len()) {
        // ⚠ A list that stops before `index` means what an old project meant there
        // (`registry::MOVED_DEFAULTS`), else the default.
        let default = crate::graph::registry::moved_default(spec, index)
            .unwrap_or_else(|| spec.params.get(index).map_or(0.0, |param| param.default));
        let from = had.get(index).copied().unwrap_or(default);
        let to = want.get(index).copied().unwrap_or(default);
        if from.to_bits() == to.to_bits() {
            continue;
        }
        if allowed && (!live || device.param_is_realtime(index)) {
            device.set_param(index, to);
        } else {
            refused = true;
        }
    }
    refused
}

/// ⛔ **Hands a device on from a plan nobody heard** — phase 2, the scheduler
/// thread.
///
/// ⚠ Either the device itself (the untaken plan owned it: built fresh, or
/// handed on to it the same way), moved and brought up to this plan's controls
/// HERE, where any `set_param` is allowed — or the untaken plan's own claim on
/// the playing one, which this plan inherits instead. Answers whether `stock`
/// now has somewhere to get its device from.
fn hand_on(from: &mut Stock, stock: &mut Stock) -> bool {
    match from.source {
        Source::Owned => {
            let Some(mut device) = from.device.take() else {
                return false;
            };
            move_controls(device.as_mut(), &from.params, &stock.params, true, false);
            // ⛔ CRD16: a device in a plan nobody heard has never processed a
            // sample, so it starts at THIS plan's controls — exactly as one
            // built fresh does (`rack_device`). ⚠ Never on the swap: a device
            // that is playing glides. ⚠ **Nor a device built to glide IN**
            // (`glides_in`, a strip placed during live play): it starts where it
            // was built — at zero — and glides to this plan's controls, as it
            // would have glided to the unheard plan's.
            if !from.glides_in {
                device.settle();
            }
            stock.glides_in = from.glides_in;
            let latency = device.latency_samples();
            stock.report.observed.store(latency, Ordering::Release);
            stock.device = Some(device);
            stock.source = Source::Owned;
            true
        }
        Source::From(at) => {
            stock.source = Source::From(at);
            // ⚠ Consumed: the untaken plan is about to be freed, and nothing
            // else may claim the same device through it.
            from.source = Source::Missing;
            true
        }
        Source::Wanted | Source::Missing => false,
    }
}

/// ⛔ **May this device's controls move on the audio thread?**
///
/// ⚠ **Not for an instrument**: four of them do real work in `set_param` —
/// see the module header. ▶ The finer answer belongs on `StockDevice` itself
/// (`param_is_realtime(index)`), and when it exists this is where it is read.
fn live_params(device: &dyn StockDevice) -> bool {
    !matches!(device.spec().domain, Domain::Instrument)
}

/// ⛔ **Where a stock slot's device is, right now.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// It holds its own device.
    Owned,
    /// The builder expects the running one; `resolve` decides where it is.
    Wanted,
    /// Take it from this slot of the plan being replaced, at the swap.
    From(u32),
    /// ⚠ Nothing to take. Renders as a missing device, and its [`Report`]
    /// asks for a fresh one.
    Missing,
}

/// ⛔ **One of Wavelyne's own devices, and what it needs to be carried.**
struct Stock {
    /// ⚠ `None` between build and swap for a carried slot, and after the
    /// device has been handed on.
    device: Option<Box<dyn StockDevice>>,
    type_id: &'static str,
    key: Option<DeviceKey>,
    /// ⛔ The controls this plan wants — and, once `device` is here, has.
    params: Box<[f64]>,
    /// ⛔ TASK-378: the fingerprint of the own data it was handed.
    state_print: u64,
    sample_rate: f64,
    max_block: usize,
    source: Source,
    /// Whether its controls may be moved on the audio thread.
    live_params: bool,
    /// ⛔ TASK-679D: **the controls that never move on the audio thread** — the
    /// ones its device answers `false` to [`StockDevice::param_is_realtime`]
    /// for, asked as it was built: a quality switch that builds or lets go
    /// memory. One of them changed, the device is built fresh rather than
    /// carried. Empty for nearly every device.
    fixed: Arc<[usize]>,
    /// ⛔⛔ **Whether its device has a side-chain input** — TASK-416,
    /// `StockDevice::takes_key`, read from the device as it was built and
    /// carried with it, so a slot that takes over the RUNNING device (which is
    /// not here until the swap) still answers. ⚠ What the graph asks before it
    /// routes a key — never the registry: this crate builds devices through
    /// one door and asks the roster nothing else.
    keyed: bool,
    /// ⛔⛔ **Whether its device hears its track's notes** — `StockDevice::takes_notes`, read from
    /// the device as it was built and carried with it, exactly as [`Self::keyed`] is.
    noted: bool,
    /// ⛔⛔ **The notes its track handed it for the block it is about to run** — written by the
    /// track's instrument node ([`DeviceRack::hand_notes`]), read by the device's own block
    /// ([`Self::run`]) and emptied there, so a note is heard once.
    ///
    /// ⚠ **Room is made off the audio thread, and only for a device a track hands notes to**
    /// ([`DeviceRack::open_notes`]): every other slot's is a `Vec` that never allocated, and an
    /// audio track costs nothing.
    heard: Vec<wavelyne_dsp::device::TimedNote>,
    /// ⛔ **Built at zero, to glide to its controls rather than be settled at
    /// them** — a strip placed while the stream was already heard. See
    /// [`Carry::has_published`] and [`hand_on`], which must not settle it.
    glides_in: bool,
    /// The latency this plan was compensated with.
    assumed: u32,
    report: Arc<Report>,
    /// ⛔⛔ **Where its card's live face is, if one is shown** — TASK-414,
    /// [`crate::faces::Shown`]. Resolved on the audio thread only when the
    /// bank's generation moves; a fresh slot resolves on its first block.
    shown: crate::faces::Shown,
    /// ⛔⛔ TASK-679D: **how many frames in a row it has been handed silence and
    /// answered silence, the transport stopped** — see [`REST_AFTER_SECONDS`].
    /// The audio thread counts it in [`Self::run`]; it goes with the device
    /// into the plan that takes it over ([`DeviceRack::take_over`]).
    quiet: u64,
}

impl Stock {
    /// ⚠ Whether a device built for `other` can serve this slot.
    fn fits(&self, other: &Self) -> bool {
        self.type_id == other.type_id
            && self.sample_rate.to_bits() == other.sample_rate.to_bits()
            && self.max_block == other.max_block
    }

    /// ⛔ **A slot with nothing in it** — TASK-384A: what a lane holds between
    /// blocks, and what the plan's rack holds while the lane has the device.
    /// ⚠ Renders as a missing device would, but nothing renders it: a slot is
    /// vacant only on the side of a swap that is not running. Off the audio
    /// thread (the `Arc` is an allocation).
    fn vacant() -> Self {
        Self {
            device: None,
            type_id: "",
            key: None,
            params: Box::default(),
            state_print: 0,
            sample_rate: 0.0,
            max_block: 0,
            source: Source::Missing,
            live_params: false,
            fixed: Arc::from(&[][..]),
            keyed: false,
            noted: false,
            heard: Vec::new(),
            glides_in: false,
            assumed: 0,
            report: Arc::new(Report::default()),
            shown: crate::faces::Shown::default(),
            quiet: 0,
        }
    }

    /// ⛔⛔ **ONE BLOCK THROUGH ITS DEVICE, ITS CARD'S FACE COPIED AROUND IT** —
    /// TASK-414; with `key` beside the block for a device with a side chain
    /// (TASK-416). The audio thread — [`DeviceRack::process_shown`] and
    /// [`DeviceRack::process_keyed`] both come here.
    ///
    /// ⚠ A device whose card is shown has the block's mid copied into its face
    /// before it runs, and what came out (mid, side, peaks) with the gain it
    /// took off and the correlation it measured after — `faces::FaceSlot`'s
    /// relaxed stores into rings the bank built. A device whose card is not
    /// shown costs [`crate::faces::Shown::face`]'s one load; `faces` `None` —
    /// every render but the live stream's — costs nothing at all. ⚠ A slot
    /// whose device has not arrived (a carry that found nothing) leaves the
    /// block alone, like a slot the rack lacks.
    ///
    /// ⛔⛔ **And the notes its track handed it** ([`Self::heard`]) in [`Block::notes`] — then
    /// emptied, so a note is heard in the block it was handed for and never again. ⚠ Empty for
    /// every device that does not hear notes, which is what it was always handed.
    /// ⛔⛔ **An instrument comes here too, with its notes** — the M12–M14
    /// release-window probe (2026-11-14): Wavelyne Wavetable's open panel never
    /// drew its live spectrum, because [`DeviceRack::process_notes_out`] ran the
    /// instrument itself and copied nothing for its face, so no instrument's face
    /// was ever drawn live. ⚠ `notes` is empty for an effect, which is what an
    /// effect was always handed; what goes IN to an instrument is the silence
    /// its block starts as.
    fn run(
        &mut self,
        samples: &mut [f64],
        key: Option<&[f64]>,
        notes: &[wavelyne_dsp::device::TimedNote],
        context: Context,
        faces: Option<&crate::faces::FaceBank>,
    ) {
        let Some(device) = self.device.as_mut() else {
            self.heard.clear();
            return;
        };
        // ⚠ An instrument's own notes when it is handed some (the probe's fix); else the
        // notes its track handed an effect (`Self::heard`).
        let heard = if notes.is_empty() {
            &self.heard[..]
        } else {
            notes
        };
        // ⛔⛔ TASK-679D: **A STOPPED, SILENT DEVICE RESTS** — [`REST_AFTER_SECONDS`].
        // `still` is this block as the device would be handed it: the live stream's (the
        // one render with a face bank), the transport stopped, no note, silence on its
        // input and on its key. ⚠ Two passes of compares over the block, nothing allocated.
        let still = faces.is_some()
            && !context.rolling
            && heard.is_empty()
            && silent(samples)
            && key.is_none_or(silent);
        if still && rested(self.quiet, context.sample_rate) && !device.sounds_alone() {
            // ⚠ Not run: what it hands on is silence, exactly, and its face keeps the
            // silence it last drew. `heard` is empty, so there is nothing to clear.
            samples.fill(0.0);
            return;
        }
        let face = faces.and_then(|bank| self.shown.face(bank, self.key));
        let level_in = face.map_or(0.0, |face| face.take_in(samples));
        // ⛔ TASK-635: the key a keyed device hears, for its face's side-chain spectrum.
        if let (Some(face), Some(key)) = (face, key) {
            face.take_key(key);
        }
        let mut block = Block::split_with_notes(samples, heard, context);
        match key {
            // ⚠ The key split the way `Block::split` splits the signal: the
            // left lane, then the right, each as long as the block's.
            Some(key) => {
                let frames = block.frames();
                let (key_left, rest) = key.split_at(frames.min(key.len()));
                let key_right = &rest[..frames.min(rest.len())];
                device.process_keyed(&mut block, [key_left, key_right]);
            }
            None => device.process(&mut block),
        }
        if let Some(face) = face {
            face.take_out(
                samples,
                level_in,
                device.reduction_db(),
                device.correlation(),
                &context,
            );
            // ⛔ The device's own readings (TASK-607: Wavelyne Sub's pitch and levels), on the
            // stack — nothing allocated.
            let mut readings = [0.0f32; wavelyne_dsp::device::READINGS];
            if device.readings(&mut readings) {
                face.take_readings(&readings);
            }
            // ⛔ TASK-635: and its per-band readings (Wavelyne Limiter's multiband reduction).
            if device.band_readings(&mut readings) {
                face.take_band_readings(&readings);
            }
        }
        // ⛔ TASK-679D: one more block of silence in and silence out, stopped — or the
        // count starts over: anything else is a device being heard or about to be.
        self.quiet = if still && silent(samples) {
            let frames = u64::try_from(samples.len() / crate::graph::CHANNELS).unwrap_or(u64::MAX);
            self.quiet.saturating_add(frames)
        } else {
            0
        };
        // ⚠ A `clear`, never a free: the room stays for the next block's.
        self.heard.clear();
    }
}

/// ⛔⛔ **A block held finite** — review of M12–M14 (slices 4, 5 and 12). Nothing between devices
/// stopped a NaN or an infinity: one from a device's bug, a hosted plugin or a float file with
/// one in it was held by the next device's filters for ever (a dynamics device answered NaN
/// until it was reset). Every slot's block passes through here on its way in and on its way
/// out, so a device never holds one and never hands one on: anything not finite becomes
/// silence, one bad sample rather than a dead chain. ⚠ A finite block is untouched, so nothing
/// that plays right moves; a pass of compares, nothing allocated.
fn hold_finite(samples: &mut [f64]) {
    for sample in samples.iter_mut() {
        if !sample.is_finite() {
            *sample = 0.0;
        }
    }
}

/// ⛔⛔ **HOW LONG A STOPPED, SILENT DEVICE IS STILL RUN BEFORE IT RESTS**, in
/// seconds — TASK-679D (the owner, 2026-11-14: *"i want this project to be fast
/// and nimble, not slow and hogging the ram and cpu usage"*).
///
/// ▶ **Measured on the release build:** a session of eight tracks and
/// twenty-four devices, the transport stopped and nothing sounding, cost the app
/// half a core for as long as it was open — every device run a hundred times a
/// second on silence, to answer silence. So the live stream rests a device
/// ([`Stock::run`]): once it has been handed silence and no notes, and has
/// answered silence, for this long with the transport stopped, it is not run
/// again — its block is zeros — until sound or a note comes in, a control of
/// its own moves, or the transport rolls. It wakes in the very block that
/// happens in, with everything it held.
///
/// ⚠ **A minute, because the wait has to outlast every silence a device can
/// hold inside its own answer**: the gap between two echoes of the longest
/// delay, the Shaper's time ring played back. A tail is never cut — a device
/// still sounding is not silent, and is run. ⛔ A device that falls silent and
/// then sounds again by itself says so (`StockDevice::sounds_alone`) and is
/// never rested; a hosted plugin never is (its own window may play it).
///
/// ⛔ **The live stream's render alone.** A bounce, a freeze, an export and a
/// test hand no face bank and are never rested, so what is written to a file is
/// to the bit what it was. ⚠ While the transport rolls nothing rests either:
/// devices declaring their own tails so a silent track costs nothing in a
/// playing song is TASK-830's.
pub const REST_AFTER_SECONDS: f64 = 60.0;

/// ⚠ What counts as silence, in and out: −160 dBFS, under the last bit of a
/// 24-bit converter. A tail still above it is being heard, and is run.
const SILENT: f64 = 1.0e-8;

/// Whether every sample of `samples` is silence ([`SILENT`]).
fn silent(samples: &[f64]) -> bool {
    samples.iter().all(|sample| sample.abs() <= SILENT)
}

/// Whether `quiet` frames of silence at `sample_rate` are [`REST_AFTER_SECONDS`]
/// of it. ⚠ Never at a rate that is not one: a device is rested only by a clock
/// that is known.
fn rested(quiet: u64, sample_rate: f64) -> bool {
    #[allow(clippy::cast_precision_loss)]
    let waited = quiet as f64;
    sample_rate > 0.0 && waited >= REST_AFTER_SECONDS * sample_rate
}

/// ⛔⛔ **A DEVICE THIS CRATE CANNOT BUILD AND MUST NOT KNOW THE SHAPE OF.**
///
/// ▶ **This trait is the whole reason a hosted plugin can be heard.** For all
/// of Phase 6 and 7 a VST 3 or a CLAP was loaded, activated, latency-
/// compensated and **never asked to process a block** — because the rack held
/// `Box<dyn StockDevice>` and `GraphBuilder::device` could only ever call
/// `registry::build`, so nothing that was not one of Wavelyne's own seventy-five
/// could reach the signal path at all.
///
/// ⛔⛔ **AND THE DEPENDENCY POINTS THIS WAY ON PURPOSE.** `wavelyne-audio` must
/// **not** depend on `wavelyne-host`: `the_app_cannot_load_a_plugin` reasons about
/// what this side of the product can reach, and widening it would make that
/// argument stop being true. So the engine declares the *shape* of a foreign
/// device and something that depends on both — `src-tauri` — supplies one.
/// ▶ **The engine still cannot open a shared library, and now it can run what
/// something else opened.**
///
/// ⚠ **`Send`, and deliberately not `Sync`.** A foreign device moves into the
/// plan and is owned by the audio thread while it renders, exactly as a stock
/// device is; two threads processing one plugin is two blocks racing for one
/// pipe.
pub trait ForeignDevice: Send {
    /// ⛔ **One block, planar, `CHANNELS · frames`** — the same shape
    /// [`DeviceRack::process`] hands a stock device.
    ///
    /// ⚠ **`events_out` is what makes a note-emitting plugin useful.** An
    /// arpeggiator, a chord device or Freally MIDI Master writes here; the
    /// caller routes or records it. ⛔ It is **cleared by the caller**, not
    /// here — a device that cleared it would silently drop whatever an earlier
    /// device in the same chain had emitted.
    ///
    /// ⛔⛔ **AND AN IMPLEMENTATION MUST NOT PUSH PAST `events_out.capacity()`.**
    /// ▶ **This is a real-time rule, not a style note.** The caller reserved
    /// that capacity off the audio thread; a `push` past it calls the allocator
    /// **inside the callback**, which is the one thing this crate may never do.
    ///
    /// ⚠ **Found by `/simplify`'s efficiency pass**, and it was live: the only
    /// implementation extended `events_out` from an `EventList` bounded at
    /// `wavelyne_host`'s 512, into a `Vec` the graph had reserved to 64. A hosted
    /// arpeggiator emitting a dense bar would have reallocated mid-block.
    ///
    /// ⛔ **What to do instead of growing it**: stop at the capacity and count
    /// what would not fit, exactly as `NoteStream::emit` and `EventList::push`
    /// already do. A dropped note is reportable; a `malloc` at 2.6 ms is not.
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: Context,
    );

    /// ⛔⛔ **ONE BLOCK, WITH ANOTHER TRACK'S AUDIO ON ITS SIDECHAIN** —
    /// TASK-361H.
    ///
    /// ▶ A vocal chain that hears the key from the beat (Freally Takelight's
    /// *Auto Key*), a compressor ducked by the kick: each needs a second input,
    /// and a hosted plugin had none — `vst3.rs` described a side-chain bus and
    /// switched it off, because nothing in the graph could feed one.
    ///
    /// ⚠ `key` is planar like `samples`, `CHANNELS · frames`, and already
    /// levelled against it by `Mixer::to_graph`: what the key track played at
    /// the moment `samples` was played, never a block early or late.
    ///
    /// ⚠ **The default ignores the key**, which is the truth about a device
    /// with no side-chain input — see [`Self::takes_key`].
    fn process_foreign_keyed(
        &mut self,
        samples: &mut [f64],
        key: &[f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: Context,
    ) {
        let _ = key;
        self.process_foreign(samples, notes, events_out, context);
    }

    /// ⛔ **Whether it has a side-chain input to feed** — TASK-361H. Asked off
    /// the audio thread, while a plan is built.
    ///
    /// ⚠ **`false` unless the device says so**, and the graph routes no key and
    /// adds no alignment delay to a device that says no: a track pointed at a
    /// key with nothing on it to hear one must sound exactly as it did.
    fn takes_key(&self) -> bool {
        false
    }

    /// ⛔⛔ **Whether a hosted AUDIO EFFECT has a note input to feed** — a VST 3 with an event
    /// input bus, a CLAP with a note port, beside its audio. Asked off the audio thread, while a
    /// plan is built.
    ///
    /// ⚠ **`false` unless the device says so**, exactly as [`Self::takes_key`]: the graph hands
    /// the notes that reach its track (`StockDevice::takes_notes`'s, the same list) only to an
    /// effect that answers `true`, in `notes` beside its block. ⚠ An instrument and a note
    /// device are handed their notes whatever this says.
    fn takes_notes(&self) -> bool {
        false
    }

    /// ⛔⛔ **HOW LATE THE NOTES IT JUST EMITTED ARE**, in frames — TASK-361.
    ///
    /// ▶ **A hosted plugin answers one block behind** (`wavelyne_host::sandbox`)
    /// — the audio is compensated for it, and the NOTES were not. A note Freally
    /// MIDI Master wrote at frame 40 of the block it was asked for came back in
    /// the next block, was read as frame 40 of THAT one, and an armed track
    /// recorded the whole part one callback late — 512 frames is about 21 ticks
    /// at 120 bpm.
    ///
    /// ⚠ **Asked on the audio thread, after every block**, because what is
    /// owed is the length of the block the answer belongs to, and a loop that
    /// wraps mid-callback makes the spans uneven. ⚠ The compensation of the
    /// track that plays them is sized when a plan is built, from the declared
    /// figure — see [`Self::emitted_notes_late_by`]. ⛔ Zero for
    /// a device that answers in the block it was asked in — every stock device,
    /// and an export's instance, which renders in step.
    fn notes_late_by(&self) -> u32 {
        0
    }

    /// ⛔⛔ **HOW LATE WHAT IT EMITS ARRIVES, IF IT CAN EMIT AT ALL** — B-1
    /// of the M2 closeout review. Asked off the audio thread, while a plan is
    /// built.
    ///
    /// ▶ A hosted INSTRUMENT that makes notes — a note-emitting plugin loaded
    /// where a synth goes — answers a block behind like any hosted device, and
    /// a track playing its notes (*MIDI From → track → Plug-in Output*) heard
    /// them that late while the bus said they were on time: the compensation
    /// held that track back another block to meet the instrument's own.
    ///
    /// ⚠ **`None` unless the device has a note output.** ⛔ **And the figure
    /// is its NOTES' lateness, never its audio's** — the review of B-1: a
    /// live voice's notes are the block it runs behind late, an export's
    /// instance's are not late at all, and a plugin's own lookahead delays its
    /// sound, not what it emits. [`Self::latency_samples`] counted the
    /// lookahead too, and put the track playing them that much early.
    fn emitted_notes_late_by(&self) -> Option<u32> {
        None
    }

    /// ⛔ **Its declared delay, re-read every block.**
    ///
    /// ⚠ A hosted plugin may change its latency at any time — a linear-phase
    /// mode is the ordinary case — so this is asked rather than remembered.
    fn latency_samples(&self) -> u32;

    /// ⚠ What to call it in a `Debug` of the rack. ⛔ Never an internal id: a
    /// rack printed in a crash report is read by a person.
    fn name(&self) -> &str;
}

/// ⛔ **One thing the rack can run.**
///
/// ⚠ **An enum rather than one trait both kinds implement.** A stock device is
/// `wavelyne-dsp`'s trait and this crate does not own it; a foreign device is this
/// crate's. Forcing them into one would mean either a blanket impl in the wrong
/// crate or a wrapper allocation per stock device, and there are seventy-five of
/// those to one of these.
enum Slot {
    /// One of Wavelyne's own — and what it takes to carry it. See [`Stock`].
    Stock(Stock),
    /// Something `src-tauri` handed over — see [`ForeignDevice`].
    Foreign {
        /// The device itself.
        device: Box<dyn ForeignDevice>,
        /// ⛔⛔ **ITS NOTES, IN A BUFFER SIZED BEFORE THE AUDIO THREAD SEES
        /// IT.**
        ///
        /// ▶ **This field is a real-time rule, not a convenience.** A foreign
        /// device emits into a `Vec`, and a `Vec` that has to grow calls the
        /// allocator — on the audio thread, under a lock, in a callback with a
        /// 2.6 ms budget. ⚠ The first draft of this file wrote
        /// `let mut events = Vec::new()` per block and would have allocated the
        /// moment a hosted arpeggiator emitted its first note.
        ///
        /// ⛔ Reserved to [`wavelyne_dsp::device::MAX_BLOCK_NOTES`] at
        /// [`DeviceRack::push_foreign`] time, which is off the audio thread,
        /// and **cleared** rather than reallocated per block.
        events: Vec<wavelyne_dsp::device::TimedNote>,
        /// ⛔⛔ **The notes its track handed it**, for a hosted effect with a note input
        /// ([`ForeignDevice::takes_notes`]) — [`Stock::heard`]'s twin, made room for by
        /// [`DeviceRack::open_notes`] and emptied after each block.
        heard: Vec<wavelyne_dsp::device::TimedNote>,
    },
}

/// ⛔ **The stock devices this plan runs**, indexed by
/// [`crate::graph::NodeKind::Device`]'s slot.
///
/// ⚠ **Owned by the plan, not shared.** A device holds filter state, delay
/// lines and envelopes, and two threads cannot both have `&mut` to that. The
/// plan is *handed over* rather than shared — see [`crate::schedule`] — so the
/// audio thread genuinely owns it while it renders.
///
/// ⛔ **A rebuild no longer resets a device's state** — ST1. The running device
/// is moved into the next plan at the swap; see the module header for the
/// protocol and why it cannot allocate on the audio thread.
#[derive(Default)]
pub struct DeviceRack {
    /// One per `Device` node, in slot order.
    devices: Vec<Slot>,
}

impl fmt::Debug for DeviceRack {
    /// ⚠ A `dyn StockDevice` is not `Debug` and should not be: a device's
    /// state is megabytes of delay line. What a reader wants is which devices
    /// are in the rack, in order.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.devices.iter().map(|slot| match slot {
                Slot::Stock(stock) => stock.type_id,
                Slot::Foreign { device, .. } => device.name(),
            }))
            .finish()
    }
}

impl fmt::Debug for Stock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Stock")
            .field("type_id", &self.type_id)
            .field("source", &self.source)
            .field("present", &self.device.is_some())
            .finish_non_exhaustive()
    }
}

impl DeviceRack {
    /// An empty rack.
    #[must_use]
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
        }
    }

    /// How many devices it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    /// The `type_id` in each slot, in order. ⚠ For a gate, not for the audio
    /// thread.
    #[must_use]
    pub fn type_ids(&self) -> Vec<&'static str> {
        self.devices
            .iter()
            .map(|slot| match slot {
                Slot::Stock(stock) => stock.type_id,
                // ⚠ A foreign device has no registry id, and inventing one
                // would put a string in a list every reader takes for a
                // `type_id`.
                Slot::Foreign { .. } => "",
            })
            .collect()
    }

    /// ⛔ **What the producer calls the device in `slot`** — TASK-638, the
    /// performance meter's heaviest devices: a stock device's name off its own
    /// spec (its `type_id` while the slot holds no device), a hosted plugin's
    /// own name. `None` for a slot the rack does not have. ⚠ Off the audio
    /// thread: this allocates. ⛔ Never through the registry: the crate has one
    /// door to it (`one_door_to_a_stock_device.rs`), and the device in hand
    /// already knows its name.
    #[must_use]
    pub fn label(&self, slot: usize) -> Option<String> {
        self.devices.get(slot).map(|held| match held {
            Slot::Stock(stock) => stock
                .device
                .as_ref()
                .map_or(stock.type_id, |device| device.spec().name)
                .to_owned(),
            Slot::Foreign { device, .. } => device.name().to_owned(),
        })
    }

    /// ⛔ **Add a device and answer its slot.** Off the audio thread.
    ///
    /// ⚠ No key: it will never be carried into another plan. See
    /// [`Self::push_built`] for one that will.
    pub fn push(&mut self, device: Box<dyn StockDevice>) -> u32 {
        let latency = device.latency_samples();
        self.push_built(device, None, &[], 0, 0.0, 0, latency, false)
    }

    /// ⛔ **Add a device that was just built, and may be carried onward.** Off
    /// the audio thread.
    ///
    /// ⚠ `params` are the controls it was built with — what it HOLDS, which is
    /// what the swap compares the next plan's against. `latency` is what the
    /// plan is compensating it by. `glides_in` says it was NOT settled at those
    /// controls but built at zero to glide to them — see [`Stock::glides_in`].
    // ⚠ Nine since TASK-378 gave it the device's own data (`state_print`);
    // each is one fact the carry compares, so a struct would only rename them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_built(
        &mut self,
        device: Box<dyn StockDevice>,
        key: Option<DeviceKey>,
        params: &[f64],
        state_print: u64,
        sample_rate: f64,
        max_block: usize,
        latency: u32,
        glides_in: bool,
    ) -> u32 {
        let live_params = live_params(device.as_ref());
        let fixed: Arc<[usize]> = (0..device.spec().params.len())
            .filter(|&index| !device.param_is_realtime(index))
            .collect();
        let keyed = device.takes_key();
        let noted = device.takes_notes();
        self.push_slot(Slot::Stock(Stock {
            type_id: device.spec().type_id,
            device: Some(device),
            key,
            params: params.into(),
            state_print,
            sample_rate,
            max_block,
            source: Source::Owned,
            live_params,
            fixed,
            keyed,
            noted,
            heard: Vec::new(),
            glides_in,
            assumed: latency,
            report: Report::new(latency),
            shown: crate::faces::Shown::default(),
            quiet: 0,
        }))
    }

    /// ⛔⛔ **Add a slot that will take over the RUNNING device** — phase 1 of
    /// the protocol in the module header. Off the audio thread; builds nothing.
    ///
    /// Answers the slot and the latency to compensate it by, which is what the
    /// device last declared — see [`Carry::latency_moved`] for what happens when
    /// the new controls move it.
    pub(crate) fn push_wanted(
        &mut self,
        key: DeviceKey,
        carried: &Carried,
        params: &[f64],
    ) -> (u32, u32) {
        let latency = carried.report.observed();
        let slot = self.push_slot(Slot::Stock(Stock {
            device: None,
            type_id: carried.type_id,
            key: Some(key),
            params: params.into(),
            state_print: carried.state_print,
            sample_rate: carried.sample_rate,
            max_block: carried.max_block,
            source: Source::Wanted,
            live_params: carried.live_params,
            fixed: Arc::clone(&carried.fixed),
            keyed: carried.keyed,
            noted: carried.noted,
            heard: Vec::new(),
            // ⚠ A carried device is playing, never settled; should it come
            // from an unheard plan instead, `hand_on` copies that plan's flag.
            glides_in: false,
            assumed: latency,
            report: Arc::clone(&carried.report),
            shown: crate::faces::Shown::default(),
            // ⚠ The running device's own count arrives with it, at the swap.
            quiet: 0,
        }));
        (slot, latency)
    }

    /// ⛔⛔ **PHASE 2: where each wanted device actually is.** The scheduler
    /// thread, inside `publish`, before the plan is visible to the audio thread.
    ///
    /// ⚠ `displaced` is a plan that was published and NEVER TAKEN — nobody heard
    /// it. Its own devices are handed on here, off the audio thread; whatever it
    /// was itself going to take from the playing plan, this one takes instead.
    /// Without it, the memory describes the plan that IS playing, and a wanted
    /// device becomes an index into that.
    ///
    /// Answers how many slots found nothing to take, which renders them as
    /// missing devices until the next plan builds them fresh.
    pub(crate) fn resolve(&mut self, mut displaced: Option<&mut Self>, memory: &Carry) -> usize {
        // ⚠ The untaken plan's keyed slots, once, rather than a search per slot.
        let index: HashMap<DeviceKey, usize> = displaced
            .as_deref()
            .map(|rack| {
                rack.devices
                    .iter()
                    .enumerate()
                    .filter_map(|(at, slot)| match slot {
                        Slot::Stock(Stock { key: Some(key), .. }) => Some((*key, at)),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut used: HashSet<usize> = HashSet::new();
        let mut misses = 0;
        for slot in &mut self.devices {
            let Slot::Stock(stock) = slot else {
                continue;
            };
            if stock.source != Source::Wanted {
                continue;
            }
            let resolved = match (stock.key, displaced.as_deref_mut()) {
                (Some(key), Some(rack)) => index
                    .get(&key)
                    .copied()
                    .filter(|at| used.insert(*at))
                    .and_then(|at| match rack.devices.get_mut(at) {
                        Some(Slot::Stock(from)) if from.fits(stock) => Some(from),
                        _ => None,
                    })
                    .is_some_and(|from| hand_on(from, stock)),
                (Some(key), None) => match memory.devices.get(&key) {
                    Some(carried)
                        if carried.type_id == stock.type_id
                            && carried.sample_rate.to_bits() == stock.sample_rate.to_bits()
                            && carried.max_block == stock.max_block =>
                    {
                        stock.source = Source::From(carried.index);
                        true
                    }
                    _ => false,
                },
                (None, _) => false,
            };
            if !resolved {
                stock.source = Source::Missing;
                stock.report.rebuild.store(true, Ordering::Release);
                misses += 1;
            }
        }
        misses
    }

    /// ⛔ **Writes what this plan can hand on into the scheduler's memory.** The
    /// scheduler thread, right after [`Self::resolve`].
    pub(crate) fn record(&self, memory: &mut Carry, misses: usize) {
        memory.devices.clear();
        // ⚠ A device this plan could not resolve renders missing until the
        // next plan builds it — so the seam must be told to build one.
        memory.stale = misses > 0;
        // ⛔ From here on, a plan built from this memory joins audio that is
        // being heard — see `Carry::has_published`.
        memory.published = true;
        for (at, slot) in self.devices.iter().enumerate() {
            let Slot::Stock(stock) = slot else {
                continue;
            };
            let (Some(key), Ok(index)) = (stock.key, u32::try_from(at)) else {
                continue;
            };
            if stock.source == Source::Missing {
                continue;
            }
            memory.devices.insert(
                key,
                Carried {
                    index,
                    type_id: stock.type_id,
                    sample_rate: stock.sample_rate,
                    max_block: stock.max_block,
                    params: Arc::from(&*stock.params),
                    state_print: stock.state_print,
                    live_params: stock.live_params,
                    fixed: Arc::clone(&stock.fixed),
                    keyed: stock.keyed,
                    noted: stock.noted,
                    assumed: stock.assumed,
                    report: Arc::clone(&stock.report),
                },
            );
        }
    }

    /// ⛔⛔ **PHASE 3: THE SWAP. THE AUDIO THREAD.** Takes every device this
    /// plan was resolved to inherit out of `old`, the plan it replaces.
    ///
    /// ⛔ **Allocates nothing, frees nothing, locks nothing.** `Option::take` of a
    /// `Box` is a pointer move; `old` keeps the empty slot and its own control
    /// list, and goes back to the scheduler to be freed. Controls are moved only
    /// where they differ and only on a device whose `set_param` is a store —
    /// see [`live_params`] — and the latency is read back into the [`Report`].
    pub(crate) fn take_over(&mut self, old: &mut Self) {
        for slot in &mut self.devices {
            let Slot::Stock(stock) = slot else {
                continue;
            };
            let Source::From(at) = stock.source else {
                continue;
            };
            let taken = match old.devices.get_mut(at as usize) {
                Some(Slot::Stock(from)) if from.fits(stock) => {
                    let quiet = from.quiet;
                    from.device
                        .take()
                        .map(|device| (device, &from.params, quiet))
                }
                _ => None,
            };
            let Some((mut device, had, quiet)) = taken else {
                // ⚠ Nothing there. Heard as a missing device for one plan, and
                // the scheduler is asked for a fresh one.
                stock.source = Source::Missing;
                stock.report.rebuild.store(true, Ordering::Release);
                continue;
            };
            // ⛔ TASK-679D: **a resting device goes on resting** — every edit publishes a
            // plan, and one that woke the whole session would cost what resting saves.
            // ⚠ Unless a control of its own differs: then it is run again for the wait,
            // so what it smooths arrives in silence, as it always did.
            stock.quiet = if same_controls(had, &stock.params) {
                quiet
            } else {
                0
            };
            if move_controls(device.as_mut(), had, &stock.params, stock.live_params, true) {
                stock.report.rebuild.store(true, Ordering::Release);
            }
            stock
                .report
                .observed
                .store(device.latency_samples(), Ordering::Release);
            stock.device = Some(device);
            stock.source = Source::Owned;
        }
    }

    /// ⛔ **Add a device this crate did not build** — see [`ForeignDevice`].
    /// Off the audio thread.
    pub fn push_foreign(&mut self, device: Box<dyn ForeignDevice>) -> u32 {
        // ⛔ **The reservation happens HERE**, where allocating is allowed.
        // See `Slot::Foreign::events`.
        self.push_slot(Slot::Foreign {
            device,
            events: Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES),
            // ⚠ No room until a track hands it notes — `open_notes`.
            heard: Vec::new(),
        })
    }

    fn push_slot(&mut self, slot: Slot) -> u32 {
        let at = u32::try_from(self.devices.len()).unwrap_or(u32::MAX);
        self.devices.push(slot);
        at
    }

    /// ⛔⛔ **`count` VACANT SLOTS, FOR A LANE TO BORROW DEVICES INTO** —
    /// TASK-384A. Off the audio thread, when the plan is built.
    pub(crate) fn vacant(count: usize) -> Self {
        Self {
            devices: (0..count).map(|_| Slot::Stock(Stock::vacant())).collect(),
        }
    }

    /// ⛔⛔ **SLOT `at` OF THIS RACK CHANGES PLACES WITH SLOT `other_at` OF
    /// `other`** — TASK-384A: a lane borrowing its devices for one block and
    /// handing them back. ⚠ The audio thread: a `Slot` is moved whole, device,
    /// controls, report and all — no allocation, no free. A slot either rack
    /// does not have leaves both alone.
    pub(crate) fn swap_slot(&mut self, at: usize, other: &mut Self, other_at: usize) {
        if let (Some(mine), Some(theirs)) =
            (self.devices.get_mut(at), other.devices.get_mut(other_at))
        {
            core::mem::swap(mine, theirs);
        }
    }

    /// ⛔⛔ **Whether the device in `slot` has a side-chain input** — TASK-416.
    /// Off the audio thread, while a plan is built: a hosted one answers for
    /// itself ([`ForeignDevice::takes_key`]); a stock one by what it said when it
    /// was built ([`Stock::keyed`]), even before a carried one has arrived. ⚠
    /// `false` for a slot the rack does not have.
    #[must_use]
    pub fn takes_key(&self, slot: usize) -> bool {
        match self.devices.get(slot) {
            Some(Slot::Stock(stock)) => stock.keyed,
            Some(Slot::Foreign { device, .. }) => device.takes_key(),
            None => false,
        }
    }

    /// ⛔⛔ **Whether the device in `slot` hears its track's notes** — an audio effect that
    /// answers MIDI. Off the audio thread, while a plan is built: a hosted one answers for itself
    /// ([`ForeignDevice::takes_notes`]); a stock one by what it said when it was built
    /// ([`Stock::noted`]), even before a carried one has arrived. ⚠ `false` for a slot the rack
    /// does not have.
    #[must_use]
    pub fn takes_notes(&self, slot: usize) -> bool {
        match self.devices.get(slot) {
            Some(Slot::Stock(stock)) => stock.noted,
            Some(Slot::Foreign { device, .. }) => device.takes_notes(),
            None => false,
        }
    }

    /// ⛔ **Room for a block's notes in `slot`** — a device its track will hand notes to
    /// ([`Self::hand_notes`]). Off the audio thread, when the plan is built: the audio thread then
    /// never grows it. ⚠ A slot the rack does not have is left alone.
    pub(crate) fn open_notes(&mut self, slot: usize) {
        if let Some(heard) = self.heard_mut(slot) {
            heard.reserve_exact(wavelyne_dsp::device::MAX_BLOCK_NOTES);
        }
    }

    /// ⛔⛔ **HAND THE DEVICE IN `slot` THE NOTES THAT REACHED ITS TRACK THIS BLOCK.** The
    /// audio thread: the track's instrument node, before the device's own block runs.
    ///
    /// ⚠ What it held is replaced, never added to. Each note is moved inside the block
    /// ([`inside`]) — B-2's rule for anything a device is handed — and the list put in time
    /// order, stably: a key played by hand arrives at frame 0 after the clip's notes, and a
    /// note-off and a note-on on one frame keep the order they came in.
    ///
    /// ⛔ **Never past the room [`Self::open_notes`] made**, which is a whole block's: a slot it
    /// was not opened for takes nothing, and nothing allocates.
    pub(crate) fn hand_notes(
        &mut self,
        slot: usize,
        notes: &[wavelyne_dsp::device::TimedNote],
        frames: usize,
    ) {
        let Some(heard) = self.heard_mut(slot) else {
            return;
        };
        heard.clear();
        let room = heard.capacity();
        heard.extend(notes.iter().take(room).map(|note| inside(*note, frames)));
        // ⚠ An insertion sort: stable, in place, and one pass over a list already in order —
        // which nearly every block's is.
        for at in 1..heard.len() {
            let mut back = at;
            while back > 0 && heard[back - 1].frame > heard[back].frame {
                heard.swap(back - 1, back);
                back -= 1;
            }
        }
    }

    /// The notes `slot` was handed, of either kind of device.
    fn heard_mut(&mut self, slot: usize) -> Option<&mut Vec<wavelyne_dsp::device::TimedNote>> {
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(stock)) => Some(&mut stock.heard),
            Some(Slot::Foreign { heard, .. }) => Some(heard),
            None => None,
        }
    }

    /// ⛔⛔ **How far ahead the stock note device in `slot` wants the arrangement's notes**,
    /// in frames — TASK-446 (`StockDevice::reads_ahead_frames`). ⚠ 0 for anything else: a
    /// hosted plugin is handed its block's notes, as every host does.
    #[must_use]
    pub fn reads_ahead(&self, slot: usize) -> u32 {
        match self.devices.get(slot) {
            Some(Slot::Stock(Stock {
                device: Some(device),
                ..
            })) => device.reads_ahead_frames(),
            _ => 0,
        }
    }

    /// ⛔ **The gain reduction the stock device in `slot` reports**, dB (zero
    /// or negative) — TASK-423, the strip compressor's light. `None` for an
    /// empty slot, a hosted device, or one that reduces nothing now.
    #[must_use]
    pub fn reduction_db(&self, slot: usize) -> Option<f64> {
        match self.devices.get(slot) {
            Some(Slot::Stock(Stock {
                device: Some(device),
                ..
            })) => device.reduction_db(),
            _ => None,
        }
    }

    /// ⚠ Whether the device in `slot` is a hosted one. ⛔ For a gate that has
    /// to assert the wiring reached the plan, which is the claim no existing
    /// plugin test makes.
    #[must_use]
    pub fn is_foreign(&self, slot: usize) -> bool {
        matches!(self.devices.get(slot), Some(Slot::Foreign { .. }))
    }

    /// ⛔ **Run one block through the device in `slot`.** The audio thread.
    ///
    /// ⛔ The block is held finite on its way in and out ([`hold_finite`]).
    ///
    /// ⚠ A slot the rack does not have leaves the block alone rather than
    /// panicking, exactly as every other slot-holding node in this crate does:
    /// a plan can be published a moment before the rack that goes with it.
    /// ⚠ `samples` is planar: `CHANNELS · frames`, the left channel then the
    /// right. See `wavelyne_dsp::device::Block`.
    pub fn process(&mut self, slot: usize, samples: &mut [f64], context: Context) {
        self.process_shown(slot, samples, context, None);
    }

    /// ⛔⛔ **[`Self::process`], with the live faces' bank** — TASK-414: a
    /// shown card's sound is copied around its device ([`Stock::run`]); a
    /// hidden one costs a load, and `None` nothing at all.
    pub fn process_shown(
        &mut self,
        slot: usize,
        samples: &mut [f64],
        context: Context,
        faces: Option<&crate::faces::FaceBank>,
    ) {
        hold_finite(samples);
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(stock)) => stock.run(samples, None, &[], context, faces),
            None => {}
            // ⚠ A foreign device with no notes still gets an events list: it
            // may emit without being sent anything, which is exactly what an
            // arpeggiator following a chord device does. ⛔ Its OWN buffer,
            // because a fresh `Vec` here would allocate on the audio thread —
            // see `Slot::Foreign::events`.
            // ⛔ And the notes its track handed it, when it has a note input — then emptied.
            Some(Slot::Foreign {
                device,
                events,
                heard,
            }) => {
                events.clear();
                device.process_foreign(samples, heard, events, context);
                heard.clear();
            }
        }
        hold_finite(samples);
    }

    /// ⛔⛔ **RUN ONE BLOCK THROUGH THE DEVICE IN `slot`, WITH ITS KEY** —
    /// TASK-361H, and for a stock device TASK-416. The audio thread.
    ///
    /// ⚠ `key` is planar, the same shape as `samples`, and already aligned by
    /// the plan. ⚠ The graph keys only a device that says it has a side-chain
    /// input — a hosted one by [`ForeignDevice::takes_key`], one of Wavelyne's
    /// own by `StockDevice::takes_key` (`Wavelyne Ducker`) — and the stock one
    /// is handed the key's two lanes beside its block. ⚠ A slot with nothing in
    /// it is run as [`Self::process`] would run it.
    ///
    /// ⛔ **With the live faces' bank** — TASK-414: the ducker's card draws
    /// the gain its KEY took off. See [`Self::process_shown`].
    pub fn process_keyed(
        &mut self,
        slot: usize,
        samples: &mut [f64],
        key: &[f64],
        context: Context,
        faces: Option<&crate::faces::FaceBank>,
    ) {
        hold_finite(samples);
        match self.devices.get_mut(slot) {
            Some(Slot::Foreign {
                device,
                events,
                heard,
            }) => {
                events.clear();
                device.process_foreign_keyed(samples, key, heard, events, context);
                heard.clear();
            }
            Some(Slot::Stock(stock)) => stock.run(samples, Some(key), &[], context, faces),
            None => {}
        }
        hold_finite(samples);
    }

    /// ⛔ **How late the notes the device in `slot` last emitted are**, in
    /// frames — see [`ForeignDevice::notes_late_by`]. The audio thread. ⚠ Zero
    /// for a stock device and for a slot the rack does not have.
    #[must_use]
    pub fn notes_late_by(&self, slot: usize) -> u32 {
        match self.devices.get(slot) {
            Some(Slot::Foreign { device, .. }) => device.notes_late_by(),
            _ => 0,
        }
    }

    /// ⛔⛔ **RUN ONE BLOCK THROUGH THE DEVICE IN `slot`, WITH NOTES — AND KEEP
    /// WHAT IT EMITTED.** The audio thread.
    ///
    /// ⚠ Separate from [`Self::process`] rather than an `Option` on it, so the
    /// dozens of audio effects that will never see a note do not carry an empty
    /// slice through every block.
    ///
    /// ▶ **This is what a note-emitting plugin needs and nothing had.** A
    /// hosted arpeggiator, a chord device or Freally MIDI Master writes notes
    /// during `process`; until there was somewhere to put them they were
    /// drained from the plugin, carried across the pipe and dropped.
    ///
    /// ⚠ **`events_out` is cleared here, once**, so a caller reusing one buffer
    /// down a chain gets each device's own output rather than an accumulation
    /// nobody asked for.
    ///
    /// ⛔⛔ **`notes` is the instrument's own copy, and it is moved inside the
    /// block here** — B-2, and its review. Every note is handed to the
    /// instrument inside the block it plays ([`inside`]); ⛔ what the caller
    /// published on a bus and what a take read were copied out before this,
    /// and keep the frame the note was made at. What the instrument EMITS is
    /// handed back untouched: the track that plays it moves its own copy.
    pub fn process_notes_out(
        &mut self,
        slot: usize,
        samples: &mut [f64],
        notes: &mut [wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: Context,
    ) {
        self.process_notes_out_shown(slot, samples, notes, events_out, context, None);
    }

    /// ⛔⛔ **[`Self::process_notes_out`], with the live faces' bank** — the M12–M14
    /// release-window probe (2026-11-14). ▶ The instrument ran here with no face,
    /// so the engine copied nothing for ANY instrument: Wavelyne Wavetable's open
    /// panel never drew its declared spectrum while a phrase played, and no
    /// instrument's face was ever live. ⛔ A stock instrument now runs through
    /// [`Stock::run`], as an effect does: a shown card's sound copied around it
    /// into the bank's rings (relaxed stores, nothing allocated —
    /// `every_shown_instrument_face_allocates_nothing`), a hidden one a load,
    /// `faces` `None` nothing at all. ⚠ The spectrum and the rest are worked out
    /// by the poll, off the audio thread, as an effect's are.
    pub fn process_notes_out_shown(
        &mut self,
        slot: usize,
        samples: &mut [f64],
        notes: &mut [wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: Context,
        faces: Option<&crate::faces::FaceBank>,
    ) {
        events_out.clear();
        let frames = samples.len() / crate::graph::CHANNELS;
        for note in notes.iter_mut() {
            *note = inside(*note, frames);
        }
        let notes = &*notes;
        hold_finite(samples);
        match self.devices.get_mut(slot) {
            // ⚠ A slot whose device has not arrived leaves the block alone (`Stock::run`).
            Some(Slot::Stock(stock)) => stock.run(samples, None, notes, context, faces),
            Some(Slot::Foreign { device, .. }) => {
                device.process_foreign(samples, notes, events_out, context);
            }
            None => {}
        }
        hold_finite(samples);
    }

    /// ⛔ **Run one block of NOTES through the device in `slot`.** The audio
    /// thread.
    ///
    /// ⚠ A slot the rack does not have leaves the stream alone — which means
    /// nothing is emitted, not that the input passes through. ⛔ That is
    /// deliberate: a chain whose second device is missing should be the chain
    /// without it, and the caller passes the input along by not calling this.
    pub fn process_note_chain(
        &mut self,
        slot: usize,
        stream: &mut wavelyne_dsp::device::NoteStream<'_>,
        silence: &mut [f64],
    ) {
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(Stock {
                device: Some(device),
                ..
            })) => device.process_notes(stream),
            // ⛔⛔ **A HOSTED ARPEGGIATOR, CHORD DEVICE OR GENERATOR RUNS
            // HERE — ON THE BLOCK'S TIME.**
            //
            // ▶ **It was handed an empty slice, and an empty slice is no
            // time.** The sandbox sent a block zero frames long, and both hosts
            // answer a zero-frame block with silence without calling the plugin
            // — so a hosted note device was never run at all: Freally MIDI
            // Master, whose CLAP is a `note-effect`, sat on a MIDI track and
            // generated nothing (TASK-361). Every DAW runs a MIDI effect for the
            // block's length; the audio it is given is silence, because there is
            // no sound yet for it to be an effect on (§ 2.4a), and what it
            // answers with is thrown away.
            //
            // ⚠ `silence` is the caller's scratch, at least `CHANNELS · frames`
            // long and free at this point of the block; zeroed here, so a
            // device can never hear the previous block's instrument.
            Some(Slot::Foreign { device, events, .. }) => {
                events.clear();
                let wanted = (stream.frames * crate::graph::CHANNELS).min(silence.len());
                let silence = &mut silence[..wanted];
                silence.fill(0.0);
                device.process_foreign(silence, stream.input(), events, stream.context);
                for note in events.iter() {
                    // ⚠ `emit` answering false is an overflow the stream
                    // records; stopping is what every stock note device does
                    // with the same answer. ⛔ The frame the plugin wrote is
                    // kept — what leaves a chain is what a bus carries and a
                    // take reads; the next device is handed a copy moved
                    // inside its block (`RenderPlan::process`).
                    if !stream.emit(*note) {
                        break;
                    }
                }
            }
            // ⚠ A slot the rack does not have passes its notes through rather
            // than swallowing them: a producer whose plugin failed to load
            // still hears the part. ⚠ The same for a carry that found nothing.
            Some(Slot::Stock(_)) | None => stream.pass_through(),
        }
    }
}

/// ⛔⛔ **A HOSTED DEVICE'S NOTE, INSIDE THE BLOCK IT IS HANDED ON IN** —
/// B-2 of the M2 closeout review.
///
/// ▶ A live voice plays, in call N, its answer to call N-1 — at the frames
/// THAT call was given. A loop wrap cuts a callback into a long span and a
/// short one, so the short call is handed notes past its own end: a note at
/// frame 300 into a block 112 frames long. Every stock instrument but one
/// plays a block's notes inside it, so the note-on never sounded and a
/// note-off that went the same way left a voice stuck on for the session.
/// ⚠ **Moved to the block's last frame**, which keeps them in the order they
/// came and as near the time they were written as the block holds — and
/// ⛔⛔ **only in the copy a device is handed** (the review of B-2): what a
/// bus carries and what a take reads keep the frame the note was made at, so
/// a note made at frame 300 of a 400-frame block is recorded at 300, not at
/// the end of the 112-frame block it came back in.
pub(crate) fn inside(
    note: wavelyne_dsp::device::TimedNote,
    frames: usize,
) -> wavelyne_dsp::device::TimedNote {
    let last = u32::try_from(frames.saturating_sub(1)).unwrap_or(u32::MAX);
    wavelyne_dsp::device::TimedNote {
        frame: note.frame.min(last),
        ..note
    }
}

/// ⛔⛔ **WOULD THESE TWO MIXERS BUILD THE SAME PLAN?** — ST1, and R1 (review
/// item 5).
///
/// The seam's `PlanInputs` asks this before every republish a seam READ would
/// make, so a window that merely re-reads the mixer does not rebuild the plan.
///
/// ⛔ **Automation is compared by what it renders** — `Curve::sounds_like` —
/// and everything else exactly. ▶ The worker re-anchors every strip's curve at
/// the playhead on every pass and, when all it moved was the anchor of a lane
/// holding one value, does not republish — so the mixer the published plan was
/// built from carries the OLD anchor. Compared with `==`, every seam read
/// during playback (every window, after every edit) rebuilt the plan.
#[must_use]
pub fn builds_the_same_plan(a: &crate::mixer::Mixer, b: &crate::mixer::Mixer) -> bool {
    let (left, right) = (a.channels(), b.channels());
    if left.len() != right.len() {
        return false;
    }
    let curves_alike =
        left.iter()
            .zip(right)
            .all(|(one, other)| match (&one.automation, &other.automation) {
                (None, None) => true,
                (Some(one), Some(other)) => one.sounds_like(other),
                _ => false,
            });
    if !curves_alike {
        return false;
    }
    // ⚠ Everything but the curves, exactly: two copies with the curves taken
    // out. Off the audio thread, on a seam read — the cost is two clones of a
    // mixer, against a plan build that resets nothing only when this says so.
    let without_curves = |mixer: &crate::mixer::Mixer| {
        let mut bare = mixer.clone();
        let ids: Vec<crate::mixer::ChannelId> =
            bare.channels().iter().map(|channel| channel.id).collect();
        for id in ids {
            if let Some(channel) = bare.get_mut(id) {
                channel.automation = None;
            }
        }
        bare
    };
    without_curves(a) == without_curves(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **R1 (review item 5) — A FLAT LANE RE-ANCHORED BY THE WORKER IS
    /// THE SAME PLAN.**
    ///
    /// ▶ The worker re-anchors every strip's curve at the playhead on every
    /// pass and, when it only moved the anchor of a lane holding one value,
    /// does not republish — so the mixer the last plan was built from carries
    /// the OLD anchor. The seam compared the two with `==`, so every seam read
    /// during playback (every window, after every edit) rebuilt the plan.
    #[test]
    fn a_flat_lane_re_anchored_builds_the_same_plan() {
        use crate::automation::Curve;
        use crate::mixer::{ChannelKind, Mixer};
        let mut published = Mixer::new();
        let pad = published.add(ChannelKind::Track, "Pad");
        let mut now = published.clone();
        let hold = |mixer: &mut Mixer, at: u64, value: f32| {
            if let Some(strip) = mixer.get_mut(pad) {
                strip.automation = Some(Curve::starting_at(at, value));
            }
        };
        hold(&mut published, 1_000, 0.25);
        hold(&mut now, 9_000_000, 0.25);
        assert!(
            builds_the_same_plan(&published, &now),
            "⛔ a lane holding one value, anchored elsewhere, rebuilt the plan"
        );

        // ⚠ And what does change the render still says so.
        hold(&mut now, 9_000_000, 0.5);
        assert!(
            !builds_the_same_plan(&published, &now),
            "a held value that moved was taken for the same plan"
        );
        hold(&mut now, 9_000_000, 0.25);
        if let Some(strip) = now.get_mut(pad) {
            strip.gain_db = -6.0;
        }
        assert!(
            !builds_the_same_plan(&published, &now),
            "a fader move was taken for the same plan"
        );
        let mut moving = published.clone();
        if let Some(strip) = moving.get_mut(pad) {
            let mut ramp = Curve::starting_at(1_000, 0.25);
            assert!(ramp.push(2_000, 1.0));
            strip.automation = Some(ramp);
        }
        assert!(
            !builds_the_same_plan(&published, &moving),
            "a lane that started moving was taken for the same plan"
        );
    }

    /// A FOREIGN DEVICE THAT COUNTS WHAT IT WAS ASKED TO DO.
    ///
    /// Stands in for a hosted plugin. Everything these gates assert is about
    /// the WIRING - that the rack reaches a device it did not build - and none
    /// of it needs a real VST 3.
    struct Stub {
        blocks: std::sync::Arc<std::sync::atomic::AtomicU32>,
        latency: u32,
        /// Notes it emits on every block, so `events_out` can be asserted.
        emits: Vec<wavelyne_dsp::device::TimedNote>,
        /// Multiplies the audio, so "it processed" is a claim about samples.
        gain: f64,
    }

    impl ForeignDevice for Stub {
        fn process_foreign(
            &mut self,
            samples: &mut [f64],
            _notes: &[wavelyne_dsp::device::TimedNote],
            events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
            _context: Context,
        ) {
            self.blocks
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            for sample in samples.iter_mut() {
                *sample *= self.gain;
            }
            events_out.extend_from_slice(&self.emits);
        }

        fn latency_samples(&self) -> u32 {
            self.latency
        }

        fn name(&self) -> &str {
            "Stub"
        }
    }

    fn a_note(key: u8) -> wavelyne_dsp::device::TimedNote {
        wavelyne_dsp::device::TimedNote {
            frame: 0,
            message: wavelyne_dsp::device::NoteMessage::on(key, 1.0),
        }
    }

    // ── A stopped, silent device rests — TASK-679D ───────────────────────────

    /// One of Wavelyne's own, by its shape: it counts its blocks and adds `level` to
    /// every sample — silence in, silence out at zero; a sound of its own above it.
    struct Counting {
        blocks: Arc<std::sync::atomic::AtomicU32>,
        level: f64,
        alone: bool,
    }

    impl StockDevice for Counting {
        fn spec(&self) -> &'static wavelyne_dsp::device::DeviceSpec {
            crate::graph::registry::find("eq").expect("the roster has an EQ")
        }

        fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

        fn set_param(&mut self, _index: usize, _value: f64) {}

        fn param(&self, _index: usize) -> f64 {
            0.0
        }

        fn latency_samples(&self) -> u32 {
            0
        }

        fn reset(&mut self) {}

        fn process(&mut self, block: &mut Block<'_>) {
            self.blocks.fetch_add(1, Ordering::Relaxed);
            for lane in &mut block.lanes {
                for sample in lane.iter_mut() {
                    *sample += self.level;
                }
            }
        }

        fn sounds_alone(&self) -> bool {
            self.alone
        }
    }

    const REST_RATE: f64 = 48_000.0;
    const REST_FRAMES: usize = 480;
    const REST_SAMPLES: usize = REST_FRAMES * crate::graph::CHANNELS;

    /// The blocks a stopped, silent device is still run for: the wait, in blocks.
    fn the_wait() -> u32 {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let blocks = (REST_AFTER_SECONDS * REST_RATE / REST_FRAMES as f64) as u32;
        blocks
    }

    /// The live stream's bank: what only the render a producer hears is handed.
    fn live() -> Option<&'static crate::faces::FaceBank> {
        Some(Box::leak(Box::new(crate::faces::FaceBank::new())))
    }

    fn stopped() -> Context<'static> {
        Context {
            sample_rate: REST_RATE,
            ..Context::default()
        }
    }

    /// A rack of one counting device: `(the rack, its slot, its count of blocks)`.
    fn counting(level: f64, alone: bool) -> (DeviceRack, usize, Arc<std::sync::atomic::AtomicU32>) {
        let blocks = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut rack = DeviceRack::new();
        let slot = rack.push(Box::new(Counting {
            blocks: Arc::clone(&blocks),
            level,
            alone,
        })) as usize;
        (rack, slot, blocks)
    }

    /// Runs `blocks` blocks of silence through `slot`, the transport stopped.
    fn silence(
        rack: &mut DeviceRack,
        slot: usize,
        blocks: u32,
        faces: Option<&'static crate::faces::FaceBank>,
    ) {
        let mut samples = [0.0_f64; REST_SAMPLES];
        for _ in 0..blocks {
            samples.fill(0.0);
            rack.process_shown(slot, &mut samples, stopped(), faces);
        }
    }

    fn ran(blocks: &std::sync::atomic::AtomicU32) -> u32 {
        blocks.load(Ordering::Relaxed)
    }

    /// ⛔⛔ **A STOPPED, SILENT DEVICE IS RUN FOR THE WAIT AND THEN NOT AGAIN** — TASK-679D.
    /// ▶ Measured on the release build: eight tracks and twenty-four devices, stopped and
    /// silent, cost the app half a core for as long as the session was open.
    #[test]
    fn a_stopped_silent_device_rests_after_the_wait() {
        let (mut rack, slot, blocks) = counting(0.0, false);
        let faces = live();
        silence(&mut rack, slot, the_wait(), faces);
        assert_eq!(ran(&blocks), the_wait(), "it is run for the whole wait");
        silence(&mut rack, slot, 500, faces);
        assert_eq!(
            ran(&blocks),
            the_wait(),
            "⛔ a stopped, silent device was still run after the wait"
        );
        // ⚠ And what it hands on while it rests is exact silence.
        let mut samples = [1.0e-9_f64; REST_SAMPLES];
        rack.process_shown(slot, &mut samples, stopped(), faces);
        assert!(samples.iter().all(|sample| *sample == 0.0));
    }

    /// ⛔ Sound coming in is processed in the block it comes in, and the wait starts over.
    #[test]
    fn sound_coming_in_wakes_a_resting_device_at_once() {
        let (mut rack, slot, blocks) = counting(0.0, false);
        let faces = live();
        silence(&mut rack, slot, the_wait() + 10, faces);
        let before = ran(&blocks);
        assert_eq!(before, the_wait(), "it was resting");
        let mut loud = [0.25_f64; REST_SAMPLES];
        rack.process_shown(slot, &mut loud, stopped(), faces);
        assert_eq!(
            ran(&blocks),
            before + 1,
            "⛔ sound came in and it was not run"
        );
        assert!(loud.iter().all(|sample| (*sample - 0.25).abs() < 1e-12));
        silence(&mut rack, slot, the_wait(), faces);
        assert_eq!(
            ran(&blocks),
            before + 1 + the_wait(),
            "⛔ it was not run for the whole wait after it woke"
        );
    }

    /// ⛔ A note wakes it too: an instrument's own, and the notes a track hands an effect.
    #[test]
    fn a_note_wakes_a_resting_device_at_once() {
        let (mut rack, slot, blocks) = counting(0.0, false);
        let faces = live();
        silence(&mut rack, slot, the_wait() + 10, faces);
        let before = ran(&blocks);
        assert_eq!(before, the_wait(), "it was resting");
        let mut samples = [0.0_f64; REST_SAMPLES];
        let mut events = Vec::new();
        rack.process_notes_out_shown(
            slot,
            &mut samples,
            &mut [a_note(60)],
            &mut events,
            stopped(),
            faces,
        );
        assert_eq!(
            ran(&blocks),
            before + 1,
            "⛔ an instrument's note did not wake it"
        );

        silence(&mut rack, slot, the_wait() + 10, faces);
        let before = ran(&blocks);
        assert_eq!(before, 2 * the_wait() + 1, "it was resting again");
        rack.open_notes(slot);
        rack.hand_notes(slot, &[a_note(64)], REST_FRAMES);
        samples.fill(0.0);
        rack.process_shown(slot, &mut samples, stopped(), faces);
        assert_eq!(
            ran(&blocks),
            before + 1,
            "⛔ a note its track handed it did not wake it"
        );
    }

    /// ⛔ Nothing rests while the transport rolls, and a stop starts the wait from nothing.
    #[test]
    fn a_rolling_transport_keeps_every_device_running() {
        let (mut rack, slot, blocks) = counting(0.0, false);
        let faces = live();
        let rolling = Context {
            rolling: true,
            ..stopped()
        };
        let mut samples = [0.0_f64; REST_SAMPLES];
        for _ in 0..the_wait() + 50 {
            rack.process_shown(slot, &mut samples, rolling, faces);
        }
        assert_eq!(
            ran(&blocks),
            the_wait() + 50,
            "⛔ a device rested while the song played"
        );
        silence(&mut rack, slot, the_wait(), faces);
        assert_eq!(
            ran(&blocks),
            2 * the_wait() + 50,
            "⛔ the wait did not start over when the transport stopped"
        );
        silence(&mut rack, slot, 10, faces);
        assert_eq!(ran(&blocks), 2 * the_wait() + 50, "and then it rests");
    }

    /// ⛔ A device still sounding is being heard: its tail is never cut.
    #[test]
    fn a_device_that_still_sounds_never_rests() {
        let (mut rack, slot, blocks) = counting(0.01, false);
        silence(&mut rack, slot, the_wait() + 200, live());
        assert_eq!(ran(&blocks), the_wait() + 200);
    }

    /// ⛔ One that falls silent and sounds again by itself says so, and is always run.
    #[test]
    fn a_device_that_sounds_alone_never_rests() {
        let (mut rack, slot, blocks) = counting(0.0, true);
        silence(&mut rack, slot, the_wait() + 200, live());
        assert_eq!(ran(&blocks), the_wait() + 200);
    }

    /// ⛔ **No render but the live stream's rests** — a bounce, a freeze, an export and a test
    /// hand no face bank, so what is written to a file is what it was.
    #[test]
    fn no_render_but_the_live_one_rests() {
        let (mut rack, slot, blocks) = counting(0.0, false);
        silence(&mut rack, slot, the_wait() + 200, None);
        assert_eq!(ran(&blocks), the_wait() + 200);
    }

    /// ⛔ A key that sounds keeps a keyed device running: what it holds follows its key.
    #[test]
    fn a_key_that_sounds_keeps_a_keyed_device_running() {
        let (mut rack, slot, blocks) = counting(0.0, false);
        let faces = live();
        let mut samples = [0.0_f64; REST_SAMPLES];
        let loud = [0.5_f64; REST_SAMPLES];
        for _ in 0..the_wait() + 50 {
            rack.process_keyed(slot, &mut samples, &loud, stopped(), faces);
        }
        assert_eq!(
            ran(&blocks),
            the_wait() + 50,
            "⛔ it rested under a key that sounded"
        );
        let quiet = [0.0_f64; REST_SAMPLES];
        for _ in 0..the_wait() + 50 {
            rack.process_keyed(slot, &mut samples, &quiet, stopped(), faces);
        }
        assert_eq!(
            ran(&blocks),
            2 * the_wait() + 50,
            "a silent key lets it rest"
        );
    }

    /// ⛔ **A resting device goes on resting in the plan that takes it over** — every edit
    /// publishes a plan, and one that woke the whole session would cost what resting saves.
    /// ⛔ **Unless a control of its own moved**: then it is run again for the wait, so what it
    /// smooths arrives in silence, as it always did.
    #[test]
    fn a_resting_device_is_carried_resting_and_a_moved_control_wakes_it() {
        let key = DeviceKey::Device([7; 16]);
        let faces = live();
        let blocks = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let device = Box::new(Counting {
            blocks: Arc::clone(&blocks),
            level: 0.0,
            alone: false,
        });
        let mut memory = Carry::default();
        let mut playing = DeviceRack::new();
        let slot = playing.push_built(device, Some(key), &[1.0], 0, REST_RATE, 512, 0, false);
        let slot = slot as usize;
        playing.record(&mut memory, 0);
        silence(&mut playing, slot, the_wait() + 10, faces);
        let rested_at = ran(&blocks);

        // The next plan, its controls the same: it takes the device over, still resting.
        let take = |from: &mut DeviceRack, memory: &mut Carry, params: &[f64]| {
            let carried = memory
                .carries(key, "eq", params, 0, REST_RATE, 512)
                .cloned()
                .expect("the device can be carried");
            let mut next = DeviceRack::new();
            let (slot, _) = next.push_wanted(key, &carried, params);
            assert_eq!(next.resolve(None, memory), 0);
            next.record(memory, 0);
            next.take_over(from);
            (next, slot as usize)
        };
        let (mut same, slot) = take(&mut playing, &mut memory, &[1.0]);
        silence(&mut same, slot, 50, faces);
        assert_eq!(
            ran(&blocks),
            rested_at,
            "⛔ a plan with nothing of its own changed woke a resting device"
        );

        // And one that moved a control of its own: run again, for the whole wait.
        let (mut moved, slot) = take(&mut same, &mut memory, &[2.0]);
        silence(&mut moved, slot, the_wait() + 50, faces);
        assert_eq!(
            ran(&blocks),
            rested_at + the_wait(),
            "⛔ a moved control did not wake it for the wait"
        );
    }

    /// A DEVICE THIS CRATE DID NOT BUILD ACTUALLY PROCESSES.
    ///
    /// THE GATE THE WHOLE DEFECT NEEDED. For all of Phase 6 and 7 a hosted
    /// plugin was loaded, activated and latency-compensated, and the rack could
    /// only ever hold one of Wavelyne's own seventy-five - so the signal went
    /// straight past it. Audio in, changed audio out, through something
    /// `registry::build` cannot make.
    /// ⛔ Review of M12–M14 (slice 12): **what a device hands on is finite** — a device that
    /// answers NaN hands the next one silence, never the NaN its filters would hold for ever.
    #[test]
    fn a_device_that_answers_nan_hands_the_next_one_silence() {
        let blocks = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::clone(&blocks),
            latency: 0,
            emits: Vec::new(),
            gain: f64::NAN,
        })) as usize;
        let mut samples = [1.0_f64; 8];
        rack.process(slot, &mut samples, Context::default());
        assert_eq!(blocks.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(samples.iter().all(|s| *s == 0.0), "{samples:?}");
    }

    #[test]
    fn a_foreign_device_in_the_rack_actually_processes() {
        let blocks = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::clone(&blocks),
            latency: 0,
            emits: Vec::new(),
            gain: 0.5,
        })) as usize;

        let mut samples = [1.0_f64; 8];
        rack.process(slot, &mut samples, Context::default());

        assert_eq!(blocks.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(
            samples.iter().all(|s| (*s - 0.5).abs() < 1e-12),
            "the block reached the rack and came back unchanged: {samples:?}"
        );
    }

    /// WHAT A FOREIGN DEVICE EMITS COMES BACK OUT.
    ///
    /// This is what an arpeggiator, a chord device or Freally MIDI Master is
    /// FOR, and until `process_notes_out` existed there was nowhere to put it -
    /// so the notes were drained from the plugin, carried across the pipe, and
    /// dropped on the floor.
    #[test]
    fn the_notes_a_foreign_device_emits_reach_the_caller() {
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(60), a_note(64)],
            gain: 1.0,
        })) as usize;

        let mut samples = [0.0_f64; 8];
        let mut events = Vec::new();
        rack.process_notes_out(slot, &mut samples, &mut [], &mut events, Context::default());

        assert_eq!(events.len(), 2, "the device's notes were dropped");
    }

    /// THE EVENT LIST IS CLEARED PER DEVICE, NOT ACCUMULATED.
    ///
    /// A caller reusing one buffer down a chain must get each device's own
    /// output. Accumulating would make the second device in a rack appear to
    /// emit the first one's notes as well as its own.
    #[test]
    fn a_reused_event_list_carries_only_this_devices_notes() {
        let mut rack = DeviceRack::new();
        let first = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(60)],
            gain: 1.0,
        })) as usize;
        let second = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(67)],
            gain: 1.0,
        })) as usize;

        let mut samples = [0.0_f64; 8];
        let mut events = Vec::new();
        rack.process_notes_out(
            first,
            &mut samples,
            &mut [],
            &mut events,
            Context::default(),
        );
        rack.process_notes_out(
            second,
            &mut samples,
            &mut [],
            &mut events,
            Context::default(),
        );

        assert_eq!(events.len(), 1, "the list accumulated across two devices");
    }

    /// A STOCK DEVICE EMITS NOTHING, AND THE LIST SAYS SO.
    ///
    /// The regression this guards: `process_notes_out` clears the caller's list
    /// itself, so a stock device — which writes nothing to it — must still leave
    /// it empty rather than holding whatever was in it.
    #[test]
    fn a_stock_device_leaves_the_event_list_empty() {
        let mut rack = DeviceRack::new();
        let device = wavelyne_dsp::registry::build("channel_strip", 48_000.0, 128).expect("built");
        let slot = rack.push(device) as usize;

        let mut samples = [0.0_f64; 8];
        let mut events = vec![a_note(60)];
        rack.process_notes_out(slot, &mut samples, &mut [], &mut events, Context::default());

        assert!(
            events.is_empty(),
            "a stock device left somebody else's notes"
        );
    }

    #[test]
    fn the_two_kinds_share_one_slot_numbering() {
        // `NodeKind::Device { slot }` does not know which kind it points at,
        // so a mixed rack must number them in one sequence.
        let mut rack = DeviceRack::new();
        let stock = rack
            .push(wavelyne_dsp::registry::build("channel_strip", 48_000.0, 128).expect("built"));
        let foreign = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: Vec::new(),
            gain: 1.0,
        }));

        assert_eq!((stock, foreign), (0, 1));
        assert!(!rack.is_foreign(0));
        assert!(rack.is_foreign(1));
        assert_eq!(rack.len(), 2);
    }

    /// A HOSTED NOTE DEVICE IN A NOTE CHAIN ACTUALLY RUNS.
    ///
    /// The `Domain::Note` half of the same defect. Sixteen of Wavelyne's own
    /// devices once had no seam to run in; a hosted arpeggiator had one and was
    /// still passed straight through, so the notes reaching the instrument were
    /// the ones the arrangement sent rather than the ones the plugin made.
    #[test]
    fn a_foreign_note_device_in_a_chain_rewrites_the_notes() {
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(72), a_note(76), a_note(79)],
            gain: 1.0,
        })) as usize;

        let arrived = [a_note(60)];
        let mut written = [a_note(0); wavelyne_dsp::device::MAX_BLOCK_NOTES];
        let mut stream =
            wavelyne_dsp::device::NoteStream::new(&arrived, &mut written, 128, Context::default());
        rack.process_note_chain(slot, &mut stream, &mut [0.0; 128 * crate::graph::CHANNELS]);

        let out: Vec<u8> = stream
            .written()
            .iter()
            .filter_map(|note| match note.message {
                wavelyne_dsp::device::NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        assert_eq!(
            out,
            vec![72, 76, 79],
            "the chain passed the arrangement's notes through instead of the plugin's"
        );
    }

    /// ⛔ NOTHING ON THE AUDIO THREAD ALLOCATES.
    ///
    /// THE RULE THIS FILE EXISTS UNDER. The first draft of the foreign path
    /// wrote `let mut events = Vec::new()` per block, which allocates the
    /// instant a hosted device emits its first note - inside a callback with a
    /// 2.6 ms budget. Capacity is the observable proxy: a `Vec` that never grows
    /// never called the allocator.
    #[test]
    fn a_foreign_devices_note_buffer_never_grows_while_rendering() {
        let full: Vec<_> = (0..wavelyne_dsp::device::MAX_BLOCK_NOTES)
            .map(|index| a_note((index % 128) as u8))
            .collect();
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: full,
            gain: 1.0,
        })) as usize;

        let capacity = |rack: &DeviceRack| match &rack.devices[slot] {
            Slot::Foreign { events, .. } => events.capacity(),
            Slot::Stock(_) => unreachable!("pushed as foreign"),
        };
        let reserved = capacity(&rack);
        assert!(
            reserved >= wavelyne_dsp::device::MAX_BLOCK_NOTES,
            "the buffer was not sized for a full block: {reserved}"
        );

        // Every path that can reach a foreign device from the audio thread.
        let mut samples = [0.0_f64; 8];
        rack.process(slot, &mut samples, Context::default());
        // ⛔⛔ **INCLUDING `process_notes_out`, WHICH THIS GATE USED TO SKIP.**
        // ▶ It is the one path `RenderPlan::process` actually takes for a hosted
        // instrument, and the only one that hands the CALLER's buffer to the
        // device rather than the slot's own — so the real-time guarantee there
        // rests on the implementation honouring `events_out.capacity()`. ⚠ The
        // gate exercised the three buffered paths and not the one that matters.
        // Found by `/code-review`.
        let mut caller = Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES);
        let reserved_by_caller = caller.capacity();
        rack.process_notes_out(
            slot,
            &mut samples,
            &mut [a_note(60)],
            &mut caller,
            Context::default(),
        );
        assert_eq!(
            caller.capacity(),
            reserved_by_caller,
            "`process_notes_out` grew the caller's buffer, which means the audio thread called \
             the allocator"
        );
        let arrived = [a_note(60)];
        let mut written = [a_note(0); wavelyne_dsp::device::MAX_BLOCK_NOTES];
        let mut stream =
            wavelyne_dsp::device::NoteStream::new(&arrived, &mut written, 128, Context::default());
        rack.process_note_chain(slot, &mut stream, &mut [0.0; 128 * crate::graph::CHANNELS]);

        assert_eq!(
            capacity(&rack),
            reserved,
            "the note buffer grew, which means the audio thread called the allocator"
        );
    }

    #[test]
    fn a_slot_the_rack_does_not_have_emits_nothing_and_does_not_panic() {
        let mut rack = DeviceRack::new();
        let mut samples = [0.25_f64; 8];
        let mut events = vec![a_note(60)];
        rack.process_notes_out(9, &mut samples, &mut [], &mut events, Context::default());
        assert_eq!(samples, [0.25_f64; 8]);
        assert!(events.is_empty());
    }

    #[test]
    fn a_rack_reports_what_is_in_it_in_order() {
        let mut rack = DeviceRack::new();
        assert!(rack.is_empty());
        for type_id in ["channel_strip", "compressor", "delay"] {
            let device = wavelyne_dsp::registry::build(type_id, 48_000.0, 128).expect("built");
            rack.push(device);
        }
        assert_eq!(rack.len(), 3);
        assert_eq!(rack.type_ids(), ["channel_strip", "compressor", "delay"]);
        assert_eq!(
            format!("{rack:?}"),
            r#"["channel_strip", "compressor", "delay"]"#
        );
    }

    #[test]
    fn a_slot_the_rack_does_not_have_leaves_the_block_alone() {
        // ⚠ The same rule `Player` and `Instrument` already follow: a project
        // can shrink between a publish and the block that renders it.
        let mut rack = DeviceRack::new();
        let mut samples = [0.25_f64; 8];
        rack.process(9, &mut samples, Context::default());
        assert_eq!(samples, [0.25_f64; 8]);
    }

    #[test]
    fn a_device_in_the_rack_actually_processes() {
        // ⛔ The point of the whole module: audio in, changed audio out.
        let mut rack = DeviceRack::new();
        let mut device =
            wavelyne_dsp::registry::build("channel_strip", 48_000.0, 128).expect("built");
        // A big low shelf cut, so silence is not the only possible answer.
        device.set_param(1, -18.0);
        device.set_param(2, 600.0);
        let slot = rack.push(device) as usize;

        // ⚠ A knob moved glides over 30 ms (TASK-411: the studio's EQ inside),
        // so 200 ms are played and the last 50 ms, the cut settled, are read.
        let mut samples: Vec<f64> = (0..9_600)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 100.0 * n as f64 / 48_000.0;
                0.5 * phase.sin()
            })
            .collect();
        let before = samples.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        for chunk in samples.chunks_mut(64) {
            rack.process(slot, chunk, Context::default());
        }
        let after = samples[7_200..]
            .iter()
            .fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(after < before * 0.5, "before {before}, after {after}");
    }

    // ── B-2: a late answer's notes land inside the block they are handed on in ──

    /// ⚠ **A hosted note device as a live voice behaves across a loop wrap.**
    /// It plays, in call N, its answer to call N-1 — at the frames that call
    /// was given — so a wrap that cut a 300-frame span and then a 112-frame one
    /// hands notes at frame 300 into a block 112 frames long. `script` is what
    /// it hands back on each call, in turn; then nothing.
    struct Late {
        script: std::collections::VecDeque<Vec<wavelyne_dsp::device::TimedNote>>,
    }

    impl ForeignDevice for Late {
        fn process_foreign(
            &mut self,
            samples: &mut [f64],
            _notes: &[wavelyne_dsp::device::TimedNote],
            events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
            _context: Context,
        ) {
            samples.fill(0.0);
            if let Some(answer) = self.script.pop_front() {
                events_out.extend_from_slice(&answer);
            }
        }

        fn latency_samples(&self) -> u32 {
            0
        }

        fn name(&self) -> &str {
            "Late"
        }
    }

    /// The block a wrap left short.
    const SHORT: usize = 112;
    /// Where in the longer span before it the answer's notes were written.
    const PAST_IT: u32 = 300;

    fn at(
        frame: u32,
        message: wavelyne_dsp::device::NoteMessage,
    ) -> wavelyne_dsp::device::TimedNote {
        wavelyne_dsp::device::TimedNote { frame, message }
    }

    fn on(frame: u32) -> wavelyne_dsp::device::TimedNote {
        at(frame, wavelyne_dsp::device::NoteMessage::on(60, 1.0))
    }

    fn off(frame: u32) -> wavelyne_dsp::device::TimedNote {
        at(frame, wavelyne_dsp::device::NoteMessage::off(60))
    }

    /// ⛔ **An instrument that writes down the frames it is handed.**
    struct Frames {
        handed: std::sync::Arc<std::sync::Mutex<Vec<u32>>>,
    }

    impl ForeignDevice for Frames {
        fn process_foreign(
            &mut self,
            samples: &mut [f64],
            notes: &[wavelyne_dsp::device::TimedNote],
            _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
            _context: Context,
        ) {
            samples.fill(0.0);
            if let Ok(mut handed) = self.handed.lock() {
                handed.extend(notes.iter().map(|note| note.frame));
            }
        }

        fn latency_samples(&self) -> u32 {
            0
        }

        fn name(&self) -> &str {
            "Frames"
        }
    }

    /// ⛔⛔ **AN INSTRUMENT IS HANDED ITS NOTES INSIDE THE BLOCK, AND WHAT
    /// LEAVES A DEVICE KEEPS ITS FRAME** — B-2 of the M2 closeout review, and
    /// its review. ⚠ What a note chain hands on and what an instrument emits
    /// are what a bus carries and a take reads — moved, a note made at 300 of
    /// a 400-frame block was recorded at the end of the 112-frame one it came
    /// back in. Only the copy the instrument is handed moves.
    #[test]
    fn an_instrument_is_handed_a_late_answer_inside_the_block() {
        let mut rack = DeviceRack::new();
        let chain = rack.push_foreign(Box::new(Late {
            script: [vec![on(PAST_IT), off(PAST_IT + 5)]].into(),
        })) as usize;
        let mut written = [on(0); wavelyne_dsp::device::MAX_BLOCK_NOTES];
        let mut stream =
            wavelyne_dsp::device::NoteStream::new(&[], &mut written, SHORT, Context::default());
        rack.process_note_chain(
            chain,
            &mut stream,
            &mut [0.0; SHORT * crate::graph::CHANNELS],
        );
        let mut notes = stream.written().to_vec();
        let left: Vec<u32> = notes.iter().map(|note| note.frame).collect();
        assert_eq!(
            left,
            [PAST_IT, PAST_IT + 5],
            "⛔ what left the note chain was moved — the bus and the take read it"
        );

        let handed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let instrument = rack.push_foreign(Box::new(Frames {
            handed: std::sync::Arc::clone(&handed),
        })) as usize;
        let mut samples = [0.0_f64; SHORT * crate::graph::CHANNELS];
        let mut events = Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES);
        rack.process_notes_out(
            instrument,
            &mut samples,
            &mut notes,
            &mut events,
            Context::default(),
        );
        let handed = handed
            .lock()
            .map(|frames| frames.clone())
            .unwrap_or_default();
        assert_eq!(
            handed.len(),
            2,
            "the note and its release did not both arrive"
        );
        assert!(
            handed.iter().all(|&frame| (frame as usize) < SHORT),
            "⛔ an instrument was handed notes at frames {handed:?} in a block {SHORT} frames long \
             — it plays a block's notes inside it, so these are lost"
        );

        let emitter = rack.push_foreign(Box::new(Late {
            script: [vec![on(PAST_IT)]].into(),
        })) as usize;
        rack.process_notes_out(
            emitter,
            &mut samples,
            &mut [],
            &mut events,
            Context::default(),
        );
        let emitted: Vec<u32> = events.iter().map(|note| note.frame).collect();
        assert_eq!(
            emitted,
            [PAST_IT],
            "what an instrument emitted was moved — the track that plays it moves its own copy"
        );
    }

    /// ⛔ **A sampler that holds a looped tone while its key is down**, released
    /// in 10 ms — so whether a note sounded, and whether it stopped, can be
    /// heard.
    fn a_held_sampler() -> Box<dyn wavelyne_dsp::device::StockDevice> {
        let Some(mut device) = wavelyne_dsp::registry::build("sampler", 48_000.0, 512) else {
            panic!("the sampler is not in this build");
        };
        let lane: Vec<f32> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 440.0 * n as f64 / 48_000.0;
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.5 * phase.sin()) as f32;
                value
            })
            .collect();
        device.load_sample(
            0,
            Some(std::sync::Arc::new(
                wavelyne_dsp::sample::SampleData::from_lanes(lane.clone(), lane, 48_000.0),
            )),
        );
        // ⚠ Loop mode, no attack, a 10 ms release.
        device.set_param(2, 1.0);
        device.set_param(7, 0.0);
        device.set_param(8, 10.0);
        device
    }

    /// Runs `blocks` short blocks through a late note device into a stock
    /// sampler, as a track's note chain feeds its instrument, and answers the
    /// loudest sample of each block.
    fn through_a_sampler(
        script: Vec<Vec<wavelyne_dsp::device::TimedNote>>,
        blocks: usize,
    ) -> Vec<f64> {
        let mut rack = DeviceRack::new();
        let chain = rack.push_foreign(Box::new(Late {
            script: script.into(),
        })) as usize;
        let sampler = rack.push(a_held_sampler()) as usize;
        let mut written = [on(0); wavelyne_dsp::device::MAX_BLOCK_NOTES];
        let mut events = Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES);
        let context = Context {
            sample_rate: 48_000.0,
            ..Context::default()
        };
        (0..blocks)
            .map(|_| {
                let mut stream =
                    wavelyne_dsp::device::NoteStream::new(&[], &mut written, SHORT, context);
                rack.process_note_chain(
                    chain,
                    &mut stream,
                    &mut [0.0; SHORT * crate::graph::CHANNELS],
                );
                let mut notes = stream.written().to_vec();
                let mut samples = [0.0_f64; SHORT * crate::graph::CHANNELS];
                rack.process_notes_out(sampler, &mut samples, &mut notes, &mut events, context);
                samples
                    .iter()
                    .fold(0.0_f64, |top, sample| top.max(sample.abs()))
            })
            .collect()
    }

    /// ⛔⛔ **A LATE NOTE-ON SOUNDS ON A STOCK INSTRUMENT.** ▶ Red before B-2:
    /// the sampler plays a block's notes inside it, and one at frame 300 of a
    /// 112-frame block was never played.
    #[test]
    fn a_late_note_on_sounds_on_a_stock_instrument() {
        let peaks = through_a_sampler(vec![vec![on(PAST_IT)]], 8);
        assert!(
            peaks.iter().any(|&peak| peak > 0.05),
            "⛔ a note a late answer handed on past the end of a short block never sounded: \
             peaks {peaks:?}"
        );
    }

    /// ⛔⛔ **AND A LATE NOTE-OFF RELEASES IT** — a dropped release is a voice
    /// stuck on for the rest of the session.
    #[test]
    fn a_late_note_off_releases_a_stock_instrument() {
        let mut script = vec![vec![on(0)]];
        script.extend(std::iter::repeat_n(Vec::new(), 3));
        script.push(vec![off(PAST_IT)]);
        let peaks = through_a_sampler(script, 64);
        assert!(peaks[1] > 0.05, "the held note never sounded: {peaks:?}");
        let last = peaks.last().copied().unwrap_or_default();
        assert!(
            last < 1e-4,
            "⛔ a note-off a late answer handed on past the end of a short block was lost, and \
             the voice is still sounding {} blocks later: peak {last}",
            peaks.len() - 5
        );
    }
}
