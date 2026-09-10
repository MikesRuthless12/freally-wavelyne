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

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use vst3::Steinberg::Vst::{
    BusDirections_, IAudioProcessor, IAudioProcessorTrait, IComponent, IComponentHandler,
    IComponentHandlerTrait, IComponentTrait, IConnectionPoint, IConnectionPointTrait,
    IEditController, IEditControllerTrait, IEventList, IEventListTrait, IHostApplication,
    IHostApplicationTrait, IParamValueQueue, IParamValueQueueTrait, IParameterChanges,
    IParameterChangesTrait, MediaTypes_, ParamID, ParamValue, ParameterInfo, ParameterInfo_,
    ProcessContext, ProcessContext_, ProcessData, ProcessModes_, ProcessSetup, String128,
    SymbolicSampleSizes_, ViewType,
};
use vst3::Steinberg::{
    char16, char8, int32, int64, kInvalidArgument, kPlatformTypeHWND, kPlatformTypeNSView,
    kPlatformTypeX11EmbedWindowID, kResultFalse, kResultOk, tresult, uint32, IBStream,
    IBStreamTrait, IBStream_, IPlugView, IPlugViewTrait, IPluginBaseTrait, IPluginFactory,
    IPluginFactoryTrait, PClassInfo, PClassInfo2, TUID,
};
use vst3::{Class, ComPtr, ComWrapper, Interface};

use crate::device::{
    Activation, BusInfo, BusKind, BusLayout, Device, DeviceDescriptor, DeviceError, Event,
    ParamFlags, ParamId, ParamInfo, PluginFormat, ProcessBlock, MAX_BUS_CHANNELS, MAX_STATE_BYTES,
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
    /// Every `performEdit` since the last drain, newest last.
    ///
    /// ⚠ `RefCell` because COM hands `&self` and the plugin calls this from its
    /// own message loop — which, inside a sandbox, is this process's main
    /// thread and the same one that drains it.
    edits: RefCell<Vec<(ParamID, ParamValue)>>,
    /// ⛔ Set when the plugin asks to be restarted — a preset that changed the
    /// parameter list, or a latency change.
    restart: RefCell<i32>,
}

impl ComponentHandler {
    /// A handler with nothing recorded yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            edits: RefCell::new(Vec::new()),
            restart: RefCell::new(0),
        }
    }

    /// Take every edit the plugin's own window has made.
    #[must_use]
    pub fn drain(&self) -> Vec<(ParamID, ParamValue)> {
        std::mem::take(&mut self.edits.borrow_mut())
    }

    /// Take and clear the restart flags the plugin has asked for.
    #[must_use]
    pub fn take_restart(&self) -> i32 {
        std::mem::take(&mut self.restart.borrow_mut())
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
        let mut edits = self.edits.borrow_mut();
        // ⛔ Bounded. A plugin sweeping a knob between two drains must not be
        // able to grow this without limit.
        if edits.len() < crate::device::MAX_BLOCK_EVENTS {
            edits.push((id, value_normalized));
        }
        kResultOk
    }

    unsafe fn endEdit(&self, _id: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        *self.restart.borrow_mut() |= flags;
        kResultOk
    }
}

/// `IBStream` over a `Vec<u8>` — how state crosses in both directions.
struct MemoryStream {
    bytes: RefCell<Vec<u8>>,
    cursor: RefCell<usize>,
}

impl MemoryStream {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes: RefCell::new(bytes),
            cursor: RefCell::new(0),
        }
    }

    fn take(&self) -> Vec<u8> {
        self.bytes.borrow().clone()
    }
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
        let bytes = self.bytes.borrow();
        let mut cursor = self.cursor.borrow_mut();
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
        let mut bytes = self.bytes.borrow_mut();
        let mut cursor = self.cursor.borrow_mut();
        // ⛔ **Bounded before it is allocated for.** A plugin's `getState` is
        // somebody else's code writing into a host's buffer, and § 2.7 does not
        // stop applying because the bytes came from a plugin rather than a file.
        if cursor.saturating_add(wanted) > MAX_STATE_BYTES {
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
        let length = self.bytes.borrow().len() as i64;
        let mut cursor = self.cursor.borrow_mut();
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
        unsafe { *pos = *self.cursor.borrow() as i64 };
        kResultOk
    }
}

/// One parameter's points inside one block.
struct ParameterQueue {
    id: ParamID,
    points: RefCell<Vec<(int32, ParamValue)>>,
}

impl Class for ParameterQueue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for ParameterQueue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id
    }

    unsafe fn getPointCount(&self) -> int32 {
        i32::try_from(self.points.borrow().len()).unwrap_or(i32::MAX)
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
        let points = self.points.borrow();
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
        let mut points = self.points.borrow_mut();
        if points.len() >= crate::device::MAX_BLOCK_EVENTS {
            return kResultFalse;
        }
        points.push((sample_offset, value));
        if !index.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *index = i32::try_from(points.len() - 1).unwrap_or(0) };
        }
        kResultOk
    }
}

/// `IParameterChanges` — the whole block's automation.
struct ParameterChanges {
    /// ⛔ **The queues, and owning them is what keeps them alive.**
    ///
    /// ⚠ A `ComPtr` from `to_com_ptr` holds a reference count of its own, so
    /// this vector *is* the ownership — keeping the `ComWrapper`s beside it as
    /// well was belt over braces, and a second list to keep in step is a second
    /// list to get wrong.
    queues: RefCell<Vec<ComPtr<IParamValueQueue>>>,
}

impl ParameterChanges {
    fn new() -> Self {
        Self {
            queues: RefCell::new(Vec::new()),
        }
    }

    /// Add one point, making the parameter's queue if it is the first.
    fn push(&self, id: ParamID, sample_offset: int32, value: ParamValue) {
        {
            let queues = self.queues.borrow();
            for queue in queues.iter() {
                // SAFETY: a live `ComPtr` to an object this host made.
                if unsafe { queue.getParameterId() } == id {
                    // SAFETY: as above.
                    unsafe { queue.addPoint(sample_offset, value, std::ptr::null_mut()) };
                    return;
                }
            }
        }
        let wrapper = ComWrapper::new(ParameterQueue {
            id,
            points: RefCell::new(vec![(sample_offset, value)]),
        });
        if let Some(pointer) = wrapper.to_com_ptr::<IParamValueQueue>() {
            self.queues.borrow_mut().push(pointer);
        }
    }

    /// Forget everything, so the object can carry the next block.
    fn clear(&self) {
        self.queues.borrow_mut().clear();
    }

    /// Every point the plugin wrote, as `(id, value)` pairs.
    fn collect(&self) -> Vec<(ParamID, ParamValue)> {
        let mut out = Vec::new();
        for queue in self.queues.borrow().iter() {
            // SAFETY: a live `ComPtr` to an object this host made.
            let id = unsafe { queue.getParameterId() };
            // SAFETY: as above.
            let count = unsafe { queue.getPointCount() };
            if count > 0 {
                let mut offset = 0_i32;
                let mut value = 0.0_f64;
                // SAFETY: as above; both out-parameters are real locals.
                if unsafe { queue.getPoint(count - 1, &mut offset, &mut value) } == kResultOk {
                    out.push((id, value));
                }
            }
        }
        out
    }
}

impl Class for ParameterChanges {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for ParameterChanges {
    unsafe fn getParameterCount(&self) -> int32 {
        i32::try_from(self.queues.borrow().len()).unwrap_or(i32::MAX)
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        if index < 0 {
            return std::ptr::null_mut();
        }
        self.queues
            .borrow()
            .get(index as usize)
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
        {
            let queues = self.queues.borrow();
            for (position, queue) in queues.iter().enumerate() {
                // SAFETY: a live `ComPtr` to an object this host made.
                if unsafe { queue.getParameterId() } == id {
                    if !index.is_null() {
                        // SAFETY: the caller's out-parameter.
                        unsafe { *index = i32::try_from(position).unwrap_or(0) };
                    }
                    return queue.as_ptr();
                }
            }
        }
        let wrapper = ComWrapper::new(ParameterQueue {
            id,
            points: RefCell::new(Vec::new()),
        });
        let Some(pointer) = wrapper.to_com_ptr::<IParamValueQueue>() else {
            return std::ptr::null_mut();
        };
        let raw = pointer.as_ptr();
        self.queues.borrow_mut().push(pointer);
        if !index.is_null() {
            // SAFETY: the caller's out-parameter.
            unsafe { *index = i32::try_from(self.queues.borrow().len() - 1).unwrap_or(0) };
        }
        raw
    }
}

/// `IEventList` — notes, in either direction.
struct EventList {
    events: RefCell<Vec<vst3::Steinberg::Vst::Event>>,
}

impl EventList {
    fn new() -> Self {
        Self {
            events: RefCell::new(Vec::new()),
        }
    }
}

impl Class for EventList {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for EventList {
    unsafe fn getEventCount(&self) -> int32 {
        i32::try_from(self.events.borrow().len()).unwrap_or(i32::MAX)
    }

    unsafe fn getEvent(&self, index: int32, e: *mut vst3::Steinberg::Vst::Event) -> tresult {
        if index < 0 || e.is_null() {
            return kInvalidArgument;
        }
        let events = self.events.borrow();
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
        let mut events = self.events.borrow_mut();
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
            match Self::open_binary(&candidate) {
                Ok(module) => return Ok(module),
                Err(reason) => last = reason,
            }
        }
        Err(DeviceError::NotLoadable {
            path: display,
            reason: last,
        })
    }

    fn open_binary(binary: &Path) -> Result<Self, String> {
        // SAFETY: loading a shared library runs its initialiser. Nothing can
        // make that sound, which is why it happens inside a sandbox process.
        let library = unsafe { libloading::Library::new(binary) }.map_err(|e| e.to_string())?;
        let (entry_name, exit_name) = entry_symbols();

        // SAFETY: the symbol's type is the one the VST 3 module contract
        // specifies for this platform's entry point.
        let entry: libloading::Symbol<'_, unsafe extern "C" fn(*mut c_void) -> bool> =
            unsafe { library.get(entry_name) }.map_err(|e| e.to_string())?;
        // SAFETY: as above, and the argument is the module handle, which every
        // platform but macOS ignores and macOS accepts as null.
        if !unsafe { entry(std::ptr::null_mut()) } {
            return Err("the module's entry point refused to initialise".to_owned());
        }

        // SAFETY: the VST 3 module contract's factory getter.
        let get_factory: libloading::Symbol<'_, unsafe extern "C" fn() -> *mut IPluginFactory> =
            unsafe { library.get(b"GetPluginFactory\0") }.map_err(|e| e.to_string())?;
        // SAFETY: as above.
        let raw = unsafe { get_factory() };
        // SAFETY: the factory the module just returned, owned by this host from
        // here on. `ComPtr::from_raw` takes that ownership.
        let factory = unsafe { ComPtr::from_raw(raw) }
            .ok_or_else(|| "the module returned no plugin factory".to_owned())?;

        // SAFETY: the module's exit point, kept so it can be called at drop.
        // ⚠ Transmuting the lifetime to `'static` is sound only because
        // `library` is dropped *after* `exit` — see the field order.
        let exit: Option<libloading::Symbol<'static, unsafe extern "C" fn() -> bool>> = unsafe {
            library
                .get::<unsafe extern "C" fn() -> bool>(exit_name)
                .ok()
                .map(|symbol| std::mem::transmute(symbol))
        };

        Ok(Self {
            factory: Some(factory),
            exit,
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
    events_in: ComWrapper<EventList>,
    events_out: ComWrapper<EventList>,
    changes_in: ComWrapper<ParameterChanges>,
    changes_out: ComWrapper<ParameterChanges>,
    project_samples: i64,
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
            events_in: ComWrapper::new(EventList::new()),
            events_out: ComWrapper::new(EventList::new()),
            changes_in: ComWrapper::new(ParameterChanges::new()),
            changes_out: ComWrapper::new(ParameterChanges::new()),
            project_samples: 0,
        })
    }

    /// ⛔ **Take every knob the plugin's own window has turned.**
    ///
    /// ⚠ Drained by the sandbox between blocks. Without this the producer moves
    /// a knob in the plugin's editor, hears it, saves, reopens and finds it back
    /// where it was.
    pub fn drain_editor_edits(&mut self) -> Vec<(ParamId, f64)> {
        let edits = self.handler.drain();
        for (id, value) in &edits {
            self.values.insert(ParamId(*id), *value);
        }
        edits
            .into_iter()
            .map(|(id, value)| (ParamId(id), value))
            .collect()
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
            "⛔ the view is attached, and NOTHING PUMPS ITS MESSAGES — this process              has no Windows message loop, only the stdio loop in `run()`"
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
            // ⚠ Side-chains and multiple outputs are a real feature and they
            // are not built: they need a render plan that can route a second
            // bus, which is a graph change rather than a host one. The
            // auxiliary buses are still *described* — the rack can show them —
            // and `active` says truthfully that they are off.
            let is_main = info.busType == as_int32(vst3::Steinberg::Vst::BusTypes_::kMain);
            // SAFETY: a live component.
            unsafe {
                component.activateBus(
                    as_int32(MediaTypes_::kAudio),
                    direction,
                    index,
                    u8::from(is_main),
                );
            }
            let bus = BusInfo {
                name: string128_to_string(&info.name),
                channels: u16::try_from(info.channelCount)
                    .unwrap_or(MAX_BUS_CHANNELS)
                    .min(MAX_BUS_CHANNELS),
                kind: if is_main { BusKind::Main } else { BusKind::Aux },
                // ⚠ **What is true, not what was asked for.** An auxiliary bus
                // is described and switched off — see the note above.
                active: is_main,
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
            processMode: as_int32(ProcessModes_::kRealtime),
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
            // ⛔ The controller as well as the processor. The editor draws from
            // the controller; skipping this is a knob that does not move when
            // the host sets it.
            // SAFETY: a live controller.
            unsafe { controller.setParamNormalized(id.0, clamped) };
        }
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
        Ok(())
    }

    fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
        let stream = ComWrapper::new(MemoryStream::new(Vec::new()));
        let pointer = stream
            .to_com_ptr::<IBStream>()
            .ok_or_else(|| DeviceError::Crashed("no state stream".to_owned()))?;
        // SAFETY: a live component and a stream this host owns for the call.
        if unsafe { self.component.getState(pointer.as_ptr()) } != kResultOk {
            return Err(DeviceError::Crashed(
                "the plugin refused to write its state".to_owned(),
            ));
        }
        // ⚠ Read through the wrapper's own data — `ComWrapper` derefs to it.
        // `IBStream` has no "give me everything" call and this host owns the
        // object, so going round the interface here is the honest route.
        let saved = stream.take();
        if saved.len() > MAX_STATE_BYTES {
            return Err(DeviceError::StateTooLarge { got: saved.len() });
        }
        Ok(saved)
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

        for (index, channel) in self.input_channels.iter_mut().enumerate() {
            let copied = match block.inputs.get(index) {
                Some(source) => {
                    let end = frames.min(source.len()).min(channel.len());
                    channel[..end].copy_from_slice(&source[..end]);
                    end
                }
                None => 0,
            };
            let end = frames.min(channel.len());
            channel[copied..end].fill(0.0);
        }

        // Events and automation in.
        self.events_in.events.borrow_mut().clear();
        self.events_out.events.borrow_mut().clear();
        self.changes_in.clear();
        self.changes_out.clear();
        for event in block.events_in {
            let offset = i32::try_from(event.sample_offset()).unwrap_or(0);
            match *event {
                Event::NoteOn {
                    channel,
                    key,
                    velocity,
                    ..
                } => push_note(&self.events_in, offset, channel, key, velocity, true),
                Event::NoteOff {
                    channel,
                    key,
                    velocity,
                    ..
                } => push_note(&self.events_in, offset, channel, key, velocity, false),
                // ⚠ VST 3 has no choke. A note-off at zero velocity is the
                // closest honest translation, and it is what every host does.
                Event::NoteChoke { channel, key, .. } => {
                    push_note(&self.events_in, offset, channel, key, 0.0, false);
                }
                Event::ParamValue { id, normalized, .. } => {
                    self.changes_in
                        .push(id.0, offset, normalized.clamp(0.0, 1.0));
                }
                // ⚠ Controllers and pitch bend reach a VST 3 plugin as
                // parameters through `IMidiMapping`, not as events. That
                // mapping is a whole extension and it is not built here; the
                // events are dropped rather than being turned into something
                // they are not.
                Event::Controller { .. } | Event::PitchBend { .. } => {}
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

        let mut input_pointers: Vec<*mut f32> = self
            .input_channels
            .iter_mut()
            .map(|channel| channel.as_mut_ptr())
            .collect();
        let mut output_pointers: Vec<*mut f32> = self
            .output_channels
            .iter_mut()
            .map(|channel| channel.as_mut_ptr())
            .collect();

        let mut input_bus = vst3::Steinberg::Vst::AudioBusBuffers {
            numChannels: i32::try_from(input_pointers.len()).unwrap_or(0),
            silenceFlags: 0,
            __field0: vst3::Steinberg::Vst::AudioBusBuffers__type0 {
                channelBuffers32: input_pointers.as_mut_ptr(),
            },
        };
        let mut output_bus = vst3::Steinberg::Vst::AudioBusBuffers {
            numChannels: i32::try_from(output_pointers.len()).unwrap_or(0),
            silenceFlags: 0,
            __field0: vst3::Steinberg::Vst::AudioBusBuffers__type0 {
                channelBuffers32: output_pointers.as_mut_ptr(),
            },
        };

        let events_in = self.events_in.to_com_ptr::<IEventList>();
        let events_out = self.events_out.to_com_ptr::<IEventList>();
        let changes_in = self.changes_in.to_com_ptr::<IParameterChanges>();
        let changes_out = self.changes_out.to_com_ptr::<IParameterChanges>();

        let mut data = ProcessData {
            processMode: as_int32(ProcessModes_::kRealtime),
            symbolicSampleSize: as_int32(SymbolicSampleSizes_::kSample32),
            numSamples: i32::try_from(frames).unwrap_or(0),
            numInputs: i32::from(!self.input_channels.is_empty()),
            numOutputs: i32::from(!self.output_channels.is_empty()),
            inputs: &mut input_bus,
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
            let end = frames.min(target.len());
            match self.output_channels.get(index) {
                Some(source) => {
                    let copied = end.min(source.len());
                    target[..copied].copy_from_slice(&source[..copied]);
                    target[copied..end].fill(0.0);
                }
                None => target[..end].fill(0.0),
            }
        }

        // ⛔⛔ **THE PLUGIN'S OWN NOTES, DRAINED** — TASK-088A. ⚠ The
        // translation is [`note_event_from`] so it can be driven by a test:
        // this loop needs a live plugin to run at all, and *"correct mechanism,
        // nothing calling it"* is this project's signature defect.
        for event in self.events_out.events.borrow().iter() {
            if let Some(translated) = note_event_from(event) {
                block.events_out.push(translated);
            }
        }

        // ⛔ Automation the plugin wrote back — a step sequencer moving its own
        // knobs, an envelope follower. Without this the host's copy drifts from
        // what the plugin is really doing and the next save records the drift.
        for (id, value) in self.changes_out.collect() {
            self.values.insert(ParamId(id), value);
        }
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
            // SAFETY: a live controller being taken down.
            unsafe {
                controller.setComponentHandler(std::ptr::null_mut());
                controller.terminate();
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
                noteId: -1,
            },
        },
    };
    if !on {
        event.__field0 = vst3::Steinberg::Vst::Event__type0 {
            noteOff: vst3::Steinberg::Vst::NoteOffEvent {
                channel: i16::from(channel),
                pitch: i16::from(key),
                velocity: velocity as f32,
                noteId: -1,
                tuning: 0.0,
            },
        };
    }
    let mut events = list.events.borrow_mut();
    if events.len() < crate::device::MAX_BLOCK_EVENTS {
        events.push(event);
    }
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

    #[test]
    fn parameter_changes_group_points_by_parameter() {
        let changes = ParameterChanges::new();
        changes.push(1, 0, 0.1);
        changes.push(2, 0, 0.9);
        changes.push(1, 64, 0.5);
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
}
