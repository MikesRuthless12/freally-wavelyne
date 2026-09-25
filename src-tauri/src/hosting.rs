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
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use wavelyne_audio::graph::{CHANNELS, MAX_BLOCK_FRAMES};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_host::device::{Event, EventList, ProcessBlock, TransportInfo};
use wavelyne_host::sandbox::{Sandbox, SandboxState, SandboxVoice, VoiceCell};
use wavelyne_project::id::{DeviceId, TrackId};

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
}

impl HostedSandbox {
    /// An entry with nothing running in it yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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

/// ⛔ **Every hosted plugin a project holds**, as the track it is on and its
/// id. ⚠ Tracks only: `load_device` addresses a device through its track.
#[must_use]
pub fn hosted_devices(project: &wavelyne_project::Project) -> Vec<HostedDevice> {
    project
        .tracks()
        .into_iter()
        .flat_map(|track| {
            track
                .chain
                .devices
                .iter()
                .filter(|device| wavelyne_host::identity::hosted_identity(&device.kind).is_some())
                .map(move |device| (track.id, device.id))
        })
        .collect()
}

/// ⛔⛔ **WHAT RECONCILING THE LOADED SANDBOXES WITH A PROJECT MEANS** — CRT2.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reconcile {
    /// Sandboxes whose device is no longer in the project — or every one, when
    /// the project was replaced.
    pub release: Vec<DeviceId>,
    /// Hosted devices in the project that have no sandbox.
    pub load: Vec<(TrackId, DeviceId)>,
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
#[must_use]
pub fn reconcile(
    wanted: &[(TrackId, DeviceId)],
    loaded: &HashSet<DeviceId>,
    replaced: bool,
) -> Reconcile {
    let present: HashSet<DeviceId> = wanted.iter().map(|(_, device)| *device).collect();
    let mut release: Vec<DeviceId> = loaded
        .iter()
        .filter(|device| replaced || !present.contains(device))
        .copied()
        .collect();
    release.sort_unstable();
    let load = wanted
        .iter()
        .filter(|(_, device)| replaced || !loaded.contains(device))
        .copied()
        .collect();
    Reconcile { release, load }
}

/// ⛔ **How many taken-away states are kept at once.** A bound, not a feature:
/// each can be megabytes, and a session that undoes forty plugins away and
/// never brings them back must not hold forty samplers' states for ever.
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
#[derive(Default)]
pub struct Parked {
    held: Mutex<std::collections::VecDeque<(DeviceId, Vec<u8>)>>,
}

impl Parked {
    /// Nothing parked.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn held(&self) -> MutexGuard<'_, std::collections::VecDeque<(DeviceId, Vec<u8>)>> {
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// ⛔ Keep `state` for `device`, replacing anything parked for it. ⚠ The
    /// oldest goes first once [`MAX_PARKED`] are held.
    pub fn park(&self, device: DeviceId, state: Vec<u8>) {
        let mut held = self.held();
        held.retain(|(id, _)| *id != device);
        if held.len() >= MAX_PARKED {
            let _ = held.pop_front();
        }
        held.push_back((device, state));
    }

    /// ⛔ **The state parked for `device`, taken** — a load hands it over once.
    pub fn take(&self, device: DeviceId) -> Option<Vec<u8>> {
        let mut held = self.held();
        let at = held.iter().position(|(id, _)| *id == device)?;
        held.remove(at).map(|(_, state)| state)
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

/// A state to put back: the track, the device, and the bytes.
pub type Restored = (TrackId, DeviceId, Vec<u8>);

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
    /// Every hosted device the project held at the last look, and its state.
    present: HashMap<DeviceId, Vec<u8>>,
    /// Devices that have left the project since, oldest first.
    gone: std::collections::VecDeque<(DeviceId, Vec<u8>)>,
}

impl Memory {
    fn take_gone(&mut self, device: DeviceId) -> Option<Vec<u8>> {
        let at = self.gone.iter().position(|(id, _)| *id == device)?;
        self.gone.remove(at).map(|(_, state)| state)
    }

    fn push_gone(&mut self, device: DeviceId, state: Vec<u8>) {
        let _ = self.take_gone(device);
        self.gone.push_back((device, state));
        let mut bytes: usize = self.gone.iter().map(|(_, state)| state.len()).sum();
        while self.gone.len() > MAX_REMEMBERED_GONE || bytes > MAX_REMEMBERED_GONE_BYTES {
            match self.gone.pop_front() {
                Some((_, dropped)) => bytes -= dropped.len(),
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
    /// hosted device in it, with the state the project holds for it. ⚠ Called
    /// under the project's own lock, so a state that did not change is only
    /// compared.
    #[must_use]
    pub fn observe<'a>(
        &self,
        generation: u64,
        stored: impl IntoIterator<Item = (TrackId, DeviceId, &'a [u8])>,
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
        for (track, device, state) in stored {
            seen.insert(device);
            let gone = memory.take_gone(device);
            if state.is_empty() {
                // ⛔ Back from a removal (`gone`), or emptied since the last look
                // (`present`) — a removal and its undo both landed in between.
                let last = gone.or_else(|| {
                    memory
                        .present
                        .get(&device)
                        .filter(|held| !held.is_empty())
                        .cloned()
                });
                if let Some(last) = last {
                    back.push((track, device, last.clone()));
                    memory.present.insert(device, last);
                    continue;
                }
            }
            match memory.present.get_mut(&device) {
                Some(held) if held.as_slice() == state => {}
                Some(held) => {
                    held.clear();
                    held.extend_from_slice(state);
                }
                None => {
                    memory.present.insert(device, state.to_vec());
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
            if let Some(state) = memory.present.remove(&device) {
                if !state.is_empty() {
                    memory.push_gone(device, state);
                }
            }
        }
        back
    }
}

/// ⛔ **Every hosted device a project holds, with the state it stores for it**
/// — borrowed, for [`Remembered::observe`] under the project's own lock.
pub fn hosted_states(
    project: &wavelyne_project::Project,
) -> impl Iterator<Item = (TrackId, DeviceId, &[u8])> {
    project.tracks().into_iter().flat_map(|track| {
        track
            .chain
            .devices
            .iter()
            .filter(|device| wavelyne_host::identity::hosted_identity(&device.kind).is_some())
            .map(move |device| (track.id, device.id, device.state.as_slice()))
    })
}

/// ⛔⛔ **WHAT A RECONCILE NEEDS FROM THE APPLICATION** — the seam
/// [`reconcile_serially`] is driven through, by `main.rs` and by its gates.
pub trait Host {
    /// Every hosted device the project holds **now** — read when the reconcile
    /// runs, never when it was asked for. `None` when the project cannot be read.
    fn wanted(&self) -> Option<Vec<HostedDevice>>;
    /// Every device that has a sandbox entry now.
    fn loaded(&self) -> HashSet<DeviceId>;
    /// ⛔⛔ **Show `remembered` the states the project stores, and put back the
    /// ones it answers** — final review B, item 7. ⚠ Under ONE hold of the
    /// project, so nothing can move between the look and the write, and the
    /// write is KEPT, never committed (`Session::keep_plugin_states`).
    fn remember(&self, remembered: &Remembered);
    /// ⛔ The live state of a plugin about to be released — `None` for one that
    /// is not running, has faulted, or runs at defaults it never chose
    /// ([`HostedSandbox::is_unrestored`]). ⚠ A round trip to the plugin.
    fn capture(&self, device: DeviceId) -> Option<Vec<u8>>;
    /// Take a sandbox down.
    fn release(&self, device: DeviceId);
    /// Load one, handing it `parked` in place of the project's state when there
    /// is one. Answers whether the plan must be rebuilt.
    ///
    /// # Errors
    /// Whatever stopped the plugin loading.
    fn load(
        &self,
        track: TrackId,
        device: DeviceId,
        parked: Option<Vec<u8>>,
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
        if !replaced {
            if let Some(state) = host.capture(device) {
                parked.park(device, state);
            }
        }
        host.release(device);
    }
    let mut moved = false;
    for (track, device) in plan.load {
        match host.load(track, device, parked.take(device)) {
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
/// ⛔ This device's own lock, never the map's — a round trip to the plugin.
#[must_use]
pub fn capture_one(entry: &HostedSandbox) -> Option<Vec<u8>> {
    if entry.is_unrestored() {
        return None;
    }
    let mut slot = entry.lock();
    let sandbox = slot.as_mut()?;
    if sandbox.state().is_faulted() && !sandbox.recover() {
        return None;
    }
    // ⚠ Bounded twice over: the watchdog on the round trip, and
    // `MAX_STATE_BYTES` on what comes back — see `Sandbox::save_state`.
    match wavelyne_host::device::Device::save_state(sandbox) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            eprintln!("[host] its state could not be saved: {error}");
            None
        }
    }
}

/// ⛔⛔ **A CHAIN, CARRYING THE STATES ITS PLUGINS HOLD NOW** — H1, review item
/// 8.
///
/// ▶ Saving a chain preset captured — and committed — EVERY plugin in the
/// project, before the dialog, even when it was cancelled. ⛔ A preset is one
/// track's chain: its own plugins are asked, and what they answer goes into the
/// preset's copy of the chain and nowhere else. The project is not touched.
#[must_use]
pub fn chain_with_states(
    chain: &wavelyne_project::track::DeviceChain,
    captured: &[(DeviceId, Vec<u8>)],
) -> wavelyne_project::track::DeviceChain {
    let mut copy = chain.clone();
    for device in &mut copy.devices {
        if let Some((_, state)) = captured.iter().find(|(id, _)| *id == device.id) {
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

/// ⛔ **The delay a running plugin reports now** — its own plus the block this
/// design runs behind — or `None` for one that is not running. ⚠ Atomics, no
/// round trip: a save asks every plugin this so the file carries THIS
/// machine's figure (H1, review item 5 — a peer's whole-track write carries
/// theirs).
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
        }
    }

    /// ⛔ **Put a loaded plugin's voice in**, and watch its latency from here
    /// on. Off the audio thread. Answers whatever voice was there.
    ///
    /// ⚠ The figure it reports NOW is taken as seen: the load that installs a
    /// voice asks for a plan of its own (`load_device` answers `installed`),
    /// and that plan compensates exactly this.
    pub fn install(&self, voice: SandboxVoice) -> Option<SandboxVoice> {
        let state = Arc::clone(voice.state());
        self.seen.store(state.total_latency(), Ordering::Relaxed);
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
    /// Where the plugin writes. Same shape.
    outputs: Vec<Vec<f32>>,
    /// Notes going in, converted from the engine's own note type.
    events_in: Vec<Event>,
    /// Notes coming out.
    events_out: EventList,
}

impl Scratch {
    fn new() -> Self {
        Self {
            inputs: (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect(),
            outputs: (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect(),
            events_in: Vec::with_capacity(wavelyne_host::device::MAX_BLOCK_EVENTS),
            events_out: EventList::new(),
        }
    }
}

/// ⛔⛔ **A HOSTED PLUGIN, AS THE RENDER GRAPH SEES IT.**
///
/// ⚠ **Everything it needs per block is allocated HERE**, in a constructor that
/// runs off the audio thread. A `Vec` grown inside the callback is a `malloc` in
/// a 2.6 ms budget, and it is the failure that only shows up on the machine with
/// the slowest allocator.
struct HostedVoice {
    /// ⛔ **The plugin's shared state — cell, scratch and name.** ⚠ Never
    /// owned, and never rebuilt: see [`Hosted`].
    shared: Arc<Hosted>,
    /// ⛔ **The delay the plugin declared**, read once when the plan was built.
    ///
    /// ⚠ Not re-read per block: `latency_samples` is asked while the plan is
    /// being built, and a plugin that changes its latency mid-session gets a
    /// fresh plan on the next republish. Asking inside the callback would mean
    /// taking the cell to answer a question the graph has already used.
    latency: u32,
}

impl HostedVoice {
    /// ⛔ **Two pointer clones and a `u32`.** Everything a block needs was
    /// allocated when the plugin loaded — see [`Hosted`].
    const fn new(shared: Arc<Hosted>, latency: u32) -> Self {
        Self { shared, latency }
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
        wavelyne_dsp::device::NoteMessage::On { note, velocity } => Some(Event::NoteOn {
            sample_offset,
            channel: 0,
            key: note,
            velocity: f64::from(velocity),
        }),
        // ⚠ **Release velocity 0.0**, because Wavelyne's own note-off carries
        // none. ⛔ Not 1.0: a plugin that maps release velocity to a release
        // time would give every note the longest tail it has, which is audible
        // and wrong in one direction rather than neutral.
        wavelyne_dsp::device::NoteMessage::Off { note } => Some(Event::NoteOff {
            sample_offset,
            channel: 0,
            key: note,
            velocity: 0.0,
        }),
        // ⚠ Everything else — pressure, timbre, all-off — has no lossless event
        // yet. ⛔ Dropped rather than approximated: a channel-pressure message
        // turned into a note-on is a wrong note, which is worse than a missing
        // expression.
        _ => None,
    }
}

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
fn as_note(event: &Event) -> Option<wavelyne_dsp::device::TimedNote> {
    #[allow(clippy::cast_possible_truncation)]
    match *event {
        Event::NoteOn {
            sample_offset,
            key,
            velocity,
            ..
        } if key <= MAX_KEY => Some(wavelyne_dsp::device::TimedNote {
            frame: sample_offset,
            message: wavelyne_dsp::device::NoteMessage::On {
                note: key,
                velocity: velocity as f32,
            },
        }),
        Event::NoteOff {
            sample_offset, key, ..
        } if key <= MAX_KEY => Some(wavelyne_dsp::device::TimedNote {
            frame: sample_offset,
            // ⚠ The release velocity is dropped, because there is nowhere in
            // Wavelyne's note type to keep it. See `as_event` for the other end.
            message: wavelyne_dsp::device::NoteMessage::Off { note: key },
        }),
        _ => None,
    }
}

impl ForeignDevice for HostedVoice {
    /// ⛔⛔ **ONE BLOCK, THROUGH A PLUGIN IN ANOTHER PROCESS.**
    ///
    /// ⚠ **Silence rather than the previous block** on every path that cannot
    /// render: no plugin in the cell, the cell contended, a frame count past the
    /// scratch. ⛔ Leaving the caller's buffer alone would replay the last block
    /// at block rate, which is a buzz — `ProcessBlock::silence_outputs` says the
    /// same thing from the other side.
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: wavelyne_dsp::device::Context,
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
        if frames > MAX_BLOCK_FRAMES {
            samples.fill(0.0);
            return;
        }

        // ⛔ **`try_lock`, never `lock`** — the same argument `VoiceCell::with`
        // makes, and for the same reason. ⚠ Two plans can hold this at once (the
        // retiring one and the live one) and only one is ever rendering, so the
        // only contention is the install/remove window. A block of silence there
        // is the honest answer; waiting is not.
        let Ok(mut scratch) = self.shared.scratch.try_lock() else {
            samples.fill(0.0);
            return;
        };
        let scratch = &mut *scratch;

        // ── The engine's planar f64 becomes the plugin's per-channel f32 ────
        //
        // ⚠ A no-op at zero frames, which is exactly right: a note device is
        // given no audio and the loop below runs no iterations.
        for (lane, row) in scratch.inputs.iter_mut().enumerate() {
            for frame in 0..frames {
                #[allow(clippy::cast_possible_truncation)]
                {
                    row[frame] = samples[lane * frames + frame] as f32;
                }
            }
        }

        scratch.events_in.clear();
        scratch.events_in.extend(notes.iter().filter_map(as_event));
        scratch.events_out.clear();

        // ⚠ **Stack arrays, not `Vec`s.** `CHANNELS` is a constant, so the
        // slice-of-slices a `ProcessBlock` wants is built on the stack — which
        // is what keeps this function allocation-free.
        let (first_in, rest_in) = scratch.inputs.split_at_mut(1);
        let (first_out, rest_out) = scratch.outputs.split_at_mut(1);
        let inputs: [&[f32]; CHANNELS] = [&first_in[0][..frames], &rest_in[0][..frames]];
        let mut outputs: [&mut [f32]; CHANNELS] =
            [&mut first_out[0][..frames], &mut rest_out[0][..frames]];

        let mut block = ProcessBlock {
            frames,
            inputs: &inputs,
            outputs: &mut outputs,
            events_in: &scratch.events_in,
            events_out: &mut scratch.events_out,
            transport: transport_from(&context),
        };

        // ⛔ **`with`, so a UI thread loading a plugin cannot stall the audio
        // callback** — see `VoiceCell::with`.
        let rendered = self
            .shared
            .cell
            .with(|voice| voice.process(&mut block))
            .is_some();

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

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn name(&self) -> &str {
        &self.shared.name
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
        Some(Box::new(HostedVoice::new(Arc::clone(shared), latency)))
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
        let wanted = vec![(track, kept), (track, arrived)];
        let loaded = HashSet::from([kept, gone]);

        let edit = reconcile(&wanted, &loaded, false);
        assert_eq!(
            edit.load,
            vec![(track, arrived)],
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
        let stock = device(DeviceKind::Stock {
            type_id: "vise".to_owned(),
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
            &hosted_devices(&project),
            &HashSet::from([hosted_id]),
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
        HostedVoice::new(Arc::new(Hosted::new("Stub".to_owned())), 0)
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
            message: wavelyne_dsp::device::NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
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
            .map(|_| HostedVoice::new(Arc::clone(&shared), 0))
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

        entry.mark_unrestored();
        assert_eq!(
            capture_one(&entry),
            None,
            "a plugin running at defaults it never chose was captured over the saved state"
        );

        entry.edited();
        assert_eq!(
            capture_one(&entry).as_deref(),
            Some(&b"the plugin's defaults"[..]),
            "a plugin the producer has worked with is captured again"
        );
    }

    /// A project, as a reconcile sees it, and what the fake plugins hold.
    #[derive(Default)]
    struct World {
        wanted: Mutex<Vec<HostedDevice>>,
        /// ⚠ What the PROJECT stores for each device — none is an empty state.
        stored: Mutex<HashMap<DeviceId, Vec<u8>>>,
        /// The project's replacement count (`Session::generation`).
        generation: std::sync::atomic::AtomicU64,
        loaded: Mutex<HashMap<DeviceId, Vec<u8>>>,
        handed: Mutex<Vec<(DeviceId, Option<Vec<u8>>)>>,
        /// How long a load takes — a spawn is seconds.
        slow_load: std::time::Duration,
        /// ⚠ The plugin is not on this machine: every load fails.
        missing: bool,
    }

    impl Host for World {
        fn wanted(&self) -> Option<Vec<HostedDevice>> {
            self.wanted.lock().ok().map(|held| held.clone())
        }
        fn loaded(&self) -> HashSet<DeviceId> {
            self.loaded
                .lock()
                .map(|held| held.keys().copied().collect())
                .unwrap_or_default()
        }
        fn remember(&self, remembered: &Remembered) {
            let (Ok(wanted), Ok(mut stored)) = (self.wanted.lock(), self.stored.lock()) else {
                return;
            };
            let back = remembered.observe(
                self.generation.load(Ordering::SeqCst),
                wanted.iter().map(|(track, device)| {
                    let state = stored.get(device).map_or(&[][..], Vec::as_slice);
                    (*track, *device, state)
                }),
            );
            for (_, device, state) in back {
                stored.insert(device, state);
            }
        }
        fn capture(&self, device: DeviceId) -> Option<Vec<u8>> {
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
            parked: Option<Vec<u8>>,
        ) -> Result<bool, String> {
            std::thread::sleep(self.slow_load);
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
                held.insert(device, parked.or(project).unwrap_or_default());
            }
            Ok(true)
        }
        fn reproject(&self) {}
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
        world.wanted.lock().expect("fresh").push((track, device));
        world
            .loaded
            .lock()
            .expect("fresh")
            .insert(device, b"an hour of tweaking".to_vec());

        // Ctrl+Z: the project no longer holds it.
        world.wanted.lock().expect("fresh").clear();
        reconcile_serially(&turn, &parked, &Remembered::new(), &world, false);
        assert!(
            world.loaded().is_empty(),
            "the undone plugin was not released"
        );

        // Ctrl+Shift+Z: back in the project.
        world.wanted.lock().expect("fresh").push((track, device));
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
        parked.park(device, b"the old project's".to_vec());
        let world = World::default();
        world
            .wanted
            .lock()
            .expect("fresh")
            .push((TrackId::new(), device));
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
        parked.park(first, vec![1]);
        for _ in 0..MAX_PARKED {
            parked.park(DeviceId::new(), vec![2]);
        }
        assert_eq!(
            parked.take(first),
            None,
            "the oldest was kept past the bound"
        );
        let last = DeviceId::new();
        parked.park(last, vec![3]);
        assert_eq!(parked.take(last), Some(vec![3]));
        assert_eq!(
            parked.take(last),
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
        world.wanted.lock().expect("fresh").push((track, device));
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
        world.wanted.lock().expect("fresh").push((track, device));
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
        world.wanted.lock().expect("fresh").push((track, device));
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
            .insert(device, b"as it sounds now".to_vec());

        world.wanted.lock().expect("fresh").clear();
        world.stored.lock().expect("fresh").remove(&device);
        reconcile_serially(&turn, &parked, &remembered, &world, false);
        world.wanted.lock().expect("fresh").push((track, device));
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
        let none: [(TrackId, DeviceId, &[u8]); 0] = [];

        // Within one project, a removed device comes back with its state.
        let back = DeviceId::new();
        let _ = remembered.observe(0, [(track, back, &b"kept"[..])]);
        let _ = remembered.observe(0, none);
        assert_eq!(
            remembered.observe(0, [(track, back, &b""[..])]),
            vec![(track, back, b"kept".to_vec())]
        );

        // More removals than the bound: the oldest is forgotten.
        let first = DeviceId::new();
        let _ = remembered.observe(0, [(track, first, &b"first"[..])]);
        let _ = remembered.observe(0, none);
        for _ in 0..MAX_REMEMBERED_GONE {
            let other = DeviceId::new();
            let _ = remembered.observe(0, [(track, other, &b"other"[..])]);
            let _ = remembered.observe(0, none);
        }
        assert!(
            remembered.observe(0, [(track, first, &b""[..])]).is_empty(),
            "a removed device's state was kept past the bound"
        );

        // A replaced project brings its own states.
        let old = DeviceId::new();
        let _ = remembered.observe(0, [(track, old, &b"the old project's"[..])]);
        let _ = remembered.observe(0, none);
        assert!(
            remembered.observe(1, [(track, old, &b""[..])]).is_empty(),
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
            .push((TrackId::new(), device));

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
            devices: vec![device(b"as saved"), device(b"as saved too")],
        };
        let live = chain.devices[0].id;
        let preset = chain_with_states(&chain, &[(live, b"as it sounds now".to_vec())]);
        assert_eq!(preset.devices[0].state, b"as it sounds now");
        assert_eq!(
            preset.devices[1].state, b"as saved too",
            "a plugin that did not answer lost its state from the preset"
        );
        assert_eq!(
            chain.devices[0].state, b"as saved",
            "the project's own chain was written to"
        );
    }

    /// ⛔ **H1, ITEM 5 — A SAVE READS THE DELAY A RUNNING PLUGIN REPORTS HERE**
    /// (its own plus the block this design runs behind), and nothing for one
    /// that is not running.
    #[test]
    fn a_running_plugin_reports_its_delay_and_a_stopped_one_nothing() {
        use wavelyne_host::device::{Activation, Device};
        let (sandbox, _) = a_sandbox_holding(b"");
        let entry = HostedSandbox::new();
        *entry.lock() = Some(sandbox);
        assert_eq!(
            reported_latency(&entry),
            None,
            "a plugin that is not running reported a delay"
        );
        if let Some(sandbox) = entry.lock().as_mut() {
            sandbox
                .activate(Activation {
                    sample_rate: 48_000.0,
                    max_block_frames: 256,
                })
                .expect("the stand-in activates");
        }
        assert_eq!(
            reported_latency(&entry),
            Some(256),
            "the block this design runs behind is part of the delay a file must carry"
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
}
