//! ⛔⛔ **WHERE A HOSTED PLUGIN BECOMES A DEVICE IN THE RENDER GRAPH.**
//!
//! ▶ **This module is the missing caller.** For the whole of Phase 6 and Phase 7
//! a VST 3 or a CLAP would scan, load, activate, report its latency and open its
//! own editor — and **never once process a block of audio**. `DeviceRack` held
//! `Vec<Box<dyn StockDevice>>`, `GraphBuilder` could only call
//! `wavelyne_dsp::registry::build`, `wavelyne_app::mixer` hit `let DeviceKind::Stock
//! { .. } else { continue }` and dropped every hosted device on the floor. Every
//! piece was correct. Nothing joined them, and what the producer heard was the
//! track without their plugin on it.
//!
//! ⚠ **The eighth time this project has found that exact shape** — see
//! `wavelyne_host::sandbox`'s header, `graph::add_stock_device`'s note about the
//! door, and `one_door_to_a_plugin.rs`.
//!
//! # Why the join lives HERE and cannot live in either crate
//!
//! ⛔ **`wavelyne-audio` must not depend on `wavelyne-host`.**
//! `src-tauri/tests/the_app_cannot_load_a_plugin.rs` reasons about what the
//! shipped binary can reach: the plugin *loaders* sit behind `wavelyne-host`'s
//! `hosting` feature, which only `wavelyne-hostproc` turns on, so the application a
//! producer runs cannot open somebody else's shared library. Widening
//! `wavelyne-audio`'s dependency list to make this convenient would make that
//! argument stop being true.
//!
//! ▶ So the engine declares a *shape* — [`wavelyne_audio::rack::ForeignDevice`] —
//! and this binary, which already depends on both, is what supplies one. The
//! engine still cannot open a shared library, and now it can run what something
//! else opened.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use wavelyne_audio::graph::{CHANNELS, MAX_BLOCK_FRAMES};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_host::device::{Event, EventList, ProcessBlock, TransportInfo};
use wavelyne_host::sandbox::{Sandbox, SandboxState, SandboxVoice, VoiceCell};
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::track::DeviceKind;

/// ⛔⛔ **A PLUGIN'S STATE, AND THE PLUGIN IT WAS TAKEN FROM** — F3-3, the M3
/// review's third round (2026-10-31).
///
/// ▶ Every route a captured state took — the Save's capture, a release's
/// [`Parked`] state, [`Remembered`], an export's live state — was keyed by the
/// device id alone. ⚠ A peer can send my plugin one back as plugin TWO under
/// the same id: the sandbox still running plugin one was captured into plugin
/// two's state, or handed to plugin two at its load, and plugin two parsed
/// plugin one's blob. ⛔ So a state travels with the kind it was captured
/// from, and lands only where `DeviceKind::reads_the_state_of` says that kind
/// is read. The bytes never left the machine; the promise was "the same
/// plugin".
pub type Captured = (DeviceKind, Vec<u8>);

/// ⛔ **A state captured from `captured.0`, for a plugin of `kind`** — only when
/// that plugin reads it (F3-3); `None` otherwise, and the state is dropped.
#[must_use]
pub fn state_for(kind: &DeviceKind, captured: Captured) -> Option<Vec<u8>> {
    let (from, state) = captured;
    kind.reads_the_state_of(&from).then_some(state)
}

/// ⛔ **Every loaded plugin's audio half, by device.**
///
/// ⚠ **`Arc<VoiceCell>` rather than the voice**, because a render plan is
/// rebuilt on every fader move and the plugin must survive that — see
/// [`VoiceCell`], which is where that argument is written down.
pub type VoiceMap = Mutex<HashMap<DeviceId, Arc<Hosted>>>;

/// ⛔⛔ **EVERY LOADED PLUGIN'S CONTROL HALF, BY DEVICE — AND EACH ONE HAS A
/// LOCK OF ITS OWN** — CRT1.
///
/// ▶ **This was `Mutex<HashMap<DeviceId, Sandbox>>`, and the one lock was held
/// across everything slow a plugin does.** `load_device` held it across
/// `Sandbox::spawn` — up to the 10 s watchdog, and for ever when that spawn's
/// own `Drop` hung — and `device_open_editor` held it across the editor's round
/// trip. `device_remove` is a synchronous command on the main thread and needs
/// the same lock, so removing ANY device while one plugin was loading froze the
/// application.
///
/// ⚠ **Now the map is held only to find, add or take an entry**, and the slow
/// work locks that one entry. Removing a device takes the entry out of the map
/// in a moment and shuts its sandbox down on a thread of its own — see
/// [`retire`].
pub type SandboxMap = Mutex<HashMap<DeviceId, Arc<HostedSandbox>>>;

/// ⛔ **One hosted device's control half, behind its own lock.**
///
/// ⚠ **`None` means "not running"**: an entry is made before its sandbox is
/// spawned (so a second loader waits on THIS lock rather than spawning a second
/// process), and a spawn that failed leaves it empty for *Open* or *Reload* to
/// try again.
#[derive(Default)]
pub struct HostedSandbox {
    slot: Mutex<Option<Sandbox>>,
    /// ⛔ **Set when the entry leaves the map** — its device was removed, or
    /// its project replaced. ⚠ A loader that was still spawning into it checks
    /// this under the voices lock before installing a voice, so a device that
    /// is gone never gets one back. See `main.rs`'s `release_sandbox`.
    retired: std::sync::atomic::AtomicBool,
    /// ⛔⛔ **THE PLUGIN REFUSED THE STATE THE PROJECT SAVED FOR IT** — H1,
    /// review item 4.
    ///
    /// ▶ A new plugin version, or a *Locate…* onto a different build, can
    /// refuse the saved state; it then runs at its DEFAULTS. `load_device`
    /// logged the refusal and carried on — and the next Save captured those
    /// defaults over the producer's settings, in the file, for good.
    ///
    /// ⛔ **While this is set the plugin's state is not captured**, so the
    /// project keeps the one the producer made. ⚠ Cleared when the producer
    /// works with the plugin — a control set from its card, or its own window
    /// opened — because from then on what it holds is their choice.
    unrestored: std::sync::atomic::AtomicBool,
    /// ⛔⛔ **THE PLUGIN THE SANDBOX IN IT WAS LOADED AS** — F3-3. ▶ The entry is
    /// keyed by the device id, and a peer can turn that device into another
    /// plugin under the same id: without this a capture could not say whose
    /// state it was. ⚠ Set in the same hold of [`Self::lock`] that puts a fresh
    /// sandbox in (`load_device`), and read under it by [`capture_one`]; its own
    /// small lock, never held across anything slow, so a reconcile can read it
    /// while a spawn holds the entry. `None` until a sandbox has been spawned.
    kind: Mutex<Option<DeviceKind>>,
    /// ⛔⛔ **THE PROCESS THE PLUGIN RUNS IN, AND THE PLUGIN'S NAME** — TASK-638:
    /// the performance meter names each sandbox's CPU and memory by the plugin
    /// it hosts. ⚠ Its own small lock, set in the same hold of [`Self::lock`]
    /// that puts the sandbox in, and read by the meter's worker WITHOUT that
    /// lock — which a slow spawn may hold for seconds.
    process: Mutex<Option<(u32, String)>>,
}

impl HostedSandbox {
    /// An entry with nothing running in it yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn kind(&self) -> MutexGuard<'_, Option<DeviceKind>> {
        self.kind
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// ⛔ F3-3: the sandbox put in this entry runs `kind` — called with
    /// [`Self::lock`] held, as the sandbox goes in.
    pub fn load_as(&self, kind: DeviceKind) {
        *self.kind() = Some(kind);
    }

    /// ⛔ F3-3: what the sandbox in this entry was loaded as — `None` before one
    /// was.
    #[must_use]
    pub fn loaded_as(&self) -> Option<DeviceKind> {
        self.kind().clone()
    }

    /// ⛔ TASK-638: the sandbox put in this entry runs in process `pid`, and
    /// hosts the plugin called `name` — called with [`Self::lock`] held, as the
    /// sandbox goes in. ⚠ A sandbox with no process (shut down) clears it.
    pub fn runs_in(&self, pid: Option<u32>, name: String) {
        let mut process = self
            .process
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *process = pid.map(|pid| (pid, name));
    }

    /// ⛔ TASK-638: the process the plugin runs in and its name, or `None`.
    #[must_use]
    pub fn process(&self) -> Option<(u32, String)> {
        self.process
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// ⛔ The plugin refused the state it was handed — see
    /// [`Self::is_unrestored`].
    pub fn mark_unrestored(&self) {
        self.unrestored.store(true, Ordering::SeqCst);
    }

    /// ⛔ **Whether this plugin runs at defaults the producer never chose**,
    /// because it refused the saved state. A capture skips it while this holds.
    #[must_use]
    pub fn is_unrestored(&self) -> bool {
        self.unrestored.load(Ordering::SeqCst)
    }

    /// ⛔ **The producer is working with the plugin now** — a control from its
    /// card, or its own window — so what it holds is theirs, and captured again.
    pub fn edited(&self) {
        self.unrestored.store(false, Ordering::SeqCst);
    }

    /// ⛔ This entry has left the map. ⚠ `SeqCst`, because the rule it keeps is
    /// an ordering: marked BEFORE the releaser takes the voices lock.
    pub fn mark_retired(&self) {
        self.retired.store(true, Ordering::SeqCst);
    }

    /// Whether this entry has left the map.
    #[must_use]
    pub fn is_retired(&self) -> bool {
        self.retired.load(Ordering::SeqCst)
    }

    /// ⛔ **This device's own lock.** ⚠ Held across a spawn, an editor or a
    /// state round trip — and therefore NEVER while the map is held. A poisoned
    /// lock is a panic in the middle of a control call; the sandbox is still the
    /// best description of the plugin there is.
    pub fn lock(&self) -> MutexGuard<'_, Option<Sandbox>> {
        self.slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// ⛔ **This device's entry, made if there is none — and the map let go before
/// the caller locks it** (CRT1). ⚠ `None` only for a poisoned map, which only a
/// panic mid-edit leaves.
#[must_use]
pub fn entry_of(map: &SandboxMap, device: DeviceId) -> Option<Arc<HostedSandbox>> {
    let mut hosted = map.lock().ok()?;
    Some(Arc::clone(
        hosted
            .entry(device)
            .or_insert_with(|| Arc::new(HostedSandbox::new())),
    ))
}

/// ⛔⛔ **EVERY LOADED PLUGIN'S PROCESS, NAMED BY THE PLUGIN** — TASK-638, the
/// performance meter. ⚠ The map held for a moment, and no entry's own lock
/// taken at all — only each entry's small [`HostedSandbox::process`] word.
#[must_use]
pub fn processes(map: &SandboxMap) -> Vec<(u32, String)> {
    let entries: Vec<Arc<HostedSandbox>> = match map.lock() {
        Ok(hosted) => hosted.values().cloned().collect(),
        Err(_) => return Vec::new(),
    };
    entries
        .iter()
        .filter(|entry| !entry.is_retired())
        .filter_map(|entry| entry.process())
        .collect()
}

/// ⛔ **This device's entry, out of the map and marked retired** — the first
/// half of a release (CRT1). ⚠ Marked BEFORE the caller takes the voices lock,
/// so a loader still spawning into it cannot put its voice back.
#[must_use]
pub fn take_entry(map: &SandboxMap, device: DeviceId) -> Option<Arc<HostedSandbox>> {
    let entry = map
        .lock()
        .ok()
        .and_then(|mut hosted| hosted.remove(&device));
    if let Some(entry) = entry.as_ref() {
        entry.mark_retired();
    }
    entry
}

/// ⛔⛔ **SHUT SANDBOXES DOWN ON A THREAD OF THEIR OWN** — CRT1, CRT2.
///
/// ▶ A shutdown gives a plugin half a second to exit on its own and then waits
/// on its threads — and the caller is usually `device_remove` or a project
/// being replaced, both on the main thread. ⚠ An entry another thread is still
/// loading into is simply waited for HERE, off the main thread, and whatever it
/// finished loading is shut down.
pub fn retire(entries: Vec<Arc<HostedSandbox>>) {
    if entries.is_empty() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("wavelyne-sandbox-retire".to_owned())
        .spawn(move || {
            for entry in entries {
                let taken = entry.lock().take();
                if let Some(mut sandbox) = taken {
                    sandbox.shutdown();
                }
            }
        });
    // ⚠ A thread that would not start leaves the sandboxes to their `Drop`, on
    // whichever thread lets go of them last — slower, never lost.
    drop(spawned);
}

/// One hosted device, as the track it is on and its id — how `load_device`
/// addresses it.
pub type HostedDevice = (TrackId, DeviceId);

/// ⛔ One hosted device as a reconcile wants it: its track, its id, and the
/// plugin it is NOW — F3-3.
pub type Wanted = (TrackId, DeviceId, DeviceKind);

/// Every hosted device of a project, with the track it is on. ⚠ Tracks only:
/// `load_device` addresses a device through its track.
fn hosted_of(
    project: &wavelyne_project::Project,
) -> impl Iterator<Item = (TrackId, &wavelyne_project::track::Device)> {
    project.tracks().into_iter().flat_map(|track| {
        track
            .chain
            .devices
            .iter()
            .filter(|device| wavelyne_host::identity::hosted_identity(&device.kind).is_some())
            .map(move |device| (track.id, device))
    })
}

/// ⛔ **Every hosted plugin a project holds**, as the track it is on and its
/// id. ⚠ Tracks only: `load_device` addresses a device through its track.
#[must_use]
pub fn hosted_devices(project: &wavelyne_project::Project) -> Vec<HostedDevice> {
    hosted_of(project)
        .map(|(track, device)| (track, device.id))
        .collect()
}

/// ⛔ **[`hosted_devices`], with the plugin each one is now** — what a
/// reconcile compares against what each sandbox was loaded as (F3-3).
#[must_use]
pub fn wanted_devices(project: &wavelyne_project::Project) -> Vec<Wanted> {
    hosted_of(project)
        .map(|(track, device)| (track, device.id, device.kind.clone()))
        .collect()
}

/// ⛔ **Every device with a sandbox entry, and what it was loaded as** — F3-3.
/// ⚠ The map is held for a moment and each entry's kind read on its own small
/// lock, never the entry's: a spawn holds that for seconds. An entry that has
/// not finished its first spawn answers `None`.
#[must_use]
pub fn loaded_kinds(map: &SandboxMap) -> HashMap<DeviceId, Option<DeviceKind>> {
    let entries: Vec<(DeviceId, Arc<HostedSandbox>)> = map
        .lock()
        .map(|hosted| {
            hosted
                .iter()
                .map(|(device, entry)| (*device, Arc::clone(entry)))
                .collect()
        })
        .unwrap_or_default();
    entries
        .into_iter()
        .map(|(device, entry)| (device, entry.loaded_as()))
        .collect()
}

/// ⛔⛔ **WHAT RECONCILING THE LOADED SANDBOXES WITH A PROJECT MEANS** — CRT2.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reconcile {
    /// Sandboxes whose device is no longer in the project — or every one, when
    /// the project was replaced — or is another plugin now (`swapped`).
    pub release: Vec<DeviceId>,
    /// Hosted devices in the project that have no sandbox, or one running
    /// another plugin.
    pub load: Vec<Wanted>,
    /// ⛔ F3-3: loaded devices that are ANOTHER plugin now — released and loaded
    /// again, with nothing of the plugin they were handed across (what it held
    /// is parked under it — R5B-3).
    pub swapped: Vec<DeviceId>,
}

/// ⛔⛔ **DECIDE WHAT TO LOAD AND WHAT TO LET GO** — CRT2.
///
/// ▶ **Only `device_add`, *Open* and *Reload* ever loaded a plugin**, so a
/// project that was REOPENED played with every VST 3 and CLAP silent — and so
/// did one brought back by Undo, a chain preset, *Locate…* or a peer — while
/// `project_new` and `project_open` never let the previous project's processes
/// go.
///
/// ⚠ **`replaced` releases everything**, including a device whose id the new
/// project happens to share: a project opened from disk means the state in
/// THAT file, not whatever the plugin was left holding by the session before.
/// An edit (undo, redo, a preset, a peer) keeps every sandbox whose device is
/// still there, with its live state.
///
/// ⛔⛔ **"STILL THERE" MEANS THE SAME PLUGIN** — F3-3, the M3 review's third
/// round (2026-10-31). ▶ A sandbox was kept for as long as its device id was in
/// the project, so a peer who sent my plugin one back as plugin TWO under the
/// same id left plugin one running for it: heard where plugin two should be,
/// opened as its window, and captured into plugin two's state at the next
/// Save. ⚠ A loaded device that is another plugin now (`reads_the_state_of`
/// says no) is released and loaded again, as a removal and an add would be.
/// An entry whose first spawn has not finished says nothing yet, and is left.
#[must_use]
pub fn reconcile(
    wanted: &[Wanted],
    loaded: &HashMap<DeviceId, Option<DeviceKind>>,
    replaced: bool,
) -> Reconcile {
    let present: HashSet<DeviceId> = wanted.iter().map(|(_, device, _)| *device).collect();
    let mut swapped: Vec<DeviceId> = if replaced {
        Vec::new()
    } else {
        wanted
            .iter()
            .filter(|(_, device, kind)| {
                loaded
                    .get(device)
                    .and_then(Option::as_ref)
                    .is_some_and(|was| !kind.reads_the_state_of(was))
            })
            .map(|(_, device, _)| *device)
            .collect()
    };
    swapped.sort_unstable();
    let mut release: Vec<DeviceId> = loaded
        .keys()
        .filter(|device| replaced || !present.contains(device) || swapped.contains(device))
        .copied()
        .collect();
    release.sort_unstable();
    let load = wanted
        .iter()
        .filter(|(_, device, _)| {
            replaced || !loaded.contains_key(device) || swapped.contains(device)
        })
        .cloned()
        .collect();
    Reconcile {
        release,
        load,
        swapped,
    }
}

/// ⛔ **How many taken-away states are kept at once.** A bound, not a feature:
/// each can be megabytes, and a session that undoes forty plugins away and
/// never brings them back must not hold forty samplers' states for ever.
/// ⚠ R5B-3: a device keeps one per plugin it has been, all inside this bound.
pub const MAX_PARKED: usize = 32;

/// ⛔⛔ **THE LIVE STATE OF A PLUGIN AN EDIT TOOK AWAY** — H1, review item 12.
///
/// ▶ Undo, Redo, *Undo to here* and a peer's removal released plugins WITHOUT
/// asking them for their state first. Add a plugin, dial a sound in, Ctrl+Z,
/// Ctrl+Shift+Z: it came back at its ADD-TIME defaults, because the only state
/// the project had for it was the one in the operation that added it.
///
/// ⛔ **So a release made by an edit asks first, and parks the answer here**;
/// the load that brings the same device back hands it the parked state rather
/// than the project's. ⚠ A REPLACED project (New, Open, a recovery, a room's
/// snapshot) clears it: that project's states are the ones in THAT file.
///
/// ⛔⛔ **AND ONLY TO THE PLUGIN IT CAME FROM** — F3-3. ▶ Keyed by the device
/// id alone, a state parked from plugin one was handed to plugin TWO when a
/// peer brought the id back as that. ⚠ Parked with the kind it was captured
/// from ([`Captured`]); a load of another plugin takes nothing, and leaves it
/// for its own (R5B-3).
#[derive(Default)]
pub struct Parked {
    held: Mutex<std::collections::VecDeque<(DeviceId, Captured)>>,
}

impl Parked {
    /// Nothing parked.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn held(&self) -> MutexGuard<'_, std::collections::VecDeque<(DeviceId, Captured)>> {
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// ⛔ Keep what `device` held, replacing anything parked for it AS THE SAME
    /// PLUGIN. ⚠ R5B-3: what it held as another plugin stays parked — a device
    /// a peer swapped away and back gets each plugin's own state. ⚠ The oldest
    /// goes first once [`MAX_PARKED`] are held, whatever device or plugin.
    pub fn park(&self, device: DeviceId, captured: Captured) {
        let mut held = self.held();
        held.retain(|(id, (from, _))| *id != device || !captured.0.reads_the_state_of(from));
        if held.len() >= MAX_PARKED {
            let _ = held.pop_front();
        }
        held.push_back((device, captured));
    }

    /// ⛔ **The state parked for `device` that a load of `kind` reads** — a
    /// load hands it over once. ⛔ F3-3: one captured from a plugin `kind` does
    /// not read is never handed over; ⚠ R5B-3: and it is left parked, for its
    /// own plugin, rather than dropped.
    pub fn take(&self, device: DeviceId, kind: &DeviceKind) -> Option<Captured> {
        let mut held = self.held();
        let at = held
            .iter()
            .position(|(id, (from, _))| *id == device && kind.reads_the_state_of(from))?;
        held.remove(at).map(|(_, captured)| captured)
    }

    /// Forget everything — a replaced project brings its own states.
    pub fn clear(&self) {
        self.held().clear();
    }
}

/// ⛔ **How many removed devices' stored states are remembered at once** —
/// final review B, item 7. The oldest goes first.
pub const MAX_REMEMBERED_GONE: usize = 32;

/// ⛔ **And how many bytes of them.** ⚠ Two of the largest states a device may
/// hold (`MAX_STATE_BYTES`), so the newest removal is always remembered and a
/// session that deletes forty samplers does not hold them all.
pub const MAX_REMEMBERED_GONE_BYTES: usize = 2 * wavelyne_project::track::MAX_STATE_BYTES;

/// A state to put back: the track, the device, the plugin it was stored for
/// (F3-3), and the bytes — what `Session::keep_plugin_states` takes.
pub type Restored = (TrackId, DeviceId, DeviceKind, Vec<u8>);

/// ⛔⛔ **THE LAST STATE THIS MACHINE STORED FOR EACH HOSTED DEVICE — AND FOR
/// ONE A PEER TOOK AWAY** — final review B, item 7.
///
/// ▶ A plugin's state never crosses a room, so a peer's Undo of a track delete
/// re-creates that track's devices with EMPTY states. `keep_local_states` keeps
/// a stored state only while the track is still held, which it is not after a
/// delete, and [`Parked`] only covers plugins that were running here (32 at
/// most). A plugin that is NOT loaded on this machine — not installed here,
/// refused its state, failed to start — came back empty, and the next Save
/// wrote the loss into the file.
///
/// ⛔ **So every reconcile shows this the states the project stores**, and it
/// keeps:
/// - what each hosted device held last time (`present`);
/// - the last state of every device that has since left the project (`gone`,
///   bounded by [`MAX_REMEMBERED_GONE`] and [`MAX_REMEMBERED_GONE_BYTES`]).
///
/// A device that is back with an empty state gets its remembered one put back
/// in the project before anything is loaded. ⚠ An empty state is never a
/// choice anybody makes — no gesture writes one — so filling it takes nothing
/// from anybody. ⚠ **Cleared whenever the project is REPLACED**
/// (`Session::generation` moved): that project's states are the ones in THAT
/// file or snapshot.
///
/// ⛔⛔ **AND ONLY INTO THE SAME PLUGIN** — F3-3, the M3 review's third round
/// (2026-10-31). ▶ Keyed by the device id alone, a peer who sent my plugin one
/// back as plugin TWO with an empty state — the same id — got plugin one's
/// state put back into plugin two. ⚠ Each state is remembered with the plugin
/// it was stored for, and comes back only to a device that reads it
/// (`DeviceKind::reads_the_state_of`); a device that is another plugin now
/// starts at its defaults, as `keep_local_states` already leaves it.
/// ⛔ R5B-3: and what it held as the plugin it WAS is set aside in `gone`,
/// not overwritten — turned back into that plugin, it gets it back.
///
/// ⚠ **Cost**: one more copy of each stored state, compared (not copied) on
/// every reconcile and copied only when it changed. That is the price of being
/// able to put back a state the project no longer holds.
#[derive(Default)]
pub struct Remembered {
    memory: Mutex<Memory>,
}

/// What [`Remembered`] holds.
#[derive(Default)]
struct Memory {
    /// The replacement of the project this was learnt from.
    generation: Option<u64>,
    /// Every hosted device the project held at the last look: the plugin it
    /// was, and its state.
    present: HashMap<DeviceId, Captured>,
    /// Devices that have left the project since, oldest first.
    gone: std::collections::VecDeque<(DeviceId, Captured)>,
}

impl Memory {
    /// ⛔ What `device` held as a plugin `kind` reads. ⚠ R5B-3: what it held
    /// as any other plugin is left.
    fn take_gone(&mut self, device: DeviceId, kind: &DeviceKind) -> Option<Captured> {
        let at = self
            .gone
            .iter()
            .position(|(id, (was, _))| *id == device && kind.reads_the_state_of(was))?;
        self.gone.remove(at).map(|(_, held)| held)
    }

    /// Remembers what `device` held, over anything held for it as the same
    /// plugin — oldest out first, inside both bounds.
    fn push_gone(&mut self, device: DeviceId, held: Captured) {
        let _ = self.take_gone(device, &held.0);
        self.gone.push_back((device, held));
        let mut bytes: usize = self.gone.iter().map(|(_, (_, state))| state.len()).sum();
        while self.gone.len() > MAX_REMEMBERED_GONE || bytes > MAX_REMEMBERED_GONE_BYTES {
            match self.gone.pop_front() {
                Some((_, (_, dropped))) => bytes -= dropped.len(),
                None => break,
            }
        }
    }
}

impl Remembered {
    /// Nothing remembered.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// ⛔⛔ **LOOK AT THE STATES THE PROJECT STORES NOW, AND ANSWER THE ONES TO
    /// PUT BACK.**
    ///
    /// `generation` is the project's replacement count; `stored` is every
    /// hosted device in it, with the plugin it is and the state the project
    /// holds for it. ⚠ Called under the project's own lock, so a state that did
    /// not change is only compared.
    #[must_use]
    pub fn observe<'a>(
        &self,
        generation: u64,
        stored: impl IntoIterator<Item = (TrackId, DeviceId, &'a DeviceKind, &'a [u8])>,
    ) -> Vec<Restored> {
        let mut memory = self.memory();
        if memory.generation != Some(generation) {
            // ⛔ A replaced project brings its own states.
            memory.present.clear();
            memory.gone.clear();
            memory.generation = Some(generation);
        }
        let mut seen = HashSet::new();
        let mut back = Vec::new();
        for (track, device, kind, state) in stored {
            seen.insert(device);
            // ⛔⛔ R5B-3: **ANOTHER PLUGIN AT THE LAST LOOK — WHAT THAT PLUGIN
            // HELD IS SET ASIDE, NEVER OVERWRITTEN.** ▶ A peer's *Locate…* onto
            // a build that names itself differently is a swap here, and this
            // look overwrote plugin one's state with plugin two's empty one:
            // the peer's undo brought plugin one back with nothing to put back,
            // and the next Save wrote its defaults over the patch. ⚠ Kept as a
            // removal is (`gone`), and handed back only to the same plugin.
            if memory
                .present
                .get(&device)
                .is_some_and(|(was, _)| !kind.reads_the_state_of(was))
            {
                if let Some(held) = memory.present.remove(&device) {
                    if !held.1.is_empty() {
                        memory.push_gone(device, held);
                    }
                }
            }
            let gone = memory.take_gone(device, kind);
            if state.is_empty() {
                // ⛔ Back from a removal (`gone`), or emptied since the last look
                // (`present`) — a removal and its undo both landed in between.
                // ⛔ F3-3: and only into the plugin it was stored for.
                let last = gone
                    .or_else(|| {
                        memory
                            .present
                            .get(&device)
                            .filter(|(_, held)| !held.is_empty())
                            .cloned()
                    })
                    .filter(|(was, _)| kind.reads_the_state_of(was));
                if let Some((_, last)) = last {
                    back.push((track, device, kind.clone(), last.clone()));
                    memory.present.insert(device, (kind.clone(), last));
                    continue;
                }
            }
            match memory.present.get_mut(&device) {
                Some((was, held)) if was == kind && held.as_slice() == state => {}
                Some((was, held)) => {
                    was.clone_from(kind);
                    held.clear();
                    held.extend_from_slice(state);
                }
                None => {
                    memory
                        .present
                        .insert(device, (kind.clone(), state.to_vec()));
                }
            }
        }
        // ⛔ Every device held last time and not now has been REMOVED: its last
        // stored state is what a re-creation gets back.
        let removed: Vec<DeviceId> = memory
            .present
            .keys()
            .filter(|device| !seen.contains(device))
            .copied()
            .collect();
        for device in removed {
            if let Some(held) = memory.present.remove(&device) {
                if !held.1.is_empty() {
                    memory.push_gone(device, held);
                }
            }
        }
        back
    }
}

/// ⛔ **Every hosted device a project holds, with the plugin it is and the state
/// it stores for it** — borrowed, for [`Remembered::observe`] under the
/// project's own lock.
pub fn hosted_states(
    project: &wavelyne_project::Project,
) -> impl Iterator<Item = (TrackId, DeviceId, &DeviceKind, &[u8])> {
    hosted_of(project)
        .map(|(track, device)| (track, device.id, &device.kind, device.state.as_slice()))
}

/// ⛔⛔ **WHAT A RECONCILE NEEDS FROM THE APPLICATION** — the seam
/// [`reconcile_serially`] is driven through, by `main.rs` and by its gates.
pub trait Host {
    /// Every hosted device the project holds **now**, with the plugin it is —
    /// read when the reconcile runs, never when it was asked for. `None` when
    /// the project cannot be read.
    fn wanted(&self) -> Option<Vec<Wanted>>;
    /// Every device that has a sandbox entry now, and the plugin it was loaded
    /// as (F3-3) — `None` while its first spawn has not finished.
    fn loaded(&self) -> HashMap<DeviceId, Option<DeviceKind>>;
    /// ⛔⛔ **Show `remembered` the states the project stores, and put back the
    /// ones it answers** — final review B, item 7. ⚠ Under ONE hold of the
    /// project, so nothing can move between the look and the write, and the
    /// write is KEPT, never committed (`Session::keep_plugin_states`).
    fn remember(&self, remembered: &Remembered);
    /// ⛔ The live state of a plugin about to be released, and the plugin it
    /// is — `None` for one that is not running, has faulted, or runs at
    /// defaults it never chose ([`HostedSandbox::is_unrestored`]). ⚠ A round
    /// trip to the plugin.
    fn capture(&self, device: DeviceId) -> Option<Captured>;
    /// Take a sandbox down.
    fn release(&self, device: DeviceId);
    /// Load one, handing it `parked` in place of the project's state when there
    /// is one — and only if the plugin it loads reads it (F3-3,
    /// [`state_for`]). Answers whether the plan must be rebuilt.
    ///
    /// # Errors
    /// Whatever stopped the plugin loading.
    fn load(
        &self,
        track: TrackId,
        device: DeviceId,
        parked: Option<Captured>,
    ) -> Result<bool, String>;
    /// Rebuild the render plan, once.
    fn reproject(&self);
}

/// ⛔⛔ **ONE RECONCILE AT A TIME, AGAINST THE PROJECT AS IT IS WHEN IT RUNS**
/// — H1, review items 12 and 13.
///
/// ▶ **Item 13.** Reconciles were not serialized: each read the project on the
/// caller's thread and then loaded on a thread of its own, so a peer's edit
/// racing an Undo could release a device the other reconcile had just loaded,
/// from a picture of the project that was already out of date. ⛔ Now each
/// takes `turn` for its whole length and reads what is wanted and what is
/// loaded INSIDE it — so the last one to run sees the last edit, whatever order
/// the threads woke in.
///
/// ▶ **Item 12.** A release made by an EDIT asks the plugin for its state and
/// parks it ([`Parked`]); the load that brings the same device back gets it.
/// ⚠ A replaced project parks nothing and clears what was parked.
///
/// ▶ **Final review B, item 7.** And a device that comes back with an EMPTY
/// state — a peer's Undo of a track delete — gets the state this machine last
/// stored for it put back in the project FIRST ([`Remembered`]), because a load
/// hands a fresh plugin the project's state, and so does the next Save.
///
/// ⛔ **F3-3.** A loaded device that is another plugin now is released and
/// loaded again ([`reconcile`]) with nothing handed across: what the old
/// plugin held is that plugin's, and the new one starts from what the project
/// holds for it — which a kind swap leaves empty (F2-1). ⚠ Anything parked is
/// handed only to the plugin it came from ([`Parked::take`]).
///
/// ⛔⛔ **R5B-3 — AND WHAT THE OLD PLUGIN HELD IS SET ASIDE, NOT DESTROYED.**
/// ▶ A swapped plugin was released without being asked for its state, so a
/// peer's undo of the swap brought it back at its defaults. ⚠ It is asked and
/// parked like any edit's release — under the plugin it is, so it reaches
/// nothing else, and comes back to it if the device becomes it again.
pub fn reconcile_serially(
    turn: &Mutex<()>,
    parked: &Parked,
    remembered: &Remembered,
    host: &impl Host,
    replaced: bool,
) {
    let _turn = turn
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    host.remember(remembered);
    let Some(wanted) = host.wanted() else {
        return;
    };
    if replaced {
        parked.clear();
    }
    let plan = reconcile(&wanted, &host.loaded(), replaced);
    for device in plan.release {
        // ⚠ A swapped device too (R5B-3): parked as the plugin it was.
        if !replaced {
            if let Some(captured) = host.capture(device) {
                parked.park(device, captured);
            }
        }
        host.release(device);
    }
    let mut moved = false;
    for (track, device, kind) in plan.load {
        match host.load(track, device, parked.take(device, &kind)) {
            Ok(changed) => moved |= changed,
            // ⚠ A plugin not on this machine is its card's own state (*Missing —
            // Locate…*), and one that would not start is its card's too. Neither
            // may stop the others loading.
            Err(error) => eprintln!("[host] {device}: {error}"),
        }
    }
    if moved {
        host.reproject();
    }
}

/// ⛔⛔ **ASK ONE PLUGIN FOR ITS STATE — OR DO NOT** — H1, review items 4 and 7.
///
/// ⚠ `None` for a plugin that is not running, one that runs at defaults it
/// never chose because it refused the saved state ([`HostedSandbox::is_unrestored`]
/// — capturing those would write the defaults over the producer's settings),
/// and one that cannot answer. ⛔ A plugin that only TIMED OUT is asked again
/// first (`Sandbox::recover`): a slow answer is not a dead plugin, and skipping
/// it would save stale settings.
///
/// ⛔⛔ F3-3: **and it says which plugin it is** — what the sandbox was loaded
/// as ([`HostedSandbox::loaded_as`]), read under the same lock that put it
/// there. A state is only ever kept, parked or handed on where that plugin is
/// read; a sandbox of no known plugin answers nothing.
///
/// ⛔ This device's own lock, never the map's — a round trip to the plugin.
#[must_use]
pub fn capture_one(entry: &HostedSandbox) -> Option<Captured> {
    if entry.is_unrestored() {
        return None;
    }
    capture_held(entry, &mut entry.lock())
}

/// ⛔ [`capture_one`], on the sandbox `slot` the caller already holds — R6A-4:
/// `load_device` holds this device's lock across its whole load, and asks the
/// plugin it is about to replace before it lets it go. `slot` is `entry`'s.
#[must_use]
pub fn capture_held(entry: &HostedSandbox, slot: &mut Option<Sandbox>) -> Option<Captured> {
    if entry.is_unrestored() {
        return None;
    }
    let sandbox = slot.as_mut()?;
    let kind = entry.loaded_as()?;
    if sandbox.state().is_faulted() && !sandbox.recover() {
        return None;
    }
    // ⚠ Bounded twice over: the watchdog on the round trip, and
    // `MAX_STATE_BYTES` on what comes back — see `Sandbox::save_state`.
    match wavelyne_host::device::Device::save_state(sandbox) {
        Ok(bytes) => Some((kind, bytes)),
        Err(error) => {
            eprintln!("[host] its state could not be saved: {error}");
            None
        }
    }
}

/// ⛔ **What *Reload* does with the sandbox a device's entry holds** — R5B-5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reload {
    /// The plugin the device is now: restarted in place, handed the
    /// project's state.
    InPlace,
    /// Another plugin, or one that cannot say which: let go, and `load_device`
    /// spawns the plugin the device is now.
    Replace,
}

/// ⛔⛔ **R5B-5 — *RELOAD* RESTARTS ONLY THE PLUGIN THE DEVICE IS NOW.**
/// `loaded` is what the entry's sandbox was loaded as
/// ([`HostedSandbox::loaded_as`]); `now` is the device's kind in the project.
///
/// ▶ `device_reload` restarted whatever sandbox the entry held with the
/// device's state: a device a peer had made another plugin, before the
/// reconcile caught up, got the old plugin's binary respawned with the new
/// plugin's blob. ⚠ The question `load_device` asks before it reuses an
/// entry, and the same answer: one that cannot say what it runs is replaced.
#[must_use]
pub fn reload_of(loaded: Option<&DeviceKind>, now: &DeviceKind) -> Reload {
    match loaded {
        Some(was) if now.reads_the_state_of(was) => Reload::InPlace,
        _ => Reload::Replace,
    }
}

/// ⛔⛔ **A CHAIN, CARRYING THE STATES ITS PLUGINS HOLD NOW** — H1, review item
/// 8.
///
/// ▶ Saving a chain preset captured — and committed — EVERY plugin in the
/// project, before the dialog, even when it was cancelled. ⛔ A preset is one
/// track's chain: its own plugins are asked, and what they answer goes into the
/// preset's copy of the chain and nowhere else. The project is not touched.
///
/// ⛔ F3-3: a state goes into the device only if that device is the plugin it
/// was captured from ([`Captured`]) — a preset is a file somebody else opens.
#[must_use]
pub fn chain_with_states(
    chain: &wavelyne_project::track::DeviceChain,
    captured: &[(DeviceId, Captured)],
) -> wavelyne_project::track::DeviceChain {
    let mut copy = chain.clone();
    for device in &mut copy.devices {
        if let Some((_, (_, state))) = captured
            .iter()
            .find(|(id, (from, _))| *id == device.id && device.kind.reads_the_state_of(from))
        {
            device.state.clone_from(state);
        }
    }
    copy
}

/// ⛔⛔ **PLUGINS ACTIVATED AT A RATE THE ENGINE IS NOT RUNNING AT, ACTIVATED
/// AGAIN** — H1, review item 16.
///
/// ▶ A hosted plugin was activated once, at the rate the engine reported when
/// it loaded — the 48 kHz FALLBACK if the device had not opened yet — and never
/// again. A session on a 44.1 kHz interface ran every plugin at the wrong rate:
/// delays and LFOs off by nine per cent, filters detuned.
///
/// ⚠ Each entry's own lock, never the map's (CRT1). A plugin that refuses the
/// new rate is left as it is; its card reports the refusal on the next *Open*.
/// Answers how many were activated again.
pub fn retune(entries: &[Arc<HostedSandbox>], rate: f64) -> usize {
    let mut retuned = 0;
    for entry in entries {
        let mut slot = entry.lock();
        let Some(sandbox) = slot.as_mut() else {
            continue;
        };
        let at = sandbox.activated_rate();
        if at.is_none_or(|at| (at - rate).abs() < f64::EPSILON) {
            continue;
        }
        let activation = wavelyne_host::device::Activation {
            sample_rate: rate,
            max_block_frames: MAX_BLOCK_FRAMES as u32,
        };
        wavelyne_host::device::Device::deactivate(sandbox);
        match wavelyne_host::device::Device::activate(sandbox, activation) {
            Ok(()) => retuned += 1,
            Err(error) => {
                eprintln!("[host] a plugin refused {rate} Hz: {error}");
                // ⚠ Back at the rate it had, rather than left silent.
                if let Some(at) = at {
                    let _ = wavelyne_host::device::Device::activate(
                        sandbox,
                        wavelyne_host::device::Activation {
                            sample_rate: at,
                            ..activation
                        },
                    );
                }
            }
        }
    }
    retuned
}

/// ⛔ **The delay a running plugin reports now** — the PLUGIN'S OWN — or
/// `None` for one that is not running. ⚠ Atomics, no round trip: a save asks
/// every plugin this so the file carries THIS machine's figure (H1, review
/// item 5 — a peer's whole-track write carries theirs).
///
/// ⛔⛔ **Never the block a live voice runs behind** — TASK-368B. It answered
/// the plugin's delay plus the 8,192-frame activation block, and a file is
/// played on machines without the plugin, where its placeholder is delayed by
/// exactly what the file says: ~170 ms of a delay that was this host's, not
/// the plugin's. The block belongs to the plan that runs the live voice —
/// `HostedVoices::take` asks the voice, which counts it once.
#[must_use]
pub fn reported_latency(entry: &HostedSandbox) -> Option<u32> {
    let slot = entry.lock();
    let sandbox = slot.as_ref()?;
    sandbox
        .state()
        .is_active()
        .then(|| wavelyne_host::device::Device::latency_samples(sandbox))
}

/// ⛔⛔ **ONE PLUGIN'S SHARED STATE — THE CELL AND ITS SCRATCH TOGETHER.**
///
/// ▶ **The scratch used to be built per plan, and that broke `VoiceCell`'s whole
/// promise.** `VoiceCell` exists so that "rebuilding a plan clones a pointer" —
/// and then `HostedVoices::take` constructed a fresh `HostedVoice` on every
/// `to_graph`, allocating **two 64 kB f32 buffers** plus two 512-entry event
/// lists, and dropping the previous set. ⚠ The automation sweep republishes
/// **fifty times a second while the transport rolls**, so ten hosted plugins was
/// roughly 64 MB/s of allocate-and-free on the worker thread. ⛔ Found by
/// `/simplify`'s efficiency pass and `/code-review`'s altitude pass, separately.
///
/// ⚠ **The name is carried here too**, so a rebuild does not `format!` a fresh
/// `String` per plugin either.
pub struct Hosted {
    /// The plugin's audio half.
    pub cell: Arc<VoiceCell>,
    /// ⛔ **Its per-block scratch**, allocated once when the plugin loads.
    ///
    /// ⚠ **`try_lock` on the audio thread, never `lock`** — the same argument
    /// `VoiceCell::with` makes. Two plans can hold this at once (the retiring
    /// one and the live one) and only one is ever rendering, so contention is
    /// the install/remove window and nothing else.
    scratch: Mutex<Scratch>,
    /// What to call it in a `Debug` of the rack.
    name: String,
    /// ⛔ **The voice's shared state, read WITHOUT the cell's lock** — IT4.
    /// See [`Self::latency_moved`]. ⚠ Its own lock, which the audio thread
    /// never takes.
    watched: Mutex<Option<Arc<SandboxState>>>,
    /// ⛔ **The delay last compensated for, or last noticed** — IT4.
    seen: AtomicU32,
    /// ⛔ **Whether the installed plugin has a side-chain input** — TASK-361H,
    /// from its layout, set by [`Self::install`]. See [`Self::takes_key`].
    keyed: AtomicBool,
    /// ⛔ **Whether the installed plugin has a note output** — B-1, from its
    /// layout, set by [`Self::install`]. See [`Self::emits_notes`].
    emits: AtomicBool,
    /// ⛔ **Whether the installed plugin has a note input** — its layout's, set by
    /// [`Self::install`]. See [`Self::takes_notes`].
    notes_in: AtomicBool,
}

impl Hosted {
    /// ⛔ A plugin's shared state. Off the audio thread: this allocates.
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            cell: Arc::new(VoiceCell::new()),
            scratch: Mutex::new(Scratch::new()),
            name,
            watched: Mutex::new(None),
            seen: AtomicU32::new(0),
            keyed: AtomicBool::new(false),
            emits: AtomicBool::new(false),
            notes_in: AtomicBool::new(false),
        }
    }

    /// ⛔ **Put a loaded plugin's voice in**, and watch its latency from here
    /// on. Off the audio thread. Answers whatever voice was there.
    ///
    /// ⚠ The figure it reports NOW is taken as seen: the load that installs a
    /// voice asks for a plan of its own (`load_device` answers `installed`),
    /// and that plan compensates exactly this.
    ///
    /// ⛔ TASK-361H: and whether it has a side chain, which its layout fixed
    /// when it loaded — with the scratch's key lanes for one that does, here,
    /// off the audio thread. ⚠ The scratch is `try_lock`ed by the audio
    /// thread, so a block during an install is silence, as a block whose cell
    /// is being swapped already is.
    pub fn install(&self, voice: SandboxVoice) -> Option<SandboxVoice> {
        let state = Arc::clone(voice.state());
        self.seen.store(state.total_latency(), Ordering::Relaxed);
        let keyed = state.key_channels() > 0;
        if keyed {
            if let Ok(mut scratch) = self.scratch.lock() {
                scratch.make_keys();
            }
        }
        self.keyed.store(keyed, Ordering::Relaxed);
        // ⛔ B-1: and whether it has a note output, which its layout fixed too.
        self.emits.store(state.emits_notes(), Ordering::Relaxed);
        // ⛔ And whether it takes notes in: an effect's note input hears its track's.
        self.notes_in.store(state.takes_notes(), Ordering::Relaxed);
        if let Ok(mut watched) = self.watched.lock() {
            *watched = Some(state);
        }
        self.cell.install(voice)
    }

    /// ⛔⛔ **HAS THE PLUGIN'S DELAY MOVED SINCE A PLAN LAST COMPENSATED IT?**
    /// — IT4.
    ///
    /// ▶ A VST 3 that switches to linear phase calls `restartComponent(
    /// kLatencyChanged)`, and the sandbox now honours it: the voice reports the
    /// new figure with every block. ⚠ But a plan's compensation is sized when
    /// the plan is BUILT, and nothing rebuilt it — so the track stayed off by
    /// the difference until something unrelated reprojected, which a stopped
    /// transport or a session nobody is editing never does.
    ///
    /// ⚠ **Answers `true` ONCE per change**, and takes the new figure as seen:
    /// one change is one new plan. A poll that kept answering yes — for a
    /// plugin on a strip no plan takes, say — would rebuild the plan fifty
    /// times a second.
    ///
    /// ⛔ **Never the cell's lock.** The audio thread `try_lock`s the cell and
    /// renders silence when it is busy; a 20 ms poll that took it would be a
    /// dropout on a timer. This reads the voice's shared atomics through a
    /// lock of its own that the audio thread never touches.
    #[must_use]
    pub fn latency_moved(&self) -> bool {
        let now = match self.watched.lock() {
            Ok(watched) => watched.as_ref().map(|state| state.total_latency()),
            Err(_) => None,
        };
        now.is_some_and(|now| self.seen.swap(now, Ordering::Relaxed) != now)
    }

    /// ⛔ **Whether the loaded plugin has a side-chain input** — TASK-361H,
    /// from the layout it loaded with. ⚠ A relaxed load of a flag
    /// [`Self::install`] set: asked for every plugin on every plan rebuild,
    /// fifty times a second while automation plays, so no lock.
    #[must_use]
    pub fn takes_key(&self) -> bool {
        self.keyed.load(Ordering::Relaxed)
    }

    /// ⛔ **Whether the loaded plugin makes notes another track can play** —
    /// B-1, from the layout it loaded with. ⚠ A relaxed load, for the same
    /// reason as [`Self::takes_key`].
    #[must_use]
    pub fn emits_notes(&self) -> bool {
        self.emits.load(Ordering::Relaxed)
    }

    /// ⛔ **Whether the loaded plugin takes notes in** — a VST 3 event input bus, a CLAP note
    /// port — from the layout it loaded with. ⚠ A relaxed load, for the same reason as
    /// [`Self::takes_key`]. See [`wavelyne_audio::rack::ForeignDevice::takes_notes`].
    #[must_use]
    pub fn takes_notes(&self) -> bool {
        self.notes_in.load(Ordering::Relaxed)
    }

    /// ⛔ **The callback the live voice runs behind**, as it measured it —
    /// what the notes it emits are late by (the review of B-1). `0` until it
    /// has measured one; ⚠ the plan is rebuilt when it does (IT4: the figure
    /// is part of [`SandboxState::total_latency`]).
    #[must_use]
    pub fn runs_behind(&self) -> u32 {
        self.watched
            .lock()
            .ok()
            .and_then(|watched| watched.as_ref().map(|state| state.runs_behind()))
            .unwrap_or(0)
    }
}

/// ⛔⛔ **DOES A LOADED PLUGIN NEED A NEW PLAN?** — IT4. See
/// [`Hosted::latency_moved`].
///
/// ⚠ **Every plugin is asked, not the first that says yes**: each answer
/// consumes its change, and one plan covers them all.
#[must_use]
pub fn latency_moved(voices: &VoiceMap) -> bool {
    voices.lock().is_ok_and(|map| {
        map.values()
            .fold(false, |moved, hosted| hosted.latency_moved() | moved)
    })
}

impl std::fmt::Debug for Hosted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Hosted")
            .field("name", &self.name)
            .field("cell", &self.cell)
            .finish()
    }
}

/// ⛔ **Everything one block needs, allocated once.**
struct Scratch {
    /// Per-channel f32 in, because the plugin wants `&[&[f32]]` and the rack
    /// speaks planar `f64`.
    inputs: Vec<Vec<f32>>,
    /// ⛔ **The side chain, the same shape** — TASK-361H. ⚠ **Empty until the
    /// plugin is known to take one** ([`Self::make_keys`]): 64 kB a plugin, and
    /// nearly none has a side chain.
    keys: Vec<Vec<f32>>,
    /// Where the plugin writes. Same shape.
    outputs: Vec<Vec<f32>>,
    /// Notes going in, converted from the engine's own note type.
    events_in: Vec<Event>,
    /// ⛔ TASK-618: each key's fine pitch as it was struck, semitones — a note's own bend is
    /// heard on top of it ([`as_events`]).
    fine: [f32; 128],
    /// Notes coming out.
    events_out: EventList,
}

impl Scratch {
    fn new() -> Self {
        Self {
            inputs: Self::lanes(),
            keys: Vec::new(),
            outputs: Self::lanes(),
            events_in: Vec::with_capacity(wavelyne_host::device::MAX_BLOCK_EVENTS),
            fine: [0.0; 128],
            events_out: EventList::new(),
        }
    }

    /// One block's lanes, `MAX_BLOCK_FRAMES` each.
    fn lanes() -> Vec<Vec<f32>> {
        (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect()
    }

    /// ⛔ **Lanes for a side chain**, for a plugin that has one. Off the audio
    /// thread; a second call allocates nothing.
    fn make_keys(&mut self) {
        if self.keys.is_empty() {
            self.keys = Self::lanes();
        }
    }
}

/// ⛔ **Where a voice's blocks go** — the live cell ([`Hosted`]) or an export's
/// own sandbox, in step ([`Offline`]). The one thing the two voices do
/// differently; everything else they share is [`Voice`].
trait Renders: Send + Sync {
    /// What to call it.
    fn name(&self) -> &str;

    /// ⛔ **One block through the plugin, with or without a key**, by
    /// [`through_plugin`]. Answers how late the notes it handed back are —
    /// TASK-361, see [`SandboxVoice::notes_late_by`] — and `0` for none.
    fn render(
        &self,
        samples: &mut [f64],
        key: Option<&[f64]>,
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: &wavelyne_dsp::device::Context<'_>,
    ) -> u32;
}

/// ⛔⛔ **A HOSTED PLUGIN, AS THE RENDER GRAPH SEES IT** — the live session's
/// ([`HostedVoice`]) or an export's ([`OfflineVoice`]).
///
/// ⚠ **Everything it needs per block is allocated in `P`**, when the plugin
/// loads, off the audio thread. A `Vec` grown inside the callback is a `malloc`
/// in a 2.6 ms budget, and it is the failure that only shows up on the machine
/// with the slowest allocator.
struct Voice<P> {
    /// ⛔ **The plugin's shared state — scratch, name and wherever its blocks
    /// go.** ⚠ Never owned, and never rebuilt: see [`Hosted`].
    shared: Arc<P>,
    /// ⛔ **The delay the plugin declared**, read once when the plan was built.
    ///
    /// ⚠ Not re-read per block: `latency_samples` is asked while the plan is
    /// being built, and a plugin that changes its latency mid-session gets a
    /// fresh plan on the next republish. Asking inside the callback would mean
    /// taking the cell to answer a question the graph has already used.
    latency: u32,
    /// ⛔ **Whether the plugin has a side-chain input** — TASK-361H, read when
    /// the plan was built. ⛔ An export keys its instance exactly as the live
    /// mix does, or the bounce is not the mix.
    keyed: bool,
    /// ⛔ **How late what it emits arrives, if it has a note output** — B-1,
    /// read when the plan was built: the block a live voice runs behind,
    /// nothing for an export's instance — never the plugin's own delay.
    emitted: Option<u32>,
    /// ⛔ **Whether the plugin has a note input** — read when the plan was built. An effect with
    /// one is handed its track's notes beside its block, live and in an export alike.
    notes_in: bool,
    /// ⛔ **How late the notes it handed back last block are** — TASK-361,
    /// [`Renders::render`]'s answer, kept here so the graph can ask after the
    /// block without taking the cell again.
    late: u32,
}

/// The live session's plugin, through its cell.
type HostedVoice = Voice<Hosted>;

/// ⛔ **An export's instance**, rendering in step — TASK-368.
type OfflineVoice = Voice<Offline>;

impl<P: Renders> Voice<P> {
    /// ⛔ **Two pointer clones and a `u32`.** Everything a block needs was
    /// allocated when the plugin loaded — see [`Hosted`].
    const fn new(shared: Arc<P>, latency: u32, keyed: bool, emitted: Option<u32>) -> Self {
        Self {
            shared,
            latency,
            keyed,
            emitted,
            notes_in: false,
            late: 0,
        }
    }

    /// ⛔ **The same voice, told whether the plugin has a note input** — see
    /// [`Self::notes_in`].
    const fn with_notes(mut self, notes_in: bool) -> Self {
        self.notes_in = notes_in;
        self
    }
}

impl Renders for Hosted {
    fn name(&self) -> &str {
        &self.name
    }

    /// ⛔⛔ **ONE BLOCK, THROUGH A PLUGIN IN ANOTHER PROCESS.**
    ///
    /// ⚠ **Silence rather than the previous block** on every path that cannot
    /// render: no plugin in the cell, the cell contended, a frame count past the
    /// scratch. ⛔ Leaving the caller's buffer alone would replay the last block
    /// at block rate, which is a buzz — `ProcessBlock::silence_outputs` says the
    /// same thing from the other side.
    fn render(
        &self,
        samples: &mut [f64],
        key: Option<&[f64]>,
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: &wavelyne_dsp::device::Context<'_>,
    ) -> u32 {
        // ⛔ **`try_lock`, never `lock`** — the same argument `VoiceCell::with`
        // makes, and for the same reason. ⚠ Two plans can hold this at once
        // (the retiring one and the live one) and only one is ever rendering,
        // so the only contention is the install/remove window. A block of
        // silence there is the honest answer; waiting is not.
        let Ok(mut scratch) = self.scratch.try_lock() else {
            samples.fill(0.0);
            return 0;
        };
        let mut late = 0;
        through_plugin(
            &mut scratch,
            samples,
            key,
            notes,
            events_out,
            context,
            |block| {
                // ⛔ **`with`, so a UI thread loading a plugin cannot stall the
                // audio callback** — see `VoiceCell::with`.
                self.cell
                    .with(|voice| {
                        voice.process(block);
                        // ⛔ TASK-361: what the notes it just played are owed.
                        late = voice.notes_late_by();
                    })
                    .is_some()
            },
        );
        late
    }
}

/// ⛔ The engine's note, as a plugin's event.
///
/// ⚠ **Channel zero.** Wavelyne's own note type carries no MIDI channel — a track
/// is the channel — and inventing one here would be a number with no meaning
/// that a plugin's channel filter could act on.
fn as_event(note: &wavelyne_dsp::device::TimedNote) -> Option<Event> {
    let sample_offset = note.frame;
    match note.message {
        // ⛔⛔ **A step's own fine pitch and pan are dropped here** (TASK-398C,
        // the Pattern Rack's graph: the note's `Place`). A plugin hears that
        // note in tune and centred. ▶ MIDI 1.0 has no per-note tuning or pan:
        // the nearest thing, the channel's pitch-bend and CC 10, would bend and
        // move every other note sounding on the track, and leave the next one
        // bent until a reset no step sends. ⛔ TASK-618: they go as the note's own
        // expression instead, after it ([`as_events`]).
        wavelyne_dsp::device::NoteMessage::On { note, velocity, .. } => Some(Event::NoteOn {
            sample_offset,
            channel: 0,
            key: note,
            velocity: f64::from(velocity),
        }),
        // ⛔⛔ **The release velocity, as CLAP and VST 3 both take it: `0.0 ..= 1.0`** —
        // TASK-437T (`wavelyne_host` hands the number to each format's own note-off). ⚠ A
        // release nobody gave goes out as it always did, at 0.0 — what a plugin hears from
        // every keyboard that senses no release. ⛔ Not MIDI's 64, nor 1.0: a plugin that maps
        // release velocity to a release time would hear a lift nobody made.
        wavelyne_dsp::device::NoteMessage::Off { note, velocity } => Some(Event::NoteOff {
            sample_offset,
            channel: 0,
            key: note,
            velocity: plugin_release(velocity),
        }),
        // ⛔⛔ **THE TRACK'S WHEELS, AS EVERY PLUGIN READS A KEYBOARD'S** —
        // TASK-381: MIDI's pitch-bend at the wheel's own place (the plugin
        // bends by its OWN range, set on its own panel), CC 1, and channel
        // pressure. `wavelyne_host` hands them to a CLAP as MIDI and to a
        // VST 3 through its `IMidiMapping`.
        wavelyne_dsp::device::NoteMessage::Channel(expression) => Some(match expression {
            wavelyne_dsp::device::Expression::Bend { position, .. } => Event::PitchBend {
                sample_offset,
                channel: 0,
                value: f64::from(position),
            },
            wavelyne_dsp::device::Expression::Modulation { amount } => Event::Controller {
                sample_offset,
                channel: 0,
                controller: 1,
                value: f64::from(amount),
            },
            wavelyne_dsp::device::Expression::Pressure { amount } => Event::ChannelPressure {
                sample_offset,
                channel: 0,
                value: f64::from(amount),
            },
            // ⛔ TASK-449: Wavelyne Glide's bend-range handshake (RPN 0,0), as MIDI's own
            // controllers — the seven bits back exactly (`Event::midi_bytes` rounds ×127).
            wavelyne_dsp::device::Expression::Controller { controller, value } => {
                Event::Controller {
                    sample_offset,
                    channel: 0,
                    controller: controller & 0x7F,
                    value: f64::from(value.min(127)) / 127.0,
                }
            }
        }),
        // ⚠ A note's own pressure, timbre and bend are its own expression
        // ([`as_events`], TASK-618); the rest — all-off, the pedal — has no
        // plugin event. ⛔ Never approximated as the whole channel's: a per-note
        // pressure turned into the channel's is a wrong expression on every
        // other note, which is worse than a missing one.
        _ => None,
    }
}

/// ⛔⛔ **A NOTE AS EVERY EVENT A PLUGIN HEARS FOR IT** — TASK-618: [`as_event`], then the
/// note's own expression — a step's fine pitch and pan after its strike, the roll's per-note
/// Mod Y (pressure) and Mod X (timbre), and a note's own bend — as
/// `Event::NoteExpression`, each for its key alone. `wavelyne_host` hands them to a CLAP as
/// note expressions and to a VST 3 as note expression values (pressure as poly pressure); a
/// plugin that takes none hears what it always did.
///
/// ⚠ `fine` is each key's fine pitch as it was struck: a note's own bend is heard on top of
/// it, because both formats' tuning is the whole offset, not a step. ⚠ A strike in tune and
/// in the middle sends nothing more, so a keyboard's notes are one event each as before.
fn as_events(
    note: &wavelyne_dsp::device::TimedNote,
    fine: &mut [f32; 128],
    mut push: impl FnMut(Event),
) {
    use wavelyne_dsp::device::NoteMessage;
    use wavelyne_host::device::NoteExpressionKind as Kind;
    if let Some(event) = as_event(note) {
        push(event);
    }
    let own = |key: u8, kind: Kind, value: f64| Event::NoteExpression {
        sample_offset: note.frame,
        channel: 0,
        key,
        kind,
        value: kind.clamp(value),
    };
    match note.message {
        NoteMessage::On {
            note: key, place, ..
        } if key <= MAX_KEY => {
            let struck = if place.fine.is_finite() {
                place.fine
            } else {
                0.0
            };
            fine[usize::from(key)] = struck;
            if struck != 0.0 {
                push(own(key, Kind::Tuning, f64::from(struck)));
            }
            if place.pan != 0.0 && place.pan.is_finite() {
                push(own(key, Kind::Pan, f64::from(place.pan).mul_add(0.5, 0.5)));
            }
        }
        NoteMessage::Pressure { note: key, amount } if key <= MAX_KEY => {
            push(own(key, Kind::Pressure, f64::from(amount)));
        }
        NoteMessage::Timbre { note: key, amount } if key <= MAX_KEY => {
            push(own(
                key,
                Kind::Brightness,
                f64::from(amount).mul_add(0.5, 0.5),
            ));
        }
        NoteMessage::Bend {
            note: key,
            semitones,
        } if key <= MAX_KEY && semitones.is_finite() => {
            let total = fine[usize::from(key)] + semitones;
            push(own(key, Kind::Tuning, f64::from(total)));
        }
        _ => {}
    }
}

/// ⛔⛔ **THE BLOCK'S NOTES AS THE EVENTS A PLUGIN IS HANDED** — TASK-618: each note with its
/// own expression ([`as_events`]), in time order, into `events_in` (cleared first), and ⚠ never
/// past `MAX_BLOCK_EVENTS`, the capacity reserved at load — this is the audio thread, and a
/// strike with its fine pitch and pan is three events.
///
/// ⛔⛔ **THE NOTES KEEP THEIR PLACES; A NOTE'S OWN EXPRESSION TAKES THE ROOM LEFT.** ▶ The cap
/// dropped whatever came after the list filled, so a block dense with a note's own pressure
/// pushed the note-off behind it out, and the plugin's note hung. A lost pressure is a value
/// one block stale; a lost note-off is a note that never ends. So everything [`as_event`]
/// makes — strikes, releases, the wheels — is counted first and always kept, and the
/// expressions are handed on only while there is room past them. ⚠ The engine hands a device
/// `MAX_BLOCK_NOTES` a block at most, below the cap (asserted below), so the notes always fit.
fn events_for(
    notes: &[wavelyne_dsp::device::TimedNote],
    fine: &mut [f32; 128],
    events_in: &mut Vec<Event>,
) {
    use wavelyne_host::device::MAX_BLOCK_EVENTS;
    events_in.clear();
    let kept = notes.iter().filter(|note| as_event(note).is_some()).count();
    let mut room = MAX_BLOCK_EVENTS.saturating_sub(kept);
    for note in notes {
        as_events(note, fine, |event| {
            if events_in.len() >= MAX_BLOCK_EVENTS {
                return;
            }
            if matches!(event, Event::NoteExpression { .. }) {
                if room == 0 {
                    return;
                }
                room -= 1;
            }
            events_in.push(event);
        });
    }
}

/// ⛔ **A block's notes always fit the events a plugin is handed** — see [`events_for`].
const _: () =
    assert!(wavelyne_dsp::device::MAX_BLOCK_NOTES <= wavelyne_host::device::MAX_BLOCK_EVENTS);

/// ⛔ **The highest note MIDI has.** Anything above it is not a pitch.
const MAX_KEY: u8 = 127;

/// ⛔ A plugin's event, as the engine's note — the direction TASK-089 records
/// into a clip.
///
/// ⛔⛔ **A KEY ABOVE 127 IS REFUSED, NOT WRAPPED.** ▶ A plugin is untrusted
/// code and `Event::NoteOn::key` is a `u8`, so it can be 200. `capture::pack`
/// stores a note in seven bits and `unpack` masks with `& 0x7F` — so 200 came
/// back as **72** and landed in the producer's clip as a wrong note, silently.
/// ⚠ `notes::NoteEvent::on` has clamped to `MAX_PITCH` since it was written;
/// this seam did not. Found by `/simplify`'s reuse pass, which noticed the two
/// types were identical *except* for the clamp.
///
/// ⛔ **Dropped rather than clamped**, because a note nobody asked for at pitch
/// 127 is as wrong as one at 72 — and out-of-range is a plugin misbehaving,
/// which is a thing to ignore rather than to guess at.
///
/// ⛔⛔ **AND ITS VELOCITY IS A LEVEL, 0 TO 1** — B-2 of the M2 closeout
/// review. ▶ It was cast straight to `f32`, so a NaN reached a stock voice as
/// a NaN gain and a stray 2.5 played two and a half times full scale. See
/// [`unit_velocity`]. ⚠ The note's frame is the plugin's own, and may lie past
/// the block it is handed on in — the rack puts it back inside
/// (`wavelyne_audio::rack`), the one door every hosted device's notes leave by.
fn as_note(event: &Event) -> Option<wavelyne_dsp::device::TimedNote> {
    match *event {
        Event::NoteOn {
            sample_offset,
            key,
            velocity,
            ..
        } if key <= MAX_KEY => Some(wavelyne_dsp::device::TimedNote {
            frame: sample_offset,
            message: wavelyne_dsp::device::NoteMessage::on(key, unit_velocity(velocity)),
        }),
        Event::NoteOff {
            sample_offset,
            key,
            velocity,
            ..
        } if key <= MAX_KEY => Some(wavelyne_dsp::device::TimedNote {
            frame: sample_offset,
            // ⛔ TASK-437T: its release velocity kept — see [`engine_release`].
            message: wavelyne_dsp::device::NoteMessage::off_with(key, engine_release(velocity)),
        }),
        _ => None,
    }
}

/// ⛔ **The engine's release velocity as a plugin's note-off takes it** — TASK-437T. ⚠ The
/// release nobody gave (`NoteMessage::DEFAULT_RELEASE`) is 0.0, as it always went out; anything
/// not a number, nothing.
fn plugin_release(velocity: f32) -> f64 {
    if velocity == wavelyne_dsp::device::NoteMessage::DEFAULT_RELEASE || !velocity.is_finite() {
        0.0
    } else {
        f64::from(velocity.clamp(0.0, 1.0))
    }
}

/// ⛔ **A plugin's release velocity as the engine's** — TASK-437T, [`plugin_release`]'s
/// inverse. ⚠ Untrusted, like its note-on's: a 0.0 (what nearly every plugin sends), anything
/// below it and a NaN are the release nobody gave; past 1.0 is the fastest.
#[allow(clippy::cast_possible_truncation)]
fn engine_release(velocity: f64) -> f32 {
    if velocity > 0.0 {
        velocity.min(1.0) as f32
    } else {
        wavelyne_dsp::device::NoteMessage::DEFAULT_RELEASE
    }
}

/// ⛔ **A plugin's note-on velocity as the engine's**: clamped to 1/127–1, and
/// a NaN — which has no direction to clamp in — at full velocity. ⚠ Never
/// zero: a note the plugin plainly sent is heard and recorded, and a
/// zero-velocity note-on is a release to a clip (`capture`'s `wire_velocity`
/// writes it as 0) — so a −0.5, a −∞ or a 0 is the softest note MIDI has (the
/// review of B-2). A note-off's velocity is [`engine_release`]'s.
#[allow(clippy::cast_possible_truncation)]
fn unit_velocity(velocity: f64) -> f32 {
    /// The softest note-on there is: velocity 1 of 127.
    const SOFTEST: f64 = 1.0 / 127.0;
    if velocity.is_nan() {
        1.0
    } else {
        velocity.clamp(SOFTEST, 1.0) as f32
    }
}

impl<P: Renders + 'static> ForeignDevice for Voice<P> {
    /// ⛔ One block — see [`Renders::render`].
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: wavelyne_dsp::device::Context,
    ) {
        self.late = self
            .shared
            .render(samples, None, notes, events_out, &context);
    }

    /// ⛔⛔ **A BLOCK WITH ANOTHER TRACK ON THE PLUGIN'S SIDE CHAIN** —
    /// TASK-361H. The same voice and scratch, and the key in lanes of its own.
    fn process_foreign_keyed(
        &mut self,
        samples: &mut [f64],
        key: &[f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: wavelyne_dsp::device::Context,
    ) {
        self.late = self
            .shared
            .render(samples, Some(key), notes, events_out, &context);
    }

    fn takes_key(&self) -> bool {
        self.keyed
    }

    fn takes_notes(&self) -> bool {
        self.notes_in
    }

    fn emitted_notes_late_by(&self) -> Option<u32> {
        self.emitted
    }

    fn notes_late_by(&self) -> u32 {
        self.late
    }

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn name(&self) -> &str {
        self.shared.name()
    }
}

/// ⛔⛔ **ONE BLOCK OF THE ENGINE'S PLANAR `f64`, THROUGH A PLUGIN'S
/// PER-CHANNEL `f32`, AND BACK** — the live voice's and an export's, one copy
/// (TASK-368: the export's voice is the second caller, and the recipe written
/// twice is the shape this file was made to close).
///
/// ⚠ `render` hands the block to the plugin and answers whether it did; on
/// `false`, and on a frame count past the scratch, the block is silence.
fn through_plugin(
    scratch: &mut Scratch,
    samples: &mut [f64],
    key: Option<&[f64]>,
    notes: &[wavelyne_dsp::device::TimedNote],
    events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
    context: &wavelyne_dsp::device::Context<'_>,
    render: impl FnOnce(&mut ProcessBlock<'_, '_>) -> bool,
) {
    let frames = samples.len() / CHANNELS;

    // ⛔⛔ **ZERO FRAMES IS A NOTE DEVICE, NOT AN ERROR.**
    //
    // ▶ **This guard read `frames == 0 || frames > MAX_BLOCK_FRAMES` and
    // returned, and that made every hosted MIDI EFFECT silently pass
    // through.** `DeviceRack::process_note_chain` calls
    // `process_foreign(&mut [], stream.input(), …)` — no audio at all,
    // because a `Domain::Note` device sits between the arrangement and the
    // instrument and there is no sound yet to be an effect on. So an
    // arpeggiator, a chord device or Freally MIDI Master used as a MIDI
    // effect never received its notes and never emitted any.
    //
    // ⚠ **And the gate was green over it.** `rack.rs`'s stub has no such
    // guard, so `a_foreign_note_device_in_a_chain_rewrites_the_notes` tested
    // a path the real adapter did not take — *every piece correct, nothing
    // joining them, and the test agreeing*, which is the shape this file's
    // own header was written to close. ⛔ Found by `/security-review`.
    //
    // ⛔⛔ **AND ZERO FRAMES WAS STILL NO TIME** — TASK-361. Past this guard
    // the block reached the sandbox zero frames long, and both hosts answer
    // such a block without calling the plugin, so a hosted note device was
    // never run at all. `process_note_chain` now hands it the block's length
    // in silence; zero stays legal here, and means what it says.
    if frames > MAX_BLOCK_FRAMES {
        samples.fill(0.0);
        return;
    }

    // ── The engine's planar f64 becomes the plugin's per-channel f32 ────
    //
    // ⚠ A no-op at zero frames, which is exactly right: a note device is
    // given no audio and the loop below runs no iterations.
    narrow(samples, frames, &mut scratch.inputs);
    // ⛔ TASK-361H: and the side chain the same way, into lanes of its own —
    // which a plugin is given only when it has a side chain (`Scratch::keys`).
    let keyed = match key {
        Some(key) if scratch.keys.len() >= CHANNELS => {
            narrow(key, frames, &mut scratch.keys);
            true
        }
        _ => false,
    };

    // ⛔ TASK-618: each note with its own expression — see `events_for`.
    let Scratch {
        events_in, fine, ..
    } = &mut *scratch;
    events_for(notes, fine, events_in);
    scratch.events_out.clear();

    let rendered = {
        // ⚠ **Stack arrays, not `Vec`s.** `CHANNELS` is a constant, so the
        // slice-of-slices a `ProcessBlock` wants is built on the stack — which
        // is what keeps this function allocation-free.
        let (first_in, rest_in) = scratch.inputs.split_at_mut(1);
        let (first_out, rest_out) = scratch.outputs.split_at_mut(1);
        let inputs: [&[f32]; CHANNELS] = [&first_in[0][..frames], &rest_in[0][..frames]];
        let keys: [&[f32]; CHANNELS] = if keyed {
            [&scratch.keys[0][..frames], &scratch.keys[1][..frames]]
        } else {
            [&[], &[]]
        };
        let mut outputs: [&mut [f32]; CHANNELS] =
            [&mut first_out[0][..frames], &mut rest_out[0][..frames]];

        let mut block = ProcessBlock {
            frames,
            inputs: &inputs,
            // ⚠ No lanes at all without a key: the sandbox then feeds the
            // plugin's side-chain bus silence, as a DAW does with none routed.
            key: if keyed { &keys } else { &[] },
            outputs: &mut outputs,
            events_in: &scratch.events_in,
            events_out: &mut scratch.events_out,
            transport: transport_from(context),
        };
        render(&mut block)
    };

    if !rendered {
        samples.fill(0.0);
        return;
    }

    // ⚠ Also a no-op at zero frames — see the guard above.
    for (lane, row) in scratch.outputs.iter().enumerate() {
        for frame in 0..frames {
            samples[lane * frames + frame] = f64::from(row[frame]);
        }
    }

    // ⛔ **And what the plugin EMITTED.** This is the four-stage pipeline's
    // missing consumer: `events_out` was drained from the plugin, carried
    // across the pipe, and dropped because nothing in the engine had
    // anywhere to put it.
    //
    // ⛔⛔ **BOUNDED BY THE CALLER'S CAPACITY, AND THAT IS A REAL-TIME
    // RULE.** ▶ This line was an unbounded `extend`, and the two buffers it
    // writes into are reserved to 64 (`graph.rs`) and 256 (`rack.rs`) while
    // `EventList` is bounded at **512** — so a hosted arpeggiator emitting a
    // dense bar reallocated a `Vec` inside the audio callback. ⚠ Found by
    // `/simplify`; see `ForeignDevice::process_foreign`, which now says so.
    //
    // ⚠ **The remainder is DROPPED, not grown into.** A dropped note is a
    // thing a producer can be told about; a `malloc` at 2.6 ms is a click
    // nobody can explain.
    let room = events_out.capacity().saturating_sub(events_out.len());
    events_out.extend(
        scratch
            .events_out
            .as_slice()
            .iter()
            .filter_map(as_note)
            .take(room),
    );
}

/// ⚠ **The engine's planar `f64`, as a plugin's per-channel `f32`** — `frames`
/// per lane, into `rows` (each at least `frames` long). One conversion for the
/// signal and a side chain (TASK-361H). ⚠ A source shorter than the block is
/// silence past its end, never a read past it. The audio thread: slices only.
#[allow(clippy::cast_possible_truncation)]
fn narrow(planar: &[f64], frames: usize, rows: &mut [Vec<f32>]) {
    for (lane, row) in rows.iter_mut().enumerate() {
        let from = planar.get(lane * frames..).unwrap_or_default();
        let from = &from[..from.len().min(frames)];
        for (slot, &value) in row.iter_mut().zip(from) {
            *slot = value as f32;
        }
        row[from.len()..frames].fill(0.0);
    }
}

/// ⛔⛔ **THE APPLICATION'S ANSWER TO "WHOSE PLUGINS?"**
///
/// ⚠ Borrows the map for as long as one plan is being built, which is a
/// UI-thread operation. See [`wavelyne_audio::mixer::Voices`].
pub struct HostedVoices<'a> {
    /// The loaded plugins.
    pub voices: &'a VoiceMap,
}

impl wavelyne_audio::mixer::Voices for HostedVoices<'_> {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        let id = DeviceId::from_bytes(key);
        let map = self.voices.lock().ok()?;
        let shared = map.get(&id)?;
        // ⛔ **Not loaded is a real answer**, not a failure: a `.wavelyne` file
        // opened on a machine without this plugin plays with that device silent
        // and its recorded latency still keeping the track aligned. See
        // `HostedSlot::latency`.
        // ⛔ **`latency_samples`, not `with`.** `VoiceCell::with` is the audio
        // thread's primitive — it drops on contention — and this is the UI
        // thread. Using it here made a momentarily busy cell answer "no plugin",
        // which this function turns into a missing-plugin placeholder: a plugin
        // flickering out of the mix on the 50 Hz automation rebuild, with no
        // fault reported anywhere. ⚠ Found by `/simplify`.
        let latency = shared.cell.latency_samples()?;
        // ⛔ IT4 — what this plan compensates, so the poll can tell when the
        // plugin has moved away from it.
        shared.seen.store(latency, Ordering::Relaxed);
        // ⛔ **Two pointer clones and a `u32`.** This used to allocate ~128 kB of
        // scratch and `format!` a name **per plugin, per plan rebuild** — fifty
        // times a second while the transport rolls. See `Hosted`.
        Some(Box::new(
            HostedVoice::new(
                Arc::clone(shared),
                latency,
                shared.takes_key(),
                // ⛔ The review of B-1: its notes are as late as the block it runs
                // behind — never its own delay, which `latency` counts too.
                shared.emits_notes().then(|| shared.runs_behind()),
            )
            .with_notes(shared.takes_notes()),
        ))
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-368 — AN EXPORT'S OWN PLUGINS
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **How many of an export's plugins start at once.** ⚠ A bound, not a
/// feature: each is a process loading its own copy of whatever the plugin
/// loads, and a sampler's library read eight times over at once is a disk the
/// rest of the machine cannot use.
const OFFLINE_STARTS_AT_ONCE: usize = 4;

/// ⛔ **The block an export's instance is primed with**, once it is running —
/// so the delay its plan compensates is the one it reports WHILE RUNNING. ⚠ A
/// plugin's delay can differ between loaded and active (a linear-phase mode is
/// the ordinary case), and the load-time figure is the only other one there is.
const PRIME_FRAMES: usize = 64;

/// ⛔ **One hosted device an export starts a plugin of its own for.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflinePlugin {
    /// The project's device — the key the export's plans ask for.
    pub device: DeviceId,
    /// What the producer calls it: the name the project records.
    pub name: String,
    /// Which format the file on this machine is.
    pub format: wavelyne_host::device::PluginFormat,
    /// That file.
    pub path: String,
    /// The plugin's id inside it.
    pub uid: String,
    /// ⛔ **The state it starts from** — what the session's own instance holds
    /// NOW when it answered, else what the project saved. ⚠ The live one is what
    /// the producer is hearing; the saved one is from their last Save.
    pub state: Vec<u8>,
}

/// ⛔ **An export's plugins before any has started**: the ones to start, and
/// the ones it renders without — with why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct OfflinePlan {
    /// Found on this machine.
    pub start: Vec<OfflinePlugin>,
    /// Not on this machine.
    pub absent: Vec<(DeviceId, String)>,
}

/// ⛔⛔ **WHICH PLUGINS AN EXPORT RUNS, FROM WHERE, AND WITH WHAT STATE.**
///
/// `live` asks the session's own instance of a device for the state it holds
/// NOW, and the plugin it is ([`Captured`]) — `None` for one that is not
/// running here, which then starts from what the project saved, as does one
/// whose instance is another plugin than the device now is (F3-3). ⚠ A device the producer switched off is not started: it
/// is not in the mix live either, and the projection leaves it out of every
/// plan.
///
/// ⚠ **Asked only of the devices that will start**, and
/// [`OFFLINE_STARTS_AT_ONCE`] at a time ([`at_most`]): each answer is a round
/// trip to a plugin's own process, and a switched-off or missing device's
/// state is thrown away. ⚠ The bytes are MOVED into the plan, never copied —
/// a sampler's state can be megabytes.
#[must_use]
pub fn offline_plan(
    project: &wavelyne_project::Project,
    index: &wavelyne_host::scan::PluginIndex,
    live: impl Fn(DeviceId) -> Option<Captured> + Sync,
) -> OfflinePlan {
    let mut plan = OfflinePlan::default();
    let mut found: Vec<(OfflinePlugin, &wavelyne_project::track::Device)> = Vec::new();
    for track in project.tracks() {
        for device in track.chain.devices.iter().filter(|device| device.enabled) {
            let Some((_, identity)) = wavelyne_host::identity::hosted_identity(&device.kind)
            else {
                continue;
            };
            match wavelyne_host::identity::resolve(&device.kind, index) {
                Some(wavelyne_host::identity::Resolution::Found { descriptor, .. }) => {
                    found.push((
                        OfflinePlugin {
                            device: device.id,
                            name: identity.name.clone(),
                            format: descriptor.format,
                            path: descriptor.path.clone(),
                            uid: descriptor.identity.uid.clone(),
                            state: Vec::new(),
                        },
                        device,
                    ));
                }
                Some(wavelyne_host::identity::Resolution::Missing { .. }) => plan
                    .absent
                    .push((device.id, "it is not on this machine".to_owned())),
                None => {}
            }
        }
    }
    let states = at_most(&found, OFFLINE_STARTS_AT_ONCE, |(plugin, _)| {
        live(plugin.device)
    });
    plan.start = found
        .into_iter()
        .zip(states)
        .map(|((mut plugin, device), state)| {
            // ⛔ F3-3: the live state of the plugin this device IS — never of
            // the one a sandbox still runs under its id after a peer's swap.
            plugin.state = state
                .flatten()
                .and_then(|captured| state_for(&device.kind, captured))
                .unwrap_or_else(|| device.state.clone());
            plugin
        })
        .collect();
    plan
}

/// ⛔ **`work` over every item, at most `workers` at once, the answers in the
/// items' order** — an export's plugins asked for their states, then started.
///
/// ⚠ **A pool, not batches.** It started `workers` at a time and waited for
/// all of them before the next, so one sampler reading its library held up the
/// three behind it — seconds the export bar spends on *Starting plugins*.
/// ⚠ An answer whose work panicked is `None`, and the rest still run: one
/// plugin's crash is that plugin's.
fn at_most<T: Sync, R: Send>(
    items: &[T],
    workers: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<Option<R>> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let answers: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers.min(items.len()) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(at) else {
                    break;
                };
                let answer =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(item))).ok();
                if let Ok(mut slot) = answers[at].lock() {
                    *slot = answer;
                }
            });
        }
    });
    answers
        .into_iter()
        .map(|answer| answer.into_inner().ok().flatten())
        .collect()
}

/// ⛔ **How the product starts one of an export's plugins**: a sandbox of its
/// own, the plugin loaded into it.
///
/// ⚠ **Not `load_device`, on purpose.** That door writes the delay it reports
/// back into the project and installs its voice where the LIVE graph finds it —
/// both wrong for an export's instance, which runs in step with the render (no
/// block behind, so a different delay) and must never reach the audio thread.
///
/// # Errors
/// Whatever the sandbox reports.
pub fn spawn_offline(
    plugin: &OfflinePlugin,
) -> Result<Sandbox, wavelyne_host::device::DeviceError> {
    Sandbox::spawn(
        plugin.format,
        std::path::Path::new(&plugin.path),
        &plugin.uid,
        wavelyne_host::sandbox::DEFAULT_WATCHDOG,
    )
}

/// ⛔ **One running instance of an export's**, shared by every plan that export
/// builds — see [`OfflineVoices`].
struct Offline {
    /// What the producer calls it.
    name: String,
    /// The rate and block size it runs at — the export's.
    activation: wavelyne_host::device::Activation,
    /// ⚠ **Control half and voice together**, never split: an export's
    /// instance is rendered on the export's own thread and nowhere else, so the
    /// voice the live design hands to the audio thread stays here.
    sandbox: Mutex<Sandbox>,
    /// Its per-block scratch, allocated once.
    scratch: Mutex<Scratch>,
    /// ⚠ Whether it has processed a block since it was last (re)activated —
    /// [`wavelyne_app::bounce::Plugins::rewind`] resets only the ones that have.
    used: AtomicBool,
    /// ⛔ **Why it stopped**, once it has — the first reason, kept.
    failed: Mutex<Option<String>>,
}

impl Offline {
    /// ⛔ **Started for an export**: loaded, handed its state, told it renders
    /// offline, activated at the export's rate and primed.
    fn start(
        plugin: &OfflinePlugin,
        activation: wavelyne_host::device::Activation,
        spawn: &(impl Fn(&OfflinePlugin) -> Result<Sandbox, wavelyne_host::device::DeviceError> + Sync),
    ) -> Result<Self, String> {
        use wavelyne_host::device::Device as _;
        let mut sandbox = spawn(plugin).map_err(|error| format!("it would not start: {error}"))?;
        if !plugin.state.is_empty() {
            // ⚠ A refusal is reported and not fatal: the session's own instance
            // refused the same state when it loaded, and plays at its defaults
            // too — so the export still sounds like the session.
            if let Err(error) = sandbox.load_state(&plugin.state) {
                eprintln!(
                    "[export] {}: the saved state was refused, so it renders at its defaults: {error}",
                    plugin.name
                );
            }
        }
        match sandbox.set_offline(true) {
            Ok(true) => {}
            Ok(false) => eprintln!(
                "[export] {} cannot be told it renders offline, so it renders as it plays live",
                plugin.name
            ),
            Err(error) => return Err(format!("it stopped answering: {error}")),
        }
        sandbox.activate(activation).map_err(|error| {
            format!("it would not run at {} Hz: {error}", activation.sample_rate)
        })?;
        // ⚠ Key lanes only for a plugin with a side chain — see `Scratch::keys`.
        let mut scratch = Scratch::new();
        if sandbox.state().key_channels() > 0 {
            scratch.make_keys();
        }
        let offline = Self {
            name: plugin.name.clone(),
            activation,
            sandbox: Mutex::new(sandbox),
            scratch: Mutex::new(scratch),
            used: AtomicBool::new(false),
            failed: Mutex::new(None),
        };
        offline.prime()?;
        Ok(offline)
    }

    /// ⛔ **One short block of silence**, so the plugin reports the delay it has
    /// while running — see [`PRIME_FRAMES`].
    fn prime(&self) -> Result<(), String> {
        let silence = [0.0_f32; PRIME_FRAMES];
        let mut left = [0.0_f32; PRIME_FRAMES];
        let mut right = [0.0_f32; PRIME_FRAMES];
        let mut events_out = EventList::new();
        let inputs: [&[f32]; CHANNELS] = [&silence, &silence];
        let mut outputs: [&mut [f32]; CHANNELS] = [&mut left, &mut right];
        let mut block = ProcessBlock {
            frames: PRIME_FRAMES,
            inputs: &inputs,
            key: &[],
            outputs: &mut outputs,
            events_in: &[],
            events_out: &mut events_out,
            transport: TransportInfo::default(),
        };
        self.lock_sandbox()
            .process_offline(&mut block)
            .map_err(|error| format!("it stopped answering: {error}"))
    }

    /// ⛔ **Back where a fresh render starts** — activated again, which is
    /// where a plugin drops its tails and its held voices, and primed again.
    fn rewind(&self) -> Result<(), String> {
        use wavelyne_host::device::Device as _;
        self.lock_sandbox()
            .activate(self.activation)
            .map_err(|error| format!("it would not start again for the next file: {error}"))?;
        self.prime()
    }

    /// ⚠ This instance's sandbox. A poisoned lock is a panic mid-block; the
    /// sandbox is still the best description of the plugin there is.
    fn lock_sandbox(&self) -> MutexGuard<'_, Sandbox> {
        self.sandbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// ⛔ It stopped — the first reason is the one kept.
    fn fail(&self, why: String) {
        let mut failed = self
            .failed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if failed.is_none() {
            eprintln!("[export] {}: {why}", self.name);
            *failed = Some(why);
        }
    }

    /// Why it stopped, if it has.
    fn failure(&self) -> Option<String> {
        self.failed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// ⛔⛔ **AN EXPORT'S PLUGINS — ITS OWN INSTANCES, IN STEP WITH THE RENDER** —
/// TASK-368.
///
/// ▶ `wavelyne_app::bounce` was handed `NoVoices`, so every bounce, stem and
/// master came out without one VST 3 or CLAP on the session. ⛔ **Not the
/// session's [`HostedVoices`]**: those voices belong to the live audio thread,
/// and two plans holding one plugin is two blocks racing for one pipe — the
/// live mix with holes where the export took its blocks, and an export with
/// the live mix spliced into it.
///
/// ⚠ **So an export starts its own**: one sandbox per plugin — the same
/// `wavelyne-hostproc`, one process per instance, over the same framed pipe —
/// loaded with the state the session's instance holds now, told it renders
/// offline, activated at the export's rate, and **closed when this is dropped**
/// — when the export ends, whether it finished or refused.
///
/// ⛔ **In step, not one block behind.** The live design runs a plugin one block
/// behind because the audio thread may never wait; an export may, and must:
/// it renders as fast as the machine allows, so the child is always late, and
/// its blocks are not all one size. Each block is sent and its own answer
/// waited for (`Sandbox::process_offline`), so a plugin's delay in an export is
/// its own, compensated like any device's.
///
/// ⚠ **One instance renders every file of the export** — the mix, then each
/// stem — shared by every plan through an `Arc`, as the live cell is, and
/// rewound before each file ([`wavelyne_app::bounce::Plugins::rewind`]).
///
/// ⚠ `Default` is an export that starts no plugin — one that writes no audio.
#[derive(Default)]
pub struct OfflineVoices {
    running: HashMap<DeviceId, Arc<Offline>>,
    /// The plugins this export renders without, and why.
    absent: HashMap<DeviceId, String>,
}

impl OfflineVoices {
    /// ⛔⛔ **START AN EXPORT'S PLUGINS** — at most [`OFFLINE_STARTS_AT_ONCE`] at
    /// once ([`at_most`]), each at `sample_rate`, through `spawn`
    /// ([`spawn_offline`] in the product; a stand-in child in the gates).
    ///
    /// ⚠ **A plugin that will not start is not an error.** It renders as a
    /// missing-plugin placeholder — its slot left out of the audio path, its
    /// recorded delay still counted — and
    /// [`wavelyne_app::bounce::Plugins::absent`] names it, which is how the
    /// README says what the export is missing.
    #[must_use]
    pub fn start(
        plan: OfflinePlan,
        sample_rate: u32,
        spawn: impl Fn(&OfflinePlugin) -> Result<Sandbox, wavelyne_host::device::DeviceError> + Sync,
    ) -> Self {
        let activation = wavelyne_host::device::Activation {
            sample_rate: f64::from(sample_rate),
            max_block_frames: MAX_BLOCK_FRAMES as u32,
        };
        let mut voices = Self {
            running: HashMap::new(),
            absent: plan.absent.into_iter().collect(),
        };
        let started = at_most(&plan.start, OFFLINE_STARTS_AT_ONCE, |plugin| {
            Offline::start(plugin, activation, &spawn)
        });
        for (plugin, outcome) in plan.start.iter().zip(started) {
            let device = plugin.device;
            match outcome.unwrap_or_else(|| Err("it would not start".to_owned())) {
                Ok(offline) => {
                    voices.running.insert(device, Arc::new(offline));
                }
                Err(why) => {
                    eprintln!("[export] {device}: {why}");
                    voices.absent.insert(device, why);
                }
            }
        }
        voices
    }
}

impl wavelyne_audio::mixer::Voices for OfflineVoices {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        let shared = self.running.get(&DeviceId::from_bytes(key))?;
        // ⚠ One that stopped is a placeholder for the rest of the export — the
        // same answer as one that never started.
        if shared.failure().is_some() {
            return None;
        }
        // ⛔ **Its own delay, no block added** — an export's instance runs in
        // step with the render. See `Sandbox::process_offline`.
        // ⛔ The review of B-1: and what it emits is not late at all — in
        // step, whatever delay its sound has.
        let (latency, keyed, emitted, notes_in) = {
            let sandbox = shared.lock_sandbox();
            (
                sandbox.state().latency(),
                sandbox.state().key_channels() > 0,
                sandbox.state().emits_notes().then_some(0),
                // ⛔ An export hands an effect's note input its track's notes, as the mix does.
                sandbox.state().takes_notes(),
            )
        };
        Some(Box::new(
            OfflineVoice::new(Arc::clone(shared), latency, keyed, emitted).with_notes(notes_in),
        ))
    }
}

impl wavelyne_app::bounce::Plugins for OfflineVoices {
    /// ⛔⛔ **Only an instance that played, and never one that stopped** —
    /// B-10 of the M2 closeout review. ▶ `render` marks an instance played
    /// before the block that then times out, so this activated a plugin the
    /// export had already given up on: one more request to a child that
    /// answers nothing, and the whole watchdog waited out against it before
    /// every file after. ⚠ One that stopped is a placeholder for the rest of
    /// the export (`take`), so there is nothing to rewind.
    fn rewind(&mut self) {
        for offline in self.running.values() {
            if offline.used.swap(false, Ordering::Relaxed) && offline.failure().is_none() {
                if let Err(why) = offline.rewind() {
                    offline.fail(why);
                }
            }
        }
    }

    fn absent(&self, key: [u8; 16]) -> Option<String> {
        let device = DeviceId::from_bytes(key);
        if let Some(why) = self.absent.get(&device) {
            return Some(why.clone());
        }
        match self.running.get(&device) {
            Some(offline) => offline.failure(),
            None => Some("it was not started for this export".to_owned()),
        }
    }
}

/// ⛔ **Closed when the export ends, whether it finished or refused** — on a
/// thread of their own, because each shutdown gives its plugin half a second
/// to exit politely, and the producer's export has already finished.
impl Drop for OfflineVoices {
    fn drop(&mut self) {
        let running: Vec<Arc<Offline>> = self.running.drain().map(|(_, offline)| offline).collect();
        if running.is_empty() {
            return;
        }
        // ⚠ A thread that would not start drops them here instead — slower,
        // never lost: the last `Arc` dropping a `Sandbox` is its shutdown.
        let closing = std::thread::Builder::new()
            .name("wavelyne-export-plugins".to_owned())
            .spawn(move || drop(running));
        drop(closing);
    }
}

/// ⛔ **An export's instance, in step** — the twin of the live cell's render,
/// as an [`OfflineVoice`] sees it.
impl Renders for Offline {
    fn name(&self) -> &str {
        &self.name
    }

    fn render(
        &self,
        samples: &mut [f64],
        key: Option<&[f64]>,
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: &wavelyne_dsp::device::Context<'_>,
    ) -> u32 {
        self.used.store(true, Ordering::Relaxed);
        // ⚠ `lock`, not `try_lock`: this is the export's thread, never the
        // audio thread, and waiting is what it is for.
        let mut scratch = self
            .scratch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        through_plugin(
            &mut scratch,
            samples,
            key,
            notes,
            events_out,
            context,
            |block| match self.lock_sandbox().process_offline(block) {
                Ok(()) => true,
                Err(error) => {
                    self.fail(format!("it stopped answering during the export: {error}"));
                    false
                }
            },
        );
        // ⚠ In step: its notes belong to the block they came back in.
        0
    }
}

/// ⛔⛔ **THE TRANSPORT A HOSTED PLUGIN IS HANDED, FROM WAVELYNE'S OWN.**
///
/// ▶ Owner, 2026-09-04: *"does the playahead on VST3's & CLAP's match my DAW's
/// playahead?"* — the beat position always did. Five fields beside it did not:
/// `position_seconds` was `0.0` while CLAP was told `HAS_SECONDS_TIMELINE`, the
/// loop was `0.0 .. 0.0` while VST 3 declared `kCycleValid` **unconditionally**,
/// the meter was hardcoded `4/4`, and `recording` was hardcoded `false`.
///
/// ⚠ **Lifted out of the audio callback so it can be gated.** It was ten lines
/// of struct literal inside a closure inside `process`, which is why nothing
/// ever checked it.
fn transport_from(context: &wavelyne_dsp::device::Context<'_>) -> TransportInfo {
    // ⚠ **One tick-to-beat conversion, used by three fields.** They were three
    // separate expressions and two of them were the constant `0.0`.
    #[allow(clippy::cast_precision_loss)]
    let to_beats = |ticks: u64| {
        if context.ppq == 0 {
            0.0
        } else {
            ticks as f64 / f64::from(context.ppq)
        }
    };
    let beats = to_beats(context.playhead_ticks);
    let loop_beats = context
        .loop_span
        .map(|(start, end)| (to_beats(start), to_beats(end)));
    // ⚠ One destructure rather than three: `is_some` plus two `map_or`s over
    // the same `Option` is the same match written out three times.
    let (loop_start_beats, loop_end_beats) = loop_beats.unwrap_or((0.0, 0.0));
    let loop_seconds = context.loop_seconds.unwrap_or((0.0, 0.0));
    TransportInfo {
        playing: context.rolling,
        recording: context.recording,
        looping: context.loop_span.is_some(),
        position_beats: beats,
        // ⛔⛔ **THE TEMPO MAP'S ANSWER, NOT THIS FUNCTION'S.**
        //
        // ⚠ It was `beats * 60 / tempo_bpm`, which is only right while the tempo
        // is constant — a map with two points or a ramp makes it disagree with
        // the seconds the producer is reading off the transport, and CLAP is told
        // `HAS_SECONDS_TIMELINE`. `Context::position_seconds` comes from
        // `Transport::seconds()`, which is the one clock.
        position_seconds: context.position_seconds,
        tempo: context.tempo_bpm,
        time_sig_numerator: context.time_sig.0,
        time_sig_denominator: context.time_sig.1,
        // ⚠ Ticks to beats through the project's own `ppq`, exactly as the
        // playhead is — the loop and the position have to be in one unit or a
        // plugin's loop lands somewhere the producer's does not.
        loop_start_beats,
        loop_end_beats,
        // ⚠ The tempo map's answer, carried from the engine — never
        // `beats * 60 / tempo`, which is right only at a constant tempo while
        // CLAP is told `HAS_SECONDS_TIMELINE` over exactly these two fields.
        loop_start_seconds: loop_seconds.0,
        loop_end_seconds: loop_seconds.1,
    }
}

#[cfg(test)]
mod tests {

    /// ⛔⛔ **THE TRACK'S WHEELS REACH A HOSTED PLUGIN** — TASK-381. ▶ They
    /// were dropped here with every other non-note: a keyboard's pitch wheel,
    /// mod wheel and aftertouch moved nothing in a hosted instrument.
    #[test]
    fn the_tracks_wheels_become_a_plugins_events() {
        use wavelyne_dsp::device::{Expression, NoteMessage, TimedNote};
        use wavelyne_host::device::Event;
        let at = |message| TimedNote { frame: 7, message };
        assert_eq!(
            super::as_event(&at(NoteMessage::Channel(Expression::Bend {
                semitones: -6.0,
                position: -0.5,
            }))),
            Some(Event::PitchBend {
                sample_offset: 7,
                channel: 0,
                value: -0.5,
            }),
            "⛔ a bend must reach a plugin as where the wheel is, for its own range"
        );
        assert_eq!(
            super::as_event(&at(NoteMessage::Channel(Expression::Modulation {
                amount: 1.0
            }))),
            Some(Event::Controller {
                sample_offset: 7,
                channel: 0,
                controller: 1,
                value: 1.0,
            })
        );
        assert_eq!(
            super::as_event(&at(NoteMessage::Channel(Expression::Pressure {
                amount: 0.25
            }))),
            Some(Event::ChannelPressure {
                sample_offset: 7,
                channel: 0,
                value: 0.25,
            })
        );
    }

    /// ⛔⛔ **A NOTE'S OWN EXPRESSION REACHES A HOSTED PLUGIN, FOR ITS KEY ALONE** — TASK-618:
    /// a step's fine pitch and pan after its strike, the roll's per-note Mod Y and Mod X as
    /// pressure and timbre, and a note's own bend on top of its fine pitch — each a
    /// `NoteExpression` for its key, never the channel's wheel. A strike in tune and centred is
    /// one event, as before.
    #[test]
    fn a_notes_own_expression_reaches_a_plugin_for_its_key_alone() {
        use wavelyne_dsp::device::{NoteMessage, Place, TimedNote};
        use wavelyne_host::device::{Event, NoteExpressionKind as Kind};
        let mut fine = [0.0_f32; 128];
        let heard = |message, fine: &mut [f32; 128]| {
            let mut out = Vec::new();
            super::as_events(&TimedNote { frame: 4, message }, fine, |event| {
                out.push(event)
            });
            out
        };
        let own = |key, kind, value| Event::NoteExpression {
            sample_offset: 4,
            channel: 0,
            key,
            kind,
            value,
        };
        // ⚠ A keyboard's strike: the note-on alone.
        assert_eq!(
            heard(NoteMessage::on(60, 0.5), &mut fine),
            vec![Event::NoteOn {
                sample_offset: 4,
                channel: 0,
                key: 60,
                velocity: 0.5,
            }]
        );
        // ⛔ A step's fine pitch and pan, after its strike.
        let placed = NoteMessage::On {
            note: 62,
            velocity: 1.0,
            place: Place {
                pan: -0.5,
                fine: 0.25,
            },
        };
        let events = heard(placed, &mut fine);
        assert_eq!(events.len(), 3, "{events:?}");
        assert_eq!(events[1], own(62, Kind::Tuning, 0.25));
        assert_eq!(events[2], own(62, Kind::Pan, 0.25));
        // ⛔ The roll's per-note Mod Y and Mod X.
        assert_eq!(
            heard(
                NoteMessage::Pressure {
                    note: 62,
                    amount: 0.75
                },
                &mut fine
            ),
            vec![own(62, Kind::Pressure, 0.75)]
        );
        assert_eq!(
            heard(
                NoteMessage::Timbre {
                    note: 62,
                    amount: -1.0
                },
                &mut fine
            ),
            vec![own(62, Kind::Brightness, 0.0)]
        );
        assert_eq!(
            heard(
                NoteMessage::Timbre {
                    note: 62,
                    amount: 0.0
                },
                &mut fine
            ),
            vec![own(62, Kind::Brightness, 0.5)],
            "the timbre at rest is the middle"
        );
        // ⛔ A note's own bend, on top of the fine pitch it was struck with.
        assert_eq!(
            heard(
                NoteMessage::Bend {
                    note: 62,
                    semitones: 2.0
                },
                &mut fine
            ),
            vec![own(62, Kind::Tuning, 2.25)]
        );
        assert_eq!(
            heard(
                NoteMessage::Bend {
                    note: 60,
                    semitones: -1.0
                },
                &mut fine
            ),
            vec![own(60, Kind::Tuning, -1.0)]
        );
        // ⚠ A pressure past full is full, and nothing is said for a key MIDI has not.
        assert_eq!(
            heard(
                NoteMessage::Pressure {
                    note: 62,
                    amount: 3.0
                },
                &mut fine
            ),
            vec![own(62, Kind::Pressure, 1.0)]
        );
        assert!(heard(
            NoteMessage::Pressure {
                note: 200,
                amount: 0.5
            },
            &mut fine
        )
        .is_empty());
        assert!(heard(
            NoteMessage::Bend {
                note: 62,
                semitones: f32::NAN
            },
            &mut fine
        )
        .is_empty());
    }

    /// ⛔⛔ **A BLOCK DENSE WITH A NOTE'S OWN EXPRESSION NEVER PUSHES ITS NOTE-OFF OUT** —
    /// TASK-618. ▶ The events handed on are capped at `MAX_BLOCK_EVENTS`, and the cap dropped
    /// whatever came after the list filled: a block of a note's own pressure, a message every
    /// half frame, then its release — and the release was the one dropped, so the plugin's
    /// note hung. Through `through_plugin` itself: the strike and the release both reach the
    /// plugin, in time order, the expression takes only the room left, and the list never
    /// passes the cap nor grows.
    #[test]
    fn a_block_dense_with_expression_never_pushes_a_note_off_out() {
        use wavelyne_dsp::device::{Context, NoteMessage, TimedNote};
        use wavelyne_host::device::{Event, MAX_BLOCK_EVENTS};
        let mut notes = vec![TimedNote {
            frame: 0,
            message: NoteMessage::on(60, 0.8),
        }];
        notes.extend((0..600_u32).map(|at| TimedNote {
            frame: at / 2,
            message: NoteMessage::Pressure {
                note: 60,
                amount: 0.5,
            },
        }));
        notes.push(TimedNote {
            frame: 400,
            message: NoteMessage::off(60),
        });
        let mut scratch = super::Scratch::new();
        let mut handed = Vec::new();
        super::through_plugin(
            &mut scratch,
            &mut [],
            None,
            &notes,
            &mut Vec::new(),
            &Context::default(),
            |block| {
                handed.extend_from_slice(block.events_in);
                true
            },
        );
        assert!(
            handed.len() <= MAX_BLOCK_EVENTS,
            "{} events went past the cap",
            handed.len()
        );
        assert!(
            matches!(handed.first(), Some(Event::NoteOn { key: 60, .. })),
            "⛔ the strike was not handed on first: {:?}",
            handed.first()
        );
        assert!(
            handed.iter().any(|event| matches!(
                event,
                Event::NoteOff {
                    sample_offset: 400,
                    key: 60,
                    ..
                }
            )),
            "⛔ the note-off was pushed out by the note's own pressure, and the plugin's note hangs"
        );
        assert!(
            handed
                .windows(2)
                .all(|pair| pair[0].sample_offset() <= pair[1].sample_offset()),
            "the events were handed on out of time order"
        );
        assert_eq!(
            handed.len(),
            MAX_BLOCK_EVENTS,
            "the note's own expression did not take the room the notes left"
        );
        assert_eq!(
            scratch.events_in.capacity(),
            MAX_BLOCK_EVENTS,
            "the list grew on the audio thread"
        );
    }

    /// ⛔⛔ **A NOTE-OFF'S VELOCITY REACHES A HOSTED PLUGIN, AND COMES BACK FROM ONE** —
    /// TASK-437T. CLAP's and VST 3's note-off both take `0.0 ..= 1.0`; `wavelyne_host` hands
    /// the number to each as its own event (`clap_event_note::velocity`, `NoteOffEvent::velocity`).
    /// ⚠ A release nobody gave goes out as it always did, at 0.0 — not MIDI's 64, which a
    /// plugin mapping release to a tail would hear as a real lift — and a plugin's own 0.0 comes
    /// back as the release nobody gave.
    #[test]
    fn a_note_offs_velocity_reaches_a_plugin_and_a_plugins_comes_back() {
        use wavelyne_dsp::device::{NoteMessage, TimedNote};
        use wavelyne_host::device::Event;
        let at = |message| TimedNote { frame: 9, message };
        let off = |velocity: f64| Event::NoteOff {
            sample_offset: 9,
            channel: 0,
            key: 62,
            velocity,
        };
        assert_eq!(
            super::as_event(&at(NoteMessage::off_with(62, 20.0 / 127.0))),
            Some(off(f64::from(20.0_f32 / 127.0))),
            "⛔ the release velocity did not reach the plugin"
        );
        assert_eq!(
            super::as_event(&at(NoteMessage::off_with(62, 1.0))),
            Some(off(1.0))
        );
        assert_eq!(
            super::as_event(&at(NoteMessage::off(62))),
            Some(off(0.0)),
            "a release nobody gave goes out as it always did"
        );
        assert_eq!(
            super::as_note(&off(0.25)).map(|note| note.message),
            Some(NoteMessage::off_with(62, 0.25)),
            "⛔ a plugin's release velocity was dropped on its way in"
        );
        for unsaid in [0.0, -1.0, f64::NAN] {
            assert_eq!(
                super::as_note(&off(unsaid)).map(|note| note.message),
                Some(NoteMessage::off(62)),
                "a plugin's {unsaid} is the release nobody gave"
            );
        }
        assert_eq!(
            super::as_note(&off(3.0)).map(|note| note.message),
            Some(NoteMessage::off_with(62, 1.0)),
            "past the fastest is the fastest"
        );
    }

    /// ⛔⛔ **EVERY FIELD OF THE TRANSPORT, AGAINST A SESSION THAT IS NOT THE
    /// DEFAULT ONE.**
    ///
    /// ▶ Owner: *"does the playahead on VST3's & CLAP's match my DAW's
    /// playahead?"* ⚠ **Deliberately 7/8, looping, recording and not at zero** —
    /// a 4/4 session stopped at the top of the song passes with every one of the
    /// five hardcoded values still in place, which is exactly why nothing caught
    /// them.
    #[test]
    fn the_transport_a_plugin_gets_is_the_one_the_producer_sees() {
        let context = wavelyne_dsp::device::Context {
            tempo_bpm: 140.0,
            // ⚠ Two bars of 7/8 at 960 ppq: 7 eighths is 3.5 beats, so 3360 ticks.
            playhead_ticks: 3360,
            ppq: 960,
            rolling: true,
            recording: true,
            loop_span: Some((1920, 5760)),
            time_sig: (7, 8),
            // ⛔⛔ **DELIBERATELY NOT `beats * 60 / tempo`.** 3.5 beats at 140 bpm
            // would be 1.5 s; the tempo map says 9.0 because the session ramps.
            // If this comes back as 1.5, somebody has reintroduced the second
            // seconds clock that CLAP was being told to trust.
            position_seconds: 9.0,
            ..wavelyne_dsp::device::Context::default()
        };
        let transport = super::transport_from(&context);

        assert!(transport.playing);
        assert!(transport.recording, "the producer is recording");
        assert!(transport.looping, "and looping");
        assert!(
            (transport.position_beats - 3.5).abs() < 1e-9,
            "{}",
            transport.position_beats
        );
        // ⛔⛔ **THE TEMPO MAP'S ANSWER, PASSED THROUGH UNTOUCHED.**
        //
        // ⚠ It was `0.0`, then briefly `beats * 60 / tempo` — which is right only
        // while the tempo is constant and disagrees with the seconds the producer
        // reads the moment the map ramps. The value itself is
        // `Transport::seconds()`'s job and is gated in `wavelyne-audio`; what this
        // asserts is that nothing here recomputes it.
        assert!(
            (transport.position_seconds - 9.0).abs() < 1e-9,
            "expected the map's 9.0, got {} — a second clock is back",
            transport.position_seconds
        );
        assert!((transport.tempo - 140.0).abs() < 1e-9);
        assert_eq!(
            (transport.time_sig_numerator, transport.time_sig_denominator),
            (7, 8),
            "the meter was hardcoded 4/4"
        );
        // ⛔ The loop, in the SAME unit as the playhead.
        assert!((transport.loop_start_beats - 2.0).abs() < 1e-9);
        assert!((transport.loop_end_beats - 6.0).abs() < 1e-9);
    }

    /// ⚠ **And no loop means no loop**, rather than a zero-length one that the
    /// format flags then declare valid.
    #[test]
    fn a_session_with_no_loop_says_so_rather_than_sending_zero_to_zero() {
        let transport = super::transport_from(&wavelyne_dsp::device::Context::default());
        assert!(!transport.looping);
        assert!((transport.loop_start_beats - 0.0).abs() < f64::EPSILON);
        assert!((transport.loop_end_beats - 0.0).abs() < f64::EPSILON);
    }
    use std::fs;

    use wavelyne_audio::rack::ForeignDevice;

    use super::*;

    /// ⛔⛔ **CRT2 — AN EDIT LOADS WHAT IS MISSING AND LETS GO OF WHAT IS
    /// GONE; A REPLACEMENT STARTS AGAIN.**
    #[test]
    fn reconciling_loads_the_missing_and_releases_the_gone() {
        let track = TrackId::new();
        let kept = DeviceId::new();
        let arrived = DeviceId::new();
        let gone = DeviceId::new();
        let wanted = vec![
            (track, kept, a_plugin("com.example.one")),
            (track, arrived, a_plugin("com.example.two")),
        ];
        let loaded = HashMap::from([
            (kept, Some(a_plugin("com.example.one"))),
            (gone, Some(a_plugin("com.example.three"))),
        ]);

        let edit = reconcile(&wanted, &loaded, false);
        assert_eq!(
            edit.load,
            vec![(track, arrived, a_plugin("com.example.two"))],
            "an undo that brings a plugin back must load it — and must not reload the one \
             that is still running with the producer's live state"
        );
        assert_eq!(
            edit.release,
            vec![gone],
            "a removed plugin's process lingers"
        );

        let replaced = reconcile(&wanted, &loaded, true);
        let mut everything = vec![kept, gone];
        everything.sort_unstable();
        assert_eq!(
            replaced.release, everything,
            "a project opened over this one keeps the old project's processes"
        );
        assert_eq!(
            replaced.load, wanted,
            "a reopened project must load every plugin it holds from ITS state"
        );
    }

    /// A VST3 whose format id is `uid`.
    fn a_plugin(uid: &str) -> DeviceKind {
        DeviceKind::Vst3 {
            identity: wavelyne_project::track::PluginIdentity {
                uid: uid.to_owned(),
                name: uid.to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        }
    }

    /// ⛔⛔ **F3-3 — A LOADED DEVICE THAT IS ANOTHER PLUGIN NOW IS RELEASED AND
    /// LOADED AGAIN.**
    ///
    /// ▶ A sandbox was kept while its device id stood, so a peer who sent my
    /// plugin one back as plugin TWO under the same id left plugin one running
    /// for it — heard, opened and captured as plugin two. ⚠ The same plugin
    /// relocated (another case in its id) is the same plugin, and is left; an
    /// entry still on its first spawn says nothing, and is left too.
    #[test]
    fn a_loaded_device_that_is_another_plugin_now_is_released_and_loaded_again() {
        let track = TrackId::new();
        let (swapped, relocated, spawning) = (DeviceId::new(), DeviceId::new(), DeviceId::new());
        let wanted = vec![
            (track, swapped, a_plugin("com.vendor.two")),
            (track, relocated, a_plugin("COM.VENDOR.ONE")),
            (track, spawning, a_plugin("com.vendor.two")),
        ];
        let loaded = HashMap::from([
            (swapped, Some(a_plugin("com.vendor.one"))),
            (relocated, Some(a_plugin("com.vendor.one"))),
            (spawning, None),
        ]);
        let plan = reconcile(&wanted, &loaded, false);
        assert_eq!(
            plan.release,
            vec![swapped],
            "⛔⛔ a sandbox running plugin one was kept for a device that is plugin two now"
        );
        assert_eq!(
            plan.load,
            vec![(track, swapped, a_plugin("com.vendor.two"))],
            "⛔⛔ the device that is plugin two now was not loaded as plugin two"
        );
        assert_eq!(plan.swapped, vec![swapped]);
    }

    /// ⛔⛔ **F3-3 — A PARKED STATE IS HANDED ONLY TO THE PLUGIN IT CAME FROM.**
    ///
    /// ⚠ R5B-3 (M3's closeout round five) changed what this pins: a state
    /// refused for another plugin used to be taken and DROPPED. It now stays
    /// parked for its own plugin, so a device a peer swapped away and back
    /// gets its sound back — and each plugin a device has been keeps its own.
    /// ⛔⛔ **THE METER NAMES EACH SANDBOX WITHOUT ITS LOCK** — TASK-638. A
    /// slow spawn holds an entry's lock for seconds; the performance meter's
    /// worker must read the process beside it, never wait on it — and a
    /// device that was removed is not Wavelyne's to count any more.
    #[test]
    fn the_meter_reads_each_sandboxes_process_without_waiting_on_it() {
        let map: SandboxMap = Mutex::new(HashMap::new());
        let loading = DeviceId::new();
        let removed = DeviceId::new();
        let (Some(entry), Some(gone)) = (entry_of(&map, loading), entry_of(&map, removed)) else {
            panic!("the entries are made");
        };
        entry.runs_in(Some(4_242), "Pro Reverb".to_owned());
        gone.runs_in(Some(5_353), "Old Delay".to_owned());
        gone.mark_retired();
        // ⚠ The entry's own lock held, as a spawn would hold it.
        let held = entry.lock();
        assert_eq!(processes(&map), [(4_242, "Pro Reverb".to_owned())]);
        drop(held);
        entry.runs_in(None, "Pro Reverb".to_owned());
        assert!(
            processes(&map).is_empty(),
            "⛔ a sandbox shut down is still counted"
        );
    }

    #[test]
    fn a_parked_state_is_handed_only_to_the_plugin_it_came_from() {
        let parked = Parked::new();
        let device = DeviceId::new();
        parked.park(device, (a_plugin("com.vendor.one"), b"one's".to_vec()));
        assert_eq!(
            parked.take(device, &a_plugin("com.vendor.two")),
            None,
            "⛔⛔ plugin one's parked state was handed to plugin two"
        );
        assert_eq!(
            parked.take(device, &a_plugin("com.vendor.one")),
            Some((a_plugin("com.vendor.one"), b"one's".to_vec())),
            "⛔⛔ a state refused for another plugin was dropped, not kept for its own"
        );
        parked.park(device, (a_plugin("com.vendor.one"), b"one's".to_vec()));
        parked.park(device, (a_plugin("com.vendor.two"), b"two's".to_vec()));
        assert_eq!(
            parked.take(device, &a_plugin("COM.VENDOR.ONE")),
            Some((a_plugin("com.vendor.one"), b"one's".to_vec())),
            "⚠ the same plugin, relocated, takes what it held — and parking plugin two's \
             state for the device did not throw plugin one's away"
        );
        assert_eq!(
            parked.take(device, &a_plugin("com.vendor.two")),
            Some((a_plugin("com.vendor.two"), b"two's".to_vec()))
        );
        assert_eq!(
            state_for(
                &a_plugin("com.vendor.two"),
                (a_plugin("com.vendor.one"), vec![1])
            ),
            None,
            "⛔⛔ a load hands one plugin's state to another"
        );
    }

    /// ⛔⛔ **F3-3 — WHAT IS REMEMBERED COMES BACK ONLY TO THE SAME PLUGIN.**
    ///
    /// ▶ A peer sends my plugin one back as plugin TWO with an empty state:
    /// the remembered state was put back by device id, into plugin two.
    #[test]
    fn a_remembered_state_comes_back_only_to_the_same_plugin() {
        let track = TrackId::new();
        let (one, two) = (a_plugin("com.vendor.one"), a_plugin("com.vendor.two"));
        let none: [(TrackId, DeviceId, &DeviceKind, &[u8]); 0] = [];

        // Emptied in place, as another plugin.
        let remembered = Remembered::new();
        let x = DeviceId::new();
        let _ = remembered.observe(0, [(track, x, &one, &b"one's"[..])]);
        assert!(
            remembered
                .observe(0, [(track, x, &two, &b""[..])])
                .is_empty(),
            "⛔⛔ plugin one's state was put back into plugin two"
        );

        // Removed, and brought back as another plugin.
        let remembered = Remembered::new();
        let y = DeviceId::new();
        let _ = remembered.observe(0, [(track, y, &one, &b"one's"[..])]);
        let _ = remembered.observe(0, none);
        assert!(
            remembered
                .observe(0, [(track, y, &two, &b""[..])])
                .is_empty(),
            "⛔⛔ a removed plugin's state came back into another plugin"
        );

        // ⚠ The control: the same plugin gets it back.
        let remembered = Remembered::new();
        let z = DeviceId::new();
        let _ = remembered.observe(0, [(track, z, &one, &b"one's"[..])]);
        assert_eq!(
            remembered.observe(0, [(track, z, &one, &b""[..])]),
            vec![(track, z, one.clone(), b"one's".to_vec())]
        );
    }

    /// ⛔⛔ **R5B-3 — A DEVICE SWAPPED AWAY AND BACK GETS EACH PLUGIN'S OWN
    /// STATE BACK.**
    ///
    /// ▶ A peer's *Locate…* onto a build that names itself differently is a
    /// swap here (`reads_the_state_of`), and the look that saw it OVERWROTE
    /// what plugin one held with plugin two's empty state: the peer's undo
    /// brought plugin one back at its defaults, and the next Save wrote them
    /// over the patch.
    #[test]
    fn a_device_swapped_away_and_back_gets_each_plugins_own_state_back() {
        let track = TrackId::new();
        let (one, two) = (a_plugin("com.vendor.one"), a_plugin("com.vendor.two"));
        let remembered = Remembered::new();
        let x = DeviceId::new();
        let _ = remembered.observe(0, [(track, x, &one, &b"one's"[..])]);
        assert!(
            remembered
                .observe(0, [(track, x, &two, &b""[..])])
                .is_empty(),
            "⛔⛔ plugin one's state was put back into plugin two"
        );
        assert_eq!(
            remembered.observe(0, [(track, x, &one, &b""[..])]),
            vec![(track, x, one.clone(), b"one's".to_vec())],
            "⛔⛔ swapped back, plugin one came back at its defaults: the look that saw the \
             swap threw its state away"
        );

        // ⚠ And the other way, once plugin two has a state of its own.
        let _ = remembered.observe(0, [(track, x, &two, &b""[..])]);
        let _ = remembered.observe(0, [(track, x, &two, &b"two's"[..])]);
        assert_eq!(
            remembered.observe(0, [(track, x, &one, &b""[..])]),
            vec![(track, x, one.clone(), b"one's".to_vec())]
        );
        assert_eq!(
            remembered.observe(0, [(track, x, &two, &b""[..])]),
            vec![(track, x, two, b"two's".to_vec())],
            "⛔⛔ plugin two's state was lost when plugin one came back"
        );
    }

    /// ⛔⛔ **R5B-5 — *RELOAD* RESTARTS ONLY THE PLUGIN THE DEVICE IS NOW.**
    ///
    /// ▶ `device_reload` read the device's state and reloaded whatever sandbox
    /// the entry held: a device a peer had made another plugin, before the
    /// reconcile caught up, got the OLD plugin's binary respawned with the
    /// NEW plugin's blob — the one rule F3-3 exists for, gone round.
    #[test]
    fn reload_restarts_only_the_plugin_the_device_is_now() {
        let (one, two) = (a_plugin("com.vendor.one"), a_plugin("com.vendor.two"));
        assert_eq!(
            reload_of(Some(&one), &two),
            Reload::Replace,
            "⛔⛔ plugin one's binary was reloaded with plugin two's state"
        );
        assert_eq!(
            reload_of(None, &one),
            Reload::Replace,
            "⛔ a sandbox of no known plugin was reloaded with a device's state"
        );
        assert_eq!(
            reload_of(Some(&one), &a_plugin("COM.VENDOR.ONE")),
            Reload::InPlace,
            "⚠ the same plugin, relocated, restarts in place"
        );
    }

    /// ⛔ **ONLY A HOSTED PLUGIN IS WANTED** — a stock device runs in this
    /// process and has no sandbox to reconcile.
    #[test]
    fn only_a_hosted_device_is_wanted() {
        use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track};
        let device = |kind: DeviceKind| Device {
            id: DeviceId::new(),
            kind,
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let hosted = device(DeviceKind::Clap {
            identity: PluginIdentity {
                uid: "com.example.reverb".to_owned(),
                name: "Reverb".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        });
        let hosted_id = hosted.id;
        let hosted_kind = hosted.kind.clone();
        let stock = device(DeviceKind::Stock {
            type_id: "compressor".to_owned(),
        });
        let mut track = Track::new(wavelyne_project::track::TrackKind::Audio, "Vocal");
        let track_id = track.id;
        track.chain.devices = vec![stock, hosted];
        let mut project =
            wavelyne_project::Project::new(wavelyne_project::id::AuthorId::new(), "Test", 0);
        project
            .commit(wavelyne_project::ops::add_track(track), 0)
            .expect("a track is valid")
            .expect("and it changed something");

        assert_eq!(hosted_devices(&project), vec![(track_id, hosted_id)]);
        assert_eq!(
            wanted_devices(&project),
            vec![(track_id, hosted_id, hosted_kind.clone())]
        );

        // ⛔ **CRT2 — and a removed TRACK takes its plugins out of the wanted
        // set**, so the reconcile `mixer_remove_track` runs lets their
        // processes and windows go rather than leaving them up until the
        // project is replaced.
        let removal = wavelyne_project::ops::remove_track(&project, track_id);
        project
            .commit(removal, 1)
            .expect("the track is there")
            .expect("and removing it changed something");
        let plan = reconcile(
            &wanted_devices(&project),
            &HashMap::from([(hosted_id, Some(hosted_kind))]),
            false,
        );
        assert_eq!(
            plan.release,
            vec![hosted_id],
            "a removed track's plugin keeps its process"
        );
        assert!(plan.load.is_empty());
    }

    /// ⛔⛔ **CRT1 — A SANDBOX BUSY SPAWNING OR DRAWING DOES NOT HOLD THE MAP.**
    ///
    /// ▶ `device_remove` runs on the main thread. With one lock over every
    /// sandbox, removing any device while one plugin loaded — up to the 10 s
    /// watchdog, or for ever — froze the application.
    ///
    /// ⚠ **Through the functions `main.rs` really calls** — `entry_of` for a
    /// load, `take_entry` for a release. The first version of this gate locked
    /// and removed from a map by hand and never called production code at all
    /// (H1, weak-test list).
    #[test]
    fn a_busy_sandbox_does_not_hold_the_map() {
        let map: SandboxMap = Mutex::new(HashMap::new());
        let device = DeviceId::new();
        let entry = entry_of(&map, device).expect("a fresh map");
        // A spawn, an editor, a state round trip — in progress.
        let busy = entry.lock();

        let (answer, removed) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let taken = take_entry(&map, device);
                let _ = answer.send(taken.is_some_and(|taken| taken.is_retired()));
            });
            assert_eq!(
                removed.recv_timeout(std::time::Duration::from_secs(2)),
                Ok(true),
                "removing a device waited on a sandbox that was busy, or left it unretired"
            );
        });
        drop(busy);
        assert!(
            entry.is_retired(),
            "a loader still holding the entry cannot see it was released"
        );
    }

    /// ⛔⛔ **IT4 — A PLUGIN WHOSE DELAY MOVED UNDER A RUNNING PLAN ASKS FOR A
    /// NEW ONE.**
    ///
    /// ▶ A VST 3 that switches to linear phase calls `restartComponent(
    /// kLatencyChanged)`; the sandbox now honours it and the voice reports the
    /// new figure with every block. ⚠ But the plan's compensation is sized
    /// when the plan is BUILT, and nothing rebuilt it — so the track stayed
    /// misaligned by the difference until something unrelated reprojected,
    /// which a stopped transport or an untouched session never does.
    #[test]
    fn a_plugin_whose_delay_moved_under_the_plan_asks_for_a_new_one() {
        let map: VoiceMap = Mutex::new(HashMap::new());
        let device = DeviceId::new();
        let hosted = Arc::new(Hosted::new("Linear".to_owned()));
        let mut sandbox = Sandbox::connect(
            std::io::empty(),
            std::io::sink(),
            None,
            std::time::Duration::from_millis(50),
        );
        let voice = sandbox.take_voice().expect("a fresh sandbox has its voice");
        assert!(hosted.install(voice).is_none(), "the cell was empty");
        assert!(
            hosted.cell.is_loaded(),
            "`install` put the voice in the cell"
        );
        map.lock()
            .expect("fresh")
            .insert(device, Arc::clone(&hosted));

        assert!(
            !latency_moved(&map),
            "a plugin just loaded has not moved — its load asks for its own plan"
        );
        let mut voices = HostedVoices { voices: &map };
        let taken = wavelyne_audio::mixer::Voices::take(&mut voices, device.to_bytes());
        assert!(taken.is_some(), "a loaded plugin is handed to the plan");
        assert!(
            !latency_moved(&map),
            "the plan just compensated exactly what the plugin reports"
        );

        // The plan was built while the plugin reported more than it does now —
        // what a restart that changed its latency leaves behind.
        let reported = hosted.cell.latency_samples().expect("loaded");
        hosted
            .seen
            .store(reported.saturating_add(512), Ordering::Relaxed);
        assert!(
            latency_moved(&map),
            "a plugin whose delay moved is compensated with the old figure until something \
             unrelated rebuilds the plan"
        );
        assert!(
            !latency_moved(&map),
            "one change is one new plan — a poll that kept answering yes would rebuild the plan \
             fifty times a second"
        );
        drop(taken);
        drop(sandbox);
    }

    /// A plugin whose cell is empty — the missing-plugin state.
    fn empty() -> HostedVoice {
        HostedVoice::new(Arc::new(Hosted::new("Stub".to_owned())), 0, false, None)
    }

    /// ⛔⛔ **A NOTE DEVICE IS GIVEN NO AUDIO, AND THAT IS NOT AN ERROR.**
    ///
    /// ▶ **THE GATE `rack.rs` COULD NOT PROVIDE.** `DeviceRack::process_note_chain`
    /// calls `process_foreign(&mut [], notes, …)` with **no audio at all**,
    /// because a `Domain::Note` device sits between the arrangement and the
    /// instrument. This adapter's first draft read `if frames == 0 { return; }`
    /// and bailed — so every hosted MIDI effect silently passed its notes
    /// through unchanged.
    ///
    /// ⚠ **And `rack.rs`'s own gate was green over it**, because its `Stub` has
    /// no such guard: it tested a path the real adapter never took. *Every piece
    /// correct, nothing joining them, and the test agreeing.* ⛔ Found by
    /// `/security-review`.
    ///
    /// ▶ **This gate drives the REAL adapter**, which is the whole point of it
    /// living here rather than beside the stub.
    #[test]
    fn a_note_device_is_not_refused_for_having_no_audio() {
        let mut device = empty();
        let notes = [wavelyne_dsp::device::TimedNote {
            frame: 0,
            message: wavelyne_dsp::device::NoteMessage::on(60, 1.0),
        }];
        let mut events = Vec::with_capacity(8);

        // ⚠ **An empty audio slice**, exactly as `process_note_chain` passes.
        device.process_foreign(
            &mut [],
            &notes,
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );

        // ⚠ With an empty cell the honest answer is silence either way, so the
        // BEHAVIOUR cannot tell "returned early" from "found no plugin".
        // ⛔ **So the claim is made against the SOURCE** — which is what
        // `one_door_to_a_stock_device.rs` does, for the same reason.
        let whole = match fs::read_to_string("src/hosting.rs") {
            Ok(text) => text,
            Err(error) => panic!("hosting.rs is beside this test: {error}"),
        };
        // ⛔ **Code, not prose.** The first version of this gate matched the
        // comment fifteen lines above `process_foreign` that QUOTES the old
        // guard — the same false positive `one_door_to_a_stock_device.rs` hit,
        // and it is fixed the same way there.
        // ⛔ **The PRODUCTION half only.** The gate's own assertion string
        // contains the needle, so scanning the whole file finds itself — which
        // is what it did, twice, before this line. `production_half` is the
        // shape `one_door_to_a_stock_device.rs` already uses.
        let production = whole
            .find("#[cfg(test)]")
            .map_or(&whole[..], |at| &whole[..at]);
        let source: String = production
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join(
                "
",
            );
        assert!(
            source.contains("if frames > MAX_BLOCK_FRAMES {"),
            "the frame guard has changed shape, so this gate is not reading what it thinks"
        );
        assert!(
            !source.contains("frames == 0 ||"),
            "the adapter refuses a block with no audio again — `process_note_chain` passes an \
             empty sample slice, so every hosted MIDI effect would pass its notes through \
             unchanged"
        );
    }

    /// ⛔⛔ **A KEY A PLUGIN INVENTED DOES NOT BECOME A DIFFERENT NOTE.**
    ///
    /// ▶ **`Event::NoteOn::key` is a `u8` and a plugin is untrusted code.**
    /// `capture::pack` stores a note in seven bits and `unpack` masks with
    /// `& 0x7F`, so **200 came back as 72** and landed in the producer's clip as
    /// a wrong note with nothing said. ⚠ Found by `/simplify`'s reuse pass,
    /// which noticed `notes::NoteEvent::on` clamps and this seam did not.
    #[test]
    fn a_key_above_127_is_refused_rather_than_wrapped() {
        // ⚠ The presence half: a legal key comes through.
        assert!(as_note(&Event::NoteOn {
            sample_offset: 0,
            channel: 0,
            key: 127,
            velocity: 1.0,
        })
        .is_some());

        for key in [128_u8, 200, 255] {
            assert!(
                as_note(&Event::NoteOn {
                    sample_offset: 0,
                    channel: 0,
                    key,
                    velocity: 1.0,
                })
                .is_none(),
                "key {key} was accepted, and it would be recorded as {} instead",
                key & 0x7F
            );
            assert!(
                as_note(&Event::NoteOff {
                    sample_offset: 0,
                    channel: 0,
                    key,
                    velocity: 0.0,
                })
                .is_none(),
                "a note-off for key {key} was accepted"
            );
        }
    }

    /// ⛔⛔ **REBUILDING A PLAN CLONES POINTERS AND ALLOCATES NOTHING.**
    ///
    /// ▶ **`VoiceCell` exists for exactly this promise** — *"a render plan is
    /// rebuilt on every fader move and the plugin must survive that"* — and
    /// `HostedVoices::take` broke it by building a fresh `HostedVoice` each
    /// time: two 64 kB f32 buffers, two 512-entry event lists and a `format!`,
    /// per plugin. ⚠ The automation sweep republishes **fifty times a second
    /// while the transport rolls**; ten plugins was ~64 MB/s of churn. ⛔ Found
    /// by `/simplify` and `/code-review`, independently.
    ///
    /// ⚠ **`Arc::strong_count` is the observable**: a `take` that allocated a
    /// new scratch would not raise it.
    #[test]
    fn taking_a_voice_for_a_new_plan_shares_the_scratch() {
        let shared = Arc::new(Hosted::new("Stub".to_owned()));
        let before = Arc::strong_count(&shared);

        // Three plans, as three fader moves would build.
        let plans: Vec<HostedVoice> = (0..3)
            .map(|_| HostedVoice::new(Arc::clone(&shared), 0, false, None))
            .collect();

        assert_eq!(
            Arc::strong_count(&shared),
            before + 3,
            "each plan built its own scratch instead of sharing one"
        );
        drop(plans);
        assert_eq!(
            Arc::strong_count(&shared),
            before,
            "a retired plan did not let go of the plugin"
        );
    }

    /// ⛔ **A BLOCK LONGER THAN THE SCRATCH IS STILL REFUSED.**
    ///
    /// ⚠ The half of the old guard that was right: the scratch is
    /// `MAX_BLOCK_FRAMES` long and sized off the audio thread, so a longer block
    /// has to be silence rather than an index past the end.
    #[test]
    fn a_block_longer_than_the_scratch_is_silence() {
        let mut device = empty();
        let mut samples = vec![0.5_f64; (MAX_BLOCK_FRAMES + 1) * CHANNELS];
        let mut events = Vec::with_capacity(8);

        device.process_foreign(
            &mut samples,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );

        assert!(
            samples.iter().all(|sample| *sample == 0.0),
            "an over-long block was not silenced"
        );
    }

    /// ⛔ **A MISSING PLUGIN IS SILENCE, NOT THE PREVIOUS BLOCK.**
    ///
    /// ⚠ Leaving the caller's buffer alone would replay the last block at block
    /// rate, which is a buzz.
    #[test]
    fn a_cell_with_no_plugin_in_it_silences_the_block() {
        let mut device = empty();
        let mut samples = vec![0.5_f64; 128 * CHANNELS];
        let mut events = Vec::with_capacity(8);

        device.process_foreign(
            &mut samples,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );

        assert!(samples.iter().all(|sample| *sample == 0.0));
    }

    /// ⛔ **THE EMIT PATH NEVER GROWS THE CALLER'S BUFFER.**
    ///
    /// ⚠ The real-time rule `ForeignDevice::process_foreign` states. A `Vec` that
    /// grows here calls the allocator inside the callback.
    #[test]
    fn the_caller_s_event_buffer_never_grows() {
        let mut device = empty();
        let mut samples = vec![0.0_f64; 128 * CHANNELS];
        let mut events = Vec::with_capacity(4);
        let reserved = events.capacity();

        for _ in 0..32 {
            device.process_foreign(
                &mut samples,
                &[],
                &mut events,
                wavelyne_dsp::device::Context::default(),
            );
        }

        assert_eq!(
            events.capacity(),
            reserved,
            "the event buffer grew, which means the audio thread called the allocator"
        );
    }

    // ── H1: the review of 2026-09-25 ──────────────────────────────────────

    /// ⚠ **A sandbox over a real pipe, with a child that answers everything** —
    /// `state` to `SaveState`, `Ok` to the rest — and counts activations.
    fn a_sandbox_holding(state: &[u8]) -> (Sandbox, Arc<std::sync::atomic::AtomicUsize>) {
        use wavelyne_host::proto::{self, ControlRequest, ControlResponse};
        let activations = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&activations);
        let state = state.to_vec();
        let (from_child, mut child_out) = std::io::pipe().expect("a pipe");
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                let Ok(request) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                let answer = match request {
                    ControlRequest::SaveState => ControlResponse::State {
                        state: state.clone(),
                    },
                    ControlRequest::Activate { .. } => {
                        counted.fetch_add(1, Ordering::SeqCst);
                        ControlResponse::Ok
                    }
                    ControlRequest::Shutdown => return,
                    _ => ControlResponse::Ok,
                };
                let Ok((kind, payload)) = proto::encode_response(answer) else {
                    return;
                };
                if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                    return;
                }
            }
        });
        let sandbox = Sandbox::connect(
            from_child,
            to_child,
            None,
            std::time::Duration::from_secs(5),
        );
        (sandbox, activations)
    }

    /// ⛔⛔ **H1, ITEM 4 — A PLUGIN THAT REFUSED ITS SAVED STATE IS NOT
    /// CAPTURED UNTIL THE PRODUCER WORKS WITH IT.**
    ///
    /// ▶ It runs at its defaults, and the next Save captured those defaults
    /// over the producer's settings, in the file, for good.
    #[test]
    fn a_plugin_that_refused_its_state_is_not_captured_until_it_is_worked_with() {
        let entry = HostedSandbox::new();
        let (sandbox, _) = a_sandbox_holding(b"the plugin's defaults");
        *entry.lock() = Some(sandbox);
        entry.load_as(the_plugin());

        entry.mark_unrestored();
        assert_eq!(
            capture_one(&entry),
            None,
            "a plugin running at defaults it never chose was captured over the saved state"
        );

        entry.edited();
        assert_eq!(
            capture_one(&entry),
            Some((the_plugin(), b"the plugin's defaults".to_vec())),
            "a plugin the producer has worked with is captured again — as the plugin it is"
        );
    }

    /// ⛔ **F3-3 — A SANDBOX OF NO KNOWN PLUGIN ANSWERS NOTHING**: a state that
    /// cannot say whose it is is never kept, parked or handed on.
    #[test]
    fn a_sandbox_of_no_known_plugin_is_not_captured() {
        let entry = HostedSandbox::new();
        let (sandbox, _) = a_sandbox_holding(b"whose?");
        *entry.lock() = Some(sandbox);
        assert_eq!(capture_one(&entry), None);
    }

    /// The plugin the reconcile gates' devices are, unless one says otherwise.
    fn the_plugin() -> DeviceKind {
        a_plugin("com.example.one")
    }

    /// A project, as a reconcile sees it, and what the fake plugins hold.
    #[derive(Default)]
    struct World {
        wanted: Mutex<Vec<Wanted>>,
        /// ⚠ What the PROJECT stores for each device — none is an empty state.
        stored: Mutex<HashMap<DeviceId, Vec<u8>>>,
        /// The project's replacement count (`Session::generation`).
        generation: std::sync::atomic::AtomicU64,
        /// What each running fake plugin was loaded as, and holds.
        loaded: Mutex<HashMap<DeviceId, Captured>>,
        /// What each load was handed, once checked against the plugin it loads.
        handed: Mutex<Vec<(DeviceId, Option<Vec<u8>>)>>,
        /// How long a load takes — a spawn is seconds.
        slow_load: std::time::Duration,
        /// ⚠ The plugin is not on this machine: every load fails.
        missing: bool,
    }

    impl Host for World {
        fn wanted(&self) -> Option<Vec<Wanted>> {
            self.wanted.lock().ok().map(|held| held.clone())
        }
        fn loaded(&self) -> HashMap<DeviceId, Option<DeviceKind>> {
            self.loaded
                .lock()
                .map(|held| {
                    held.iter()
                        .map(|(device, (kind, _))| (*device, Some(kind.clone())))
                        .collect()
                })
                .unwrap_or_default()
        }
        fn remember(&self, remembered: &Remembered) {
            let (Ok(wanted), Ok(mut stored)) = (self.wanted.lock(), self.stored.lock()) else {
                return;
            };
            let back = remembered.observe(
                self.generation.load(Ordering::SeqCst),
                wanted.iter().map(|(track, device, kind)| {
                    let state = stored.get(device).map_or(&[][..], Vec::as_slice);
                    (*track, *device, kind, state)
                }),
            );
            for (_, device, _, state) in back {
                stored.insert(device, state);
            }
        }
        fn capture(&self, device: DeviceId) -> Option<Captured> {
            self.loaded.lock().ok()?.get(&device).cloned()
        }
        fn release(&self, device: DeviceId) {
            if let Ok(mut held) = self.loaded.lock() {
                held.remove(&device);
            }
        }
        fn load(
            &self,
            _track: TrackId,
            device: DeviceId,
            parked: Option<Captured>,
        ) -> Result<bool, String> {
            // ⚠ As `load_device`: the plugin the device is when the load
            // starts (`locate_for_load`), handed a parked state only if it
            // reads it (`state_for`). ⚠ Read BEFORE the spawn's wait, so a
            // removal landing during it is the next reconcile's to undo — the
            // race `two_reconciles_at_once_end_with_what_the_project_holds`
            // drives.
            let Some(kind) = self.wanted.lock().ok().and_then(|wanted| {
                wanted
                    .iter()
                    .find(|(_, id, _)| *id == device)
                    .map(|(_, _, kind)| kind.clone())
            }) else {
                return Err("not in the project".to_owned());
            };
            std::thread::sleep(self.slow_load);
            let parked = parked.and_then(|captured| state_for(&kind, captured));
            if let Ok(mut handed) = self.handed.lock() {
                handed.push((device, parked.clone()));
            }
            if self.missing {
                return Err("not on this machine".to_owned());
            }
            // ⚠ As `load_device`: the parked state, else the project's.
            let project = self
                .stored
                .lock()
                .ok()
                .and_then(|stored| stored.get(&device).cloned());
            if let Ok(mut held) = self.loaded.lock() {
                held.insert(device, (kind, parked.or(project).unwrap_or_default()));
            }
            Ok(true)
        }
        fn reproject(&self) {}
    }

    /// ⛔⛔ **F3-3 — A PEER TURNS MY LOADED PLUGIN INTO ANOTHER: THE OLD ONE IS
    /// LET GO, THE NEW ONE LOADED, AND NOTHING OF THE OLD ONE HANDED TO IT.**
    ///
    /// ▶ The reconcile kept the sandbox while the device id stood, so plugin
    /// one ran on as plugin two — and a Save captured plugin one's state into
    /// plugin two's. ⚠ Brought back as plugin one later, it gets its own
    /// state back.
    #[test]
    fn a_plugin_swapped_under_a_loaded_device_is_loaded_again_with_nothing_of_the_other() {
        let turn = Mutex::new(());
        let parked = Parked::new();
        let remembered = Remembered::new();
        let track = TrackId::new();
        let device = DeviceId::new();
        let (one, two) = (a_plugin("com.vendor.one"), a_plugin("com.vendor.two"));
        let world = World::default();
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, one.clone()));
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, b"one's, as saved".to_vec());
        reconcile_serially(&turn, &parked, &remembered, &world, true);
        // Tweaked since.
        world
            .loaded
            .lock()
            .expect("fresh")
            .insert(device, (one.clone(), b"one's, live".to_vec()));

        // A peer sends the device back as plugin two: the project keeps
        // nothing of plugin one (F2-1).
        *world.wanted.lock().expect("fresh") = vec![(track, device, two.clone())];
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, Vec::new());
        reconcile_serially(&turn, &parked, &remembered, &world, false);

        assert_eq!(
            world.loaded.lock().expect("fresh").get(&device).cloned(),
            Some((two.clone(), Vec::new())),
            "⛔⛔ plugin one still runs where the project now holds plugin two"
        );
        assert_eq!(
            world.handed.lock().expect("fresh").last(),
            Some(&(device, None)),
            "⛔⛔ plugin two was handed plugin one's state"
        );
        assert_eq!(
            world.stored.lock().expect("fresh").get(&device).cloned(),
            Some(Vec::new()),
            "⛔⛔ plugin one's state was put back into plugin two"
        );

        // ⚠ And the other way: turned back into plugin one — a peer's undo,
        // which carries no state — it is handed nothing of plugin two, and its
        // OWN state back: the live one set aside when it was swapped away, and
        // the stored one put back in the project.
        //
        // ⚠ R5B-3 (M3's closeout round five) changed what this pins: it used
        // to be `Some((one, Vec::new()))` — plugin one back at its defaults,
        // against this gate's own doc above. The swap released plugin one
        // uncaptured and `Remembered` overwrote what it held.
        world
            .loaded
            .lock()
            .expect("fresh")
            .insert(device, (two.clone(), b"two's, live".to_vec()));
        *world.wanted.lock().expect("fresh") = vec![(track, device, one.clone())];
        reconcile_serially(&turn, &parked, &remembered, &world, false);
        assert_eq!(
            world.loaded.lock().expect("fresh").get(&device).cloned(),
            Some((one.clone(), b"one's, live".to_vec())),
            "⛔⛔ swapped away and back, plugin one came back without its own live state"
        );
        assert_eq!(
            world.stored.lock().expect("fresh").get(&device).cloned(),
            Some(b"one's, as saved".to_vec()),
            "⛔⛔ swapped away and back, the project kept an empty state for plugin one — the \
             next Save writes its defaults over the patch"
        );

        // ⚠ And plugin two, brought back again, gets ITS live state.
        *world.wanted.lock().expect("fresh") = vec![(track, device, two.clone())];
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, Vec::new());
        reconcile_serially(&turn, &parked, &remembered, &world, false);
        assert_eq!(
            world.loaded.lock().expect("fresh").get(&device).cloned(),
            Some((two, b"two's, live".to_vec()))
        );
    }

    /// ⛔⛔ **H1, ITEM 12 — ADD, TWEAK, UNDO, REDO: THE PLUGIN COMES BACK WITH
    /// THE SOUND IT HAD.**
    ///
    /// ▶ Undo released the plugin without asking it for anything, and Redo
    /// loaded it from the operation that ADDED it — its defaults.
    #[test]
    fn an_edit_that_takes_a_plugin_away_and_brings_it_back_keeps_its_sound() {
        let turn = Mutex::new(());
        let parked = Parked::new();
        let track = TrackId::new();
        let device = DeviceId::new();
        let world = World::default();
        // Added and tweaked: loaded, holding what the producer dialled in.
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, the_plugin()));
        world
            .loaded
            .lock()
            .expect("fresh")
            .insert(device, (the_plugin(), b"an hour of tweaking".to_vec()));

        // Ctrl+Z: the project no longer holds it.
        world.wanted.lock().expect("fresh").clear();
        reconcile_serially(&turn, &parked, &Remembered::new(), &world, false);
        assert!(
            world.loaded().is_empty(),
            "the undone plugin was not released"
        );

        // Ctrl+Shift+Z: back in the project.
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, the_plugin()));
        reconcile_serially(&turn, &parked, &Remembered::new(), &world, false);
        assert_eq!(
            world.handed.lock().expect("fresh").last(),
            Some(&(device, Some(b"an hour of tweaking".to_vec()))),
            "the plugin came back at the defaults it was added with"
        );
    }

    /// ⛔ **And a REPLACED project brings its own states** — nothing parked
    /// from the last one reaches it.
    #[test]
    fn a_replaced_project_does_not_inherit_parked_states() {
        let turn = Mutex::new(());
        let parked = Parked::new();
        let device = DeviceId::new();
        parked.park(device, (the_plugin(), b"the old project's".to_vec()));
        let world = World::default();
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((TrackId::new(), device, the_plugin()));
        reconcile_serially(&turn, &parked, &Remembered::new(), &world, true);
        assert_eq!(
            world.handed.lock().expect("fresh").last(),
            Some(&(device, None)),
            "a reopened project was handed the previous session's state"
        );
    }

    /// ⛔ **The parked states are bounded** — each can be megabytes.
    #[test]
    fn parked_states_are_bounded_and_taken_once() {
        let parked = Parked::new();
        let first = DeviceId::new();
        parked.park(first, (the_plugin(), vec![1]));
        for _ in 0..MAX_PARKED {
            parked.park(DeviceId::new(), (the_plugin(), vec![2]));
        }
        assert_eq!(
            parked.take(first, &the_plugin()),
            None,
            "the oldest was kept past the bound"
        );
        let last = DeviceId::new();
        parked.park(last, (the_plugin(), vec![3]));
        assert_eq!(
            parked.take(last, &the_plugin()),
            Some((the_plugin(), vec![3]))
        );
        assert_eq!(
            parked.take(last, &the_plugin()),
            None,
            "a parked state was handed out twice"
        );
    }

    /// ⛔⛔ **FINAL REVIEW B, ITEM 7 — A PEER'S UNDO OF A TRACK DELETE BRINGS
    /// BACK THE STATE THIS MACHINE STORED, FOR A PLUGIN THAT IS NOT LOADED
    /// HERE.**
    ///
    /// ▶ States never cross a room, so the peer's undo re-creates the device
    /// EMPTY. `keep_local_states` only helps while the track is held, and
    /// `Parked` only holds what a RUNNING plugin answered — this one is not
    /// installed on this machine, so nothing was parked. The next Save wrote
    /// the empty state over the producer's settings.
    #[test]
    fn a_peers_undo_of_a_track_delete_brings_back_a_state_no_plugin_here_held() {
        let turn = Mutex::new(());
        let parked = Parked::new();
        let remembered = Remembered::new();
        let track = TrackId::new();
        let device = DeviceId::new();
        let world = World {
            missing: true,
            ..World::default()
        };
        // Opened here: the file stores the producer's settings for a plugin
        // this machine does not have.
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, the_plugin()));
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, b"the producer's settings".to_vec());
        reconcile_serially(&turn, &parked, &remembered, &world, true);
        assert!(
            world.loaded().is_empty(),
            "the fixture's plugin must not be loaded here"
        );

        // A peer deletes the track: the device and its state leave the project.
        world.wanted.lock().expect("fresh").clear();
        world.stored.lock().expect("fresh").remove(&device);
        reconcile_serially(&turn, &parked, &remembered, &world, false);

        // The peer undoes it: the device is back, with an EMPTY state.
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, the_plugin()));
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, Vec::new());
        reconcile_serially(&turn, &parked, &remembered, &world, false);

        assert_eq!(
            world.stored.lock().expect("fresh").get(&device).cloned(),
            Some(b"the producer's settings".to_vec()),
            "a peer's undo of a track delete left the project with no settings for a plugin \
             this machine does not run — the next Save writes the loss into the file"
        );
    }

    /// ⛔ **ITEM 7 — AND A PLUGIN THAT IS LOADED HERE COMES BACK WITH WHAT IT
    /// HELD**: the project gets the stored state before the load, and the load
    /// is still handed the live one that was parked.
    #[test]
    fn a_loaded_plugin_brought_back_by_a_peer_gets_the_live_state_and_the_project_is_not_empty() {
        let turn = Mutex::new(());
        let parked = Parked::new();
        let remembered = Remembered::new();
        let track = TrackId::new();
        let device = DeviceId::new();
        let world = World::default();
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, the_plugin()));
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, b"as saved".to_vec());
        reconcile_serially(&turn, &parked, &remembered, &world, true);
        // Tweaked since the save.
        world
            .loaded
            .lock()
            .expect("fresh")
            .insert(device, (the_plugin(), b"as it sounds now".to_vec()));

        world.wanted.lock().expect("fresh").clear();
        world.stored.lock().expect("fresh").remove(&device);
        reconcile_serially(&turn, &parked, &remembered, &world, false);
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((track, device, the_plugin()));
        world
            .stored
            .lock()
            .expect("fresh")
            .insert(device, Vec::new());
        reconcile_serially(&turn, &parked, &remembered, &world, false);

        assert_eq!(
            world.handed.lock().expect("fresh").last(),
            Some(&(device, Some(b"as it sounds now".to_vec()))),
            "the plugin came back without the live state it was released with"
        );
        assert_eq!(
            world.stored.lock().expect("fresh").get(&device).cloned(),
            Some(b"as saved".to_vec()),
            "the project was left with an empty state for a device that came back"
        );
    }

    /// ⛔ **ITEM 7 — WHAT IS REMEMBERED IS BOUNDED, AND A REPLACED PROJECT
    /// INHERITS NONE OF IT.**
    #[test]
    fn remembered_states_are_bounded_and_forgotten_when_the_project_is_replaced() {
        let remembered = Remembered::new();
        let track = TrackId::new();
        let kind = the_plugin();
        let none: [(TrackId, DeviceId, &DeviceKind, &[u8]); 0] = [];

        // Within one project, a removed device comes back with its state.
        let back = DeviceId::new();
        let _ = remembered.observe(0, [(track, back, &kind, &b"kept"[..])]);
        let _ = remembered.observe(0, none);
        assert_eq!(
            remembered.observe(0, [(track, back, &kind, &b""[..])]),
            vec![(track, back, kind.clone(), b"kept".to_vec())]
        );

        // More removals than the bound: the oldest is forgotten.
        let first = DeviceId::new();
        let _ = remembered.observe(0, [(track, first, &kind, &b"first"[..])]);
        let _ = remembered.observe(0, none);
        for _ in 0..MAX_REMEMBERED_GONE {
            let other = DeviceId::new();
            let _ = remembered.observe(0, [(track, other, &kind, &b"other"[..])]);
            let _ = remembered.observe(0, none);
        }
        assert!(
            remembered
                .observe(0, [(track, first, &kind, &b""[..])])
                .is_empty(),
            "a removed device's state was kept past the bound"
        );

        // A replaced project brings its own states.
        let old = DeviceId::new();
        let _ = remembered.observe(0, [(track, old, &kind, &b"the old project's"[..])]);
        let _ = remembered.observe(0, none);
        assert!(
            remembered
                .observe(1, [(track, old, &kind, &b""[..])])
                .is_empty(),
            "a replaced project was handed the previous project's state"
        );
    }

    /// ⛔⛔ **H1, ITEM 13 — TWO RECONCILES AT ONCE END WITH EXACTLY WHAT THE
    /// PROJECT HOLDS.**
    ///
    /// ▶ Reconciles were not serialized, and each read the project when it was
    /// ASKED. An Undo's reconcile loading a plugin (seconds) raced a peer's
    /// edit that removed it again: the second read "loaded" before the first
    /// had finished, released nothing, and the first then finished loading a
    /// plugin nobody wanted — a process and a window for a device that is gone.
    #[test]
    fn two_reconciles_at_once_end_with_what_the_project_holds() {
        let turn = Mutex::new(());
        let parked = Parked::new();
        let device = DeviceId::new();
        let world = World {
            slow_load: std::time::Duration::from_millis(300),
            ..World::default()
        };
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((TrackId::new(), device, the_plugin()));

        std::thread::scope(|scope| {
            scope.spawn(|| reconcile_serially(&turn, &parked, &Remembered::new(), &world, false));
            // The removal lands while that load is still spawning.
            std::thread::sleep(std::time::Duration::from_millis(50));
            world.wanted.lock().expect("fresh").clear();
            scope.spawn(|| reconcile_serially(&turn, &parked, &Remembered::new(), &world, false));
        });

        assert!(
            world.loaded().is_empty(),
            "a plugin the project no longer holds was left running"
        );
    }

    /// ⛔⛔ **H1, ITEM 8 — A PRESET CARRIES ITS OWN TRACK'S LIVE STATES, AND
    /// NOTHING ELSE CHANGES.**
    #[test]
    fn a_preset_chain_carries_what_its_plugins_hold_now() {
        use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, PluginIdentity};
        let device = |state: &[u8]| Device {
            id: DeviceId::new(),
            kind: DeviceKind::Clap {
                identity: PluginIdentity {
                    uid: "com.example.reverb".to_owned(),
                    name: "Reverb".to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1".to_owned(),
                },
            },
            domain: Domain::Audio,
            enabled: true,
            state: state.to_vec(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let chain = DeviceChain {
            devices: vec![
                device(b"as saved"),
                device(b"as saved too"),
                device(b"mine, as saved"),
            ],
        };
        let live = chain.devices[0].id;
        let swapped = chain.devices[2].id;
        let reverb = chain.devices[0].kind.clone();
        let preset = chain_with_states(
            &chain,
            &[
                (live, (reverb, b"as it sounds now".to_vec())),
                // ⛔ F3-3: a sandbox still running ANOTHER plugin under the id.
                (swapped, (a_plugin("com.vendor.one"), b"one's".to_vec())),
            ],
        );
        assert_eq!(preset.devices[0].state, b"as it sounds now");
        assert_eq!(
            preset.devices[1].state, b"as saved too",
            "a plugin that did not answer lost its state from the preset"
        );
        assert_eq!(
            preset.devices[2].state, b"mine, as saved",
            "⛔⛔ another plugin's live state went into this plugin's preset"
        );
        assert_eq!(
            chain.devices[0].state, b"as saved",
            "the project's own chain was written to"
        );
    }

    /// ⛔ **H1, ITEM 5 — A SAVE READS THE DELAY A RUNNING PLUGIN REPORTS HERE**,
    /// and nothing for one that is not running.
    ///
    /// ⛔⛔ **TASK-368B — AND IT IS THE PLUGIN'S OWN.** This gate asserted the
    /// opposite: *"the block this design runs behind is part of the delay a
    /// file must carry"* — so a 32-frame plugin, activated as `load_device`
    /// activates one, went into the file as 8,224 frames, and a machine without
    /// it delayed its placeholder by ~170 ms that were never the plugin's.
    #[test]
    fn a_running_plugin_reports_its_own_delay_and_a_stopped_one_nothing() {
        use wavelyne_host::device::{Activation, Device};
        let (log, _logged) = std::sync::mpsc::channel();
        let entry = HostedSandbox::new();
        *entry.lock() = Some(a_quartering_child(32, log));
        assert_eq!(
            reported_latency(&entry),
            None,
            "a plugin that is not running reported a delay"
        );
        if let Some(sandbox) = entry.lock().as_mut() {
            // ⚠ As `load_device` activates a live plugin: at the largest block
            // the engine may ever ask for.
            sandbox
                .activate(Activation {
                    sample_rate: 48_000.0,
                    max_block_frames: MAX_BLOCK_FRAMES as u32,
                })
                .expect("the stand-in activates");
            // ⚠ One block, so the plugin's own figure arrives with an answer.
            let silence = [0.0_f32; 64];
            let mut left = [0.0_f32; 64];
            let mut right = [0.0_f32; 64];
            let mut events_out = EventList::new();
            let inputs: [&[f32]; CHANNELS] = [&silence, &silence];
            let mut outputs: [&mut [f32]; CHANNELS] = [&mut left, &mut right];
            sandbox
                .process_offline(&mut ProcessBlock {
                    frames: 64,
                    inputs: &inputs,
                    key: &[],
                    outputs: &mut outputs,
                    events_in: &[],
                    events_out: &mut events_out,
                    transport: TransportInfo::default(),
                })
                .expect("the stand-in answers");
        }
        assert_eq!(
            reported_latency(&entry),
            Some(32),
            "⛔ the delay a Save writes into the file is not the plugin's own — the \
             {MAX_BLOCK_FRAMES}-frame activation block went in with it"
        );
    }

    /// ⛔⛔ **H1, ITEM 16 — A PLUGIN RUNNING AT A RATE THE ENGINE IS NOT RUNNING
    /// AT IS ACTIVATED AGAIN, AND ONE THAT IS RIGHT IS LEFT ALONE.**
    #[test]
    fn a_plugin_activated_at_the_wrong_rate_is_activated_again() {
        use wavelyne_host::device::{Activation, Device};
        let (mut sandbox, activations) = a_sandbox_holding(b"");
        sandbox
            .activate(Activation {
                sample_rate: 48_000.0,
                max_block_frames: 512,
            })
            .expect("the stand-in activates");
        let entry = Arc::new(HostedSandbox::new());
        *entry.lock() = Some(sandbox);
        let entries = vec![Arc::clone(&entry)];

        assert_eq!(
            retune(&entries, 48_000.0),
            0,
            "a plugin at the right rate was restarted"
        );
        assert_eq!(
            retune(&entries, 44_100.0),
            1,
            "a plugin activated at the 48 kHz fallback kept running at it on a 44.1 kHz device"
        );
        assert_eq!(
            entry.lock().as_ref().and_then(Sandbox::activated_rate),
            Some(44_100.0)
        );
        assert_eq!(activations.load(Ordering::SeqCst), 2);
    }

    // ── TASK-368: an export's own plugins ─────────────────────────────────

    /// ⚠ **The stand-in plugin over a real pipe** — the same framed protocol
    /// `wavelyne-hostproc` speaks, and the gain every hosting gate uses as the
    /// signature: each block comes back multiplied by a quarter, declaring
    /// `latency`. Every control request it is sent is told to `log`, in order.
    fn a_quartering_child(latency: u32, log: std::sync::mpsc::Sender<String>) -> Sandbox {
        a_quartering_child_that_hangs_after(
            usize::MAX,
            latency,
            log,
            std::time::Duration::from_secs(5),
        )
    }

    /// ⚠ **The same stand-in, hung after `blocks` blocks** — B-10: the block
    /// after them is never answered, and from then on it reads every request
    /// and answers none, as a plugin stuck in its own `process` does. Every
    /// control request still reaches `log`, so a test can tell what was SENT
    /// to a child that no longer answers. ⚠ `watchdog` is how long the
    /// sandbox waits for each answer.
    fn a_quartering_child_that_hangs_after(
        blocks: usize,
        latency: u32,
        log: std::sync::mpsc::Sender<String>,
        watchdog: std::time::Duration,
    ) -> Sandbox {
        use wavelyne_host::proto::{
            self, AudioMessage, ControlRequest, ControlResponse, FrameKind,
        };
        let (from_child, mut child_out) = std::io::pipe().expect("a pipe");
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut request = AudioMessage::default();
            let mut answer = AudioMessage::default();
            let mut outgoing = Vec::new();
            let mut left = blocks;
            let mut hung = false;
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                if kind == FrameKind::ProcessRequest {
                    if left == 0 {
                        hung = true;
                    }
                    if hung {
                        continue;
                    }
                    left -= 1;
                    if request.decode_into(&buffer).is_err() {
                        return;
                    }
                    answer.frames = request.frames;
                    answer.channels = request.channels;
                    answer.samples.clear();
                    answer
                        .samples
                        .extend(request.samples.iter().map(|sample| sample * 0.25));
                    answer.latency_samples = latency;
                    answer.encode_into(&mut outgoing);
                    if proto::write_frame(&mut child_out, FrameKind::ProcessResponse, &outgoing)
                        .is_err()
                    {
                        return;
                    }
                    continue;
                }
                let Ok(control) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                let said = match &control {
                    ControlRequest::LoadState { state } => {
                        format!("state {}", String::from_utf8_lossy(state))
                    }
                    ControlRequest::SetOffline { offline } => format!("offline {offline}"),
                    ControlRequest::Activate { activation } => {
                        format!("activate {}", activation.sample_rate)
                    }
                    ControlRequest::Shutdown => "shutdown".to_owned(),
                    other => format!("{other:?}"),
                };
                let _ = log.send(said);
                if control == ControlRequest::Shutdown {
                    return;
                }
                if hung {
                    continue;
                }
                let Ok((kind, payload)) = proto::encode_response(ControlResponse::Ok) else {
                    return;
                };
                if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                    return;
                }
            }
        });
        Sandbox::connect(from_child, to_child, None, watchdog)
    }

    // ── TASK-361H: a side chain ──────────────────────────────────────────

    /// ⚠ **A stand-in plugin with a side chain, loaded over a real pipe** —
    /// it answers the load with a stereo main input and a stereo auxiliary one
    /// after it (Freally Takelight's layout), `Ok` to every other request, and
    /// every block with its signal MINUS its key: silence exactly when the key
    /// arrives, level with the signal.
    fn a_keyed_child() -> Result<Sandbox, wavelyne_host::device::DeviceError> {
        a_keyed_child_making_notes(0)
    }

    /// ⚠ **The same stand-in with `note_outputs` note outputs** — B-1: a
    /// plugin that makes notes another track can play.
    fn a_keyed_child_making_notes(
        note_outputs: u16,
    ) -> Result<Sandbox, wavelyne_host::device::DeviceError> {
        use wavelyne_host::device::{BusInfo, BusKind, BusLayout, DeviceDescriptor, PluginFormat};
        use wavelyne_host::proto::{
            self, AudioMessage, ControlRequest, ControlResponse, FrameKind,
        };
        let (from_child, mut child_out) = std::io::pipe().expect("a pipe");
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let bus = |kind, name: &str| BusInfo {
                name: name.to_owned(),
                channels: 2,
                kind,
                active: true,
            };
            let mut buffer = Vec::new();
            let mut request = AudioMessage::default();
            let mut answer = AudioMessage::default();
            let mut outgoing = Vec::new();
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                if kind == FrameKind::ProcessRequest {
                    if request.decode_into(&buffer).is_err() {
                        return;
                    }
                    let frames = request.frames as usize;
                    let main = request.main_channels();
                    answer.frames = request.frames;
                    answer.channels = 2;
                    answer.samples.clear();
                    for lane in 0..2 {
                        let signal = request.channel(lane).unwrap_or_default();
                        let key = (request.key_channels > 0)
                            .then(|| request.channel(main + lane))
                            .flatten()
                            .unwrap_or_default();
                        answer.samples.extend((0..frames).map(|frame| {
                            signal.get(frame).copied().unwrap_or(0.0)
                                - key.get(frame).copied().unwrap_or(0.0)
                        }));
                    }
                    answer.encode_into(&mut outgoing);
                    if proto::write_frame(&mut child_out, FrameKind::ProcessResponse, &outgoing)
                        .is_err()
                    {
                        return;
                    }
                    continue;
                }
                let Ok(control) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                if control == ControlRequest::Shutdown {
                    return;
                }
                let response = match control {
                    ControlRequest::Load { path, uid, .. } => ControlResponse::Loaded {
                        descriptor: Box::new(DeviceDescriptor {
                            identity: wavelyne_project::track::PluginIdentity {
                                uid,
                                name: "Keyed".to_owned(),
                                vendor: "Example".to_owned(),
                                version: "1".to_owned(),
                            },
                            format: PluginFormat::Clap,
                            path,
                            domain: wavelyne_project::track::Domain::Audio,
                            has_editor: false,
                            what_it_is: String::new(),
                        }),
                        params: Vec::new(),
                        layout: Box::new(BusLayout {
                            inputs: vec![
                                bus(BusKind::Main, "Input"),
                                bus(BusKind::Aux, "Sidechain"),
                            ],
                            outputs: vec![bus(BusKind::Main, "Output")],
                            note_inputs: 0,
                            note_outputs,
                        }),
                        latency_samples: 0,
                    },
                    _ => ControlResponse::Ok,
                };
                let Ok((kind, payload)) = proto::encode_response(response) else {
                    return;
                };
                if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                    return;
                }
            }
        });
        Sandbox::connect_loaded(
            from_child,
            to_child,
            None,
            std::time::Duration::from_secs(5),
            PluginFormat::Clap,
            std::path::Path::new("Keyed.clap"),
            "com.example.keyed",
        )
    }

    /// ⛔⛔ **A LOADED PLUGIN WITH A SIDE CHAIN IS OFFERED ITS KEY** — the
    /// live half. ▶ Nothing told the graph a hosted plugin had a side-chain
    /// input, so no key could be routed to one.
    #[test]
    fn a_loaded_plugin_with_a_side_chain_is_offered_its_key() {
        let mut sandbox = a_keyed_child().expect("the stand-in loads");
        assert_eq!(
            sandbox.state().key_channels(),
            2,
            "the layout's side chain was not read"
        );
        let map: VoiceMap = Mutex::new(HashMap::new());
        let device = DeviceId::new();
        let hosted = Arc::new(Hosted::new("Keyed".to_owned()));
        let voice = sandbox.take_voice().expect("a fresh sandbox has its voice");
        assert!(hosted.install(voice).is_none());
        map.lock()
            .expect("fresh")
            .insert(device, Arc::clone(&hosted));
        let mut voices = HostedVoices { voices: &map };
        let taken = wavelyne_audio::mixer::Voices::take(&mut voices, device.to_bytes())
            .expect("a loaded plugin is handed to the plan");
        assert!(
            taken.takes_key(),
            "⛔ a plugin with a side-chain bus told the graph it has none, so no key can reach it"
        );
        drop(taken);
        drop(sandbox);
    }

    /// ⛔⛔ **A LOADED PLUGIN THAT MAKES NOTES SAYS SO, AND ONE THAT MAKES
    /// NONE DOES NOT** — B-1 of the M2 closeout review, the live half and an
    /// export's. ▶ The graph levels a track playing another track's notes by
    /// how late they are; nothing told it a hosted instrument made any.
    #[test]
    fn a_loaded_plugin_with_a_note_output_says_it_makes_notes() {
        use wavelyne_audio::mixer::Voices as _;
        for (outputs, makes) in [(1, true), (0, false)] {
            let mut sandbox = a_keyed_child_making_notes(outputs).expect("the stand-in loads");
            let map: VoiceMap = Mutex::new(HashMap::new());
            let device = DeviceId::new();
            let hosted = Arc::new(Hosted::new("Notes".to_owned()));
            let voice = sandbox.take_voice().expect("a fresh sandbox has its voice");
            assert!(hosted.install(voice).is_none());
            map.lock()
                .expect("fresh")
                .insert(device, Arc::clone(&hosted));
            let mut voices = HostedVoices { voices: &map };
            let taken = voices
                .take(device.to_bytes())
                .expect("a loaded plugin is handed to the plan");
            // ⚠ Live, as late as the block it runs behind: none measured yet.
            assert_eq!(
                taken.emitted_notes_late_by(),
                makes.then_some(0),
                "⛔ a plugin with {outputs} note output(s) told the graph otherwise"
            );
            drop(taken);
            drop(sandbox);

            let plan = OfflinePlan {
                start: vec![nova(device, b"")],
                absent: Vec::new(),
            };
            let mut exported =
                OfflineVoices::start(plan, 48_000, |_| a_keyed_child_making_notes(outputs));
            let taken = exported
                .take(device.to_bytes())
                .expect("the export did not start the plugin");
            // ⚠ In an export, in step: not late at all.
            assert_eq!(
                taken.emitted_notes_late_by(),
                makes.then_some(0),
                "⛔ an export's instance with {outputs} note output(s) said otherwise"
            );
        }
    }

    /// ⛔⛔ **AN EXPORT KEYS ITS OWN INSTANCE, IN STEP** — the bounce is the
    /// mix, side chain included.
    #[test]
    fn an_exports_keyed_plugin_hears_its_key_in_the_same_block() {
        use wavelyne_audio::mixer::Voices as _;
        let device = DeviceId::new();
        let plan = OfflinePlan {
            start: vec![nova(device, b"")],
            absent: Vec::new(),
        };
        let mut voices = OfflineVoices::start(plan, 48_000, |_| a_keyed_child());
        let mut taken = voices
            .take(device.to_bytes())
            .expect("⛔ the export did not start the keyed plugin");
        assert!(
            taken.takes_key(),
            "⛔ the export's instance was not offered its key"
        );
        let frames = 64;
        let mut samples = vec![0.5_f64; frames * CHANNELS];
        let key = vec![0.5_f64; frames * CHANNELS];
        let mut events = Vec::with_capacity(8);
        taken.process_foreign_keyed(
            &mut samples,
            &key,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );
        assert!(
            samples.iter().all(|sample| sample.abs() < 1e-9),
            "⛔ the plugin's signal minus its key was not silence — the key never reached its \
             side chain: {:?}",
            &samples[..4]
        );
        // ⚠ And unkeyed, the side chain is silence: the signal comes back whole.
        let mut samples = vec![0.5_f64; frames * CHANNELS];
        taken.process_foreign(
            &mut samples,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );
        assert!(
            samples.iter().all(|sample| (sample - 0.5).abs() < 1e-9),
            "an unkeyed block heard a key"
        );
        drop(taken);
        drop(voices);
    }

    fn nova(device: DeviceId, state: &[u8]) -> OfflinePlugin {
        OfflinePlugin {
            device,
            name: "Nova".to_owned(),
            format: wavelyne_host::device::PluginFormat::Vst3,
            path: "Nova.vst3".to_owned(),
            uid: "com.example.nova".to_owned(),
            state: state.to_vec(),
        }
    }

    /// Every line the child has logged so far, waiting up to a second for the
    /// first.
    fn logged(log: &std::sync::mpsc::Receiver<String>) -> Vec<String> {
        let mut lines = Vec::new();
        if let Ok(first) = log.recv_timeout(std::time::Duration::from_secs(1)) {
            lines.push(first);
        }
        while let Ok(line) = log.try_recv() {
            lines.push(line);
        }
        lines
    }

    /// One planar stereo block of `frames` frames of `0.5` through `device`.
    fn half_through(device: &mut Box<dyn ForeignDevice>, frames: usize) -> Vec<f64> {
        let mut samples = vec![0.5_f64; frames * CHANNELS];
        let mut events = Vec::with_capacity(8);
        device.process_foreign(
            &mut samples,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );
        samples
    }

    /// ⛔⛔ **TASK-368 — AN EXPORT STARTS AN INSTANCE OF ITS OWN: THE STATE THE
    /// SESSION HOLDS, TOLD IT IS OFFLINE, AT THE EXPORT'S RATE — IN STEP, AND
    /// CLOSED WHEN THE EXPORT ENDS.**
    #[test]
    fn an_export_starts_its_own_instance_offline_in_step_and_closes_it() {
        use wavelyne_app::bounce::Plugins as _;
        use wavelyne_audio::mixer::Voices as _;
        let device = DeviceId::new();
        let (log_tx, log) = std::sync::mpsc::channel();
        let plan = OfflinePlan {
            start: vec![nova(device, b"as it sounds now")],
            absent: Vec::new(),
        };
        let mut voices =
            OfflineVoices::start(plan, 96_000, |_| Ok(a_quartering_child(32, log_tx.clone())));
        assert_eq!(
            logged(&log),
            vec!["state as it sounds now", "offline true", "activate 96000"],
            "⛔ the export's instance was not handed the session's state, told it renders \
             offline, and activated at the export's rate — in that order"
        );

        let mut taken = voices
            .take(device.to_bytes())
            .expect("⛔ the export's plans were not handed the plugin it started");
        assert_eq!(
            taken.latency_samples(),
            32,
            "⛔ the export compensates a delay that is not the plugin's own — a block behind is \
             the live design's, not an export's"
        );
        for frames in [64, 37, 2_048] {
            assert!(
                half_through(&mut taken, frames)
                    .iter()
                    .all(|sample| (sample - 0.125).abs() < 1e-9),
                "⛔ a block of {frames} frames did not come back through the plugin in the same \
                 call"
            );
        }
        assert_eq!(voices.absent(device.to_bytes()), None);
        assert_eq!(
            voices.absent(DeviceId::new().to_bytes()),
            Some("it was not started for this export".to_owned())
        );

        // ⛔ The next file starts from a plugin with nothing ringing in it — and
        // only a plugin that played is reset.
        voices.rewind();
        assert_eq!(
            logged(&log),
            vec!["activate 96000"],
            "a played plugin was not rewound"
        );
        voices.rewind();
        assert!(
            log.recv_timeout(std::time::Duration::from_millis(200))
                .is_err(),
            "a plugin that had not played since was reset again"
        );

        drop(taken);
        drop(voices);
        assert_eq!(
            log.recv_timeout(std::time::Duration::from_secs(3))
                .ok()
                .as_deref(),
            Some("shutdown"),
            "⛔ the export's instance was left running after the export ended"
        );
    }

    /// ⛔⛔ **A PLUGIN THAT STOPPED ANSWERING DURING AN EXPORT IS NOT WOKEN
    /// FOR THE NEXT FILE** — B-10 of the M2 closeout review.
    ///
    /// ▶ `render` marked the instance played before the block that then timed
    /// out, so the rewind before the next file — the next stem — activated
    /// it again: one more request to a child that answers nothing, and the
    /// whole watchdog waited out against it, per file, for an instance the
    /// export had already given up on.
    #[test]
    fn a_plugin_that_stopped_answering_is_not_rewound_for_the_next_file() {
        use wavelyne_app::bounce::Plugins as _;
        use wavelyne_audio::mixer::Voices as _;
        let device = DeviceId::new();
        let (log_tx, log) = std::sync::mpsc::channel();
        let plan = OfflinePlan {
            start: vec![nova(device, b"")],
            absent: Vec::new(),
        };
        // ⚠ It answers the block that primes it, and nothing after. ⚠ Two seconds to answer, not
        // 400 ms: under `cargo test`'s six lanes beside another session's CI, the stand-in's
        // thread missed 400 ms on the PRIMING block and the test failed before it tested
        // anything (676's check, 2026-11-22). A rewind that waited on the hung instance still
        // fails below, by far: its bound is 100 ms.
        let mut voices = OfflineVoices::start(plan, 48_000, |_| {
            Ok(a_quartering_child_that_hangs_after(
                1,
                0,
                log_tx.clone(),
                std::time::Duration::from_secs(2),
            ))
        });
        assert_eq!(
            logged(&log),
            vec!["offline true", "activate 48000"],
            "the stand-in did not start as an export's instance"
        );
        let mut taken = voices
            .take(device.to_bytes())
            .expect("the export did not start the plugin");
        // ⚠ The block it never answers: silence, and the instance has failed.
        assert!(half_through(&mut taken, 64)
            .iter()
            .all(|sample| *sample == 0.0));
        assert!(
            voices
                .absent(device.to_bytes())
                .is_some_and(|why| why.starts_with("it stopped answering")),
            "the instance that timed out was not named as stopped"
        );

        let started = std::time::Instant::now();
        voices.rewind();
        let took = started.elapsed();
        let sent = logged_within(&log, std::time::Duration::from_millis(200));
        assert!(
            !sent.iter().any(|line| line.starts_with("activate")),
            "⛔ an instance that had stopped answering was activated again for the next file: \
             {sent:?}"
        );
        assert!(
            took < std::time::Duration::from_millis(100),
            "⛔ the rewind before the next file waited {took:?} on an instance that had stopped \
             answering"
        );
        drop(taken);
        drop(voices);
    }

    /// Every line the child logs within `wait`.
    fn logged_within(
        log: &std::sync::mpsc::Receiver<String>,
        wait: std::time::Duration,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        while let Ok(line) = log.recv_timeout(wait) {
            lines.push(line);
        }
        lines
    }

    /// ⛔⛔ **A PLUGIN'S VELOCITY IS A LEVEL BY THE TIME IT IS A NOTE** — B-2
    /// of the M2 closeout review.
    ///
    /// ▶ A plugin is untrusted code, and `as_note` cast its `f64` velocity
    /// straight to `f32`: a NaN reached a stock voice as a NaN gain, and a
    /// stray 2.5 played two and a half times full scale. ⚠ The ends are
    /// clamped, and a NaN — which has no direction — plays at full velocity:
    /// a note the plugin plainly sent is heard and recorded, never turned into
    /// a zero-velocity note-on, which a clip reads as a release.
    ///
    /// ⛔ **And so is never quieter than 1/127** — the review of B-2: a −0.5,
    /// a −∞ or a 0 clamped to zero WAS that release.
    #[test]
    fn a_plugins_velocity_is_a_level_by_the_time_it_is_a_note() {
        let softest = 1.0_f32 / 127.0;
        for (sent, kept) in [
            (f64::NAN, 1.0_f32),
            (f64::INFINITY, 1.0),
            (f64::NEG_INFINITY, softest),
            (2.5, 1.0),
            (-0.5, softest),
            (0.0, softest),
            (0.25, 0.25),
        ] {
            let note = as_note(&Event::NoteOn {
                sample_offset: 0,
                channel: 0,
                key: 60,
                velocity: sent,
            });
            let Some(wavelyne_dsp::device::TimedNote {
                message: wavelyne_dsp::device::NoteMessage::On { velocity, .. },
                ..
            }) = note
            else {
                panic!("a note-on with a velocity of {sent} was dropped: {note:?}");
            };
            assert!(
                velocity.is_finite() && (velocity - kept).abs() < 1e-6,
                "⛔ a plugin's velocity of {sent} reached the engine as {velocity}, not {kept}"
            );
        }
    }

    /// ⛔ **A PLUGIN THAT WILL NOT START IS NAMED AND RENDERS AS A
    /// PLACEHOLDER, AND THE OTHERS STILL START.**
    #[test]
    fn a_plugin_that_will_not_start_is_named_and_the_others_still_start() {
        use wavelyne_app::bounce::Plugins as _;
        use wavelyne_audio::mixer::Voices as _;
        let (broken, working) = (DeviceId::new(), DeviceId::new());
        let (log_tx, _log) = std::sync::mpsc::channel();
        let plan = OfflinePlan {
            start: vec![nova(broken, b""), nova(working, b"")],
            absent: vec![(DeviceId::new(), "it is not on this machine".to_owned())],
        };
        let mut voices = OfflineVoices::start(plan, 48_000, |plugin| {
            if plugin.device == broken {
                Err(wavelyne_host::device::DeviceError::NotFound(
                    "Nova.vst3".to_owned(),
                ))
            } else {
                Ok(a_quartering_child(0, log_tx.clone()))
            }
        });
        assert!(voices.take(broken.to_bytes()).is_none());
        assert!(
            voices
                .absent(broken.to_bytes())
                .is_some_and(|why| why.starts_with("it would not start")),
            "a plugin that would not start was not named"
        );
        assert!(voices.take(working.to_bytes()).is_some());
        assert_eq!(voices.absent(working.to_bytes()), None);
    }

    /// ⛔ **THE PLAN: A PLUGIN NOT ON THIS MACHINE IS ABSENT, ONE SWITCHED OFF
    /// IS NOT STARTED, AND ONE THAT IS HERE STARTS FROM WHAT THE SESSION HOLDS
    /// NOW** — the live state over the saved one.
    #[test]
    fn an_exports_plan_starts_what_is_here_from_the_live_state() {
        use wavelyne_project::track::{
            Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind,
        };
        // ⚠ A different NAME for the one that is gone too: `resolve` falls back
        // to name and vendor, and would find "Nova" by name.
        let identity = |uid: &str| PluginIdentity {
            uid: uid.to_owned(),
            name: if uid == "com.example.gone" {
                "Gone"
            } else {
                "Nova"
            }
            .to_owned(),
            vendor: "Example".to_owned(),
            version: "1".to_owned(),
        };
        let device = |uid: &str, enabled: bool| Device {
            id: DeviceId::new(),
            kind: DeviceKind::Vst3 {
                identity: identity(uid),
            },
            domain: Domain::Audio,
            enabled,
            state: b"as saved".to_vec(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let (here, gone, off) = (
            device("com.example.nova", true),
            device("com.example.gone", true),
            device("com.example.nova", false),
        );
        let (here_id, gone_id) = (here.id, gone.id);
        let mut track = Track::new(TrackKind::Audio, "Vox");
        track.chain.devices = vec![here, gone, off];
        let mut project =
            wavelyne_project::Project::new(wavelyne_project::id::AuthorId::new(), "Test", 0);
        project
            .commit(wavelyne_project::ops::add_track(track), 0)
            .expect("a track is valid")
            .expect("and it changed something");
        let index = wavelyne_host::scan::PluginIndex {
            plugins: vec![wavelyne_host::scan::ScannedPlugin {
                descriptor: wavelyne_host::device::DeviceDescriptor {
                    identity: identity("com.example.nova"),
                    format: wavelyne_host::device::PluginFormat::Vst3,
                    path: "C:/Plugins/Nova.vst3".to_owned(),
                    domain: Domain::Audio,
                    has_editor: false,
                    what_it_is: String::new(),
                },
                key: wavelyne_host::scan::CacheKey {
                    path: "C:/Plugins/Nova.vst3".to_owned(),
                    modified: 0,
                    size: 0,
                },
            }],
            blocked: Vec::new(),
        };
        let asked = Mutex::new(Vec::new());
        let nova = DeviceKind::Vst3 {
            identity: identity("com.example.nova"),
        };
        let plan = offline_plan(&project, &index, |device| {
            asked.lock().expect("not poisoned").push(device);
            (device == here_id).then(|| (nova.clone(), b"as it sounds now".to_vec()))
        });
        assert_eq!(
            asked.into_inner().expect("not poisoned"),
            vec![here_id],
            "⚠ a device that will not start was asked for its state — a round trip to its \
             process, thrown away"
        );

        // ⛔⛔ F3-3: a sandbox still running ANOTHER plugin under the device's
        // id — a peer's swap the reconcile has not caught up with — hands the
        // export nothing; it starts from what the project saved.
        let other = DeviceKind::Vst3 {
            identity: identity("com.example.other"),
        };
        let swapped = offline_plan(&project, &index, |device| {
            (device == here_id).then(|| (other.clone(), b"the other's".to_vec()))
        });
        assert_eq!(
            swapped.start.first().map(|plugin| plugin.state.clone()),
            Some(b"as saved".to_vec()),
            "⛔⛔ an export handed one plugin's live state to another"
        );
        assert_eq!(
            plan.start,
            vec![OfflinePlugin {
                device: here_id,
                name: "Nova".to_owned(),
                format: wavelyne_host::device::PluginFormat::Vst3,
                path: "C:/Plugins/Nova.vst3".to_owned(),
                uid: "com.example.nova".to_owned(),
                state: b"as it sounds now".to_vec(),
            }],
            "⛔ the export would not start the plugin the producer is hearing, as they hear it"
        );
        assert_eq!(
            plan.absent,
            vec![(gone_id, "it is not on this machine".to_owned())]
        );
    }

    /// ⛔⛔ **TASK-368, THE WHOLE CHAIN: A SONG, ITS EXPORT, THE EXPORT'S OWN
    /// SANDBOX OVER A REAL PIPE — AND THE PLUGIN'S SIGNATURE IN THE FILE.**
    ///
    /// ▶ Every export was rendered with `NoVoices`, so a song through a plugin
    /// exported at the level it had without one.
    #[test]
    fn an_export_runs_its_own_sandbox_and_its_signature_is_in_the_file() {
        use wavelyne_project::track::{
            Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind,
        };
        let mut project =
            wavelyne_project::Project::new(wavelyne_project::id::AuthorId::nil(), "Hosted", 0);
        let ppq = u64::from(project.ppq());
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        project
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("a track is valid")
            .expect("and it changed something");
        let mut source = wavelyne_project::source::MidiSource::empty("Keys", ppq * 4);
        for beat in 0..4 {
            let note = wavelyne_project::ops::note(
                wavelyne_project::id::AuthorId::nil(),
                beat * ppq,
                ppq * 3 / 4,
                60,
                100,
            );
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(wavelyne_project::ops::add_midi_source(source), 2)
            .expect("a source is valid")
            .expect("and it changed something");
        project
            .commit(
                wavelyne_project::ops::place_pattern(track_id, source_id, 0, ppq * 4, "Verse"),
                3,
            )
            .expect("a placement is valid")
            .expect("and it changed something");
        let piano = Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "factory.grandpiano".to_owned(),
            },
            domain: Domain::Instrument,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let plugin = Device {
            id: DeviceId::new(),
            kind: DeviceKind::Vst3 {
                identity: PluginIdentity {
                    uid: "com.example.nova".to_owned(),
                    name: "Nova".to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1".to_owned(),
                },
            },
            domain: Domain::Audio,
            ..piano.clone()
        };
        let plugin_id = plugin.id;
        for (at, device) in [piano, plugin].into_iter().enumerate() {
            let found = project.track(track_id).expect("the track is there");
            let gesture = wavelyne_project::chain::add_device(found, device, at)
                .expect("the chain takes it");
            project
                .commit(gesture, 4 + i64::try_from(at).unwrap_or(0))
                .expect("a device is valid")
                .expect("and it changed something");
        }

        let mut mixer = wavelyne_audio::mixer::Mixer::new();
        let mut projection = wavelyne_app::mixer::Projection::new();
        projection.apply(&project, &mut mixer);
        let mut playback = wavelyne_app::playback::Playback::new(48_000);
        playback.reproject(&project);
        projection.wire_streams(&project, &mut mixer, &playback);
        let render = |plugins: &mut dyn wavelyne_app::bounce::Plugins| {
            wavelyne_app::bounce::render_hosted(
                &project,
                &mixer,
                &projection,
                48_000,
                None,
                wavelyne_app::bounce::Reading::Audible,
                0,
                plugins,
                wavelyne_app::exporting::silent(),
            )
            .expect("the song renders")
        };

        let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |worst, s| worst.max(s.abs()));
        let bare = peak(&render(&mut wavelyne_audio::mixer::NoVoices));
        let (log_tx, _log) = std::sync::mpsc::channel();
        let mut voices = OfflineVoices::start(
            OfflinePlan {
                start: vec![nova(plugin_id, b"")],
                absent: Vec::new(),
            },
            48_000,
            |_| Ok(a_quartering_child(0, log_tx.clone())),
        );
        let through = peak(&render(&mut voices));

        assert!(
            bare > 0.01,
            "the piano was silent, so this proves nothing: {bare}"
        );
        assert!(
            (through - bare * 0.25).abs() < bare * 0.02,
            "⛔ the export does not carry the plugin's signature: {bare} came out as {through}, \
             and through the plugin's own sandbox it is {}",
            bare * 0.25
        );
    }

    /// ⛔⛔ **TASK-368 — THE EXPORT COMMAND STARTS THE EXPORT'S OWN PLUGINS AND
    /// HANDS THEM TO EVERY FILE.** ⚠ A gate on `main.rs`, which only the
    /// running application can drive: the companion export reached through
    /// `export` rather than `export_hosted` renders every plugin as a
    /// placeholder, and nothing else would say so.
    #[test]
    fn the_export_command_hands_the_export_its_own_plugins() {
        let main = match fs::read_to_string("src/main.rs") {
            Ok(text) => text,
            Err(error) => panic!("main.rs is beside this test: {error}"),
        };
        let body_of = |name: &str| -> String {
            let start = main
                .find(&format!("\nfn {name}("))
                .unwrap_or_else(|| panic!("`{name}` is not where it was"));
            let rest = &main[start..];
            rest[..rest.find("\n}\n").unwrap_or(rest.len())]
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let body = body_of("export_companion");
        for needle in ["start_offline_voices(", "companion::export_hosted("] {
            assert!(
                body.contains(needle),
                "⛔ `export_companion` never calls `{needle}` — the export renders without the \
                 producer's plugins"
            );
        }
        // ⚠ The start is shared with the phone's render (`start_offline_voices`): its own plugins,
        // started from the plan.
        let start = body_of("start_offline_voices");
        for needle in [
            "offline_plan_now(",
            "hosting::OfflineVoices::start(",
            "hosting::spawn_offline",
        ] {
            assert!(
                start.contains(needle),
                "⛔ `start_offline_voices` never calls `{needle}` — the export renders without the \
                 producer's plugins"
            );
        }
        // ⚠ And the plan it starts holds what the session's instances hold NOW.
        let plan = body_of("offline_plan_now");
        for needle in ["hosting::offline_plan(", "hosting::capture_one("] {
            assert!(
                plan.contains(needle),
                "⛔ `offline_plan_now` never calls `{needle}` — the export starts its plugins \
                 without the state the producer is hearing"
            );
        }
        assert!(
            !body.contains("companion::export("),
            "⛔ `export_companion` calls the companion export that renders every plugin as a \
             placeholder"
        );
    }
}
