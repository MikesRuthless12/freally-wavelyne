//! ⛔ **VST 3 hosting** — TASK-069.
//!
//! ## ⛔ The binding decision, and it is closed
//!
//! The roadmap wrote this task as a `cxx` C++ bridge to the official SDK,
//! because the SDK was GPLv3-or-proprietary and the only Rust binding
//! (`vst3-sys`) was GPLv3. ⛔ **Both halves of that stopped being true.**
//! `docs/legal/vst3-sdk.md` records the licence read from the file itself: the
//! SDK is **MIT** from 3.8, and `vst3` (coupler-rs) is MIT **and** Apache-2.0
//! and was written for closed-source hosts.
//!
//! **So the bridge is not built, and the consequence is bigger than one file:**
//!
//! | | Before | Now |
//! |---|---|---|
//! | C++ toolchain in the build | required | ⛔ **none** |
//! | …on three CI runners | required | ⛔ **none** |
//! | …in the README's build requirements | required | ⛔ **none** |
//! | SDK vendored into the tree | required | ⛔ **none** — `vst3` 0.3.0 ships pre-generated bindings with `build = false` |
//! | The claim | *"the bridge is the only C++ in the repository"* | ⛔ ***"there is no C++ in the repository"*** |
//!
//! ⚠ **The crate was evaluated, not assumed** — the roadmap asked for exactly
//! that. It is maintained by coupler-rs, its bindings are generated from the
//! 3.8.0 headers and shipped in the crate source, and the surface this host uses
//! is small: factory, component, audio processor, edit controller, and five COM
//! objects implemented on this side. ⛔ It is pinned at `=0.3.0` because the
//! binding *is* the ABI.
//!
//! ⛔ **`vst3-sys` stays banned in `deny.toml`.** It is GPLv3 as a derivative of
//! the *old* SDK — a fact about that crate, not about VST3 and not about Rust.
//!
//! ## What is implemented on this side of the boundary
//!
//! VST 3 is COM, and a host is not a caller — it is a set of objects the plugin
//! calls back into. Five of them live here:
//!
//! | Object | What it is for |
//! |---|---|
//! | [`HostApplication`] | `IHostApplication` — the context every plugin's `initialize` is handed |
//! | [`ComponentHandler`] | `IComponentHandler` — where a knob turned in the plugin's own window arrives |
//! | `MemoryStream` | `IBStream` — how state crosses, in both directions, over a bounded `Vec<u8>` |
//! | `ParameterChanges` / `ParameterQueue` | `IParameterChanges` — automation, at sample offsets inside the block |
//! | `EventList` | `IEventList` — notes |
//!
//! ## ⚠ Where the two formats differ, and what this module does about it
//!
//! - **Values are already normalised.** VST 3 speaks `0..=1` natively, so
//!   [`crate::device::ParamInfo::min_plain`] and `max_plain` are `0..=1` too and
//!   `getParamStringByValue` is what produces the readout. That is the honest
//!   record: the plugin's plain range is its own business and it does not
//!   publish one.
//! - **Two objects, one plugin.** `IComponent` processes and `IEditController`
//!   holds the parameters, and they may be separate classes. ⛔ The state has to
//!   be pushed from the first into the second with `setComponentState` or the
//!   window opens showing defaults over a preset that is really loaded.
//! - **One event stream in, two out.** [`crate::device::Event`] is one ordered
//!   list; it is split into `IEventList` and `IParameterChanges` here, which is
//!   arithmetic — the module header of [`crate::device`] explains why the merge
//!   direction is the safe one.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use crate::noteids::NoteIds;
use vst3::Steinberg::Vst::{
    BusDirections_, IAudioProcessor, IAudioProcessorTrait, IComponent, IComponentHandler,
    IComponentHandlerTrait, IComponentTrait, IConnectionPoint, IConnectionPointTrait,
    IEditController, IEditControllerTrait, IEventList, IEventListTrait, IHostApplication,
    IHostApplicationTrait, IMidiMapping, IMidiMappingTrait, INoteExpressionController,
    IParamValueQueue, IParamValueQueueTrait, IParameterChanges, IParameterChangesTrait,
    MediaTypes_, ParamID, ParamValue, ParameterInfo, ParameterInfo_, ProcessContext,
    ProcessContext_, ProcessData, ProcessModes_, ProcessSetup, String128, SymbolicSampleSizes_,
    ViewType,
};
use vst3::Steinberg::{
    char16, char8, int32, int64, kInvalidArgument, kPlatformTypeHWND, kPlatformTypeNSView,
    kPlatformTypeX11EmbedWindowID, kResultFalse, kResultOk, tresult, uint32, IBStream,
    IBStreamTrait, IBStream_, IPlugView, IPlugViewTrait, IPluginBaseTrait, IPluginFactory,
    IPluginFactoryTrait, PClassInfo, PClassInfo2, TUID,
};
use vst3::{Class, ComPtr, ComWrapper, Interface};

use crate::device::{
    copy_lanes, copy_padded, Activation, BusInfo, BusKind, BusLayout, Device, DeviceDescriptor,
    DeviceError, Event, ParamFlags, ParamId, ParamInfo, PendingParams, PluginFormat, ProcessBlock,
    MAX_BUS_CHANNELS, MAX_STATE_BYTES,
};

/// ⛔ **A VST 3 enum constant, as the `int32` the VST 3 API takes.**
///
/// ⛔ **This exists because the constants are a DIFFERENT TYPE on different
/// platforms and the parameters are not.** `vst3`'s own CHANGELOG says why: an
/// enum with no explicit base type has a different underlying integer type per
/// compiler, and the crate resolves that with `#[cfg]` — so
/// `support::DefaultEnumType` is `c_int` on Windows and `c_uint` on macOS and
/// Linux, while `MediaType`, `BusType` and `BusDirection` are `int32`
/// everywhere.
///
/// ⚠ **A plain `as int32` at each site does not work**, and that is the trap:
/// it is a *necessary* cast on macOS and Linux and an **unnecessary** one on
/// Windows, where `clippy::unnecessary_cast` rejects it — and CI runs clippy
/// with `-D warnings` on all three. So the platform difference is resolved once,
/// here, by the same mechanism the crate itself uses.
///
/// ⚠ Every one of those aliases is the *same* type, so one function serves all
/// of them.
#[cfg(target_os = "windows")]
const fn as_int32(value: vst3::Steinberg::Vst::MediaTypes) -> vst3::Steinberg::int32 {
    value
}

/// A VST 3 enum constant, as the `int32` the VST 3 API takes. See the Windows
/// half above for why this is `#[cfg]`-gated.
#[cfg(not(target_os = "windows"))]
#[allow(
    clippy::cast_possible_wrap,
    reason = "every VST 3 enum constant is a small non-negative number, and the \
              API's own parameter type for them is int32"
)]
const fn as_int32(value: vst3::Steinberg::Vst::MediaTypes) -> vst3::Steinberg::int32 {
    value as vst3::Steinberg::int32
}

/// ⛔ **The most parameters this host will read from one plugin.**
///
/// ⚠ Serum has about 1 400 and Surge XT about 2 000, so this is well clear of
/// any real plugin. It is a bound before an allocation on a number that came
/// from somebody else's code, not a product limit — the same guard
/// `wavelyne_audio::wav`'s `MAX_CHANNELS` is at the file end of the product.
const MAX_PARAMS: i32 = 65_536;

/// The category string that marks a class as an audio plugin.
///
/// ⚠ A `.vst3` factory also lists controllers, and a host that instantiated one
/// of those as a plugin gets an object with no `IAudioProcessor` and a confusing
/// error four calls later.
const AUDIO_MODULE_CLASS: &str = "Audio Module Class";

// ─────────────────────────────────────────────────────────────────────────────
// The five COM objects this host provides
// ─────────────────────────────────────────────────────────────────────────────

/// `IHostApplication` — what a plugin's `initialize` is handed.
///
/// ⚠ **Not optional in practice.** A plugin handed a null context is entitled to
/// refuse to initialise, and several do.
pub struct HostApplication;

impl Class for HostApplication {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for HostApplication {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        if name.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: the caller gave us a `String128` to fill, which is the whole
        // contract of this method.
        unsafe { write_string128(&mut *name, "Freally Wavelyne") };
        kResultOk
    }

    unsafe fn createInstance(
        &self,
        _cid: *mut TUID,
        _iid: *mut TUID,
        _obj: *mut *mut c_void,
    ) -> tresult {
        // ⛔ Wavelyne creates nothing on a plugin's behalf. The interfaces a plugin
        // asks for here (`IMessage`, `IAttributeList`) are the component/
        // controller messaging channel, and this host keeps them in one process
        // so it does not need one. Refusing is correct and every plugin handles
        // it; inventing an object it would then send messages nobody reads
        // would not be.
        kResultFalse
    }
}

/// `IComponentHandler` — where a knob turned in the plugin's own window lands.
///
/// ⛔ **This is the whole reason a plugin's editor and Wavelyne's automation agree
/// on anything.** Without it a producer moves a knob in the plugin's window and
/// the host never hears about it, so the value is lost on the next save.
pub struct ComponentHandler {
    /// Every parameter the plugin's own window has moved since the last
    /// block, with the newest value of each.
    ///
    /// ⚠ `RefCell` because COM hands `&self` and the plugin calls this from its
    /// own message loop — which, inside a sandbox, is this process's main
    /// thread, the same one `process` runs on.
    ///
    /// ⛔⛔ **IT4 — THIS WAS A LIST NOTHING DRAINED.** Every `performEdit` was
    /// pushed and stayed: it filled at 512 and then dropped every edit after
    /// it, for as long as the plugin was loaded, and not one of them reached
    /// the processor — so a knob turned in the plugin's own window moved the
    /// knob and not the sound. ▶ `process` drains it into the block's
    /// `inputParameterChanges` now (see [`feed_parameter_changes`]), and it
    /// coalesces, so a sweep of one knob is one entry however long it is.
    ///
    /// ⛔ **A `Mutex`, not a `RefCell`** (Gemini's review, S-11): a plugin calls
    /// `performEdit` from whatever thread it likes, and two at once were a data
    /// race or a borrow panic unwinding across COM. The plugin's threads wait
    /// for it; the render path only TRIES it ([`Self::edits_now`]) and never
    /// waits: an edit made mid-block is taken at the next one.
    edits: Mutex<PendingParams>,
    /// ⛔ Set when the plugin asks to be restarted — a preset that changed the
    /// parameter list, or a latency change. ⚠ Read by `honour_restart` at the
    /// top of every block; it was read by nothing. Atomic, for the same reason.
    restart: AtomicI32,
}

impl ComponentHandler {
    /// A handler with nothing recorded yet. ⚠ The one allocation it makes.
    #[must_use]
    pub fn new() -> Self {
        Self {
            edits: Mutex::new(PendingParams::with_capacity(
                crate::device::MAX_BLOCK_EVENTS,
            )),
            restart: AtomicI32::new(0),
        }
    }

    /// The edits, for the plugin's own threads: waits its turn, and a panic
    /// elsewhere never stops it (nothing may unwind across COM).
    fn edits_waiting(&self) -> MutexGuard<'_, PendingParams> {
        self.edits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The edits, for the render path: never waits. `None` while a plugin
    /// thread holds them, and the block goes on without them.
    fn edits_now(&self) -> Option<MutexGuard<'_, PendingParams>> {
        match self.edits.try_lock() {
            Ok(edits) => Some(edits),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// Take every edit the plugin's own window has made, as a list.
    ///
    /// ⚠ **Allocates**, so it is for a caller off the render path.
    /// `process` uses [`Self::drain_into`].
    #[must_use]
    pub fn drain(&self) -> Vec<(ParamID, ParamValue)> {
        let mut out = Vec::new();
        self.edits_waiting()
            .drain(|id, value| out.push((id.0, value)));
        out
    }

    /// ⛔ **Hand every pending edit to `each` and forget them — allocation
    /// free**, keeping the reserved list for the next block.
    pub fn drain_into(&self, mut each: impl FnMut(ParamID, ParamValue)) {
        if let Some(mut edits) = self.edits_now() {
            edits.drain(|id, value| each(id.0, value));
        }
    }

    /// ⛔ **[`Self::drain_into`], stopping where `each` could take no more and
    /// KEEPING the rest for the next block** — H1, review item 10. See
    /// [`PendingParams::drain_while`].
    pub fn drain_while(&self, mut each: impl FnMut(ParamID, ParamValue) -> bool) {
        if let Some(mut edits) = self.edits_now() {
            edits.drain_while(|id, value| each(id.0, value));
        }
    }

    /// Take and clear the restart flags the plugin has asked for.
    #[must_use]
    pub fn take_restart(&self) -> i32 {
        self.restart.swap(0, Ordering::AcqRel)
    }
}

impl Default for ComponentHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Class for ComponentHandler {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for ComponentHandler {
    unsafe fn beginEdit(&self, _id: ParamID) -> tresult {
        // ⚠ A gesture boundary. Wavelyne's own undo groups by operation rather
        // than by gesture, so there is nothing to do here — and answering `ok`
        // is what tells the plugin the host understood.
        kResultOk
    }

    unsafe fn performEdit(&self, id: ParamID, value_normalized: ParamValue) -> tresult {
        // ⛔ Bounded AND coalescing — IT4. A plugin sweeping a knob between two
        // blocks is one entry, and the newest value wins; only more than
        // `MAX_BLOCK_EVENTS` DIFFERENT parameters in one block is dropped, and
        // then it is counted.
        self.edits_waiting()
            .set(ParamId(id), value_normalized.clamp(0.0, 1.0));
        kResultOk
    }

    unsafe fn endEdit(&self, _id: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        self.restart.fetch_or(flags, Ordering::AcqRel);
        kResultOk
    }
}

/// `IBStream` over a `Vec<u8>` — how state crosses in both directions.
///
/// ⛔ **One `Mutex` over the bytes and the cursor** (Gemini's review, S-11): a
/// plugin reads and writes its state from whichever thread it likes, and two
/// `RefCell`s were a data race, or a borrow panic unwinding across COM. Held
/// together, so a read never sees a cursor another thread's write moved
/// half-way.
struct MemoryStream {
    state: Mutex<StreamState>,
}

/// The stream's bytes and where it is in them, changed together.
struct StreamState {
    bytes: Vec<u8>,
    cursor: usize,
    /// ⛔ Gemini's review, B-26: **sticky once a write was refused for the bound**, so a plugin
    /// that ignores the refusal and answers OK cannot have a cut-off state kept as its whole one.
    over: bool,
}

impl MemoryStream {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            state: Mutex::new(StreamState {
                bytes,
                cursor: 0,
                over: false,
            }),
        }
    }

    /// The stream, for whichever thread asks: waits its turn, and a panic
    /// elsewhere never stops it (nothing may unwind across COM).
    fn state(&self) -> MutexGuard<'_, StreamState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self) -> Vec<u8> {
        self.state().bytes.clone()
    }

    /// Whether a write was refused for the bound.
    fn overflowed(&self) -> bool {
        self.state().over
    }
}

/// What a plugin's `getState` into `stream` comes to.
///
/// ⛔ Gemini's review, B-26: **the bound is asked first.** A plugin may ignore a refused write and
/// still answer OK, and what the stream holds then is a cut-off state, never the plugin's whole
/// one; one that fails after a refusal failed because of it.
fn saved_state(said: tresult, stream: &MemoryStream) -> Result<Vec<u8>, DeviceError> {
    if stream.overflowed() {
        return Err(DeviceError::StateTooLarge {
            got: MAX_STATE_BYTES.saturating_add(1),
        });
    }
    if said != kResultOk {
        return Err(DeviceError::Crashed(
            "the plugin refused to write its state".to_owned(),
        ));
    }
    let saved = stream.take();
    if saved.len() > MAX_STATE_BYTES {
        return Err(DeviceError::StateTooLarge { got: saved.len() });
    }
    Ok(saved)
}

impl Class for MemoryStream {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for MemoryStream {
    unsafe fn read(
        &self,
        buffer: *mut c_void,
        num_bytes: int32,
        num_bytes_read: *mut int32,
    ) -> tresult {
        if buffer.is_null() || num_bytes < 0 {
            return kInvalidArgument;
        }
        let mut state = self.state();
        let StreamState { bytes, cursor, .. } = &mut *state;
        let available = bytes.len().saturating_sub(*cursor);
        let wanted = num_bytes as usize;
        let taken = available.min(wanted);
        if taken > 0 {
            // SAFETY: `buffer` is `num_bytes` writable bytes by the caller's
            // contract, and `taken <= num_bytes`.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    bytes[*cursor..].as_ptr(),
                    buffer.cast::<u8>(),
                    taken,
                );
            }
            *cursor += taken;
        }
        if !num_bytes_read.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *num_bytes_read = i32::try_from(taken).unwrap_or(i32::MAX) };
        }
        kResultOk
    }

    unsafe fn write(
        &self,
        buffer: *mut c_void,
        num_bytes: int32,
        num_bytes_written: *mut int32,
    ) -> tresult {
        if buffer.is_null() || num_bytes < 0 {
            return kInvalidArgument;
        }
        let wanted = num_bytes as usize;
        let mut state = self.state();
        let StreamState {
            bytes,
            cursor,
            over,
        } = &mut *state;
        // ⛔ **Bounded before it is allocated for.** A plugin's `getState` is
        // somebody else's code writing into a host's buffer, and § 2.7 does not
        // stop applying because the bytes came from a plugin rather than a file.
        // ⚠ And remembered (B-26): every later write is refused too, and the save says so.
        if *over || cursor.saturating_add(wanted) > MAX_STATE_BYTES {
            *over = true;
            return kResultFalse;
        }
        if bytes.len() < *cursor + wanted {
            bytes.resize(*cursor + wanted, 0);
        }
        // SAFETY: `buffer` is `num_bytes` readable bytes by the caller's
        // contract, and the destination was just sized to hold them.
        unsafe {
            std::ptr::copy_nonoverlapping(
                buffer.cast::<u8>(),
                bytes[*cursor..].as_mut_ptr(),
                wanted,
            );
        }
        *cursor += wanted;
        if !num_bytes_written.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *num_bytes_written = num_bytes };
        }
        kResultOk
    }

    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        let mut state = self.state();
        let length = state.bytes.len() as i64;
        let cursor = &mut state.cursor;
        // ⛔ **Compared as `i64`, and that is a portability fix rather than a
        // style.** The `vst3` crate's own CHANGELOG says it: an enum with no
        // explicit base type has a different underlying integer type on
        // different platforms, and it resolves that with `#[cfg]`. So these
        // three constants are `i32` on Windows and `u32` on macOS and Linux —
        // a `match` on the `i32` parameter compiles on one and fails on the
        // other two, and an `as i32` to fix it is an unnecessary cast clippy
        // rejects on Windows.
        //
        // ⚠ `i64::from` is the portable form because `i64: From<i32>` **and**
        // `i64: From<u32>` both hold, so the same expression compiles wherever
        // the constant landed and costs no cast on either.
        let mode = i64::from(mode);
        let base = if mode == i64::from(IBStream_::IStreamSeekMode_::kIBSeekSet) {
            0
        } else if mode == i64::from(IBStream_::IStreamSeekMode_::kIBSeekCur) {
            *cursor as i64
        } else if mode == i64::from(IBStream_::IStreamSeekMode_::kIBSeekEnd) {
            length
        } else {
            return kInvalidArgument;
        };
        let target = base.saturating_add(pos).clamp(0, length);
        *cursor = target as usize;
        if !result.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *result = target };
        }
        kResultOk
    }

    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        if pos.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: the caller's out-parameter.
        unsafe { *pos = self.state().cursor as i64 };
        kResultOk
    }
}

/// ⛔ **How many different parameters one block's changes can carry** — the
/// size of [`ParameterChanges`]'s pool, made once per device.
///
/// ⚠ A block rarely moves more than a handful. ⛔ A value from the editor or
/// the host that finds the pool spent STAYS in its queue for the next block
/// (`feed_parameter_changes`, H1 review item 10) — this comment used to promise
/// that and nothing did it: the queue was cleared whatever `push` managed. A
/// block's own automation past the pool is dropped for that block, because it
/// belongs to that block's timeline.
const PARAMETER_QUEUES: usize = 128;

/// ⛔ **How many points one parameter can carry in one block.** A point past it
/// replaces the last one, so the value the block ends on still arrives.
const POINTS_PER_QUEUE: usize = 32;

/// One parameter's points inside one block.
///
/// ⚠ The id changes because the queue is **reused** for whichever parameter
/// the next block moves — see [`ParameterChanges`].
///
/// ⛔ **An atomic and a `Mutex`, not a `Cell` and a `RefCell`** (Gemini's
/// review, S-11): a plugin may write its output changes from its own worker
/// threads inside one `process` call, and two at once were a data race, or a
/// borrow panic unwinding across COM. Uncontended, the lock is one atomic
/// exchange and never allocates; only the plugin's own threads ever wait on it.
struct ParameterQueue {
    id: AtomicU32,
    points: Mutex<Vec<(int32, ParamValue)>>,
}

impl ParameterQueue {
    /// An empty queue whose points are reserved now, off the render path.
    fn reserved() -> Self {
        Self {
            id: AtomicU32::new(0),
            points: Mutex::new(Vec::with_capacity(POINTS_PER_QUEUE)),
        }
    }

    /// The parameter this queue carries this block.
    fn id(&self) -> ParamID {
        self.id.load(Ordering::Acquire)
    }

    /// The points, for whichever thread asks: waits its turn, and a panic
    /// elsewhere never stops it (nothing may unwind across COM).
    fn points(&self) -> MutexGuard<'_, Vec<(int32, ParamValue)>> {
        self.points.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ⛔ Add a point without ever growing the list: a full queue replaces its
    /// last point, so the value the block ends on is the one that survives.
    fn add(&self, sample_offset: int32, value: ParamValue) -> Option<usize> {
        let mut points = self.points();
        if points.len() < points.capacity() {
            points.push((sample_offset, value));
            return Some(points.len() - 1);
        }
        let last = points.len().checked_sub(1)?;
        points[last] = (sample_offset.max(points[last].0), value);
        Some(last)
    }
}

impl Class for ParameterQueue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for ParameterQueue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id()
    }

    unsafe fn getPointCount(&self) -> int32 {
        i32::try_from(self.points().len()).unwrap_or(i32::MAX)
    }

    unsafe fn getPoint(
        &self,
        index: int32,
        sample_offset: *mut int32,
        value: *mut ParamValue,
    ) -> tresult {
        if index < 0 || sample_offset.is_null() || value.is_null() {
            return kInvalidArgument;
        }
        let points = self.points();
        let Some(point) = points.get(index as usize) else {
            return kResultFalse;
        };
        // SAFETY: the caller's out-parameters, both checked non-null above.
        unsafe {
            *sample_offset = point.0;
            *value = point.1;
        }
        kResultOk
    }

    unsafe fn addPoint(
        &self,
        sample_offset: int32,
        value: ParamValue,
        index: *mut int32,
    ) -> tresult {
        // ⛔ Never grown — see `ParameterQueue::add`. A plugin writing more
        // points than the queue holds keeps its LAST one, which is the value
        // the host's copy has to end on.
        let Some(at) = self.add(sample_offset, value) else {
            return kResultFalse;
        };
        if !index.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *index = i32::try_from(at).unwrap_or(0) };
        }
        kResultOk
    }
}

/// `IParameterChanges` — the whole block's automation.
///
/// ⛔⛔ **A POOL, MADE ONCE — IT4.** ▶ Every block used to make a fresh COM
/// object per parameter it carried and drop the last block's, which is an
/// allocation and a free per parameter per block on the thread that renders
/// the plugin — and draining the editor's edits into it every block would
/// have made that the steady state. ⚠ Now [`PARAMETER_QUEUES`] queues are
/// made with the device, `clear` empties the ones in use without freeing
/// them, and a block claims them in order.
struct ParameterChanges {
    /// ⛔ **The queues, and owning them is what keeps them alive** — the
    /// wrappers for reaching their data, the pointers for handing out.
    wrappers: Vec<ComWrapper<ParameterQueue>>,
    pointers: Vec<ComPtr<IParamValueQueue>>,
    /// How many of them this block has claimed.
    ///
    /// ⛔ **Behind a lock, held for the whole claim** (Gemini's review, S-11):
    /// two of the plugin's threads adding parameters at once could each read
    /// the same count and claim the same queue. ⚠ Always taken before a
    /// queue's own points, never after, so the two locks cannot wait on each
    /// other.
    used: Mutex<usize>,
}

impl ParameterChanges {
    fn new() -> Self {
        let wrappers: Vec<ComWrapper<ParameterQueue>> = (0..PARAMETER_QUEUES)
            .map(|_| ComWrapper::new(ParameterQueue::reserved()))
            .collect();
        let pointers = wrappers
            .iter()
            .filter_map(|wrapper| wrapper.to_com_ptr::<IParamValueQueue>())
            .collect();
        Self {
            wrappers,
            pointers,
            used: Mutex::new(0),
        }
    }

    /// The claimed count, for whichever thread asks (see `used`).
    fn used(&self) -> MutexGuard<'_, usize> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The queue already carrying `id` this block, or a fresh one claimed from
    /// the pool — `None` only when the pool is spent.
    fn queue_for(&self, id: ParamID) -> Option<usize> {
        let mut used = self.used();
        let claimed = *used;
        if let Some(at) = self.wrappers[..claimed]
            .iter()
            .position(|queue| queue.id() == id)
        {
            return Some(at);
        }
        if claimed >= self.pointers.len() {
            return None;
        }
        let queue = &self.wrappers[claimed];
        queue.id.store(id, Ordering::Release);
        queue.points().clear();
        *used = claimed + 1;
        Some(claimed)
    }

    /// Add one point, claiming the parameter's queue if it is the first.
    /// Answers whether the point was delivered — `false` when the pool is spent.
    fn push(&self, id: ParamID, sample_offset: int32, value: ParamValue) -> bool {
        match self.queue_for(id) {
            Some(at) => self.wrappers[at].add(sample_offset, value).is_some(),
            None => false,
        }
    }

    /// ⛔ Forget everything, so the object can carry the next block — WITHOUT
    /// freeing a queue or a point list.
    fn clear(&self) {
        let mut used = self.used();
        for queue in &self.wrappers[..*used] {
            queue.points().clear();
        }
        *used = 0;
    }

    /// ⛔ The value each parameter ENDED the block on — allocation-free.
    fn for_each_last(&self, mut each: impl FnMut(ParamID, ParamValue)) {
        let used = *self.used();
        for queue in &self.wrappers[..used] {
            let last = queue.points().last().map(|(_, value)| *value);
            if let Some(value) = last {
                each(queue.id(), value);
            }
        }
    }

    /// Every point the plugin wrote, as `(id, value)` pairs. ⚠ Allocates —
    /// for a test; `process` uses [`Self::for_each_last`].
    #[cfg(test)]
    fn collect(&self) -> Vec<(ParamID, ParamValue)> {
        let mut out = Vec::new();
        self.for_each_last(|id, value| out.push((id, value)));
        out
    }
}

impl Class for ParameterChanges {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for ParameterChanges {
    unsafe fn getParameterCount(&self) -> int32 {
        i32::try_from(*self.used()).unwrap_or(i32::MAX)
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        let Ok(index) = usize::try_from(index) else {
            return std::ptr::null_mut();
        };
        if index >= *self.used() {
            return std::ptr::null_mut();
        }
        self.pointers
            .get(index)
            .map_or(std::ptr::null_mut(), ComPtr::as_ptr)
    }

    unsafe fn addParameterData(
        &self,
        id: *const ParamID,
        index: *mut int32,
    ) -> *mut IParamValueQueue {
        if id.is_null() {
            return std::ptr::null_mut();
        }
        // SAFETY: checked non-null; the caller's in-parameter.
        let id = unsafe { *id };
        let Some(at) = self.queue_for(id) else {
            return std::ptr::null_mut();
        };
        if !index.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *index = i32::try_from(at).unwrap_or(0) };
        }
        self.pointers
            .get(at)
            .map_or(std::ptr::null_mut(), ComPtr::as_ptr)
    }
}

/// ⛔⛔ **WHAT THE PROCESSOR HAS TO HEAR THIS BLOCK, BEFORE THE BLOCK'S OWN
/// AUTOMATION** — IT4.
///
/// ▶ **Two sources, and neither reached the processor.** A knob turned in the
/// plugin's own window arrives at the host through `performEdit` (the
/// controller already knows; the PROCESSOR learns only from
/// `inputParameterChanges`), and a value the host sets through `set_param`
/// moved the controller's knob and nothing else. ⚠ Both go in at offset 0 —
/// they happened between blocks — and the host's copy of the value follows
/// them, so the card and the next save agree with what is sounding.
///
/// ⛔ **Allocation-free**: both queues keep their capacity and the changes come
/// from a pool.
fn feed_parameter_changes(
    handler: &ComponentHandler,
    pending: &mut PendingParams,
    changes: &ParameterChanges,
    values: &mut HashMap<ParamId, f64>,
) {
    // ⛔⛔ H1, review item 10: a value the pool cannot take this block STAYS
    // queued and goes in the next one. ▶ `push` dropped everything past the
    // pool's 128 without a word and `drain` cleared it anyway — a preset load
    // moving 200 parameters left the card, the project and the sound
    // disagreeing for good. ⚠ The host's copy follows only what was delivered.
    handler.drain_while(|id, value| {
        let delivered = changes.push(id, 0, value);
        if delivered {
            if let Some(held) = values.get_mut(&ParamId(id)) {
                *held = value;
            }
        }
        delivered
    });
    pending.drain_while(|id, value| {
        let delivered = changes.push(id.0, 0, value);
        if delivered {
            if let Some(held) = values.get_mut(&id) {
                *held = value;
            }
        }
        delivered
    });
}

/// ⛔ **What a `restartComponent` asks the host to do**, as two answers:
/// restart the processing (a new latency, a new bus layout, a component that
/// asked to be reloaded) and re-read every parameter from the controller.
///
/// ⚠ Its own function so it can be driven without a plugin.
const fn restart_actions(flags: int32) -> (bool, bool) {
    use vst3::Steinberg::Vst::RestartFlags_::{
        kIoChanged, kLatencyChanged, kParamValuesChanged, kReloadComponent,
    };
    (
        flags & (kLatencyChanged | kIoChanged | kReloadComponent) != 0,
        flags & (kParamValuesChanged | kReloadComponent) != 0,
    )
}

/// ⛔ **One `restartComponent` request, carried out** — the half of
/// `Vst3Device::honour_restart` that needs no plugin, so a gate can drive it
/// (H1, review item 11).
///
/// `act(reread, restart)` does the work: re-read the knobs, and — only for a
/// device that is active — restart the processing.
fn carry_out_restart(handler: &ComponentHandler, active: bool, act: impl FnOnce(bool, bool)) {
    let flags = handler.take_restart();
    if flags == 0 {
        return;
    }
    let (restart, reread) = restart_actions(flags);
    let restarting = restart && active;
    act(reread, restarting);
    if restarting {
        // ⛔⛔ H1, review item 11: **what the plugin asked for WHILE it was
        // being restarted, and the restart did, is already done.** Plenty of
        // plugins call `restartComponent(kLatencyChanged)` from inside
        // `setActive` or `setupProcessing` — the calls a restart makes — and the
        // flag waiting at the top of the next block restarted it again, which
        // raised it again: a plugin re-activated every block.
        //
        // ⛔⛔ **AND ONLY THAT** — final review B, item 12. ▶ This discarded
        // EVERY flag raised during the restart. A preset change the plugin
        // announced from `setActive` (`kParamValuesChanged`) never had its
        // knobs re-read — the card and the project disagreed with the sound —
        // and a bus change (`kIoChanged`) never had its layout read again,
        // because the layout is read BEFORE the activation that raised it.
        let during = handler.take_restart();
        let kept = still_asked_after_a_restart(during);
        if kept != 0 {
            handler.restart.fetch_or(kept, Ordering::AcqRel);
        }
    }
}

/// ⛔ **What a restart leaves undone of the flags a plugin raised DURING it** —
/// final review B, item 12.
///
/// ⚠ A restart re-activates the plugin, and its latency is read live after
/// that, so `kLatencyChanged` is satisfied. `kReloadComponent` is a restart AND
/// a re-read (see [`restart_actions`]): its restart half is the one that just
/// ran, so only its re-read is kept — keeping the whole flag would restart a
/// plugin that raises it from `setActive` on every block. ⛔ Everything else —
/// `kParamValuesChanged`, `kIoChanged`, and any flag this host does not act on
/// — is kept for the next block.
const fn still_asked_after_a_restart(during: int32) -> int32 {
    use vst3::Steinberg::Vst::RestartFlags_::{
        kLatencyChanged, kParamValuesChanged, kReloadComponent,
    };
    let kept = during & !(kLatencyChanged | kReloadComponent);
    if during & kReloadComponent != 0 {
        kept | kParamValuesChanged
    } else {
        kept
    }
}

/// `IEventList` — notes, in either direction.
///
/// ⛔ **A `Mutex`, not a `RefCell`** (Gemini's review, S-11): a plugin may add
/// its output events from its own worker threads inside one `process` call,
/// and two at once were a data race, or a borrow panic unwinding across COM.
/// Uncontended, the lock is one atomic exchange and never allocates.
struct EventList {
    events: Mutex<Events>,
}

/// One list's events.
struct Events(Vec<vst3::Steinberg::Vst::Event>);

// SAFETY: an `Event` is plain data, copied in and handed back by value. The
// pointers some kinds carry (a SysEx's bytes, a text's characters) are the
// plugin's, valid for the block, and this list never reads through them: it
// only holds the values, so which thread holds them does not matter.
unsafe impl Send for Events {}

impl std::ops::Deref for Events {
    type Target = Vec<vst3::Steinberg::Vst::Event>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Events {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl EventList {
    fn new() -> Self {
        Self {
            events: Mutex::new(Events(Vec::new())),
        }
    }

    /// The events, for whichever thread asks: waits its turn, and a panic
    /// elsewhere never stops it (nothing may unwind across COM).
    fn events(&self) -> MutexGuard<'_, Events> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Class for EventList {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for EventList {
    unsafe fn getEventCount(&self) -> int32 {
        i32::try_from(self.events().len()).unwrap_or(i32::MAX)
    }

    unsafe fn getEvent(&self, index: int32, e: *mut vst3::Steinberg::Vst::Event) -> tresult {
        if index < 0 || e.is_null() {
            return kInvalidArgument;
        }
        let events = self.events();
        let Some(event) = events.get(index as usize) else {
            return kResultFalse;
        };
        // SAFETY: the caller's out-parameter, checked non-null.
        unsafe { *e = *event };
        kResultOk
    }

    unsafe fn addEvent(&self, e: *mut vst3::Steinberg::Vst::Event) -> tresult {
        if e.is_null() {
            return kInvalidArgument;
        }
        let mut events = self.events();
        if events.len() >= crate::device::MAX_BLOCK_EVENTS {
            return kResultFalse;
        }
        // SAFETY: the caller's in-parameter, checked non-null.
        events.push(unsafe { *e });
        kResultOk
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The module: a `.vst3` on disk
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **A plugin's DLLs are never looked for in the working directory** (Gemini's review, S-13).
///
/// The sandbox runs this process with `%TEMP%` as its working directory, and Windows' default
/// DLL search order looks there for a plugin's dependent DLLs: anything able to write a DLL into
/// the user's `%TEMP%` could have it loaded into a plugin's process. `SetDllDirectoryW("")` takes
/// the working directory out of the search and changes nothing else, so a plugin that leans on
/// `PATH` or the system folders still finds what it found. `wavelyne-hostproc` calls this first
/// thing, before any plugin is opened. Answers whether Windows took it.
#[must_use]
pub fn no_dll_from_the_working_directory() -> bool {
    #[cfg(target_os = "windows")]
    {
        // SAFETY: an empty, NUL-terminated wide string, read before the call returns.
        unsafe { windows::Win32::System::LibraryLoader::SetDllDirectoryW(windows::core::w!("")) }
            .is_ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        // ⚠ Only Windows searches the working directory for a library's dependencies.
        true
    }
}

/// ⛔ **Where the shared library actually is inside a `.vst3`.**
///
/// ⚠ A `.vst3` is a **bundle** on every platform — a directory with a layout —
/// and on Windows it is *also* allowed to be a plain DLL with that extension.
/// Both shapes are in the wild and a host that handles one of them finds half a
/// producer's plugins.
#[must_use]
pub fn binary_inside_bundle(path: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let stem = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());

    if path.is_file() {
        // Windows' plain-DLL shape, and the only one that is not a directory.
        candidates.push(path.to_path_buf());
    }

    let contents = path.join("Contents");
    if cfg!(target_os = "windows") {
        for architecture in ["x86_64-win", "arm64-win", "x86-win"] {
            candidates.push(contents.join(architecture).join(format!("{stem}.vst3")));
        }
    } else if cfg!(target_os = "macos") {
        candidates.push(contents.join("MacOS").join(&stem));
    } else {
        for architecture in ["x86_64-linux", "aarch64-linux"] {
            candidates.push(contents.join(architecture).join(format!("{stem}.so")));
        }
    }
    candidates
}

/// The platform's module entry and exit symbol names.
const fn entry_symbols() -> (&'static [u8], &'static [u8]) {
    if cfg!(target_os = "windows") {
        (b"InitDll\0", b"ExitDll\0")
    } else if cfg!(target_os = "macos") {
        (b"bundleEntry\0", b"bundleExit\0")
    } else {
        (b"ModuleEntry\0", b"ModuleExit\0")
    }
}

/// The entry point's refusal, the same words on every platform.
const ENTRY_REFUSED: &str = "the module's entry point refused to initialise";

/// What the entry point was handed that must outlive the exit point.
#[cfg(target_os = "macos")]
type Entered = Option<mac::Bundle>;
/// What the entry point was handed that must outlive the exit point.
#[cfg(not(target_os = "macos"))]
type Entered = ();

/// ⛔⛔ **Run the module's entry point as the VST 3 SDK's own host does**
/// (Gemini's review, S-5). One signature, `fn(*mut c_void) -> bool` called
/// with null, served all three platforms, and fits none: Windows' `InitDll`
/// takes nothing and is optional; Linux's `ModuleEntry` takes the library's
/// own handle; macOS's `bundleEntry` takes the bundle, and a compliant one
/// retains what it is given.
#[cfg(target_os = "windows")]
fn enter(
    library: libloading::Library,
    _bundle: &Path,
) -> Result<(libloading::Library, Entered), String> {
    // SAFETY: the symbol's type is the SDK's `bool InitDll ()`.
    let entered = match unsafe { library.get::<unsafe extern "C" fn() -> bool>(b"InitDll\0") } {
        // SAFETY: as above.
        Ok(init) => unsafe { init() },
        // ⚠ Optional: a module without one has nothing to set up.
        Err(_) => true,
    };
    if entered {
        Ok((library, ()))
    } else {
        Err(ENTRY_REFUSED.to_owned())
    }
}

/// See the Windows `enter`. ⚠ Required here, and handed the `dlopen` handle.
#[cfg(all(unix, not(target_os = "macos")))]
fn enter(
    library: libloading::Library,
    _bundle: &Path,
) -> Result<(libloading::Library, Entered), String> {
    let handle = libloading::os::unix::Library::from(library).into_raw();
    // SAFETY: the handle `into_raw` gave up on the line above, taken straight
    // back; nothing closed it in between.
    let library: libloading::Library =
        unsafe { libloading::os::unix::Library::from_raw(handle) }.into();
    let entered = {
        // SAFETY: the SDK's `bool ModuleEntry (void* sharedLibraryHandle)`.
        let entry =
            unsafe { library.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry\0") }
                .map_err(|e| format!("no ModuleEntry: {e}"))?;
        // SAFETY: as above, with the handle of the library it lives in.
        unsafe { entry(handle) }
    };
    if entered {
        Ok((library, ()))
    } else {
        Err(ENTRY_REFUSED.to_owned())
    }
}

/// See the Windows `enter`. ⚠ Required here, and handed the bundle itself.
#[cfg(target_os = "macos")]
fn enter(
    library: libloading::Library,
    bundle: &Path,
) -> Result<(libloading::Library, Entered), String> {
    let bundle =
        mac::Bundle::of(bundle).ok_or_else(|| "the bundle could not be opened".to_owned())?;
    let entered = {
        // SAFETY: the SDK's `bool bundleEntry (CFBundleRef)`.
        let entry =
            unsafe { library.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"bundleEntry\0") }
                .map_err(|e| format!("no bundleEntry: {e}"))?;
        // SAFETY: as above, with a live bundle this host keeps until after the
        // exit point.
        unsafe { entry(bundle.as_ptr()) }
    };
    if entered {
        Ok((library, Some(bundle)))
    } else {
        Err(ENTRY_REFUSED.to_owned())
    }
}

/// The `CFBundleRef` macOS's entry point is owed.
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::os::unix::ffi::OsStrExt;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: *const c_void,
            buffer: *const u8,
            length: isize,
            is_directory: u8,
        ) -> *const c_void;
        fn CFBundleCreate(allocator: *const c_void, url: *const c_void) -> *mut c_void;
        fn CFRelease(object: *const c_void);
    }

    /// A `CFBundleRef` this host made, released when dropped.
    pub(super) struct Bundle(*mut c_void);

    // SAFETY: CoreFoundation's retain and release are thread-safe, and this
    // host only hands the pointer to `bundleEntry` and releases it.
    unsafe impl Send for Bundle {}
    // SAFETY: as above; nothing reads through it.
    unsafe impl Sync for Bundle {}

    impl Bundle {
        /// The bundle at `path`, or `None` if CoreFoundation cannot make one.
        pub(super) fn of(path: &std::path::Path) -> Option<Self> {
            let bytes = path.as_os_str().as_bytes();
            let length = isize::try_from(bytes.len()).ok()?;
            // SAFETY: a byte buffer and its length; null is the default allocator.
            let url = unsafe {
                CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), length, 1)
            };
            if url.is_null() {
                return None;
            }
            // SAFETY: a live URL, released straight after: the bundle keeps its own.
            let bundle = unsafe { CFBundleCreate(std::ptr::null(), url) };
            // SAFETY: the URL made above, released once.
            unsafe { CFRelease(url) };
            (!bundle.is_null()).then_some(Self(bundle))
        }

        pub(super) fn as_ptr(&self) -> *mut c_void {
            self.0
        }
    }

    impl Drop for Bundle {
        fn drop(&mut self) {
            // SAFETY: the bundle `of` made, released once.
            unsafe { CFRelease(self.0) };
        }
    }
}

/// A loaded `.vst3` module and its factory.
struct Module {
    /// ⛔ **An `Option` so `Drop` can RELEASE IT BEFORE the exit point runs.**
    ///
    /// ⛔ **Declaration order is not enough here, and that was the bug.** A
    /// field drops *after* `Drop::drop` returns — so an `exit()` in the body
    /// ran while the factory was still alive, and the release that followed
    /// went through a vtable in a module whose globals had already been torn
    /// down. Every unload took that path: removing a device, reloading a
    /// crashed one, closing a project.
    factory: Option<ComPtr<IPluginFactory>>,
    exit: Option<libloading::Symbol<'static, unsafe extern "C" fn() -> bool>>,
    /// ⛔ The bundle `bundleEntry` was handed, released only after the exit
    /// point has run (a field drops after `Drop::drop`).
    #[cfg(target_os = "macos")]
    bundle: Option<mac::Bundle>,
    // ⛔ Last, so it is dropped last: the library must outlive every symbol and
    // every object that came out of it.
    library: libloading::Library,
}

impl Module {
    /// The factory, which exists for as long as the module does.
    ///
    /// ⚠ `Option` only so [`Drop`] can take it. Between `open` and the drop it
    /// is always `Some`, and a `None` here would be a use after teardown —
    /// which is why this refuses rather than unwrapping.
    fn factory(&self) -> Result<&ComPtr<IPluginFactory>, DeviceError> {
        self.factory
            .as_ref()
            .ok_or_else(|| DeviceError::Crashed("the plugin module is shutting down".to_owned()))
    }
}

impl Module {
    /// Open a `.vst3`, run its entry point and take its factory.
    fn open(path: &Path) -> Result<Self, DeviceError> {
        let display = path.display().to_string();
        let mut last = String::from("no candidate binary inside the bundle");
        for candidate in binary_inside_bundle(path) {
            if !candidate.exists() {
                last = format!("{} is not there", candidate.display());
                continue;
            }
            match Self::open_binary(path, &candidate) {
                Ok(module) => return Ok(module),
                Err(reason) => last = reason,
            }
        }
        Err(DeviceError::NotLoadable {
            path: display,
            reason: last,
        })
    }

    fn open_binary(bundle: &Path, binary: &Path) -> Result<Self, String> {
        // SAFETY: loading a shared library runs its initialiser. Nothing can
        // make that sound, which is why it happens inside a sandbox process.
        let library = unsafe { libloading::Library::new(binary) }.map_err(|e| e.to_string())?;
        let (library, entered) = enter(library, bundle)?;
        #[cfg(not(target_os = "macos"))]
        let () = entered;
        let (_, exit_name) = entry_symbols();

        // SAFETY: the module's exit point, kept so it can be called at drop.
        // ⚠ Transmuting the lifetime to `'static` is sound only because
        // `library` is dropped *after* `exit` — see the field order.
        let exit: Option<libloading::Symbol<'static, unsafe extern "C" fn() -> bool>> = unsafe {
            library
                .get::<unsafe extern "C" fn() -> bool>(exit_name)
                .ok()
                .map(|symbol| std::mem::transmute(symbol))
        };
        // ⛔ **Entered, so every failure from here leaves through the exit
        // point** (Gemini's review, S-5): a module whose entry ran and whose
        // factory was then missing was unloaded without its exit.
        let leave = |why: String| {
            if let Some(exit) = exit.as_ref() {
                // SAFETY: the module's own exit point, once, with nothing out
                // of the module alive.
                unsafe { exit() };
            }
            Err(why)
        };

        // SAFETY: the VST 3 module contract's factory getter.
        let get_factory = match unsafe {
            library.get::<unsafe extern "C" fn() -> *mut IPluginFactory>(b"GetPluginFactory\0")
        } {
            Ok(get_factory) => get_factory,
            Err(e) => return leave(format!("no GetPluginFactory: {e}")),
        };
        // SAFETY: as above.
        let raw = unsafe { get_factory() };
        // SAFETY: the factory the module just returned, owned by this host from
        // here on. `ComPtr::from_raw` takes that ownership.
        let Some(factory) = (unsafe { ComPtr::from_raw(raw) }) else {
            return leave("the module returned no plugin factory".to_owned());
        };

        Ok(Self {
            factory: Some(factory),
            exit,
            #[cfg(target_os = "macos")]
            bundle: entered,
            library,
        })
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // ⛔ **The factory is released FIRST, by hand.** A field would be
        // dropped after this function returns, so releasing it through a vtable
        // in a module whose exit point had already run — which is what the
        // ordering below exists to prevent.
        drop(self.factory.take());
        if let Some(exit) = self.exit.take() {
            // SAFETY: the module's own exit point, called exactly once, after
            // every object out of it has been released — including the factory
            // on the line above.
            unsafe { exit() };
        }
        // ⛔ The bundle `bundleEntry` was handed, released once the exit point
        // has run.
        #[cfg(target_os = "macos")]
        drop(self.bundle.take());
        // ⚠ And `library` drops after this returns, which is the one ordering a
        // field position really does give.
        let _ = &self.library;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The device
// ─────────────────────────────────────────────────────────────────────────────

/// One VST 3 plugin, loaded, as a [`Device`].
pub struct Vst3Device {
    processor: Option<ComPtr<IAudioProcessor>>,
    controller: Option<ComPtr<IEditController>>,
    component: ComPtr<IComponent>,
    handler: ComWrapper<ComponentHandler>,
    _host: ComWrapper<HostApplication>,
    // ⛔ Last: everything above came out of it.
    //
    // ⛔ **Held to keep the shared library loaded, and read by nothing.** The
    // compiler is right that nothing reads it and wrong that it does nothing:
    // dropping it runs the module's exit point and unloads the `.vst3`, and the
    // field's position last is what makes that happen after every COM object is
    // released. `#[expect]` rather than `#[allow]` so the day something does
    // read it, this line has to go.
    #[expect(dead_code)]
    module: Module,

    descriptor: DeviceDescriptor,
    params: Vec<ParamInfo>,
    values: HashMap<ParamId, f64>,
    layout: BusLayout,
    activation: Option<Activation>,
    fault: Option<DeviceError>,
    active: bool,

    view: Option<ComPtr<IPlugView>>,
    input_channels: Vec<Vec<f32>>,
    output_channels: Vec<Vec<f32>>,
    /// ⚠ The per-channel pointers `process` hands the plugin, kept so a block
    /// refills them instead of collecting two fresh `Vec`s. Their capacity is
    /// reserved at activation, beside the channels they point into.
    input_pointers: Vec<*mut f32>,
    output_pointers: Vec<*mut f32>,
    /// ⛔ **The side chain's channels and their pointers** — TASK-361H. Empty
    /// for a plugin with no side-chain bus.
    key_channels: Vec<Vec<f32>>,
    key_pointers: Vec<*mut f32>,
    /// ⛔⛔ **Whether the side-chain bus is switched on** — B-6. Only while a
    /// key is routed to it; see [`Self::follow_the_key`].
    keyed: bool,
    /// ⚠ **A switch of the side chain the plugin refused** — not asked again
    /// until the key changes, or every block would be a reconfiguration.
    key_refused: Option<bool>,
    events_in: ComWrapper<EventList>,
    events_out: ComWrapper<EventList>,
    changes_in: ComWrapper<ParameterChanges>,
    changes_out: ComWrapper<ParameterChanges>,
    /// ⛔ **Values the HOST set, waiting for the processor's next block** —
    /// IT4. `set_param` reaches the controller at once; the processor only
    /// through `inputParameterChanges`, which is filled from here.
    pending: PendingParams,
    project_samples: i64,
    /// ⛔ **An export's instance** — TASK-368. Set up with `kOffline` at its
    /// next activation, and every block says so; see [`Self::set_offline`].
    offline: bool,
    /// ⛔⛔ **WHICH PARAMETER EACH MIDI CONTROLLER MOVES** — TASK-381, from
    /// the plugin's own `IMidiMapping`, asked once at load for every CC,
    /// `kAfterTouch` and `kPitchBend` (see [`read_midi_map`]). A VST 3 takes
    /// no controller as an event, so this is how the mod wheel, channel
    /// pressure and the pitch wheel reach one at all. ⚠ `None` where the
    /// plugin maps nothing — it then hears nothing, which is its choice.
    midi_map: Vec<Option<ParamID>>,
    /// ⛔⛔ **WHETHER IT TAKES NOTE EXPRESSION** — TASK-618: its controller implements
    /// `INoteExpressionController`, asked once at load. Only then do its notes carry an id
    /// ([`NoteIds`]) and a note's timbre, tuning and pan reach it as note expression values;
    /// a note's pressure reaches every VST 3 as poly pressure ([`push_expression`]).
    expressions: bool,
    /// ⛔ **The id each key was last struck with** — TASK-618, one per strike: see [`NoteIds`].
    note_ids: NoteIds,
}

impl std::fmt::Debug for Vst3Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vst3Device")
            .field("name", &self.descriptor.identity.name)
            .field("uid", &self.descriptor.identity.uid)
            .field("path", &self.descriptor.path)
            .field("params", &self.params.len())
            .field("active", &self.active)
            .finish()
    }
}

impl Vst3Device {
    /// ⛔ **Every audio plugin inside one `.vst3`**, for the scanner.
    ///
    /// # Errors
    /// [`DeviceError::NotLoadable`] when the bundle will not open.
    pub fn describe_all(path: &Path) -> Result<Vec<DeviceDescriptor>, DeviceError> {
        let module = Module::open(path)?;
        let display = path.display().to_string();
        let mut found = Vec::new();
        // SAFETY: a live factory from the module just opened.
        let count = unsafe { module.factory()?.countClasses() };
        for index in 0..count {
            if let Some(class) = read_class(module.factory()?, index) {
                if class.category != AUDIO_MODULE_CLASS {
                    continue;
                }
                found.push(DeviceDescriptor {
                    identity: wavelyne_project::track::PluginIdentity {
                        uid: class.uid,
                        name: class.name,
                        vendor: class.vendor,
                        version: class.version,
                    },
                    format: PluginFormat::Vst3,
                    path: display.clone(),
                    // ⚠ From the subcategory string, not from the ports. Asking
                    // the ports means instantiating every plugin on the machine,
                    // which is what makes a scan take an hour. The real layout
                    // is read when the device is loaded.
                    domain: domain_from_subcategories(&class.subcategories),
                    has_editor: true,
                    what_it_is: String::new(),
                });
            }
        }
        Ok(found)
    }

    /// ⛔ **Open a `.vst3` and instantiate one plugin from it.**
    ///
    /// # Errors
    /// [`DeviceError::NotLoadable`] when the bundle will not open,
    /// [`DeviceError::NoSuchPlugin`] when it opens and does not hold `uid`.
    pub fn open(path: &Path, uid: &str) -> Result<Self, DeviceError> {
        let module = Module::open(path)?;
        let display = path.display().to_string();

        // SAFETY: a live factory from the module just opened.
        let count = unsafe { module.factory()?.countClasses() };
        let mut chosen = None;
        for index in 0..count {
            let Some(class) = read_class(module.factory()?, index) else {
                continue;
            };
            if class.category != AUDIO_MODULE_CLASS {
                continue;
            }
            if uid.is_empty() || class.uid.eq_ignore_ascii_case(uid) {
                chosen = Some(class);
                break;
            }
        }
        let class = chosen.ok_or_else(|| DeviceError::NoSuchPlugin {
            bundle: display.clone(),
            uid: uid.to_owned(),
        })?;

        let cid = cid_as_fidstring(&class.cid);
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: `cid` is the sixteen raw bytes the factory itself reported,
        // the iid is `IComponent`'s own, and `raw` is a real local.
        let created = unsafe {
            module.factory()?.createInstance(
                cid.as_ptr(),
                iid_as_fidstring(&IComponent::IID).as_ptr(),
                &mut raw,
            )
        };
        if created != kResultOk || raw.is_null() {
            return Err(DeviceError::NotLoadable {
                path: display,
                reason: format!("the factory refused to create {}", class.name),
            });
        }
        // SAFETY: the factory just handed this pointer over with one reference.
        let component = unsafe { ComPtr::<IComponent>::from_raw(raw.cast()) }.ok_or_else(|| {
            DeviceError::NotLoadable {
                path: display.clone(),
                reason: "the factory returned a null component".to_owned(),
            }
        })?;

        let host = ComWrapper::new(HostApplication);
        let context =
            host.to_com_ptr::<IHostApplication>()
                .ok_or_else(|| DeviceError::NotLoadable {
                    path: display.clone(),
                    reason: "the host application object could not be made".to_owned(),
                })?;

        // SAFETY: a live component, and a context this host owns and outlives
        // it — `_host` is a field of the returned struct.
        if unsafe { component.initialize(context.as_ptr().cast()) } != kResultOk {
            return Err(DeviceError::NotLoadable {
                path: display,
                reason: format!("{} refused to initialise", class.name),
            });
        }

        let processor = component.cast::<IAudioProcessor>();
        // ⚠ The controller may be the same object or a separate class. Both are
        // legal and both are common; asking the component to cast first is what
        // a host does, and `getControllerClassId` is the fallback.
        let controller = component.cast::<IEditController>().or_else(|| {
            let mut controller_cid = [0_i8 as char8; 16];
            // SAFETY: a live component and a real local out-parameter.
            if unsafe { component.getControllerClassId(&mut controller_cid) } != kResultOk {
                return None;
            }
            let cid = cid_as_fidstring(&controller_cid);
            let mut raw: *mut c_void = std::ptr::null_mut();
            // SAFETY: as in the component's own creation above.
            let created = unsafe {
                module.factory().ok()?.createInstance(
                    cid.as_ptr(),
                    iid_as_fidstring(&IEditController::IID).as_ptr(),
                    &mut raw,
                )
            };
            if created != kResultOk || raw.is_null() {
                return None;
            }
            // SAFETY: the factory just handed this over with one reference.
            let controller = unsafe { ComPtr::<IEditController>::from_raw(raw.cast()) }?;
            // SAFETY: a live controller and a context that outlives it.
            unsafe { controller.initialize(context.as_ptr().cast()) };
            Some(controller)
        });

        let handler = ComWrapper::new(ComponentHandler::new());
        if let (Some(controller), Some(pointer)) = (
            controller.as_ref(),
            handler.to_com_ptr::<IComponentHandler>(),
        ) {
            // SAFETY: a live controller and a handler this host owns for at
            // least as long as the device.
            unsafe { controller.setComponentHandler(pointer.as_ptr()) };
        }

        // ⛔⛔ **THE TWO STEPS THAT MAKE A CONTROLLER READY TO DRAW.**
        //
        // ▶ **Without them `createView` answers null and the producer's plugin
        // never opens.** Measured on `Soundlab CL-2A`, 2026-09-04: the controller
        // existed, `createView("editor")` returned nothing, and the host reported
        // *"this plugin has no editor"* over a plugin that plainly has one.
        //
        // ⚠ **A dual-component plugin is two objects that have never met.** The
        // VST 3 host is what introduces them: an `IConnectionPoint` each way so
        // the controller hears parameter traffic, and the component's own state
        // handed over so the controller knows what it is editing. A controller
        // that has been told neither has nothing to draw, and the well-behaved
        // ones say so by refusing rather than by drawing something wrong.
        if let Some(controller) = controller.as_ref() {
            connect_component_and_controller(&component, controller);
            hand_the_state_over(&component, controller);
        }

        let layout = read_layout(&component);
        let params = controller.as_ref().map(read_params).unwrap_or_default();
        let midi_map = controller.as_ref().map(read_midi_map).unwrap_or_default();
        // ⛔ TASK-618: whether a note's own expression can reach it as note expression.
        let expressions = controller
            .as_ref()
            .is_some_and(|controller| controller.cast::<INoteExpressionController>().is_some());
        let values = params
            .iter()
            .map(|info| (info.id, info.default_normalized))
            .collect();

        let descriptor = DeviceDescriptor {
            identity: wavelyne_project::track::PluginIdentity {
                uid: class.uid,
                name: class.name,
                vendor: class.vendor,
                version: class.version,
            },
            format: PluginFormat::Vst3,
            path: display,
            domain: layout.domain(),
            has_editor: controller.is_some(),
            what_it_is: String::new(),
        };

        Ok(Self {
            processor,
            controller,
            component,
            handler,
            _host: host,
            module,
            descriptor,
            params,
            values,
            layout,
            activation: None,
            fault: None,
            active: false,
            view: None,
            input_channels: Vec::new(),
            output_channels: Vec::new(),
            input_pointers: Vec::new(),
            output_pointers: Vec::new(),
            key_channels: Vec::new(),
            key_pointers: Vec::new(),
            keyed: false,
            key_refused: None,
            events_in: ComWrapper::new(EventList::new()),
            events_out: ComWrapper::new(EventList::new()),
            changes_in: ComWrapper::new(ParameterChanges::new()),
            changes_out: ComWrapper::new(ParameterChanges::new()),
            pending: PendingParams::with_capacity(crate::device::MAX_BLOCK_EVENTS),
            project_samples: 0,
            offline: false,
            midi_map,
            expressions,
            note_ids: NoteIds::new(),
        })
    }

    /// ⛔⛔ **WHETHER THIS INSTANCE RENDERS OFFLINE — AN EXPORT** (TASK-368).
    ///
    /// ⚠ **Read at the next [`Device::activate`]**, because VST 3 takes the
    /// mode in `setupProcessing`, which is only legal while the component is
    /// inactive; and carried in every block's `ProcessData`, which the spec
    /// requires to agree with the setup.
    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
    }

    /// The process mode this instance is set up in.
    fn process_mode(&self) -> vst3::Steinberg::int32 {
        if self.offline {
            as_int32(ProcessModes_::kOffline)
        } else {
            as_int32(ProcessModes_::kRealtime)
        }
    }

    /// ⛔⛔ **DO WHAT A `restartComponent` ASKED, BETWEEN TWO BLOCKS** — IT4.
    ///
    /// ▶ The flags were recorded and read by nothing. A plugin that switched to
    /// linear phase called `restartComponent(kLatencyChanged)` and the host
    /// carried on as though it had not: VST 3 says the new latency takes effect
    /// only once the host deactivates and reactivates the component, so the
    /// plugin kept reporting — and PDC kept compensating — the old one.
    ///
    /// ⚠ **The new figure reaches the host by itself** once this has run:
    /// `wavelyne-hostproc` answers every block with `latency_samples()`, the
    /// voice publishes it, and the next render plan sizes its delay from it.
    ///
    /// ⚠ Called at the top of `process`, which in the sandbox is the same
    /// thread as the plugin's own message loop — the "UI thread" the VST 3
    /// contract asks a restart to happen on — and never inside the plugin's
    /// own `process` call.
    fn honour_restart(&mut self) {
        // ⚠ A second handle on the handler (a reference count), so the body below
        // can borrow `self` whole — see `carry_out_restart`.
        let handler = self.handler.clone();
        let active = self.active;
        carry_out_restart(&handler, active, |reread, restart| {
            if reread {
                if let Some(controller) = self.controller.as_ref() {
                    for info in &self.params {
                        // SAFETY: a live controller.
                        let value = unsafe { controller.getParamNormalized(info.id.0) };
                        self.values.insert(info.id, value);
                    }
                }
            }
            if restart {
                if let Some(activation) = self.activation {
                    // ⚠ `activate` deactivates first and reads the layout again,
                    // which is what a bus change needs as well as a latency change.
                    self.layout = read_layout(&self.component);
                    if let Err(error) = self.activate(activation) {
                        // ⚠ H1, review item 11: said on the sandbox's stderr,
                        // which the host inherits, rather than only kept here.
                        eprintln!(
                            "[vst3] {}: the restart it asked for failed: {error}",
                            self.descriptor.identity.name
                        );
                        self.fault = Some(error);
                    }
                }
            }
        });
    }

    /// ⛔⛔ **THE SIDE CHAIN FOLLOWS THE KEY, BETWEEN TWO BLOCKS** — B-6 of
    /// the M2 closeout review.
    ///
    /// ▶ A routed key switches the bus on, and a key taken away switches it
    /// off again — VST 3's convention, so a gate or a ducker listens to its
    /// side chain only while something is routed to it. ⚠ Called at the top of
    /// `process`, as [`Self::honour_restart`] is, so the reconfiguration
    /// ([`switch_key_bus`]) happens between two blocks and never inside the
    /// plugin's own `process`; it happens only when the routing changes, which
    /// is a plan rebuild, never block to block.
    ///
    /// ⛔ A component that will not start again after the switch is a fault:
    /// it is inactive, and processing it would be calling an inactive plugin.
    ///
    /// ⚠ **A bus the plugin refuses stays as it was** and is not asked for
    /// again until the key changes: each try is a reconfiguration, and one a
    /// block would be a dropout a block.
    fn follow_the_key(&mut self, routed: bool) {
        let wanted = routed && !self.key_channels.is_empty();
        if wanted == self.keyed {
            self.key_refused = None;
            return;
        }
        if !self.active || self.key_refused == Some(wanted) {
            return;
        }
        match switch_key_bus(&self.component, self.processor.as_ref(), wanted) {
            KeySwitch::Done => {
                self.keyed = wanted;
                if let Some(bus) = self.layout.inputs.get_mut(KEY_BUS as usize) {
                    bus.active = wanted;
                }
            }
            KeySwitch::Refused => {
                eprintln!(
                    "[vst3] {} refused to switch its side chain {}",
                    self.descriptor.identity.name,
                    if wanted { "on" } else { "off" }
                );
                self.key_refused = Some(wanted);
            }
            KeySwitch::Dead => {
                let error = DeviceError::Crashed(format!(
                    "{} would not start again after its side chain was switched",
                    self.descriptor.identity.name
                ));
                eprintln!("[vst3] {error}");
                self.fault = Some(error);
                self.active = false;
            }
        }
    }

    /// ⛔ **Show the plugin's own window, parented to a native handle** —
    /// TASK-071.
    ///
    /// ⚠ **VST 3 does not hand a host a window; it hands it a *view* it must
    /// attach to one.** `createView` makes the object, `isPlatformTypeSupported`
    /// asks whether it speaks this platform's embedding, and `attached` puts it
    /// inside the handle. Skipping the middle call is how a host ends up with a
    /// plugin drawn into nothing on the one platform it was not tested on.
    ///
    /// # Errors
    /// [`DeviceError::Crashed`] carrying what the plugin refused.
    pub fn open_editor(&mut self, parent: u64) -> Result<(i32, i32), DeviceError> {
        trace_editor!("open_editor: parent handle = {parent:#x}");
        trace_editor!(
            "open_editor: thread = {:?}, controller present = {}",
            std::thread::current().id(),
            self.controller.is_some()
        );
        self.close_editor();
        // ⛔⛔ **TWO DIFFERENT FAILURES SHARED ONE SENTENCE.** Both this and the
        // `createView` below said *"this plugin has no editor"*, so a plugin
        // whose edit controller never came up and one that simply declines to
        // draw were indistinguishable from the outside — and the scan claims
        // `has_editor: true` for **every** VST3, so `Open` is offered either way.
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| DeviceError::Crashed("this plugin has no edit controller".to_owned()))?;
        // SAFETY: a live controller; `kEditor` is the crate's own constant.
        let raw = unsafe { controller.createView(ViewType::kEditor) };
        trace_editor!(
            "createView -> {}",
            if raw.is_null() { "NULL" } else { "a view" }
        );
        // SAFETY: the controller just handed this over with one reference.
        let view = unsafe { ComPtr::<IPlugView>::from_raw(raw) }.ok_or_else(|| {
            DeviceError::NoEditor("the plugin's controller returned no editor view".to_owned())
        })?;

        let platform = native_platform_type();
        // SAFETY: a live view and a static C string.
        let supported = unsafe { view.isPlatformTypeSupported(platform) };
        trace_editor!("isPlatformTypeSupported -> {supported} (0 = yes)");
        if supported != kResultOk {
            return Err(DeviceError::Crashed(
                "the plugin's editor does not support this platform's windows".to_owned(),
            ));
        }
        // SAFETY: `parent` is a native window handle the caller keeps alive
        // until `close_editor`, which is `crate::editor`'s contract.
        let attached = unsafe { view.attached(parent as usize as *mut c_void, platform) };
        trace_editor!("attached({parent:#x}) -> {attached} (0 = ok)");
        if attached != kResultOk {
            return Err(DeviceError::Crashed(
                "the plugin's editor refused to attach".to_owned(),
            ));
        }
        self.view = Some(view);
        // ⚠ Asked AFTER attaching, for the reason `editor_size` carries.
        let size = self.editor_size().unwrap_or((0, 0));
        trace_editor!("editor_size -> {size:?}");
        trace_editor!(
            "the view is attached; the sandbox's own loop in `run()` pumps its window messages"
        );
        Ok(size)
    }

    /// Detach and release the plugin's own window.
    pub fn close_editor(&mut self) {
        if let Some(view) = self.view.take() {
            // SAFETY: a live view being taken down, exactly once.
            unsafe { view.removed() };
        }
    }

    /// How big the plugin's editor wants to be, in pixels.
    ///
    /// ⚠ Asked *after* attaching, because a view that has not been attached is
    /// entitled to answer with nothing.
    #[must_use]
    pub fn editor_size(&self) -> Option<(i32, i32)> {
        let view = self.view.as_ref()?;
        let mut rect = vst3::Steinberg::ViewRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: a live view and a real local out-parameter.
        if unsafe { view.getSize(&mut rect) } != kResultOk {
            return None;
        }
        Some((rect.right - rect.left, rect.bottom - rect.top))
    }
}

/// One class in a factory, in Rust terms.
struct ClassRecord {
    cid: [i8; 16],
    uid: String,
    name: String,
    vendor: String,
    version: String,
    category: String,
    subcategories: String,
}

/// Read one class out of a factory, preferring the richer `PClassInfo2`.
fn read_class(factory: &ComPtr<IPluginFactory>, index: int32) -> Option<ClassRecord> {
    let mut info = PClassInfo {
        cid: [0; 16],
        cardinality: 0,
        category: [0; 32],
        name: [0; 64],
    };
    // SAFETY: a live factory and a real local out-parameter.
    if unsafe { factory.getClassInfo(index, &mut info) } != kResultOk {
        return None;
    }
    let mut record = ClassRecord {
        cid: info.cid,
        uid: uid_string(&info.cid),
        name: char8_string(&info.name),
        vendor: String::new(),
        version: String::new(),
        category: char8_string(&info.category),
        subcategories: String::new(),
    };
    if let Some(factory2) = factory.cast::<vst3::Steinberg::IPluginFactory2>() {
        let mut info2 = PClassInfo2 {
            cid: [0; 16],
            cardinality: 0,
            category: [0; 32],
            name: [0; 64],
            classFlags: 0,
            subCategories: [0; 128],
            vendor: [0; 64],
            version: [0; 64],
            sdkVersion: [0; 64],
        };
        // SAFETY: a live factory and a real local out-parameter.
        use vst3::Steinberg::IPluginFactory2Trait;
        if unsafe { factory2.getClassInfo2(index, &mut info2) } == kResultOk {
            record.vendor = char8_string(&info2.vendor);
            record.version = char8_string(&info2.version);
            record.subcategories = char8_string(&info2.subCategories);
        }
    }
    Some(record)
}

/// What a VST 3 subcategory string makes a plugin.
fn domain_from_subcategories(subcategories: &str) -> wavelyne_project::track::Domain {
    use wavelyne_project::track::Domain;
    for part in subcategories.split('|') {
        match part.trim() {
            "Instrument" => return Domain::Instrument,
            "Instrument|Synth" | "Synth" => return Domain::Instrument,
            _ => {}
        }
    }
    Domain::Audio
}

/// ⛔ **The side chain's bus**: the auxiliary input at index 1, right after a
/// main input at index 0 — exactly the bus [`BusLayout::key_input_channels`]
/// names, so the bus switched on and the bus `process` feeds cannot be two
/// different ones (TASK-361H).
const KEY_BUS: i32 = 1;

/// ⛔⛔ **SWITCH THE SIDE CHAIN ON OR OFF — A RECONFIGURATION, SO BETWEEN TWO
/// BLOCKS AND WITH THE COMPONENT STOPPED** — B-6 of the M2 closeout review.
///
/// ⚠ VST 3 switches a bus only while the component is inactive: processing
/// stops, the component is deactivated, the bus is switched, and both start
/// again — never inside the plugin's own `process`.
///
/// ⛔ **And the plugin's answer is read** — the review of B-6: a bus it
/// refused is not on, and must never be described to it as on.
fn switch_key_bus(
    component: &ComPtr<IComponent>,
    processor: Option<&ComPtr<IAudioProcessor>>,
    on: bool,
) -> KeySwitch {
    // SAFETY: a live processor and a live component, between two blocks.
    unsafe {
        if let Some(processor) = processor {
            processor.setProcessing(0);
        }
        component.setActive(0);
        let switched = component.activateBus(
            as_int32(MediaTypes_::kAudio),
            as_int32(BusDirections_::kInput),
            KEY_BUS,
            u8::from(on),
        ) == kResultOk;
        if component.setActive(1) != kResultOk {
            return KeySwitch::Dead;
        }
        if let Some(processor) = processor {
            processor.setProcessing(1);
        }
        if switched {
            KeySwitch::Done
        } else {
            KeySwitch::Refused
        }
    }
}

/// ⚠ **What switching the side chain came to** — [`switch_key_bus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeySwitch {
    /// The bus is as asked, and the component running again.
    Done,
    /// ⚠ The plugin refused the bus: it is as it was, and the component is
    /// running again.
    Refused,
    /// ⛔ The component would not start again — a plugin that has stopped.
    Dead,
}

/// ⛔ **How many input buses `process` describes** — none, the main one, or
/// the main one and the side chain (TASK-361H), and the side chain only while
/// it is switched on (B-6): a bus the plugin was told is off is not handed to
/// it.
///
/// ⚠ The side chain counts only with a main bus before it: it is bus 1, and a
/// count of one would hand the plugin the key as its signal.
fn input_bus_count(main_channels: usize, key_channels: usize, keyed: bool) -> i32 {
    match (main_channels, key_channels, keyed) {
        (0, _, _) => 0,
        (_, 0, _) | (_, _, false) => 1,
        _ => 2,
    }
}

/// Read every bus the component declares.
fn read_layout(component: &ComPtr<IComponent>) -> BusLayout {
    let mut layout = BusLayout::default();
    for (direction, is_input) in [
        (as_int32(BusDirections_::kInput), true),
        (as_int32(BusDirections_::kOutput), false),
    ] {
        // SAFETY: a live component.
        let count = unsafe { component.getBusCount(as_int32(MediaTypes_::kAudio), direction) };
        for index in 0..count {
            let mut info = new_bus_info();
            // SAFETY: a live component and a real local out-parameter.
            let read = unsafe {
                component.getBusInfo(as_int32(MediaTypes_::kAudio), direction, index, &mut info)
            };
            if read != kResultOk {
                continue;
            }
            // ⛔ **Only the MAIN bus is switched on**, and that is not a
            // simplification — it is what keeps the activation and the
            // rendering agreeing. `process` describes exactly one
            // `AudioBusBuffers` per direction, so a plugin told its side-chain
            // was active would index `data.inputs[1]` past a single stack
            // local. ⚠ A plugin whose output bus is off renders nothing while
            // reporting no error, so the main one must be on.
            //
            // ⚠ Multiple outputs are a real feature and they are not built.
            // The other auxiliary buses are still *described* — the rack can
            // show them — and `active` says truthfully that they are off.
            //
            // ⛔⛔ **AND THE SIDE CHAIN STAYS OFF UNTIL A KEY IS ROUTED** —
            // B-6 of the M2 closeout review. ▶ It was switched on here, keyed
            // or not, and fed silence: VST 3's convention is that an auxiliary
            // bus stays off until the host routes something to it, and a gate
            // or a ducker with its side chain on listens to it — so the
            // silence closed the gate on every track that never asked for a
            // key. ⚠ Described here, and switched by `Vst3Device::follow_the_key`
            // the block a key arrives, between two blocks ([`switch_key_bus`]).
            let is_main = info.busType == as_int32(vst3::Steinberg::Vst::BusTypes_::kMain);
            // ⛔ **The main bus at index 0, and no other** (Gemini's review, S-10):
            // every bus called main was switched on, so a second one, or a main
            // one after an auxiliary, was indexed past the one buffer `process`
            // hands over, on the stack.
            let on = is_main && index == 0;
            // SAFETY: a live component.
            unsafe {
                component.activateBus(
                    as_int32(MediaTypes_::kAudio),
                    direction,
                    index,
                    u8::from(on),
                );
            }
            let bus = BusInfo {
                name: string128_to_string(&info.name),
                channels: u16::try_from(info.channelCount)
                    .unwrap_or(MAX_BUS_CHANNELS)
                    .min(MAX_BUS_CHANNELS),
                kind: if is_main { BusKind::Main } else { BusKind::Aux },
                // ⚠ **What is true, not what was asked for.** Every auxiliary
                // bus is described and switched off; the side chain's flag
                // follows the key (`Vst3Device::follow_the_key`).
                active: on,
            };
            if is_input {
                layout.inputs.push(bus);
            } else {
                layout.outputs.push(bus);
            }
        }

        // SAFETY: a live component.
        let notes = unsafe { component.getBusCount(as_int32(MediaTypes_::kEvent), direction) };
        for index in 0..notes {
            // SAFETY: a live component.
            unsafe {
                component.activateBus(as_int32(MediaTypes_::kEvent), direction, index, 1);
            }
        }
        let notes = u16::try_from(notes).unwrap_or(0);
        if is_input {
            layout.note_inputs = notes;
        } else {
            layout.note_outputs = notes;
        }
    }
    layout
}

/// Read every parameter the controller declares.
/// ⛔ **Introduce the component and the controller to each other.**
///
/// ⚠ **Both directions, and a failure either way is survivable.** A
/// single-component plugin — where the component *is* the controller — has no
/// connection points at all and does not need any; asking and being refused is
/// the normal answer there, not an error to propagate.
fn connect_component_and_controller(
    component: &ComPtr<IComponent>,
    controller: &ComPtr<IEditController>,
) {
    // ⛔ Never one object to itself (Gemini's review, S-6): a plugin whose
    // component is its controller has nothing to connect.
    if one_object(component, controller) {
        return;
    }
    let (Some(from), Some(to)) = (
        component.cast::<IConnectionPoint>(),
        controller.cast::<IConnectionPoint>(),
    ) else {
        return;
    };
    // SAFETY: two live objects this host holds references to, connected to each
    // other and disconnected together when the device drops.
    unsafe {
        from.connect(to.as_ptr());
        to.connect(from.as_ptr());
    }
}

/// ⛔ **Undo [`connect_component_and_controller`]**, before either is
/// terminated (Gemini's review, S-6): the two were connected and never
/// disconnected, so each kept a pointer into the other past its teardown.
fn disconnect_component_and_controller(
    component: &ComPtr<IComponent>,
    controller: &ComPtr<IEditController>,
) {
    let (Some(from), Some(to)) = (
        component.cast::<IConnectionPoint>(),
        controller.cast::<IConnectionPoint>(),
    ) else {
        return;
    };
    // SAFETY: two live objects this host connected to each other.
    unsafe {
        from.disconnect(to.as_ptr());
        to.disconnect(from.as_ptr());
    }
}

/// Whether the component and the controller are one object: COM's identity
/// rule, that every interface of an object answers with the same `FUnknown`
/// (Gemini's review, S-6).
fn one_object(component: &ComPtr<IComponent>, controller: &ComPtr<IEditController>) -> bool {
    match (
        component.cast::<vst3::Steinberg::FUnknown>(),
        controller.cast::<vst3::Steinberg::FUnknown>(),
    ) {
        (Some(a), Some(b)) => a.as_ptr() == b.as_ptr(),
        _ => false,
    }
}

/// ⛔ **Hand the component's state to the controller.**
///
/// ▶ **`setComponentState` is how a controller learns what it is editing.**
/// Without it the parameter values it shows are its own defaults rather than the
/// processor's, and many plugins refuse to build a view at all.
///
/// ⚠ **Best effort.** A plugin with no state to give, or one that declines, is
/// not a plugin that failed to load — it is one that had nothing to say.
fn hand_the_state_over(component: &ComPtr<IComponent>, controller: &ComPtr<IEditController>) {
    let stream = ComWrapper::new(MemoryStream::new(Vec::new()));
    let Some(pointer) = stream.to_com_ptr::<IBStream>() else {
        return;
    };
    // SAFETY: a live component and a stream this host owns for the call.
    if unsafe { component.getState(pointer.as_ptr()) } != kResultOk {
        return;
    }
    // ⚠ **Rewound first.** `getState` leaves the cursor at the end, and a
    // controller handed a stream positioned past its own data reads nothing.
    let rewound = ComWrapper::new(MemoryStream::new(stream.take()));
    let Some(pointer) = rewound.to_com_ptr::<IBStream>() else {
        return;
    };
    // SAFETY: as above.
    unsafe {
        controller.setComponentState(pointer.as_ptr());
    }
}

/// ⛔⛔ **EVERY MIDI CONTROLLER THE PLUGIN MAPS, AND TO WHICH PARAMETER** —
/// TASK-381.
///
/// ▶ Asked once, off the audio thread, for bus 0 and channel 0 (Wavelyne
/// sends every note on channel 0 — a track is the channel): each CC,
/// `kAfterTouch` and `kPitchBend`. ⚠ A controller that does not implement
/// `IMidiMapping` maps nothing, and a plugin that changes its mapping later
/// (`kMidiCCAssignmentChanged`) is heard as it was at load until it is
/// loaded again.
fn read_midi_map(controller: &ComPtr<IEditController>) -> Vec<Option<ParamID>> {
    let mut map = vec![None; crate::device::VST3_CONTROLLERS];
    let Some(mapping) = controller.cast::<IMidiMapping>() else {
        return map;
    };
    for (number, slot) in map.iter_mut().enumerate() {
        let Ok(number) = i16::try_from(number) else {
            continue;
        };
        let mut id: ParamID = 0;
        // SAFETY: a live controller, and a real local out-parameter.
        if unsafe { mapping.getMidiControllerAssignment(0, 0, number, &mut id) } == kResultOk {
            *slot = Some(id);
        }
    }
    map
}

fn read_params(controller: &ComPtr<IEditController>) -> Vec<ParamInfo> {
    // SAFETY: a live controller.
    let count = unsafe { controller.getParameterCount() };
    // ⛔ **Bounded before it is reserved for.** Somebody else's `i32`: a
    // garbage `i32::MAX` asks for about three hundred gigabytes of `ParamInfo`
    // and aborts the process — which inside `--describe` reads as the scanner
    // dying for no stated reason. ⚠ Every other count crossing this boundary is
    // clamped and this one was not.
    let count = count.clamp(0, MAX_PARAMS);
    let mut params = Vec::with_capacity(count as usize);
    for index in 0..count {
        let mut info = ParameterInfo {
            id: 0,
            title: [0; 128],
            shortTitle: [0; 128],
            units: [0; 128],
            stepCount: 0,
            defaultNormalizedValue: 0.0,
            unitId: 0,
            flags: 0,
        };
        // SAFETY: a live controller and a real local out-parameter.
        if unsafe { controller.getParameterInfo(index, &mut info) } != kResultOk {
            continue;
        }
        if info.flags & ParameterInfo_::ParameterFlags_::kIsHidden != 0 {
            continue;
        }
        params.push(ParamInfo {
            id: ParamId(info.id),
            name: string128_to_string(&info.title),
            module: String::new(),
            unit: string128_to_string(&info.units),
            // ⛔ VST 3 IS normalised, so the "plain" range is the unit interval
            // and `getParamStringByValue` is what produces a readout. Inventing
            // a plain range here would be a second, wrong answer to a question
            // the plugin already answers.
            min_plain: 0.0,
            max_plain: 1.0,
            default_normalized: info.defaultNormalizedValue.clamp(0.0, 1.0),
            step_count: u32::try_from(info.stepCount).unwrap_or(0),
            flags: ParamFlags {
                automatable: info.flags & ParameterInfo_::ParameterFlags_::kCanAutomate != 0,
                read_only: info.flags & ParameterInfo_::ParameterFlags_::kIsReadOnly != 0,
                is_bypass: info.flags & ParameterInfo_::ParameterFlags_::kIsBypass != 0,
                stepped: info.stepCount > 0,
            },
        });
    }
    params
}

fn new_bus_info() -> vst3::Steinberg::Vst::BusInfo {
    vst3::Steinberg::Vst::BusInfo {
        mediaType: 0,
        direction: 0,
        channelCount: 0,
        name: [0; 128],
        busType: 0,
        flags: 0,
    }
}

/// A `TUID` as the thirty-two hex characters every host and project file uses.
fn uid_string(cid: &[char8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in cid {
        out.push_str(&format!("{:02X}", *byte as u8));
    }
    out
}

/// A `TUID` as the `FIDString` the factory wants.
fn iid_as_fidstring(iid: &vst3::com_scrape_types::Guid) -> [char8; 17] {
    let mut out = [0_i8 as char8; 17];
    for (index, byte) in iid.iter().enumerate() {
        out[index] = *byte as char8;
    }
    out
}

/// ⛔ **A class id as the `FIDString` the factory wants, ZERO BYTES AND ALL.**
///
/// ⛔ **A `TUID` is sixteen raw bytes, not a string**, and about six in ten
/// contain a zero. `CString::new` refuses every one of those — so passing a
/// class id through it would have failed to instantiate most real plugins,
/// reporting "no such plugin" about a plugin that is right there. The factory
/// takes a *pointer to sixteen bytes*; the seventeenth is a terminator that
/// costs nothing and keeps the array printable in a debugger.
fn cid_as_fidstring(cid: &[char8; 16]) -> [char8; 17] {
    let mut out = [0_i8 as char8; 17];
    out[..16].copy_from_slice(cid);
    out
}

/// A fixed-size C string field, as a `String`.
fn char8_string(bytes: &[char8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(
        &bytes[..end]
            .iter()
            .map(|byte| *byte as u8)
            .collect::<Vec<u8>>(),
    )
    .into_owned()
}

/// A `String128` — UTF-16 — as a `String`.
fn string128_to_string(text: &[char16; 128]) -> String {
    let end = text
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// Write a `&str` into a `String128` as UTF-16, nul-terminated.
fn write_string128(target: &mut String128, text: &str) {
    let encoded: Vec<u16> = text.encode_utf16().take(127).collect();
    for (index, unit) in encoded.iter().enumerate() {
        target[index] = *unit as char16;
    }
    target[encoded.len()] = 0;
}

impl Device for Vst3Device {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    fn activate(&mut self, activation: Activation) -> Result<(), DeviceError> {
        if !activation.is_plausible() {
            return Err(DeviceError::ImplausibleActivation(activation));
        }
        if self.processor.is_none() {
            return Err(DeviceError::ActivationRefused {
                sample_rate: activation.sample_rate,
                frames: activation.max_block_frames,
            });
        }
        self.deactivate();
        let processor = self
            .processor
            .clone()
            .ok_or(DeviceError::ActivationRefused {
                sample_rate: activation.sample_rate,
                frames: activation.max_block_frames,
            })?;

        let mut setup = ProcessSetup {
            processMode: self.process_mode(),
            symbolicSampleSize: as_int32(SymbolicSampleSizes_::kSample32),
            maxSamplesPerBlock: i32::try_from(activation.max_block_frames).unwrap_or(i32::MAX),
            sampleRate: activation.sample_rate,
        };
        // SAFETY: a live processor and a real local.
        if unsafe { processor.setupProcessing(&mut setup) } != kResultOk {
            return Err(DeviceError::ActivationRefused {
                sample_rate: activation.sample_rate,
                frames: activation.max_block_frames,
            });
        }
        // ⛔ B-6: the side chain as the key last left it — off until one is
        // routed — switched while the component is still inactive, which is
        // the only time VST 3 allows it. ⚠ A restart re-read the layout, which
        // describes every auxiliary bus as off; its flag is put back here.
        if self.layout.key_input_channels() > 0 {
            // SAFETY: a live component, inactive.
            let switched = unsafe {
                self.component.activateBus(
                    as_int32(MediaTypes_::kAudio),
                    as_int32(BusDirections_::kInput),
                    KEY_BUS,
                    u8::from(self.keyed),
                )
            } == kResultOk;
            // ⚠ A side chain the plugin will not switch on is off — never
            // described to it as on (the review of B-6).
            if !switched {
                self.keyed = false;
            }
            if let Some(bus) = self.layout.inputs.get_mut(KEY_BUS as usize) {
                bus.active = self.keyed;
            }
        }
        // SAFETY: a live component.
        if unsafe { self.component.setActive(1) } != kResultOk {
            return Err(DeviceError::ActivationRefused {
                sample_rate: activation.sample_rate,
                frames: activation.max_block_frames,
            });
        }
        // SAFETY: a live processor.
        unsafe { processor.setProcessing(1) };

        let frames = activation.max_block_frames as usize;
        self.input_channels = vec![vec![0.0; frames]; self.layout.main_input_channels() as usize];
        self.output_channels = vec![vec![0.0; frames]; self.layout.main_output_channels() as usize];
        self.input_pointers = Vec::with_capacity(self.input_channels.len());
        self.output_pointers = Vec::with_capacity(self.output_channels.len());
        // ⛔ TASK-361H: the side chain, sized beside the signal it keys.
        self.key_channels = vec![vec![0.0; frames]; self.layout.key_input_channels() as usize];
        self.key_pointers = Vec::with_capacity(self.key_channels.len());
        self.activation = Some(activation);
        self.active = true;
        Ok(())
    }

    fn deactivate(&mut self) {
        if !self.active {
            return;
        }
        if let Some(processor) = self.processor.as_ref() {
            // SAFETY: a live processor.
            unsafe { processor.setProcessing(0) };
        }
        // SAFETY: a live component.
        unsafe { self.component.setActive(0) };
        self.active = false;
        self.activation = None;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn params(&self) -> &[ParamInfo] {
        &self.params
    }

    fn param_value(&self, id: ParamId) -> Result<f64, DeviceError> {
        self.values
            .get(&id)
            .copied()
            .ok_or(DeviceError::NoSuchParam(id))
    }

    fn set_param(&mut self, id: ParamId, normalized: f64) -> Result<(), DeviceError> {
        let info = self
            .params
            .iter()
            .find(|info| info.id == id)
            .ok_or(DeviceError::NoSuchParam(id))?;
        if info.flags.read_only {
            return Err(DeviceError::ReadOnlyParam(id));
        }
        let clamped = normalized.clamp(0.0, 1.0);
        if let Some(controller) = self.controller.as_ref() {
            // ⛔ The controller: the editor draws from it, and skipping this is
            // a knob that does not move when the host sets it.
            // SAFETY: a live controller.
            unsafe { controller.setParamNormalized(id.0, clamped) };
        }
        // ⛔⛔ **AND THE PROCESSOR — IT4.** VST 3 delivers a parameter to the
        // processor only through `IParameterChanges` in `process`, and this
        // used to queue nothing: a value set here moved the knob and was never
        // heard. ⚠ Queued, newest-wins, for the next block — see
        // `feed_parameter_changes`.
        self.pending.set(id, clamped);
        self.values.insert(id, clamped);
        Ok(())
    }

    fn format_param(&mut self, id: ParamId, normalized: f64) -> Option<String> {
        let controller = self.controller.as_ref()?;
        let mut text: String128 = [0; 128];
        // SAFETY: a live controller and a real local out-parameter.
        let read = unsafe {
            controller.getParamStringByValue(id.0, normalized.clamp(0.0, 1.0), &mut text)
        };
        if read != kResultOk {
            return None;
        }
        let value = string128_to_string(&text);
        if value.is_empty() {
            None
        } else {
            Some(value)
        }
    }

    fn latency_samples(&self) -> u32 {
        self.processor.as_ref().map_or(0, |processor| {
            // SAFETY: a live processor.
            unsafe { processor.getLatencySamples() }
        })
    }

    fn bus_layout(&self) -> &BusLayout {
        &self.layout
    }

    fn set_bus_layout(&mut self, layout: &BusLayout) -> Result<(), DeviceError> {
        // ⛔ Only what VST 3 can express with speaker arrangements: mono and
        // stereo. Wavelyne is stereo through Phase 6 and a surround arrangement
        // nothing renders is a model that will be wrong when something does.
        let Some(processor) = self.processor.as_ref() else {
            return Err(DeviceError::BusLayoutRefused);
        };
        let mut inputs: Vec<u64> = layout
            .inputs
            .iter()
            .map(|bus| arrangement_for(bus.channels))
            .collect();
        let mut outputs: Vec<u64> = layout
            .outputs
            .iter()
            .map(|bus| arrangement_for(bus.channels))
            .collect();
        // SAFETY: a live processor and two real local vectors whose lengths are
        // the counts passed alongside them.
        let result = unsafe {
            processor.setBusArrangements(
                inputs.as_mut_ptr(),
                i32::try_from(inputs.len()).unwrap_or(0),
                outputs.as_mut_ptr(),
                i32::try_from(outputs.len()).unwrap_or(0),
            )
        };
        if result != kResultOk {
            return Err(DeviceError::BusLayoutRefused);
        }
        self.layout = read_layout(&self.component);
        // ⚠ B-6: reading the layout switched the side chain off, so it is off;
        // a key still routed switches it on again at the next block.
        self.keyed = false;
        Ok(())
    }

    fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
        let stream = ComWrapper::new(MemoryStream::new(Vec::new()));
        let pointer = stream
            .to_com_ptr::<IBStream>()
            .ok_or_else(|| DeviceError::Crashed("no state stream".to_owned()))?;
        // SAFETY: a live component and a stream this host owns for the call.
        let said = unsafe { self.component.getState(pointer.as_ptr()) };
        // ⚠ Read through the wrapper's own data — `ComWrapper` derefs to it.
        // `IBStream` has no "give me everything" call and this host owns the
        // object, so going round the interface here is the honest route.
        saved_state(said, &stream)
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError> {
        if state.len() > MAX_STATE_BYTES {
            return Err(DeviceError::StateTooLarge { got: state.len() });
        }
        if state.is_empty() {
            return Ok(());
        }
        let stream = ComWrapper::new(MemoryStream::new(state.to_vec()));
        let pointer = stream
            .to_com_ptr::<IBStream>()
            .ok_or(DeviceError::StateRefused)?;
        // SAFETY: a live component and a stream this host owns for the call.
        if unsafe { self.component.setState(pointer.as_ptr()) } != kResultOk {
            return Err(DeviceError::StateRefused);
        }
        // ⛔ **And push it into the controller.** A host that stops at the
        // component opens the plugin's own window showing defaults over a
        // preset that is really loaded — the single most common VST 3 hosting
        // bug there is.
        if let Some(controller) = self.controller.as_ref() {
            let rewind = ComWrapper::new(MemoryStream::new(state.to_vec()));
            if let Some(pointer) = rewind.to_com_ptr::<IBStream>() {
                // SAFETY: a live controller and a stream owned for the call.
                unsafe { controller.setComponentState(pointer.as_ptr()) };
            }
            for info in &self.params {
                // SAFETY: a live controller.
                let value = unsafe { controller.getParamNormalized(info.id.0) };
                self.values.insert(info.id, value);
            }
        }
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
        // ⛔ IT4 — a restart the plugin asked for happens BETWEEN blocks, before
        // anything below borrows the processor.
        self.honour_restart();
        // ⛔ B-6 — and so does switching the side chain for a key routed or
        // taken away.
        self.follow_the_key(!block.key.is_empty());
        let (Some(processor), Some(activation)) = (self.processor.as_ref(), self.activation) else {
            block.silence_outputs();
            return;
        };
        if !self.active {
            block.silence_outputs();
            return;
        }
        let frames = block.frames.min(activation.max_block_frames as usize);
        if frames == 0 {
            block.silence_outputs();
            return;
        }

        copy_lanes(&mut self.input_channels, block.inputs, frames);
        // ⛔ TASK-361H: the side chain, or silence where nothing keys it — the
        // bus is off then (B-6), and its lanes are cleared anyway, so a key
        // routed again never replays the last one it was given.
        copy_lanes(&mut self.key_channels, block.key, frames);

        // Events and automation in.
        self.events_in.events().clear();
        self.events_out.events().clear();
        self.changes_in.clear();
        self.changes_out.clear();
        // ⛔⛔ IT4 — what the plugin's own window and the host changed since the
        // last block, first and at offset 0, so the block's own automation
        // below can still move the same parameter later in the block.
        feed_parameter_changes(
            &self.handler,
            &mut self.pending,
            &self.changes_in,
            &mut self.values,
        );
        // ⛔ **Inside the block** (Gemini's review, S-15), as the CLAP host holds it:
        // an offset past the end is an index past the plugin's buffers.
        let last = u32::try_from(block.frames.saturating_sub(1)).unwrap_or(u32::MAX);
        for event in block.events_in {
            let offset = i32::try_from(event.sample_offset().min(last)).unwrap_or(0);
            // ⛔ TASK-618: a strike takes a new id, and its off, choke and expressions the one
            // it took — see `NoteIds`.
            let expressions = self.expressions;
            match *event {
                Event::NoteOn {
                    channel,
                    key,
                    velocity,
                    ..
                } => {
                    let id = self.note_ids.strike(expressions, channel, key);
                    push_note(&self.events_in, offset, channel, key, velocity, true, id);
                }
                Event::NoteOff {
                    channel,
                    key,
                    velocity,
                    ..
                } => push_note(
                    &self.events_in,
                    offset,
                    channel,
                    key,
                    velocity,
                    false,
                    self.note_ids.of(expressions, channel, key),
                ),
                // ⚠ VST 3 has no choke. A note-off at zero velocity is the
                // closest honest translation, and it is what every host does.
                Event::NoteChoke { channel, key, .. } => {
                    push_note(
                        &self.events_in,
                        offset,
                        channel,
                        key,
                        0.0,
                        false,
                        self.note_ids.of(expressions, channel, key),
                    );
                }
                // ⛔⛔ TASK-618: a note's own expression, per note — see `push_expression`.
                Event::NoteExpression {
                    channel,
                    key,
                    kind,
                    value,
                    ..
                } => push_expression(
                    &self.events_in,
                    offset,
                    channel,
                    key,
                    kind,
                    value,
                    self.note_ids.of(expressions, channel, key),
                    expressions,
                ),
                Event::ParamValue { id, normalized, .. } => {
                    let _ = self
                        .changes_in
                        .push(id.0, offset, normalized.clamp(0.0, 1.0));
                }
                // ⛔⛔ **Controllers, the pitch wheel and channel pressure reach
                // a VST 3 as the parameters its `IMidiMapping` names**
                // (TASK-381) — the SDK's own way, since a VST 3 takes none of
                // them as events. ⚠ One the plugin maps to nothing is
                // dropped: there is nothing else honest to turn it into.
                Event::Controller { .. }
                | Event::PitchBend { .. }
                | Event::ChannelPressure { .. } => {
                    if let Some((number, value)) = event.vst3_controller() {
                        if let Some(Some(id)) = self.midi_map.get(usize::from(number)) {
                            let _ = self.changes_in.push(*id, offset, value);
                        }
                    }
                }
            }
        }

        let mut context = ProcessContext {
            state: process_context_state(&block.transport),
            sampleRate: activation.sample_rate,
            // ⛔⛔ **THE PROJECT CLOCK FOLLOWS THE PLAYHEAD; THE CONTINUOUS ONE
            // DOES NOT.** They are different fields on purpose and were the same
            // free-running counter.
            //
            // ▶ `projectTimeSamples` is *"project time in samples"* — the
            // sample-accurate twin of `projectTimeMusic`, and plenty of plugins
            // prefer it. Counting `+= frames` made it agree with the playhead
            // only until the first relocate, then disagree **for ever, by exactly
            // the distance jumped**. Derived from the position, the two cannot
            // drift because there is only one clock.
            //
            // ⚠ `continousTimeSamples` is the one that is *supposed* to run on
            // through a locate and a loop — so it keeps the counter, which is
            // what that counter was always right for.
            #[allow(clippy::cast_possible_truncation)]
            projectTimeSamples: (block.transport.position_seconds * activation.sample_rate) as i64,
            systemTime: 0,
            continousTimeSamples: self.project_samples,
            projectTimeMusic: block.transport.position_beats,
            // ⚠ Where THIS bar started, not the top of the song. A plugin that
            // syncs to bars was told every bar begins at zero.
            barPositionMusic: block.transport.bar_start_beats(),
            cycleStartMusic: block.transport.loop_start_beats,
            cycleEndMusic: block.transport.loop_end_beats,
            tempo: block.transport.tempo,
            timeSigNumerator: i32::from(block.transport.time_sig_numerator),
            timeSigDenominator: i32::from(block.transport.time_sig_denominator),
            chord: vst3::Steinberg::Vst::Chord {
                keyNote: 0,
                rootNote: 0,
                chordMask: 0,
            },
            smpteOffsetSubframes: 0,
            frameRate: vst3::Steinberg::Vst::FrameRate {
                framesPerSecond: 0,
                flags: 0,
            },
            samplesToNextClock: 0,
        };

        // ⚠ Refilled every block, into lists whose capacity was reserved at
        // activation — a pointer per channel written, never a `Vec` allocated
        // per block.
        self.input_pointers.clear();
        self.input_pointers.extend(
            self.input_channels
                .iter_mut()
                .map(|channel| channel.as_mut_ptr()),
        );
        self.output_pointers.clear();
        self.output_pointers.extend(
            self.output_channels
                .iter_mut()
                .map(|channel| channel.as_mut_ptr()),
        );
        self.key_pointers.clear();
        self.key_pointers.extend(
            self.key_channels
                .iter_mut()
                .map(|channel| channel.as_mut_ptr()),
        );

        // ⛔⛔ **One input bus, or two with the side chain** — TASK-361H. The
        // main bus first and the key second, in bus order: VST 3 hands a
        // plugin its buses by position, and the side chain is described only
        // while it is switched on (B-6, `follow_the_key`). ⚠ On the stack, so
        // a block allocates nothing.
        let mut input_buses = [
            vst3::Steinberg::Vst::AudioBusBuffers {
                numChannels: i32::try_from(self.input_pointers.len()).unwrap_or(0),
                silenceFlags: 0,
                __field0: vst3::Steinberg::Vst::AudioBusBuffers__type0 {
                    channelBuffers32: self.input_pointers.as_mut_ptr(),
                },
            },
            vst3::Steinberg::Vst::AudioBusBuffers {
                numChannels: i32::try_from(self.key_pointers.len()).unwrap_or(0),
                silenceFlags: 0,
                __field0: vst3::Steinberg::Vst::AudioBusBuffers__type0 {
                    channelBuffers32: self.key_pointers.as_mut_ptr(),
                },
            },
        ];
        let buses_in = input_bus_count(
            self.input_channels.len(),
            self.key_channels.len(),
            self.keyed,
        );
        let mut output_bus = vst3::Steinberg::Vst::AudioBusBuffers {
            numChannels: i32::try_from(self.output_pointers.len()).unwrap_or(0),
            silenceFlags: 0,
            __field0: vst3::Steinberg::Vst::AudioBusBuffers__type0 {
                channelBuffers32: self.output_pointers.as_mut_ptr(),
            },
        };

        let events_in = self.events_in.to_com_ptr::<IEventList>();
        let events_out = self.events_out.to_com_ptr::<IEventList>();
        let changes_in = self.changes_in.to_com_ptr::<IParameterChanges>();
        let changes_out = self.changes_out.to_com_ptr::<IParameterChanges>();

        let mut data = ProcessData {
            processMode: self.process_mode(),
            symbolicSampleSize: as_int32(SymbolicSampleSizes_::kSample32),
            numSamples: i32::try_from(frames).unwrap_or(0),
            numInputs: buses_in,
            numOutputs: i32::from(!self.output_channels.is_empty()),
            inputs: input_buses.as_mut_ptr(),
            outputs: &mut output_bus,
            inputParameterChanges: changes_in
                .as_ref()
                .map_or(std::ptr::null_mut(), ComPtr::as_ptr),
            outputParameterChanges: changes_out
                .as_ref()
                .map_or(std::ptr::null_mut(), ComPtr::as_ptr),
            inputEvents: events_in
                .as_ref()
                .map_or(std::ptr::null_mut(), ComPtr::as_ptr),
            outputEvents: events_out
                .as_ref()
                .map_or(std::ptr::null_mut(), ComPtr::as_ptr),
            processContext: &mut context,
        };

        // SAFETY: every pointer in `data` is to a local or to an object this
        // host owns, all of which outlive the call; `numSamples` is no larger
        // than the buffers were sized for at activation.
        let result = unsafe { processor.process(&mut data) };
        if result != kResultOk {
            self.fault = Some(DeviceError::Crashed(format!(
                "{} refused to process",
                self.descriptor.identity.name
            )));
            block.silence_outputs();
            return;
        }
        self.project_samples = self.project_samples.saturating_add(frames as i64);

        for (index, target) in block.outputs.iter_mut().enumerate() {
            copy_padded(
                target,
                self.output_channels
                    .get(index)
                    .map_or(&[][..], Vec::as_slice),
                frames,
            );
        }

        // ⛔⛔ **THE PLUGIN'S OWN NOTES, DRAINED** — TASK-088A. ⚠ The
        // translation is [`note_event_from`] so it can be driven by a test:
        // this loop needs a live plugin to run at all, and *"correct mechanism,
        // nothing calling it"* is this project's signature defect.
        for event in self.events_out.events().iter() {
            if let Some(translated) = note_event_from(event) {
                block.events_out.push(translated);
            }
        }

        // ⛔ Automation the plugin wrote back — a step sequencer moving its own
        // knobs, an envelope follower. Without this the host's copy drifts from
        // what the plugin is really doing and the next save records the drift.
        // ⚠ Walked in place rather than collected: a `Vec` per block here was
        // one more allocation on the thread that renders the plugin.
        // ⚠ And only parameters the plugin declared: an `insert` of an id nobody
        // listed could grow the map on this thread.
        let values = &mut self.values;
        self.changes_out.for_each_last(|id, value| {
            if let Some(held) = values.get_mut(&ParamId(id)) {
                *held = value;
            }
        });
    }

    fn fault(&self) -> Option<DeviceError> {
        self.fault.clone()
    }
}

/// ⛔⛔ **ONE VST 3 EVENT, AS WAVELYNE'S WIRE SPELLS IT** — TASK-088A.
///
/// ⚠ **Its own function so it can be gated.** The drain that calls it needs a
/// loaded plugin that actually emits, and this project has hit *"correct
/// mechanism, nothing calling it"* fourteen times — a translation nothing can
/// exercise without a real plugin is one more. ▶ CLAP's equivalent is
/// `clap.rs:850–861`, and **the two hosts must agree**, because the layer above
/// them cannot tell which is which.
///
/// `None` for anything that is not a note: VST 3 carries data, polyphonic
/// pressure, note expression and chords in the same list, and a host that
/// guessed at those would put nonsense on a track.
fn note_event_from(event: &vst3::Steinberg::Vst::Event) -> Option<Event> {
    // ⚠ **Saturating rather than wrapping.** A negative offset from a plugin
    // that miscounted must land at the start of the block, not four billion
    // samples into it.
    let offset = u32::try_from(event.sampleOffset).unwrap_or(0);
    if event.r#type == as_uint16(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOnEvent) {
        // SAFETY: the union's discriminant is `type`, which was just checked.
        let note = unsafe { event.__field0.noteOn };
        return Some(Event::NoteOn {
            sample_offset: offset,
            channel: note.channel.max(0) as u8,
            key: note.pitch.max(0) as u8,
            velocity: f64::from(note.velocity),
        });
    }
    if event.r#type == as_uint16(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOffEvent) {
        // SAFETY: as above.
        let note = unsafe { event.__field0.noteOff };
        return Some(Event::NoteOff {
            sample_offset: offset,
            channel: note.channel.max(0) as u8,
            key: note.pitch.max(0) as u8,
            velocity: f64::from(note.velocity),
        });
    }
    None
}

/// The platform-window type string this platform's editors attach to.
fn native_platform_type() -> vst3::Steinberg::FIDString {
    if cfg!(target_os = "windows") {
        kPlatformTypeHWND
    } else if cfg!(target_os = "macos") {
        kPlatformTypeNSView
    } else {
        kPlatformTypeX11EmbedWindowID
    }
}

impl Drop for Vst3Device {
    fn drop(&mut self) {
        self.close_editor();
        self.deactivate();
        if let Some(controller) = self.controller.as_ref() {
            // ⛔ **One object is terminated once** (Gemini's review, S-6): a
            // plugin whose component is its controller was terminated twice,
            // once as each, and a second `terminate` is a use after teardown.
            let separate = !one_object(&self.component, controller);
            if separate {
                disconnect_component_and_controller(&self.component, controller);
            }
            // SAFETY: a live controller being taken down.
            unsafe {
                controller.setComponentHandler(std::ptr::null_mut());
                if separate {
                    controller.terminate();
                }
            }
        }
        // SAFETY: a live component being taken down, after the controller.
        unsafe { self.component.terminate() };
    }
}

/// Push one note event into a list.
fn push_note(
    list: &ComWrapper<EventList>,
    offset: int32,
    channel: u8,
    key: u8,
    velocity: f64,
    on: bool,
    id: int32,
) {
    let mut event = vst3::Steinberg::Vst::Event {
        busIndex: 0,
        sampleOffset: offset,
        ppqPosition: 0.0,
        flags: 0,
        r#type: if on {
            as_uint16(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOnEvent)
        } else {
            as_uint16(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOffEvent)
        },
        __field0: vst3::Steinberg::Vst::Event__type0 {
            noteOn: vst3::Steinberg::Vst::NoteOnEvent {
                channel: i16::from(channel),
                pitch: i16::from(key),
                tuning: 0.0,
                velocity: velocity as f32,
                length: 0,
                noteId: id,
            },
        },
    };
    if !on {
        event.__field0 = vst3::Steinberg::Vst::Event__type0 {
            noteOff: vst3::Steinberg::Vst::NoteOffEvent {
                channel: i16::from(channel),
                pitch: i16::from(key),
                velocity: velocity as f32,
                noteId: id,
                tuning: 0.0,
            },
        };
    }
    push_event(list, event);
}

/// One event onto the list, while it has room.
fn push_event(list: &ComWrapper<EventList>, event: vst3::Steinberg::Vst::Event) {
    let mut events = list.events();
    if events.len() < crate::device::MAX_BLOCK_EVENTS {
        events.push(event);
    }
}

/// ⛔ **Wavelyne's kind of note expression as VST 3's type** — TASK-618. `None` for
/// pressure, which VST 3 carries as its own poly-pressure event instead.
fn vst3_expression_type(
    kind: crate::device::NoteExpressionKind,
) -> Option<vst3::Steinberg::Vst::NoteExpressionTypeID> {
    use vst3::Steinberg::Vst::NoteExpressionTypeIDs_ as Types;
    match kind {
        crate::device::NoteExpressionKind::Pressure => None,
        crate::device::NoteExpressionKind::Brightness => Some(Types::kBrightnessTypeID),
        crate::device::NoteExpressionKind::Tuning => Some(Types::kTuningTypeID),
        crate::device::NoteExpressionKind::Pan => Some(Types::kPanTypeID),
    }
}

/// ⛔⛔ **A NOTE'S OWN EXPRESSION, AS THIS VST 3 CAN HEAR IT** — TASK-618. Pressure as the
/// SDK's poly-pressure event, which any VST 3 may read and which names its note by key
/// (and by id, where it takes them); timbre, tuning and pan as note expression values for a
/// plugin that takes note expression, keyed by its note's id (`id`, its strike's: see
/// [`NoteIds`]); else nothing — the fallback every VST 3 had, and never the whole channel's
/// mapped controller.
fn push_expression(
    list: &ComWrapper<EventList>,
    offset: int32,
    channel: u8,
    key: u8,
    kind: crate::device::NoteExpressionKind,
    value: f64,
    id: int32,
    expressions: bool,
) {
    let (r#type, body) = match vst3_expression_type(kind) {
        None => (
            vst3::Steinberg::Vst::Event_::EventTypes_::kPolyPressureEvent,
            vst3::Steinberg::Vst::Event__type0 {
                polyPressure: vst3::Steinberg::Vst::PolyPressureEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(key),
                    #[allow(clippy::cast_possible_truncation)]
                    pressure: kind.clamp(value) as f32,
                    noteId: id,
                },
            },
        ),
        Some(type_id) if expressions => (
            vst3::Steinberg::Vst::Event_::EventTypes_::kNoteExpressionValueEvent,
            vst3::Steinberg::Vst::Event__type0 {
                noteExpressionValue: vst3::Steinberg::Vst::NoteExpressionValueEvent {
                    typeId: type_id,
                    noteId: id,
                    value: kind.vst3_normalized(value),
                },
            },
        ),
        Some(_) => return,
    };
    push_event(
        list,
        vst3::Steinberg::Vst::Event {
            busIndex: 0,
            sampleOffset: offset,
            ppqPosition: 0.0,
            flags: 0,
            r#type: as_uint16(r#type),
            __field0: body,
        },
    );
}

/// The `ProcessContext` state flags for a transport.
fn process_context_state(transport: &crate::device::TransportInfo) -> uint32 {
    // ⚠ **`as_uint32`, not `as u32`** — the same platform split [`as_int32`]
    // documents, in the other direction: these constants are already `u32` off
    // Windows, where a cast to `u32` is the one clippy calls unnecessary.
    let mut state = as_uint32(
        ProcessContext_::StatesAndFlags_::kProjectTimeMusicValid
            | ProcessContext_::StatesAndFlags_::kTempoValid
            | ProcessContext_::StatesAndFlags_::kTimeSigValid,
    );
    if transport.playing {
        state |= as_uint32(ProcessContext_::StatesAndFlags_::kPlaying);
    }
    if transport.recording {
        state |= as_uint32(ProcessContext_::StatesAndFlags_::kRecording);
    }
    if transport.looping {
        state |= as_uint32(ProcessContext_::StatesAndFlags_::kCycleActive);
    }
    // ⛔⛔ **`kCycleValid` MEANS THE CYCLE FIELDS CAN BE TRUSTED**, and it was
    // set unconditionally over a hardcoded `0.0 .. 0.0`. A plugin that read the
    // cycle bounds was handed a zero-length loop and told it was good. It flies
    // only when there is a loop to describe.
    if transport.looping {
        state |= as_uint32(ProcessContext_::StatesAndFlags_::kCycleValid);
    }
    state
}

/// A VST 3 enum constant, as the `uint32` a `ProcessContext`'s flags are.
///
/// ⚠ The other half of [`as_int32`], and it exists for the same reason: the
/// cast is necessary on Windows and unnecessary — therefore a clippy failure —
/// everywhere else.
#[cfg(target_os = "windows")]
#[allow(
    clippy::cast_sign_loss,
    reason = "the flags are a bit set, and the API's own field for them is uint32"
)]
const fn as_uint32(value: vst3::Steinberg::Vst::MediaTypes) -> uint32 {
    value as uint32
}

/// A VST 3 enum constant, as the `uint32` a `ProcessContext`'s flags are.
#[cfg(not(target_os = "windows"))]
const fn as_uint32(value: vst3::Steinberg::Vst::MediaTypes) -> uint32 {
    value
}

/// A VST 3 event type, as the `uint16` an `Event`'s tag is.
///
/// ⚠ The narrowing is real on every platform — the constants are 32-bit and
/// the field is 16 — so unlike [`as_int32`] this needs no `#[cfg]`. It is a
/// function rather than an `as` at four sites so that the three conversions
/// this file needs read the same way.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "every event type is a small non-negative number and the API's own field is uint16"
)]
const fn as_uint16(value: vst3::Steinberg::Vst::MediaTypes) -> u16 {
    value as u16
}

/// The speaker arrangement a channel count means.
fn arrangement_for(channels: u16) -> u64 {
    match channels {
        0 => 0,
        1 => 1,     // kSpeakerL
        2 => 1 | 2, // kSpeakerL | kSpeakerR
        // ⚠ Anything wider is refused rather than guessed at: an arrangement is
        // a *named* layout and a bit pattern that is not one of them is a bus a
        // plugin will silently mis-map.
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// ⛔ Gemini's review (2026-12-01), S-11: a plugin calls `performEdit` and
    /// `restartComponent` from whatever thread it likes (its UI, a timer, a
    /// worker), and the handler held its edits in a `RefCell`: two threads at
    /// once were a data race, or a borrow panic unwinding across COM. It is
    /// `Sync` now, and eight threads editing at once lose nothing.
    #[test]
    fn the_component_handler_takes_edits_from_any_thread() {
        fn shared_across_threads<T: Send + Sync>() {}
        shared_across_threads::<ComponentHandler>();

        let handler = std::sync::Arc::new(ComponentHandler::new());
        let threads: Vec<_> = (0..8u32)
            .map(|n| {
                let handler = std::sync::Arc::clone(&handler);
                std::thread::spawn(move || {
                    for _ in 0..200 {
                        // SAFETY: the trait's methods are `unsafe` for COM's sake;
                        // these take plain values.
                        unsafe {
                            handler.performEdit(n, 0.5);
                            handler.restartComponent(1 << n);
                        }
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no thread panicked");
        }
        let mut ids: Vec<ParamID> = handler.drain().into_iter().map(|(id, _)| id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..8).collect::<Vec<_>>());
        assert_eq!(handler.take_restart(), 0xff);
        assert_eq!(handler.take_restart(), 0, "taken once");
    }

    /// ⛔ Gemini's review (2026-12-01), S-11's rest: the stream a plugin's state
    /// crosses in, the block's parameter changes and its event lists held their
    /// data in `RefCell`s and `Cell`s, and a plugin may write its output changes
    /// and events from its own worker threads inside one `process` call. Two at
    /// once were a data race, or a borrow panic unwinding across COM. Each is
    /// `Sync` now, and eight threads writing at once lose nothing and share no
    /// queue.
    #[test]
    fn the_block_objects_take_writes_from_any_thread() {
        fn shared_across_threads<T: Send + Sync>() {}
        shared_across_threads::<MemoryStream>();
        shared_across_threads::<ParameterQueue>();
        shared_across_threads::<ParameterChanges>();
        shared_across_threads::<EventList>();

        // Eight threads, each adding its own parameter's points.
        let changes = std::sync::Arc::new(ParameterChanges::new());
        let threads: Vec<_> = (0..8u32)
            .map(|n| {
                let changes = std::sync::Arc::clone(&changes);
                std::thread::spawn(move || {
                    for point in 0..20 {
                        let mut at = 0;
                        // SAFETY: the trait's methods are `unsafe` for COM's sake;
                        // these take a live id and out-parameter.
                        let queue = unsafe { changes.addParameterData(&n, &mut at) };
                        assert!(!queue.is_null(), "the pool had room");
                        assert!(changes.push(n, point, f64::from(n)));
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no thread panicked");
        }
        let mut ended = changes.collect();
        ended.sort_by_key(|(id, _)| *id);
        assert_eq!(
            ended,
            (0..8u32).map(|n| (n, f64::from(n))).collect::<Vec<_>>(),
            "each parameter has one queue of its own, ending on its own value"
        );
        // SAFETY: as above.
        assert_eq!(unsafe { changes.getParameterCount() }, 8);

        // Eight threads adding events at once: every one lands, up to the cap.
        let events = std::sync::Arc::new(EventList::new());
        let threads: Vec<_> = (0..8)
            .map(|n| {
                let events = std::sync::Arc::clone(&events);
                std::thread::spawn(move || {
                    for _ in 0..16 {
                        let mut event = an_event(MediaTypes_::kEvent, n);
                        // SAFETY: a live event, read before the call returns.
                        unsafe { events.addEvent(&mut event) };
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no thread panicked");
        }
        // SAFETY: as above.
        assert_eq!(unsafe { events.getEventCount() }, 8 * 16);

        // Eight threads writing a state stream at once: every byte lands.
        let stream = std::sync::Arc::new(MemoryStream::new(Vec::new()));
        let threads: Vec<_> = (0..8u8)
            .map(|n| {
                let stream = std::sync::Arc::clone(&stream);
                std::thread::spawn(move || {
                    for _ in 0..64 {
                        let mut byte = n;
                        let mut written = 0;
                        // SAFETY: one readable byte and an out-parameter.
                        unsafe {
                            stream.write(std::ptr::from_mut(&mut byte).cast(), 1, &mut written);
                        }
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no thread panicked");
        }
        let mut written = stream.take();
        assert_eq!(written.len(), 8 * 64, "no write overwrote another");
        written.sort_unstable();
        assert_eq!(written.iter().filter(|&&b| b == 7).count(), 64);
    }

    /// ⛔ Gemini's review (2026-12-01), S-5: on Windows `InitDll` takes no
    /// argument and is optional (the SDK's own host calls it only if it is
    /// there), and this host refused any module without one. A Windows DLL
    /// with no `InitDll` must get as far as asking for its factory.
    #[cfg(target_os = "windows")]
    #[test]
    fn a_windows_module_with_no_init_dll_is_not_refused_for_it() {
        let system = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let kernel = system.join("System32").join("kernel32.dll");
        let refused = match Module::open_binary(&kernel, &kernel) {
            Ok(_) => panic!("kernel32 is no plugin, and it loaded as one"),
            Err(why) => why,
        };
        assert!(
            refused.contains("GetPluginFactory"),
            "refused before its factory was asked for: {refused}"
        );
    }

    /// One VST 3 event of a given type, with a note in its union.
    ///
    /// ⚠ `zeroed` and then filled: the struct is a C union with padding, and
    /// there is no safe constructor for one.
    fn an_event(
        kind: vst3::Steinberg::Vst::MediaTypes,
        offset: i32,
    ) -> vst3::Steinberg::Vst::Event {
        // SAFETY: every field is written before it is read, and the union's
        // discriminant is set to match the arm that is filled in.
        let mut event: vst3::Steinberg::Vst::Event = unsafe { std::mem::zeroed() };
        event.r#type = as_uint16(kind);
        event.sampleOffset = offset;
        event
    }

    /// ⛔⛔ **A NOTE THE PLUGIN EMITTED BECOMES A NOTE WAVELYNE CAN ROUTE** —
    /// TASK-088A.
    ///
    /// ▶ This is the half of the pipeline that has no caller until a real
    /// plugin emits, which is why the translation was lifted out of the drain:
    /// a mechanism nothing can exercise is how this project has shipped a
    /// correct feature that did nothing, fourteen times.
    #[test]
    fn a_plugins_note_on_crosses_with_its_pitch_channel_and_velocity() {
        let mut event = an_event(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOnEvent, 64);
        event.__field0.noteOn = vst3::Steinberg::Vst::NoteOnEvent {
            channel: 3,
            pitch: 60,
            tuning: 0.0,
            velocity: 0.75,
            length: 0,
            noteId: -1,
        };

        let translated = note_event_from(&event).expect("a note-on is a note");
        assert_eq!(
            translated,
            Event::NoteOn {
                sample_offset: 64,
                channel: 3,
                key: 60,
                velocity: 0.75,
            }
        );
    }

    /// A NOTE-OFF IS A NOTE-OFF, NOT A SECOND NOTE-ON.
    ///
    /// ⚠ The two arms read different members of the same union, so a copied
    /// branch that forgot to change one reads the wrong bytes and every note
    /// hangs.
    #[test]
    fn a_plugins_note_off_crosses_as_a_note_off() {
        let mut event = an_event(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOffEvent, 8);
        event.__field0.noteOff = vst3::Steinberg::Vst::NoteOffEvent {
            channel: 1,
            pitch: 72,
            velocity: 0.5,
            noteId: -1,
            tuning: 0.0,
        };

        assert_eq!(
            note_event_from(&event).expect("a note-off is a note"),
            Event::NoteOff {
                sample_offset: 8,
                channel: 1,
                key: 72,
                velocity: 0.5,
            }
        );
    }

    /// ⛔ **ANYTHING THAT IS NOT A NOTE IS DROPPED, NOT GUESSED AT.**
    ///
    /// VST 3 carries data, polyphonic pressure, note expression and chords in
    /// the same list. A host that translated one of those by reading the
    /// note-on member of the union would put a nonsense pitch on a track.
    #[test]
    fn a_data_event_is_not_translated_into_a_note() {
        let event = an_event(vst3::Steinberg::Vst::Event_::EventTypes_::kDataEvent, 0);
        assert!(note_event_from(&event).is_none());
        let chord = an_event(vst3::Steinberg::Vst::Event_::EventTypes_::kChordEvent, 0);
        assert!(note_event_from(&chord).is_none());
    }

    /// ⚠ **A NEGATIVE OFFSET LANDS AT THE START OF THE BLOCK.**
    ///
    /// A plugin that miscounted would otherwise put the note four billion
    /// samples into a block of 512.
    #[test]
    fn an_offset_before_the_block_is_clamped_rather_than_wrapped() {
        let mut event = an_event(vst3::Steinberg::Vst::Event_::EventTypes_::kNoteOnEvent, -5);
        event.__field0.noteOn = vst3::Steinberg::Vst::NoteOnEvent {
            channel: 0,
            pitch: 40,
            tuning: 0.0,
            velocity: 1.0,
            length: 0,
            noteId: -1,
        };
        assert_eq!(
            note_event_from(&event),
            Some(Event::NoteOn {
                sample_offset: 0,
                channel: 0,
                key: 40,
                velocity: 1.0,
            })
        );
    }

    #[test]
    fn the_platform_window_type_is_this_platforms() {
        let platform = native_platform_type();
        // SAFETY: a static, nul-terminated C string constant.
        let text = unsafe { std::ffi::CStr::from_ptr(platform) };
        if cfg!(target_os = "windows") {
            assert_eq!(text.to_bytes(), b"HWND");
        } else if cfg!(target_os = "macos") {
            assert_eq!(text.to_bytes(), b"NSView");
        } else {
            assert_eq!(text.to_bytes(), b"X11EmbedWindowID");
        }
    }

    #[test]
    fn a_file_that_is_not_a_bundle_is_refused_by_name() {
        let path = std::env::temp_dir().join("wavelyne-not-a-plugin.vst3");
        std::fs::write(&path, b"this is not a shared library").expect("writes");
        let error = Vst3Device::open(&path, "").expect_err("refused");
        assert!(matches!(error, DeviceError::NotLoadable { .. }), "{error}");
        assert!(
            error.to_string().contains("wavelyne-not-a-plugin"),
            "{error}"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_bundle_layout_is_the_one_this_platform_uses() {
        let candidates = binary_inside_bundle(Path::new("/plugins/Reverb.vst3"));
        assert!(!candidates.is_empty());
        let joined = candidates
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(" ");
        if cfg!(target_os = "windows") {
            assert!(joined.contains("x86_64-win"), "{joined}");
        } else if cfg!(target_os = "macos") {
            assert!(joined.contains("MacOS"), "{joined}");
        } else {
            assert!(joined.contains("x86_64-linux"), "{joined}");
        }
    }

    #[test]
    fn a_class_id_with_a_zero_byte_in_it_still_reaches_the_factory() {
        // ⛔ **A TUID is sixteen RAW BYTES, and about six in ten contain a
        // zero.** Passing one through `CString::new` refuses every one of
        // those — so most real plugins would have failed to instantiate with
        // "no such plugin", which is the wrong answer to a plugin that is right
        // there. The factory wants a pointer to the sixteen bytes, not a C
        // string.
        let cid: [char8; 16] = [
            0x12, 0x00, 0x34, 0x00, 0x56, 0x78, 0x00, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
            0x77, 0x00,
        ];
        let wire = cid_as_fidstring(&cid);
        for (index, byte) in cid.iter().enumerate() {
            assert_eq!(wire[index], *byte, "byte {index} survived");
        }
        assert_eq!(wire[16], 0, "and there is a terminator past the sixteen");
    }

    #[test]
    fn a_uid_is_thirty_two_hex_characters() {
        let cid: [i8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, -1];
        let uid = uid_string(&cid);
        assert_eq!(uid.len(), 32);
        assert!(uid.ends_with("FF"), "{uid}");
        assert!(uid.starts_with("000102"), "{uid}");
    }

    /// ⛔⛔ **`kCycleValid` FLIES ONLY WHEN THERE IS A CYCLE.**
    ///
    /// ⚠ It was in the unconditional block, over a hardcoded `0.0 .. 0.0`: the
    /// plugin was told the loop fields could be trusted and handed a zero-length
    /// loop. A flag that is always set carries no information at all.
    #[test]
    fn the_cycle_is_only_declared_valid_when_there_is_one() {
        let stopped = crate::device::TransportInfo {
            playing: false,
            recording: false,
            looping: false,
            position_beats: 0.0,
            position_seconds: 0.0,
            tempo: 120.0,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            loop_start_beats: 0.0,
            loop_end_beats: 0.0,
            loop_start_seconds: 0.0,
            loop_end_seconds: 0.0,
        };
        assert_eq!(
            process_context_state(&stopped)
                & as_uint32(ProcessContext_::StatesAndFlags_::kCycleValid),
            0,
            "no loop, so the cycle fields are not to be trusted"
        );
        let looping = crate::device::TransportInfo {
            looping: true,
            loop_start_beats: 2.0,
            loop_end_beats: 6.0,
            ..stopped
        };
        assert_ne!(
            process_context_state(&looping)
                & as_uint32(ProcessContext_::StatesAndFlags_::kCycleValid),
            0,
            "there is a loop, and now the fields mean something"
        );
    }

    /// ⛔ **One input bus, or two with a key — never the key alone, and never
    /// a side chain that is switched off** (B-6).
    #[test]
    fn the_key_is_described_as_the_second_bus_or_not_at_all() {
        assert_eq!(
            input_bus_count(0, 0, false),
            0,
            "an instrument has no input bus"
        );
        assert_eq!(input_bus_count(2, 0, false), 1);
        assert_eq!(
            input_bus_count(2, 2, true),
            2,
            "⛔ the side chain was not described"
        );
        assert_eq!(
            input_bus_count(2, 2, false),
            1,
            "⛔ a side chain nothing keys was handed to the plugin as a second bus"
        );
        assert_eq!(
            input_bus_count(0, 2, true),
            0,
            "a key with no signal bus before it would be read as the signal"
        );
    }

    #[test]
    fn a_string128_round_trips_through_utf16() {
        let mut buffer: String128 = [0; 128];
        write_string128(&mut buffer, "Freally Wavelyne");
        assert_eq!(string128_to_string(&buffer), "Freally Wavelyne");
    }

    #[test]
    fn a_string128_is_truncated_rather_than_overrunning_its_field() {
        let mut buffer: String128 = [0; 128];
        write_string128(&mut buffer, &"x".repeat(400));
        assert_eq!(string128_to_string(&buffer).len(), 127);
        assert_eq!(buffer[127], 0, "the terminator survives");
    }

    #[test]
    fn a_subcategory_of_instrument_makes_an_instrument() {
        use wavelyne_project::track::Domain;
        assert_eq!(
            domain_from_subcategories("Instrument|Synth"),
            Domain::Instrument
        );
        assert_eq!(domain_from_subcategories("Fx|Reverb"), Domain::Audio);
        assert_eq!(domain_from_subcategories(""), Domain::Audio);
    }

    #[test]
    fn only_mono_and_stereo_get_an_arrangement() {
        assert_eq!(arrangement_for(1), 1);
        assert_eq!(arrangement_for(2), 3);
        assert_eq!(arrangement_for(6), 0, "a guess is worse than a refusal");
    }

    #[test]
    fn the_process_context_says_what_is_true_and_nothing_else() {
        let rolling = process_context_state(&crate::device::TransportInfo {
            playing: true,
            looping: true,
            ..crate::device::TransportInfo::default()
        });
        assert_ne!(
            rolling & as_uint32(ProcessContext_::StatesAndFlags_::kPlaying),
            0
        );
        assert_ne!(
            rolling & as_uint32(ProcessContext_::StatesAndFlags_::kCycleActive),
            0
        );
        assert_eq!(
            rolling & as_uint32(ProcessContext_::StatesAndFlags_::kRecording),
            0
        );
    }

    #[test]
    fn a_memory_stream_reads_back_what_was_written_to_it() {
        let stream = MemoryStream::new(Vec::new());
        let payload = b"preset bytes".to_vec();
        let mut written = 0_i32;
        // SAFETY: a real local buffer and a real out-parameter.
        let result = unsafe {
            stream.write(
                payload.as_ptr() as *mut c_void,
                i32::try_from(payload.len()).expect("small"),
                &mut written,
            )
        };
        assert_eq!(result, kResultOk);
        assert_eq!(written as usize, payload.len());

        let mut seeked = 0_i64;
        // SAFETY: as above.
        unsafe {
            stream.seek(
                0,
                as_int32(IBStream_::IStreamSeekMode_::kIBSeekSet),
                &mut seeked,
            );
        }
        let mut back = vec![0_u8; payload.len()];
        let mut read = 0_i32;
        // SAFETY: as above.
        unsafe {
            stream.read(
                back.as_mut_ptr().cast(),
                i32::try_from(back.len()).expect("small"),
                &mut read,
            );
        }
        assert_eq!(read as usize, payload.len());
        assert_eq!(back, payload);
        assert_eq!(stream.take(), payload);
    }

    /// ⛔ Gemini's review (2026-12-01), B-26: a plugin that ignores the refusal and answers OK had
    /// its cut-off state kept as its whole one.
    #[test]
    fn a_state_cut_off_at_the_limit_is_too_large_even_when_the_plugin_says_ok() {
        let stream = MemoryStream::new(Vec::new());
        let big = vec![0_u8; 1024];
        let mut written = 0_i32;
        for _ in 0..(MAX_STATE_BYTES / big.len() + 1) {
            // SAFETY: a real local buffer and a real out-parameter.
            unsafe {
                let _ = stream.write(big.as_ptr() as *mut c_void, 1024, &mut written);
            }
        }
        let said = saved_state(kResultOk, &stream);
        assert!(
            matches!(said, Err(DeviceError::StateTooLarge { .. })),
            "a cut-off state came back as {:?}",
            said.map(|bytes| bytes.len())
        );
    }

    #[test]
    fn a_plugin_cannot_write_a_state_larger_than_the_limit() {
        let stream = MemoryStream::new(vec![0; MAX_STATE_BYTES]);
        // SAFETY: a real local buffer and a real out-parameter.
        unsafe {
            let mut at = 0_i64;
            stream.seek(
                0,
                as_int32(IBStream_::IStreamSeekMode_::kIBSeekEnd),
                &mut at,
            );
        }
        let payload = [0_u8; 16];
        let mut written = 0_i32;
        // SAFETY: as above.
        let result = unsafe { stream.write(payload.as_ptr() as *mut c_void, 16, &mut written) };
        assert_eq!(
            result, kResultFalse,
            "a state past the limit is refused rather than allocated for"
        );
    }

    #[test]
    fn the_component_handler_records_what_the_plugins_own_window_did() {
        let handler = ComponentHandler::new();
        // SAFETY: a plain object with no COM invariants of its own.
        unsafe {
            handler.beginEdit(7);
            handler.performEdit(7, 0.25);
            handler.endEdit(7);
        }
        let edits = handler.drain();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].0, 7);
        assert!((edits[0].1 - 0.25).abs() < f64::EPSILON);
        assert!(handler.drain().is_empty(), "draining takes them");
    }

    /// ⛔⛔ **IT4 — A KNOB SWEPT IN THE PLUGIN'S OWN WINDOW IS ONE PENDING EDIT
    /// PER PARAMETER, NOT A LIST THAT FILLS AND THEN DROPS EVERYTHING.**
    ///
    /// ▶ The list was bounded at 512 and never drained, so the 513th edit —
    /// and every one after it, for as long as the plugin was loaded — was
    /// thrown away. A different knob touched after a long sweep never arrived.
    #[test]
    fn a_knob_swept_in_the_plugins_window_is_one_edit_not_a_full_list() {
        let handler = ComponentHandler::new();
        // SAFETY: a plain object with no COM invariants of its own.
        unsafe {
            for step in 0..10_000_u32 {
                handler.performEdit(7, f64::from(step) / 10_000.0);
            }
            handler.performEdit(8, 0.75);
        }
        let edits = handler.drain();
        assert_eq!(
            edits.len(),
            2,
            "one entry per parameter, the newest value each — got {} entries",
            edits.len()
        );
        let seven = edits.iter().find(|(id, _)| *id == 7).expect("knob 7");
        assert!((seven.1 - 0.9999).abs() < 1e-9, "the newest value wins");
        assert!(
            edits
                .iter()
                .any(|(id, value)| *id == 8 && (value - 0.75).abs() < 1e-9),
            "the edit made after the sweep was dropped"
        );
    }

    /// ⛔ **IT4 — DRAINING THE EDITS KEEPS THE LIST'S CAPACITY**, so the block
    /// that drains it does not hand the next edit an allocation.
    #[test]
    fn draining_the_editor_edits_keeps_the_lists_capacity() {
        let handler = ComponentHandler::new();
        // SAFETY: as above.
        unsafe { handler.performEdit(1, 0.5) };
        let _ = handler.drain();
        // SAFETY: as above.
        unsafe { handler.performEdit(2, 0.5) };
        assert!(
            handler.edits_waiting().capacity() >= crate::device::MAX_BLOCK_EVENTS,
            "the drain threw the reserved list away, so the next edit allocated"
        );
    }

    /// ⛔⛔ **IT4 — A BLOCK'S PARAMETER CHANGES REUSE THEIR QUEUES.**
    ///
    /// ▶ Every block made a fresh COM object per parameter and dropped the
    /// last block's, which is an allocation and a free per parameter per block
    /// on the thread that renders the plugin. ⚠ The first queue is held across
    /// the clear, so the allocator cannot hand the same address back by luck.
    #[test]
    fn a_block_of_parameter_changes_reuses_its_queues() {
        let changes = ParameterChanges::new();
        changes.push(1, 0, 0.1);
        // SAFETY: a queue this object owns, taken with a reference of its own.
        let held = unsafe { vst3::ComRef::from_raw(changes.getParameterData(0)) }
            .map(|queue| queue.to_com_ptr())
            .expect("a queue for the first parameter");
        changes.clear();
        changes.push(9, 0, 0.9);
        // SAFETY: as above.
        let next = unsafe { changes.getParameterData(0) };
        assert_eq!(
            next,
            held.as_ptr(),
            "the next block made a new queue instead of reusing the one it had"
        );
        // SAFETY: a live queue this test holds a reference to.
        assert_eq!(unsafe { held.getParameterId() }, 9);
    }

    /// ⛔⛔ **IT4 — `process` HANDS THE PROCESSOR WHAT THE EDITOR AND THE HOST
    /// CHANGED, AND HONOURS A LATENCY RESTART.**
    ///
    /// ⚠ Against the source, because `process` needs a live plugin to run at
    /// all — and *"correct mechanism, nothing calling it"* is this crate's
    /// signature defect: `ComponentHandler::drain` and `take_restart` were both
    /// correct and both uncalled.
    #[test]
    fn process_feeds_the_editors_edits_and_the_hosts_values_to_the_processor() {
        let source = match std::fs::read_to_string("src/vst3.rs") {
            Ok(text) => text,
            Err(error) => panic!("vst3.rs is beside this test: {error}"),
        };
        // ⚠ Strict about both cuts: a slice that silently fell back to the
        // whole file would find these needles in this test's own messages.
        let production = source
            .find("\n#[cfg(test)]\nmod tests")
            .map(|at| &source[..at])
            .expect("the test module is where it was, so the production half is known");
        let start = production
            .find("    fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {")
            .expect("`process` is where it was");
        let end = production[start..]
            .find("\n    }\n")
            .map(|at| start + at)
            .expect("`process` ends where a method ends");
        let process: String = production[start..end]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            process.contains("feed_parameter_changes("),
            "`process` never drains the handler or the host's pending values into \
             `inputParameterChanges` — a knob turned in the plugin's window is never heard"
        );
        assert!(
            process.contains("honour_restart("),
            "`process` never reads the restart flags — a plugin that changes its latency is \
             never restarted and PDC never learns the new figure"
        );
        let set_param = production
            .find("    fn set_param(&mut self, id: ParamId, normalized: f64)")
            .map(|at| &production[at..])
            .and_then(|rest| rest.find("\n    }\n").map(|end| &rest[..end]))
            .expect("`set_param` is where it was");
        assert!(
            set_param.contains("self.pending.set("),
            "a value the host sets moves the controller's knob and never reaches the processor"
        );
    }

    /// ⛔ **IT4 — THE FEED ITSELF**: both sources land in the block's changes
    /// at offset 0, the host's copy follows, and both queues are empty after.
    #[test]
    fn the_editors_edits_and_the_hosts_values_land_in_the_blocks_changes() {
        let handler = ComponentHandler::new();
        // SAFETY: a plain object with no COM invariants of its own.
        unsafe { handler.performEdit(7, 0.25) };
        let mut pending = PendingParams::with_capacity(8);
        pending.set(ParamId(9), 0.5);
        let changes = ParameterChanges::new();
        let mut values = HashMap::from([(ParamId(7), 0.0), (ParamId(9), 0.0)]);

        feed_parameter_changes(&handler, &mut pending, &changes, &mut values);

        let mut landed = changes.collect();
        landed.sort_by_key(|(id, _)| *id);
        assert_eq!(landed.len(), 2, "{landed:?}");
        assert_eq!(landed[0].0, 7);
        assert!((landed[0].1 - 0.25).abs() < 1e-12, "the editor's edit");
        assert_eq!(landed[1].0, 9);
        assert!((landed[1].1 - 0.5).abs() < 1e-12, "the host's value");
        assert!(
            (values[&ParamId(7)] - 0.25).abs() < 1e-12,
            "the host's copy followed"
        );
        assert!(pending.is_empty() && handler.drain().is_empty());
    }

    /// ⛔ **IT4 — WHICH RESTART MEANS WHAT.** A latency change restarts the
    /// processing, which is what makes the plugin report the new figure; a
    /// values change re-reads the knobs; a title change is neither.
    #[test]
    fn a_latency_restart_restarts_the_processing() {
        use vst3::Steinberg::Vst::RestartFlags_::{
            kLatencyChanged, kParamTitlesChanged, kParamValuesChanged,
        };
        assert_eq!(restart_actions(kLatencyChanged), (true, false));
        assert_eq!(restart_actions(kParamValuesChanged), (false, true));
        assert_eq!(
            restart_actions(kLatencyChanged | kParamValuesChanged),
            (true, true)
        );
        assert_eq!(restart_actions(kParamTitlesChanged), (false, false));
        assert_eq!(restart_actions(0), (false, false));
    }

    #[test]
    fn a_restart_request_is_remembered_until_it_is_taken() {
        let handler = ComponentHandler::new();
        // SAFETY: as above.
        unsafe {
            handler.restartComponent(1);
            handler.restartComponent(2);
        }
        assert_eq!(handler.take_restart(), 3);
        assert_eq!(handler.take_restart(), 0);
    }

    /// ⛔⛔ **MORE EDITS THAN THE POOL HOLDS ARRIVE OVER THE NEXT BLOCKS —
    /// NONE IS LOST** — H1, review item 10.
    ///
    /// ▶ The block's changes are a pool of `PARAMETER_QUEUES` (128); the
    /// editor's queue and the host's each hold `MAX_BLOCK_EVENTS` (512). A
    /// preset load or a "randomise" moving 200 parameters: `push` dropped
    /// everything past 128 without a word and `drain` cleared it anyway, so the
    /// card and the project disagreed with the sound for good.
    #[test]
    fn more_edits_than_the_pool_holds_arrive_over_the_next_blocks() {
        const MOVED: u32 = 200;
        let handler = ComponentHandler::new();
        for id in 0..MOVED {
            // SAFETY: a plain object with no COM invariants of its own.
            unsafe { handler.performEdit(id, 0.5) };
        }
        let mut pending = PendingParams::with_capacity(crate::device::MAX_BLOCK_EVENTS);
        for id in 1000..1000 + MOVED {
            pending.set(ParamId(id), 0.25);
        }
        let changes = ParameterChanges::new();
        let mut values = HashMap::new();
        let mut delivered = std::collections::BTreeSet::new();
        for _block in 0..8 {
            changes.clear();
            feed_parameter_changes(&handler, &mut pending, &changes, &mut values);
            delivered.extend(changes.collect().into_iter().map(|(id, _)| id));
        }
        assert_eq!(
            delivered.len(),
            2 * MOVED as usize,
            "only {} of {} parameter changes ever reached the processor",
            delivered.len(),
            2 * MOVED
        );
    }

    /// ⛔⛔ **A PLUGIN THAT ASKS FOR A RESTART WHILE RESTARTING IS RESTARTED
    /// ONCE** — H1, review item 11.
    ///
    /// ▶ Plenty of plugins call `restartComponent(kLatencyChanged)` from inside
    /// `setActive` or `setupProcessing` — the very calls a restart makes. The
    /// flag was then waiting at the top of the next block, which restarted
    /// again, which raised it again: a plugin re-activated EVERY BLOCK, with
    /// the dropouts and the CPU that costs.
    #[test]
    fn a_plugin_that_asks_for_a_restart_while_restarting_is_restarted_once() {
        use vst3::Steinberg::Vst::RestartFlags_::kLatencyChanged;
        let handler = ComponentHandler::new();
        // SAFETY: a plain object with no COM invariants of its own.
        unsafe { handler.restartComponent(kLatencyChanged) };
        let mut restarts = 0;
        for _block in 0..5 {
            carry_out_restart(&handler, true, |_, restart| {
                if restart {
                    restarts += 1;
                    // What the plugin does from inside `setActive`.
                    // SAFETY: as above.
                    unsafe { handler.restartComponent(kLatencyChanged) };
                }
            });
        }
        assert_eq!(restarts, 1, "the plugin was re-activated every block");
    }

    /// ⛔⛔ **WHAT A PLUGIN ASKS FOR DURING A RESTART, AND THE RESTART DID NOT
    /// DO, IS DONE ON THE NEXT BLOCK** — final review B, item 12.
    ///
    /// ▶ Every flag raised during a restart was thrown away. A plugin that
    /// announces a preset change (`kParamValuesChanged`) or a bus change
    /// (`kIoChanged`) from inside `setActive` had its knobs never re-read and
    /// its layout never read again. ⚠ Its latency change is still done once —
    /// the restart itself read that.
    #[test]
    fn what_a_restart_did_not_do_is_done_on_the_next_block() {
        use vst3::Steinberg::Vst::RestartFlags_::{
            kIoChanged, kLatencyChanged, kParamValuesChanged,
        };
        let handler = ComponentHandler::new();
        // SAFETY: a plain object with no COM invariants of its own.
        unsafe { handler.restartComponent(kLatencyChanged) };
        let mut acted = Vec::new();
        for block in 0..4 {
            carry_out_restart(&handler, true, |reread, restart| {
                acted.push((block, reread, restart));
                if block == 0 && restart {
                    // What the plugin does from inside `setActive`.
                    let raised = kLatencyChanged | kParamValuesChanged | kIoChanged;
                    // SAFETY: as above.
                    unsafe { handler.restartComponent(raised) };
                }
            });
        }
        assert_eq!(
            acted,
            vec![(0, false, true), (1, true, true)],
            "block 0 restarts for the latency; block 1 must re-read the knobs and restart for the \
             bus change the plugin announced during it — and the latency change it raised then \
             must not restart it again after that"
        );
    }

    /// ⛔ **A reload asked for during a restart keeps its re-read, not its
    /// restart** — final review B, item 12. The restart half is the one that
    /// just ran; keeping it would restart a plugin that raises it from
    /// `setActive` on every block.
    #[test]
    fn a_reload_asked_for_during_a_restart_rereads_and_does_not_loop() {
        use vst3::Steinberg::Vst::RestartFlags_::{
            kIoChanged, kLatencyChanged, kParamTitlesChanged, kParamValuesChanged, kReloadComponent,
        };
        assert_eq!(still_asked_after_a_restart(kLatencyChanged), 0);
        assert_eq!(
            still_asked_after_a_restart(kReloadComponent),
            kParamValuesChanged
        );
        assert_eq!(
            still_asked_after_a_restart(kParamValuesChanged | kIoChanged | kParamTitlesChanged),
            kParamValuesChanged | kIoChanged | kParamTitlesChanged,
            "a flag the restart did not satisfy was thrown away"
        );
        let handler = ComponentHandler::new();
        // SAFETY: a plain object with no COM invariants of its own.
        unsafe { handler.restartComponent(kReloadComponent) };
        let mut restarts = 0;
        let mut rereads = 0;
        for _block in 0..5 {
            carry_out_restart(&handler, true, |reread, restart| {
                rereads += usize::from(reread);
                if restart {
                    restarts += 1;
                    // SAFETY: as above.
                    unsafe { handler.restartComponent(kReloadComponent) };
                }
            });
        }
        assert_eq!(
            restarts, 1,
            "a plugin asking to reload from `setActive` looped"
        );
        assert_eq!(rereads, 2, "the reload's re-read was lost");
    }

    #[test]
    fn parameter_changes_group_points_by_parameter() {
        let changes = ParameterChanges::new();
        let _ = changes.push(1, 0, 0.1);
        let _ = changes.push(2, 0, 0.9);
        let _ = changes.push(1, 64, 0.5);
        // SAFETY: an object this test owns.
        assert_eq!(unsafe { changes.getParameterCount() }, 2);
        let collected = changes.collect();
        assert_eq!(collected.len(), 2);
        let first = collected
            .iter()
            .find(|(id, _)| *id == 1)
            .expect("parameter 1");
        assert!(
            (first.1 - 0.5).abs() < f64::EPSILON,
            "the last point of the block wins"
        );
    }

    // ── B-6: a side chain is switched on only while a key is routed ───────

    /// ⚠ **A component with a stereo main input and a stereo side chain after
    /// it** — Freally Takelight's layout — **and one more auxiliary input and
    /// an auxiliary output** besides its main one, writing down every bus it is
    /// asked to switch, every activation and every block it is handed (how many
    /// input buses), in order. ⚠ It can refuse to switch its side chain on
    /// (`refuse_bus`) and to start again (`refuse_restart`).
    ///
    /// ⚠ **One object for component and controller**, as nih-plug and iPlug2
    /// build them, with a connection point: it counts how often it is
    /// terminated and connected (Gemini's review, S-6).
    #[derive(Default)]
    struct Keyed {
        said: RefCell<Vec<String>>,
        refuse_bus: std::cell::Cell<bool>,
        refuse_restart: std::cell::Cell<bool>,
        terminated: std::cell::Cell<u32>,
        connected: std::cell::Cell<u32>,
        /// Every bus a main one, as a plugin may declare (Gemini's review, S-10).
        all_main: std::cell::Cell<bool>,
    }

    impl Class for Keyed {
        type Interfaces = (
            IComponent,
            IAudioProcessor,
            IEditController,
            IConnectionPoint,
        );
    }

    impl IEditControllerTrait for Keyed {
        unsafe fn setComponentState(&self, _state: *mut IBStream) -> tresult {
            kResultOk
        }

        unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
            kResultOk
        }

        unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
            kResultOk
        }

        unsafe fn getParameterCount(&self) -> int32 {
            0
        }

        unsafe fn getParameterInfo(&self, _index: int32, _info: *mut ParameterInfo) -> tresult {
            kInvalidArgument
        }

        unsafe fn getParamStringByValue(
            &self,
            _id: ParamID,
            _value: ParamValue,
            _string: *mut String128,
        ) -> tresult {
            kResultFalse
        }

        unsafe fn getParamValueByString(
            &self,
            _id: ParamID,
            _string: *mut vst3::Steinberg::Vst::TChar,
            _value: *mut ParamValue,
        ) -> tresult {
            kResultFalse
        }

        unsafe fn normalizedParamToPlain(&self, _id: ParamID, value: ParamValue) -> ParamValue {
            value
        }

        unsafe fn plainParamToNormalized(&self, _id: ParamID, value: ParamValue) -> ParamValue {
            value
        }

        unsafe fn getParamNormalized(&self, _id: ParamID) -> ParamValue {
            0.0
        }

        unsafe fn setParamNormalized(&self, _id: ParamID, _value: ParamValue) -> tresult {
            kResultOk
        }

        unsafe fn setComponentHandler(&self, _handler: *mut IComponentHandler) -> tresult {
            kResultOk
        }

        unsafe fn createView(
            &self,
            _name: vst3::Steinberg::FIDString,
        ) -> *mut vst3::Steinberg::IPlugView {
            std::ptr::null_mut()
        }
    }

    impl IConnectionPointTrait for Keyed {
        unsafe fn connect(&self, _other: *mut IConnectionPoint) -> tresult {
            self.connected.set(self.connected.get() + 1);
            kResultOk
        }

        unsafe fn disconnect(&self, _other: *mut IConnectionPoint) -> tresult {
            kResultOk
        }

        unsafe fn notify(&self, _message: *mut vst3::Steinberg::Vst::IMessage) -> tresult {
            kResultOk
        }
    }

    impl IAudioProcessorTrait for Keyed {
        unsafe fn setBusArrangements(
            &self,
            _inputs: *mut vst3::Steinberg::Vst::SpeakerArrangement,
            _num_ins: int32,
            _outputs: *mut vst3::Steinberg::Vst::SpeakerArrangement,
            _num_outs: int32,
        ) -> tresult {
            kResultOk
        }

        unsafe fn getBusArrangement(
            &self,
            _direction: vst3::Steinberg::Vst::BusDirection,
            _index: int32,
            _arrangement: *mut vst3::Steinberg::Vst::SpeakerArrangement,
        ) -> tresult {
            kResultFalse
        }

        unsafe fn canProcessSampleSize(&self, _size: int32) -> tresult {
            kResultOk
        }

        unsafe fn getLatencySamples(&self) -> uint32 {
            0
        }

        unsafe fn setupProcessing(&self, _setup: *mut ProcessSetup) -> tresult {
            kResultOk
        }

        unsafe fn setProcessing(&self, state: vst3::Steinberg::TBool) -> tresult {
            self.said.borrow_mut().push(format!(
                "processing {}",
                if state == 0 { "off" } else { "on" }
            ));
            kResultOk
        }

        unsafe fn process(&self, data: *mut ProcessData) -> tresult {
            // SAFETY: the host's own `ProcessData`, live for the call.
            let inputs = unsafe { data.as_ref() }.map_or(-1, |data| data.numInputs);
            self.said.borrow_mut().push(format!("process {inputs} in"));
            kResultOk
        }

        unsafe fn getTailSamples(&self) -> uint32 {
            0
        }
    }

    impl IPluginBaseTrait for Keyed {
        unsafe fn initialize(&self, _context: *mut vst3::Steinberg::FUnknown) -> tresult {
            kResultOk
        }

        unsafe fn terminate(&self) -> tresult {
            self.terminated.set(self.terminated.get() + 1);
            kResultOk
        }
    }

    impl IComponentTrait for Keyed {
        unsafe fn getControllerClassId(&self, _class_id: *mut TUID) -> tresult {
            kResultFalse
        }

        unsafe fn setIoMode(&self, _mode: vst3::Steinberg::Vst::IoMode) -> tresult {
            kResultOk
        }

        unsafe fn getBusCount(
            &self,
            media: vst3::Steinberg::Vst::MediaType,
            direction: vst3::Steinberg::Vst::BusDirection,
        ) -> int32 {
            if media != as_int32(MediaTypes_::kAudio) {
                return 0;
            }
            if direction == as_int32(BusDirections_::kInput) {
                3
            } else {
                2
            }
        }

        unsafe fn getBusInfo(
            &self,
            media: vst3::Steinberg::Vst::MediaType,
            direction: vst3::Steinberg::Vst::BusDirection,
            index: int32,
            bus: *mut vst3::Steinberg::Vst::BusInfo,
        ) -> tresult {
            let input = direction == as_int32(BusDirections_::kInput);
            if media != as_int32(MediaTypes_::kAudio)
                || bus.is_null()
                || !(0..if input { 3 } else { 2 }).contains(&index)
            {
                return kInvalidArgument;
            }
            // SAFETY: a real out-parameter the host handed over, checked above.
            let info = unsafe { &mut *bus };
            info.mediaType = media;
            info.direction = direction;
            info.channelCount = 2;
            info.busType = if index == 0 || self.all_main.get() {
                as_int32(vst3::Steinberg::Vst::BusTypes_::kMain)
            } else {
                as_int32(vst3::Steinberg::Vst::BusTypes_::kAux)
            };
            kResultOk
        }

        unsafe fn getRoutingInfo(
            &self,
            _in_info: *mut vst3::Steinberg::Vst::RoutingInfo,
            _out_info: *mut vst3::Steinberg::Vst::RoutingInfo,
        ) -> tresult {
            kResultFalse
        }

        unsafe fn activateBus(
            &self,
            media: vst3::Steinberg::Vst::MediaType,
            direction: vst3::Steinberg::Vst::BusDirection,
            index: int32,
            state: vst3::Steinberg::TBool,
        ) -> tresult {
            if self.refuse_bus.get() && index == 1 && state != 0 {
                self.said.borrow_mut().push("audio in 1 refused".to_owned());
                return kResultFalse;
            }
            self.said.borrow_mut().push(format!(
                "{} {} {index} {}",
                if media == as_int32(MediaTypes_::kAudio) {
                    "audio"
                } else {
                    "event"
                },
                if direction == as_int32(BusDirections_::kInput) {
                    "in"
                } else {
                    "out"
                },
                if state == 0 { "off" } else { "on" }
            ));
            kResultOk
        }

        unsafe fn setActive(&self, state: vst3::Steinberg::TBool) -> tresult {
            if self.refuse_restart.get() && state != 0 {
                self.said.borrow_mut().push("active refused".to_owned());
                return kResultFalse;
            }
            self.said
                .borrow_mut()
                .push(format!("active {}", if state == 0 { "off" } else { "on" }));
            kResultOk
        }

        unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
            kResultOk
        }

        unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
            kResultOk
        }
    }

    /// ⛔⛔ **A SIDE-CHAIN BUS NOTHING KEYS IS LEFT OFF** — B-6 of the M2
    /// closeout review.
    ///
    /// ▶ Every VST 3 with an auxiliary input after its main one had that bus
    /// switched on at load, keyed or not, and fed silence. VST 3's convention
    /// is that an auxiliary bus stays off until the host routes something to
    /// it — and a gate or a ducker with its side chain on listens to it, so
    /// the silence closed the gate on every track that never asked for a key.
    #[test]
    fn a_side_chain_bus_nothing_keys_is_left_off() {
        let keyed = ComWrapper::new(Keyed::default());
        let component = keyed
            .to_com_ptr::<IComponent>()
            .expect("the stand-in is a component");
        let layout = read_layout(&component);
        assert_eq!(
            layout.key_input_channels(),
            2,
            "the side chain is no longer described, so no key can ever be offered to it"
        );
        let said = keyed.said.borrow().clone();
        assert!(
            said.iter().any(|line| line == "audio in 0 on"),
            "the main input was not switched on: {said:?}"
        );
        assert!(
            said.iter().any(|line| line == "audio in 1 off"),
            "⛔ the side-chain bus was switched on with nothing routed to it — a gate keyed by \
             it hears silence and closes: {said:?}"
        );
        assert!(
            !layout.inputs[1].active,
            "the layout says the side chain is on"
        );
        // ⚠ And no other auxiliary bus either: `process` describes two input
        // buffers and one output, and a plugin told a third was active would
        // read past them.
        for other in ["audio in 2 on", "audio out 1 on"] {
            assert!(
                !said.iter().any(|line| line == other),
                "{other}: an auxiliary bus `process` never feeds was switched on: {said:?}"
            );
        }
    }

    /// ⛔⛔ **A ROUTED KEY SWITCHES THE SIDE CHAIN ON, BETWEEN TWO BLOCKS,
    /// AND IT IS HANDED TO THE PLUGIN** — B-6, and TASK-361H's own claim kept:
    /// a plugin that keys from its side chain (Freally Takelight's *Auto Key*)
    /// hears the key the graph routes to it.
    ///
    /// ⚠ VST 3 switches a bus only while the component is inactive, so the
    /// switch is a reconfiguration: stopped, switched, started again — and
    /// only the side chain's bus, never another auxiliary.
    #[test]
    fn a_routed_key_switches_the_side_chain_on_and_a_removed_one_off() {
        let keyed = ComWrapper::new(Keyed::default());
        let component = keyed
            .to_com_ptr::<IComponent>()
            .expect("the stand-in is a component");
        let layout = read_layout(&component);
        let key = layout.key_input_channels() as usize;
        keyed.said.borrow_mut().clear();

        assert_eq!(switch_key_bus(&component, None, true), KeySwitch::Done);
        assert_eq!(
            *keyed.said.borrow(),
            ["active off", "audio in 1 on", "active on"],
            "⛔ the side chain was not switched on, with the component stopped, for a key"
        );
        assert_eq!(
            input_bus_count(2, key, true),
            2,
            "⛔ the keyed plugin was not handed its side chain"
        );

        keyed.said.borrow_mut().clear();
        assert_eq!(switch_key_bus(&component, None, false), KeySwitch::Done);
        assert_eq!(
            *keyed.said.borrow(),
            ["active off", "audio in 1 off", "active on"],
            "the side chain was left on after its key was taken away"
        );
        assert_eq!(input_bus_count(2, key, false), 1);
    }

    // ── B-6, through the device: what `process` and `activate` do with it ──

    /// ⚠ **A `Vst3Device` over the stand-in**, as `load` would make one — its
    /// module this test process itself, since no `.vst3` is on a CI runner.
    /// ⛔ Gemini's review (2026-12-01), S-6: a plugin whose component is its
    /// controller (nih-plug, iPlug2) was terminated twice when its device
    /// dropped, once as each, and connected to itself. One object, one
    /// `terminate`, and no connection to itself.
    #[test]
    fn a_single_component_plugin_is_terminated_once_and_never_connected_to_itself() {
        let keyed = ComWrapper::new(Keyed::default());
        let component = keyed
            .to_com_ptr::<IComponent>()
            .expect("the stand-in is a component");
        let controller = component
            .cast::<IEditController>()
            .expect("the stand-in is its own controller");

        connect_component_and_controller(&component, &controller);
        assert_eq!(
            keyed.connected.get(),
            0,
            "the plugin was connected to itself"
        );

        let mut device = a_device_over(&keyed);
        device.controller = Some(controller);
        drop(device);
        assert_eq!(
            keyed.terminated.get(),
            1,
            "one object was terminated more than once"
        );
    }

    /// ⛔ Gemini's review (2026-12-01), S-10: every bus a plugin called main was
    /// switched on, and `process` hands over one buffer per direction, so a second
    /// main bus (or a main one after an auxiliary) was indexed past it on the stack.
    /// Only a main bus at index 0 is switched on.
    #[test]
    fn only_the_first_main_bus_is_switched_on() {
        let keyed = ComWrapper::new(Keyed::default());
        keyed.all_main.set(true);
        let component = keyed
            .to_com_ptr::<IComponent>()
            .expect("the stand-in is a component");
        let layout = read_layout(&component);
        let on = |buses: &[BusInfo]| buses.iter().filter(|bus| bus.active).count();
        assert_eq!(on(&layout.inputs), 1, "{:?}", keyed.said.borrow());
        assert_eq!(on(&layout.outputs), 1, "{:?}", keyed.said.borrow());
        assert!(
            !keyed
                .said
                .borrow()
                .iter()
                .any(|line| line == "audio out 1 on" || line == "audio in 1 on"),
            "a second main bus was switched on: {:?}",
            keyed.said.borrow()
        );
    }

    fn a_device_over(stand_in: &ComWrapper<Keyed>) -> Vst3Device {
        let component = stand_in
            .to_com_ptr::<IComponent>()
            .expect("the stand-in is a component");
        let processor = stand_in.to_com_ptr::<IAudioProcessor>();
        #[cfg(windows)]
        let library = libloading::os::windows::Library::this()
            .expect("this process can name itself")
            .into();
        #[cfg(unix)]
        let library = libloading::os::unix::Library::this().into();
        let layout = read_layout(&component);
        Vst3Device {
            processor,
            controller: None,
            component,
            handler: ComWrapper::new(ComponentHandler::new()),
            _host: ComWrapper::new(HostApplication),
            module: Module {
                factory: None,
                exit: None,
                #[cfg(target_os = "macos")]
                bundle: None,
                library,
            },
            descriptor: DeviceDescriptor {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: "com.example.keyed".to_owned(),
                    name: "Keyed".to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1".to_owned(),
                },
                format: PluginFormat::Vst3,
                path: "Keyed.vst3".to_owned(),
                domain: wavelyne_project::track::Domain::Audio,
                has_editor: false,
                what_it_is: String::new(),
            },
            params: Vec::new(),
            values: HashMap::new(),
            layout,
            activation: None,
            fault: None,
            active: false,
            view: None,
            input_channels: Vec::new(),
            output_channels: Vec::new(),
            input_pointers: Vec::new(),
            output_pointers: Vec::new(),
            key_channels: Vec::new(),
            key_pointers: Vec::new(),
            keyed: false,
            key_refused: None,
            events_in: ComWrapper::new(EventList::new()),
            events_out: ComWrapper::new(EventList::new()),
            changes_in: ComWrapper::new(ParameterChanges::new()),
            changes_out: ComWrapper::new(ParameterChanges::new()),
            pending: PendingParams::with_capacity(crate::device::MAX_BLOCK_EVENTS),
            project_samples: 0,
            offline: false,
            midi_map: vec![None; crate::device::VST3_CONTROLLERS],
            expressions: false,
            note_ids: NoteIds::new(),
        }
    }

    /// ⚠ The device, activated, with what the stand-in said so far forgotten.
    fn running(stand_in: &ComWrapper<Keyed>) -> Vst3Device {
        let mut device = a_device_over(stand_in);
        device
            .activate(Activation {
                sample_rate: 48_000.0,
                max_block_frames: 512,
            })
            .expect("the stand-in activates");
        stand_in.said.borrow_mut().clear();
        device
    }

    /// ⛔ Gemini's review (2026-12-01), S-15: an event's offset went to the plugin as
    /// it came, so one past the block's end was an index past the plugin's buffers.
    /// It is held inside the block, as the CLAP host holds it.
    #[test]
    fn an_event_past_the_block_reaches_the_plugin_inside_it() {
        let keyed = ComWrapper::new(Keyed::default());
        let mut device = running(&keyed);
        let signal = [0.25_f32; 64];
        let mut left = [0.0_f32; 64];
        let mut right = [0.0_f32; 64];
        let mut events_out = crate::device::EventList::new();
        let inputs: [&[f32]; 2] = [&signal, &signal];
        let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
        let late = [Event::NoteOn {
            sample_offset: 1_000,
            channel: 0,
            key: 60,
            velocity: 1.0,
        }];
        let mut block = ProcessBlock {
            frames: 64,
            inputs: &inputs,
            key: &[],
            outputs: &mut outputs,
            events_in: &late,
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };
        device.process(&mut block);
        let offsets: Vec<i32> = device
            .events_in
            .events()
            .iter()
            .map(|event| event.sampleOffset)
            .collect();
        assert_eq!(
            offsets,
            vec![63],
            "an offset past the block reached the plugin"
        );
    }

    /// One block through `device`, with a key routed or none.
    fn a_block(device: &mut Vst3Device, keyed: bool) {
        let signal = [0.25_f32; 64];
        let key = [0.5_f32; 64];
        let mut left = [0.0_f32; 64];
        let mut right = [0.0_f32; 64];
        let mut events_out = crate::device::EventList::new();
        let inputs: [&[f32]; 2] = [&signal, &signal];
        let keys: [&[f32]; 2] = [&key, &key];
        let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
        let mut block = ProcessBlock {
            frames: 64,
            inputs: &inputs,
            key: if keyed { &keys } else { &[] },
            outputs: &mut outputs,
            events_in: &[],
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };
        device.process(&mut block);
    }

    /// ⛔⛔ **A NOTE'S OWN EXPRESSION REACHES A VST 3 PER NOTE, OR NOT AT ALL** — TASK-618,
    /// through the device's own `process`. A plugin that takes note expression: its notes
    /// carry ids, its pressure is poly pressure, its timbre, tuning and pan note expression
    /// values on that id. One that does not: notes as they always were (no id), pressure
    /// still as poly pressure (any VST 3 may read it), the other three left out.
    #[test]
    fn a_notes_own_expression_reaches_a_vst3_per_note() {
        use crate::device::{Event, NoteExpressionKind};
        use vst3::Steinberg::Vst::Event_::EventTypes_ as Types;
        let events = [
            Event::NoteOn {
                sample_offset: 0,
                channel: 0,
                key: 61,
                velocity: 0.8,
            },
            Event::NoteExpression {
                sample_offset: 4,
                channel: 0,
                key: 61,
                kind: NoteExpressionKind::Pressure,
                value: 0.75,
            },
            Event::NoteExpression {
                sample_offset: 5,
                channel: 0,
                key: 61,
                kind: NoteExpressionKind::Brightness,
                value: 0.25,
            },
            Event::NoteExpression {
                sample_offset: 6,
                channel: 0,
                key: 61,
                kind: NoteExpressionKind::Tuning,
                value: 12.0,
            },
            Event::NoteExpression {
                sample_offset: 7,
                channel: 0,
                key: 61,
                kind: NoteExpressionKind::Pan,
                value: 0.9,
            },
        ];
        let heard = |expressions: bool| {
            let stand_in = ComWrapper::new(Keyed::default());
            let mut device = running(&stand_in);
            device.expressions = expressions;
            let signal = [0.25_f32; 64];
            let mut left = [0.0_f32; 64];
            let mut right = [0.0_f32; 64];
            let mut events_out = crate::device::EventList::new();
            let inputs: [&[f32]; 2] = [&signal, &signal];
            let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
            let mut block = ProcessBlock {
                frames: 64,
                inputs: &inputs,
                key: &[],
                outputs: &mut outputs,
                events_in: &events,
                events_out: &mut events_out,
                transport: crate::device::TransportInfo::default(),
            };
            device.process(&mut block);
            let list = device.events_in.events().clone();
            list.iter()
                .map(|event| {
                    // SAFETY: each member read is the one its `type` names.
                    unsafe {
                        if event.r#type == as_uint16(Types::kNoteOnEvent) {
                            (
                                "on",
                                event.sampleOffset,
                                event.__field0.noteOn.noteId,
                                0,
                                0.0,
                            )
                        } else if event.r#type == as_uint16(Types::kPolyPressureEvent) {
                            let pressure = event.__field0.polyPressure;
                            assert_eq!(pressure.pitch, 61);
                            (
                                "pressure",
                                event.sampleOffset,
                                pressure.noteId,
                                0,
                                f64::from(pressure.pressure),
                            )
                        } else if event.r#type == as_uint16(Types::kNoteExpressionValueEvent) {
                            let value = event.__field0.noteExpressionValue;
                            (
                                "expression",
                                event.sampleOffset,
                                value.noteId,
                                value.typeId,
                                value.value,
                            )
                        } else {
                            ("other", event.sampleOffset, 0, 0, 0.0)
                        }
                    }
                })
                .collect::<Vec<_>>()
        };
        use vst3::Steinberg::Vst::NoteExpressionTypeIDs_ as Ids;
        // ⚠ The first strike a fresh device makes — see `NoteIds`.
        let id = 0;
        assert_eq!(
            heard(true),
            vec![
                ("on", 0, id, 0, 0.0),
                ("pressure", 4, id, 0, 0.75),
                ("expression", 5, id, Ids::kBrightnessTypeID, 0.25),
                ("expression", 6, id, Ids::kTuningTypeID, 0.5 + 12.0 / 240.0),
                ("expression", 7, id, Ids::kPanTypeID, 0.9_f64),
            ],
            "⛔ a plugin that takes note expression did not hear each on its note"
        );
        assert_eq!(
            heard(false),
            vec![("on", 0, -1, 0, 0.0), ("pressure", 4, -1, 0, 0.75)],
            "⛔ a plugin that takes no note expression heard what it cannot take"
        );
        let mut ids = NoteIds::new();
        for (channel, key) in [(0, 61), (1, 61), (0, 62)] {
            ids.strike(true, channel, key);
        }
        assert_ne!(
            ids.of(true, 0, 61),
            ids.of(true, 1, 61),
            "two channels' keys share an id"
        );
        assert_ne!(ids.of(true, 0, 61), ids.of(true, 0, 62));
    }

    /// ⛔ **A note's id wraps to 0, never into `-1`, VST 3's "no id"** — TASK-618, and a
    /// plugin without note expression counts nothing and hears no id, as it always did.
    #[test]
    fn a_note_id_wraps_to_zero_never_to_no_id() {
        let mut ids = NoteIds::new();
        ids.next = int32::MAX;
        assert_eq!(ids.strike(true, 0, 60), int32::MAX);
        assert_eq!(
            ids.strike(true, 0, 61),
            0,
            "⛔ the count ran past the largest id into the negatives"
        );
        assert_eq!(ids.of(true, 0, 60), int32::MAX, "a strike's id was lost");
        assert_eq!(ids.of(true, 0, 62), -1, "a key never struck has an id");
        assert_eq!(ids.strike(false, 0, 62), -1);
        assert_eq!(ids.of(false, 0, 61), -1);
        assert_eq!(
            ids.next, 1,
            "a plugin without note expression counted a strike"
        );
    }

    /// ⚠ One block of `events` through `device`, and the id each note event went out with.
    fn ids_heard(
        device: &mut Vst3Device,
        events: &[crate::device::Event],
    ) -> Vec<(&'static str, int32)> {
        use vst3::Steinberg::Vst::Event_::EventTypes_ as Types;
        let signal = [0.25_f32; 64];
        let mut left = [0.0_f32; 64];
        let mut right = [0.0_f32; 64];
        let mut events_out = crate::device::EventList::new();
        let inputs: [&[f32]; 2] = [&signal, &signal];
        let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
        let mut block = ProcessBlock {
            frames: 64,
            inputs: &inputs,
            key: &[],
            outputs: &mut outputs,
            events_in: events,
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };
        device.process(&mut block);
        let list = device.events_in.events().clone();
        list.iter()
            .map(|event| {
                // SAFETY: each member read is the one its `type` names.
                unsafe {
                    if event.r#type == as_uint16(Types::kNoteOnEvent) {
                        ("on", event.__field0.noteOn.noteId)
                    } else if event.r#type == as_uint16(Types::kNoteOffEvent) {
                        ("off", event.__field0.noteOff.noteId)
                    } else if event.r#type == as_uint16(Types::kPolyPressureEvent) {
                        ("pressure", event.__field0.polyPressure.noteId)
                    } else if event.r#type == as_uint16(Types::kNoteExpressionValueEvent) {
                        ("expression", event.__field0.noteExpressionValue.noteId)
                    } else {
                        ("other", 0)
                    }
                }
            })
            .collect()
    }

    /// ⛔⛔ **A KEY STRUCK AGAIN IN ITS OWN RELEASE IS A NEW NOTE, WITH AN ID OF ITS OWN** —
    /// TASK-618. ▶ The id was the key's (`channel·128 + key`), so C4 struck while the last C4
    /// still rang out in its release went out with the releasing note's id: a plugin that keys
    /// its voices by id bent, panned and brightened the releasing voice too, or matched the
    /// expression to the wrong one. Across blocks, through the device's own `process`: each
    /// strike an id of its own, each note-off its own strike's, an expression the sounding one's.
    #[test]
    fn a_key_struck_again_in_its_release_is_a_new_note_to_a_vst3() {
        use crate::device::{Event, NoteExpressionKind};
        let stand_in = ComWrapper::new(Keyed::default());
        let mut device = running(&stand_in);
        device.expressions = true;
        let on = |sample_offset| Event::NoteOn {
            sample_offset,
            channel: 0,
            key: 60,
            velocity: 0.8,
        };
        let off = |sample_offset| Event::NoteOff {
            sample_offset,
            channel: 0,
            key: 60,
            velocity: 0.0,
        };
        let first = ids_heard(&mut device, &[on(0), off(10)]);
        let struck = first[0].1;
        assert!(struck >= 0, "⛔ a note-on went out with no id: {struck}");
        assert_eq!(
            first,
            vec![("on", struck), ("off", struck)],
            "⛔ a note-off did not carry its own strike's id"
        );
        let second = ids_heard(&mut device, &[on(0)]);
        let again = second[0].1;
        assert!(again >= 0, "⛔ a note-on went out with no id: {again}");
        assert_eq!(second, vec![("on", again)]);
        assert_ne!(
            struck, again,
            "⛔ C4 struck again in its release went out with the releasing note's id"
        );
        let then = ids_heard(
            &mut device,
            &[
                Event::NoteExpression {
                    sample_offset: 5,
                    channel: 0,
                    key: 60,
                    kind: NoteExpressionKind::Tuning,
                    value: 1.0,
                },
                off(20),
            ],
        );
        assert_eq!(
            then,
            vec![("expression", again), ("off", again)],
            "⛔ the expression or the release did not reach the note sounding"
        );
    }

    /// ⛔⛔ **THE TRACK'S WHEELS REACH A VST 3 AS THE PARAMETERS ITS
    /// `IMidiMapping` NAMES** — TASK-381. Through the device's own `process`:
    /// the mod wheel to what CC 1 maps to, channel pressure to `kAfterTouch`'s
    /// and the pitch wheel to `kPitchBend`'s (full down is 0.0), at their
    /// offsets — and a controller the plugin maps to nothing reaches nothing.
    /// ▶ They were dropped here, every one, before it.
    #[test]
    fn the_wheels_reach_a_vst3_through_its_midi_mapping() {
        use crate::device::{Event, VST3_AFTERTOUCH, VST3_PITCH_BEND};
        let stand_in = ComWrapper::new(Keyed::default());
        let mut device = running(&stand_in);
        device.midi_map[1] = Some(42);
        device.midi_map[usize::from(VST3_AFTERTOUCH)] = Some(43);
        device.midi_map[usize::from(VST3_PITCH_BEND)] = Some(44);
        let events = [
            Event::Controller {
                sample_offset: 0,
                channel: 0,
                controller: 1,
                value: 1.0,
            },
            Event::PitchBend {
                sample_offset: 4,
                channel: 0,
                value: -1.0,
            },
            Event::ChannelPressure {
                sample_offset: 8,
                channel: 0,
                value: 0.5,
            },
            Event::Controller {
                sample_offset: 9,
                channel: 0,
                controller: 74,
                value: 0.3,
            },
        ];
        let signal = [0.25_f32; 64];
        let mut left = [0.0_f32; 64];
        let mut right = [0.0_f32; 64];
        let mut events_out = crate::device::EventList::new();
        let inputs: [&[f32]; 2] = [&signal, &signal];
        let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
        let mut block = ProcessBlock {
            frames: 64,
            inputs: &inputs,
            key: &[],
            outputs: &mut outputs,
            events_in: &events,
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };
        device.process(&mut block);
        let mut heard = device.changes_in.collect();
        heard.sort_by_key(|(id, _)| *id);
        assert_eq!(
            heard,
            vec![(42, 1.0), (43, 0.5), (44, 0.0)],
            "⛔ the mod wheel, the pressure and the bend did not reach the parameters \
             the plugin maps them to"
        );
    }

    /// ⛔⛔ **`process` SWITCHES THE SIDE CHAIN FOR A ROUTED KEY, BETWEEN TWO
    /// BLOCKS, AND HANDS IT OVER** — B-6, the wiring. ▶ Every other gate drove
    /// `switch_key_bus` by hand, and stayed green with `process` never calling
    /// it.
    #[test]
    fn process_switches_the_side_chain_for_a_routed_key_and_hands_it_over() {
        let stand_in = ComWrapper::new(Keyed::default());
        let mut device = running(&stand_in);
        a_block(&mut device, false);
        a_block(&mut device, true);
        a_block(&mut device, true);
        a_block(&mut device, false);
        assert_eq!(
            *stand_in.said.borrow(),
            [
                "process 1 in",
                "processing off",
                "active off",
                "audio in 1 on",
                "active on",
                "processing on",
                "process 2 in",
                "process 2 in",
                "processing off",
                "active off",
                "audio in 1 off",
                "active on",
                "processing on",
                "process 1 in",
            ],
            "⛔ a routed key did not switch the side chain on — stopped, switched, started \
             again, between two blocks — and the plugin was not handed it as its second bus"
        );
    }

    /// ⛔⛔ **A RESTART KEEPS A ROUTED SIDE CHAIN ON.** ▶ A restart reads the
    /// layout again, which switches every auxiliary bus off; `activate` puts
    /// the side chain back as the key left it, or the plugin is handed a
    /// second bus it was just told is off.
    #[test]
    fn a_restart_keeps_a_routed_side_chain_switched_on() {
        let stand_in = ComWrapper::new(Keyed::default());
        let mut device = running(&stand_in);
        a_block(&mut device, true);
        // SAFETY: a plain object this test owns — what a plugin does when its
        // latency changes.
        unsafe {
            device
                .handler
                .restartComponent(vst3::Steinberg::Vst::RestartFlags_::kLatencyChanged);
        }
        stand_in.said.borrow_mut().clear();
        a_block(&mut device, true);
        let said = stand_in.said.borrow().clone();
        assert_eq!(
            said.iter()
                .rev()
                .find(|line| line.starts_with("audio in 1"))
                .map(String::as_str),
            Some("audio in 1 on"),
            "⛔ the restart left the side chain off under a routed key: {said:?}"
        );
        assert_eq!(said.last().map(String::as_str), Some("process 2 in"));
        assert!(device.layout.inputs[1].active, "the layout says it is off");
    }

    /// ⛔⛔ **A SIDE CHAIN THE PLUGIN WILL NOT SWITCH ON IS NOT DESCRIBED AS
    /// ON** — and is not asked again every block. ▶ `activateBus`'s answer was
    /// ignored, so a refused bus was handed to the plugin as its second one.
    #[test]
    fn a_side_chain_the_plugin_refuses_is_not_described_as_on() {
        let stand_in = ComWrapper::new(Keyed::default());
        stand_in.refuse_bus.set(true);
        let mut device = running(&stand_in);
        a_block(&mut device, true);
        a_block(&mut device, true);
        let said = stand_in.said.borrow().clone();
        assert_eq!(
            said.iter().filter(|line| *line == "process 1 in").count(),
            2,
            "⛔ a side chain the plugin refused was handed to it as a second bus: {said:?}"
        );
        assert_eq!(
            said.iter().filter(|line| *line == "active off").count(),
            1,
            "the refused switch was tried again on every block, a reconfiguration each: {said:?}"
        );
        assert!(!device.layout.inputs[1].active, "the layout says it is on");
        assert!(
            device.fault().is_none(),
            "a refused bus is not a dead plugin"
        );
    }

    /// ⛔ **A plugin that will not start again after the switch is faulted**,
    /// and inactive — never processed while it is stopped. ⚠ The sandbox's
    /// loop reports it (`wavelyne-hostproc`'s own gate).
    #[test]
    fn a_plugin_that_will_not_start_again_after_the_switch_is_faulted() {
        let stand_in = ComWrapper::new(Keyed::default());
        let mut device = running(&stand_in);
        stand_in.refuse_restart.set(true);
        a_block(&mut device, true);
        assert!(
            device.fault().is_some(),
            "the plugin that stopped is not faulted"
        );
        assert!(!device.is_active());
        assert!(
            !stand_in
                .said
                .borrow()
                .iter()
                .any(|line| line.starts_with("process ")),
            "a stopped plugin was asked to process"
        );
    }
}
