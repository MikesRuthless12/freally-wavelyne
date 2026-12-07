//! ⛔ **The seam between a scan, a project's device chain, and the interface** —
//! TASK-070, TASK-070A, TASK-071A, TASK-073.
//!
//! ⚠ **It lives here rather than in `src-tauri` for the reason `session` and
//! `window` do: it can be tested without a window.** Phase Gate 5's four
//! product-breaking defects were all at a seam, and every one of them was
//! invisible to a test that stood on one side and built its own version of the
//! other. So the whole of the assembly — the scan's lifecycle, what a card
//! shows, which drops the rack accepts — is here, and `src-tauri` is a set of
//! one-line commands over it.
//!
//! ## ⛔ The scan never blocks anything
//!
//! FR-041: *"the UI never blocks."* [`PluginScan::start`] puts the walk on a
//! thread of its own and answers immediately; [`PluginScan::progress`] is what
//! the panel polls. ⚠ **The panel polls rather than being pushed to**, and that
//! is not laziness — `wavelyne-what-a-green-suite-hid` records that Tauri's event
//! API needs `core:event:allow-listen` and this product grants no capabilities,
//! so an emit *runs, returns `Ok`, and does nothing*. A poll is the shape that
//! works.
//!
//! ## ⛔ What a card shows, and where each part comes from
//!
//! | On the card | Where it comes from |
//! |---|---|
//! | Name and badge | `Device.kind` — ⛔ so a producer can see at a glance which devices survive moving the project to another machine |
//! | Bypass | `Device.enabled`, and it keeps the latency — `wavelyne_project::chain` |
//! | Latency, in samples **and** milliseconds | `Device.latency_samples` at the session's rate. ⚠ No host shows this well and a producer tracking vocals needs to know which device is costing them 40 ms |
//! | Preset name | `Device.preset_name` |
//! | Missing | `wavelyne_host::identity::resolve` against the scan |
//! | Crashed | The supervisor's fault, which is FR-042's greyed card |

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_host::device::{DeviceDescriptor, PluginFormat};
use wavelyne_host::identity::{self, Resolution};
use wavelyne_host::paths::{PathError, PluginFolder, ScanPaths};
use wavelyne_host::scan::{self, PluginIndex, ScanProgress};
use wavelyne_project::chain;
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::track::{Device, DeviceKind, Domain};
use wavelyne_project::Project;

/// The document the scan's results live in, beside the preferences.
pub const INDEX_FILE: &str = "plugins.json";

/// The document the scan **paths** live in.
///
/// ⚠ Separate from the index on purpose: the paths are the user's own setting and
/// are precious, the index is a cache and is disposable. Deleting a corrupt
/// cache must not delete somebody's five folders with it.
pub const PATHS_FILE: &str = "plugin-paths.json";

/// Everything the plugins panel draws.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PluginsState {
    /// Every folder, standard and the user's own.
    pub folders: Vec<PluginFolder>,
    /// How many folders of their own the user may still add.
    pub folders_remaining: u32,
    /// Everything the last scan found.
    pub index: PluginIndex,
    /// ⛔ Where a scan has got to, or `None` when none is running.
    pub scanning: Option<ScanProgress>,
}

/// ⛔ **The scan, and the thread it runs on.**
pub struct PluginScan {
    paths: Mutex<ScanPaths>,
    index: Mutex<PluginIndex>,
    progress: Mutex<Option<ScanProgress>>,
    running: Arc<AtomicBool>,
    /// ⛔ **Where the installer puts the three bundled plugins** — TASK-368B
    /// over TASK-361A's `scan::bundled_plugins`. Common Files in the product
    /// (`scan::bundled_root`); ⚠ a scratch folder, or none, in a gate — see
    /// [`Self::with_bundled_root`], so a unit test never reads the machine it
    /// happens to run on.
    bundled_root: Option<std::path::PathBuf>,
}

impl Default for PluginScan {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginScan {
    /// A scan with nothing found and the standard folders switched on.
    ///
    /// ⚠ **The bundled plugins are looked for where the installer puts them**
    /// — see [`Self::with_bundled_root`] for a gate's own folder.
    #[must_use]
    pub fn new() -> Self {
        Self {
            paths: Mutex::new(ScanPaths::default()),
            index: Mutex::new(PluginIndex::default()),
            progress: Mutex::new(None),
            running: Arc::new(AtomicBool::new(false)),
            bundled_root: scan::bundled_root(),
        }
    }

    /// ⛔ **Look for the bundled plugins under `root` instead** — or nowhere,
    /// with `None`.
    ///
    /// ⚠ **A seam for the gates, and the reason it exists is the machine.** A
    /// gate counting what the browser lists would count the three on a machine
    /// with Wavelyne installed and not on one without — green on a runner, red
    /// on the owner's PC, for a reason that has nothing to do with the code.
    #[must_use]
    pub fn with_bundled_root(mut self, root: Option<std::path::PathBuf>) -> Self {
        self.bundled_root = root;
        self
    }

    /// A scan restored from what was written last time.
    #[must_use]
    pub fn restored(paths: ScanPaths, index: PluginIndex) -> Self {
        let scan = Self::new();
        if let Ok(mut slot) = scan.paths.lock() {
            *slot = paths;
        }
        if let Ok(mut slot) = scan.index.lock() {
            *slot = index;
        }
        scan
    }

    /// ⛔⛔ **EVERYTHING THE PANEL DRAWS — AND THE ROSTER IS PART OF IT.**
    ///
    /// ▶ **The sixth instance of this project's own defect, and the closest
    /// one yet.** Phase Gate 7 found the seventy-five stock devices
    /// unreachable and fixed [`Self::index`] to prepend them. This function
    /// cloned `self.index` **directly**, one layer below that fix — and
    /// `plugins_state` is the ONLY command the browser panel calls. So
    /// `device_rack`, `device_add` and `locate_for_load` all saw the roster,
    /// five gates in `plugins::browser` called `index()` and passed, and a
    /// producer typing `compressor` into the filter got nothing.
    ///
    /// ⚠ **The lesson is which door a gate knocks on.** Every gate that
    /// existed asked `index()`, which was right; nothing asked the thing the
    /// panel asks. `the_browser_panel_sees_the_stock_roster` now goes through
    /// `state()`, because that is the function with a user on the other end.
    #[must_use]
    pub fn state(&self) -> PluginsState {
        let paths = self.paths.lock().ok();
        let folders = paths
            .as_ref()
            .map(|paths| paths.folders())
            .unwrap_or_default();
        let used = paths.as_ref().map_or(0, |paths| paths.user.len());
        PluginsState {
            folders,
            folders_remaining: u32::try_from(
                wavelyne_host::paths::MAX_USER_FOLDERS.saturating_sub(used),
            )
            .unwrap_or(0),
            // ⛔ `index()`, not the raw field — see this function's note.
            index: self.index(),
            scanning: self.progress.lock().ok().and_then(|slot| slot.clone()),
        }
    }

    /// The paths, for writing to disk.
    #[must_use]
    pub fn paths(&self) -> ScanPaths {
        self.paths
            .lock()
            .map(|paths| paths.clone())
            .unwrap_or_default()
    }

    /// ⛔⛔ **Every device a producer can reach** — what was scanned, and
    /// **Wavelyne's own roster** (`registry::ALL`).
    ///
    /// ▶ **THE ROSTER WAS UNREACHABLE, and every gate was green.** Fifty-four
    /// devices, their panels, their curves, their recipe strings — all built,
    /// all tested, and **not one of them in the browser**, because this index
    /// held only what the scanner found on disk and a stock device is
    /// compiled in rather than scanned. `device_add` looks a uid up here and
    /// answers *"no scanned plugin has the id hilt"*; the browser lists what is
    /// here and listed none of them. ⚠ It is the fifth time this project has
    /// shipped a whole mechanism with nothing calling it, and the first four
    /// were found the same way: by asking what a producer would actually press.
    ///
    /// ⚠ **Merged here rather than injected at scan time**, because a stock
    /// device is not scanned — `scan::describe_one` refuses one by name. They
    /// are a property of the build, so they are added wherever the index is
    /// read and never written to the cache; see [`Self::scanned`].
    ///
    /// ⛔⛔ **AND THE THREE BUNDLED PLUGINS THE INSTALLER PUT DOWN** — TASK-368B.
    ///
    /// ▶ TASK-361A taught `scan::bundled_plugins` to know Freally MIDI Master,
    /// Flipcopy and Takelight from their files alone — no scan, nothing opened —
    /// and nothing asked it: a first launch has an empty cache, so the browser
    /// offered none of the three until a scan happened to run. ⚠ Merged here,
    /// for the roster's reason: what the installer put down is a property of
    /// the machine NOW, so it is looked at wherever the index is read and
    /// never written to the cache ([`Self::scanned`]), which would go on
    /// offering one a later uninstall took away. ⚠ Only those whose `.clap` is
    /// there, and only those the scan has not described for real.
    #[must_use]
    pub fn index(&self) -> PluginIndex {
        let mut index = self.resolvable();
        // ⛔ **Wavelyne's own first**, because they are the ones that are always
        // there — a producer looking for a compressor should not have to scroll
        // past somebody else's to find `Wavelyne Compressor`. ⚠ Then the three bundled ones,
        // which the browser draws as Wavelyne's own too, before anybody else's
        // — `resolvable` puts them first.
        let mut all = stock_plugins();
        all.append(&mut index.plugins);
        index.plugins = all;
        index
    }

    /// ⛔ **Every plugin a project's device can be FOUND as on this machine** —
    /// what the scan described, and the bundled plugins the installer put down
    /// (TASK-368B), without the stock roster.
    ///
    /// ⚠ **For `identity::resolve`**, which compares formats and never matches a
    /// stock entry — so the callers that resolve (the rack, a load, an export's
    /// plan) read the scan rather than clone ~1,700 roster entries in front of
    /// it (`main.rs`'s P5). ⛔ Those callers reading [`Self::scanned`] instead
    /// would list a bundled plugin in the browser, let it be added, and then
    /// find it *Missing* on a fresh profile, because the cache has not got it.
    #[must_use]
    pub fn resolvable(&self) -> PluginIndex {
        let mut index = self.scanned();
        let mut found = self
            .bundled_root
            .as_deref()
            .map(|root| scan::bundled_plugins(root, &index))
            .unwrap_or_default();
        found.append(&mut index.plugins);
        index.plugins = found;
        index
    }

    /// ⛔ **Only what the scan found**, for writing to disk.
    ///
    /// ⚠ **The cache must not carry the stock roster.** It is a property of the
    /// build rather than of the machine, so a cache written by one version and
    /// read by another would resurrect devices that no longer exist — and the
    /// browser would offer a device `registry::build` answers `None` for.
    #[must_use]
    pub fn scanned(&self) -> PluginIndex {
        self.index
            .lock()
            .map(|index| index.clone())
            .unwrap_or_default()
    }

    /// Add one of the user's own folders.
    ///
    /// # Errors
    /// [`PathError`], which says which rule was broken.
    pub fn add_folder(&self, path: &std::path::Path) -> Result<(), PathError> {
        let mut paths = self.paths.lock().map_err(|_| PathError::TooMany {
            limit: wavelyne_host::paths::MAX_USER_FOLDERS,
        })?;
        paths.add(path)
    }

    /// Remove one of the user's own folders.
    pub fn remove_folder(&self, path: &str) -> bool {
        self.paths.lock().is_ok_and(|mut paths| paths.remove(path))
    }

    /// Switch a standard folder on or off.
    pub fn set_folder_enabled(&self, path: &str, enabled: bool) -> bool {
        self.paths
            .lock()
            .is_ok_and(|mut paths| paths.set_enabled(path, enabled))
    }

    /// Let a blocked plugin be tried again.
    pub fn unblock(&self, path: &str) -> bool {
        self.index.lock().is_ok_and(|mut index| index.unblock(path))
    }

    /// Is a scan running right now?
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// Where the running scan has got to.
    #[must_use]
    pub fn progress(&self) -> Option<ScanProgress> {
        self.progress.lock().ok().and_then(|slot| slot.clone())
    }

    /// ⛔ **Start a scan on a thread of its own, and answer at once.**
    ///
    /// `finished` is called **on the scan's own thread** when the walk ends,
    /// with the index it produced. ⛔ **That is how the cache reaches the
    /// disk.** Without it a producer scans four hundred plugins, quits, and
    /// waits for the whole walk again on the next launch — which is precisely
    /// what the path + mtime + size key exists to prevent, and what
    /// `Plugins::restored` reads back.
    ///
    /// ⚠ Answers `false` when one is already running. A second *Rescan* press
    /// must not start a second walk — two processes per plugin is how a scan
    /// takes twice as long and blocks twice as much.
    pub fn start(
        self: &Arc<Self>,
        timeout: Duration,
        finished: impl FnOnce(&PluginIndex) + Send + 'static,
    ) -> bool {
        if self.running.swap(true, Ordering::AcqRel) {
            return false;
        }
        let scan = Arc::clone(self);
        let running = Arc::clone(&self.running);
        let started = std::thread::Builder::new()
            .name("wavelyne-plugin-scan".to_owned())
            .spawn(move || {
                let folders = scan
                    .paths
                    .lock()
                    .map(|paths| paths.to_scan())
                    .unwrap_or_default();
                // ⚠ **`scanned()`, not `index()`.** `index()` merges Wavelyne's own
                // seventy-five in on read, and they are a property of the build
                // rather than of this machine — handing them to the walk as
                // "what was here last time" puts seventy-five entries with no
                // file behind them into the cache-hit map.
                let previous = scan.scanned();
                // ⛔⛔ **NOT CLEARED. THE LIST GROWS, AND IS REPLACED AT THE END.**
                //
                // ▶ Owner: *"the plugins should load into the list as they're
                // found not all after"* — which is about things ARRIVING, not
                // about the ones already there leaving.
                //
                // ⛔⛔ **Clearing it greyed out every loaded plugin mid-scan.**
                // `device_rack` reads this same index and `identity::resolve`
                // treats *absent from the index* as **not installed on this
                // machine** — so pressing Rescan and then clicking between
                // tracks drew every hosted device as a greyed *"plugin not
                // found — Locate…"* card, knobs and Open button gone, until the
                // walk finished. A producer would reasonably think the rescan
                // had destroyed their project.
                //
                // ⚠ So the walk **adds**, and the single assignment after it
                // takes anything that has genuinely gone. During the scan the
                // index is old ∪ new, which is the honest answer to *"what do
                // we know about right now"*.
                let found = scan::scan(
                    &folders,
                    &previous,
                    timeout,
                    |progress| {
                        if let Ok(mut slot) = scan.progress.lock() {
                            *slot = Some(progress);
                        }
                    },
                    |plugin| {
                        // ⚠ A push under the same lock `state()` reads, so a poll
                        // that lands mid-walk sees a whole plugin or not that
                        // plugin — never half of one.
                        if let Ok(mut slot) = scan.index.lock() {
                            // ⚠ **Only if it is not already there.** The index is
                            // no longer cleared first, so a plugin carried over
                            // from the previous run would otherwise be listed
                            // twice for the length of the walk.
                            let known = slot.plugins.iter().any(|existing| {
                                existing.descriptor.identity.uid == plugin.descriptor.identity.uid
                                    && existing.descriptor.path == plugin.descriptor.path
                            });
                            if !known {
                                slot.plugins.push(plugin.clone());
                            }
                        }
                    },
                );
                // ⛔⛔ **SETTLED, NOT SWAPPED — CRT6.** The walk started from a
                // copy of the blocklist and the index taken when it began, and
                // replacing the live index with its result wholesale undid a
                // *Try again* pressed during the scan and wiped a plugin
                // *Locate…* had put in. See [`settle`].
                let settled = match scan.index.lock() {
                    Ok(mut slot) => {
                        let settled = settle(found, &previous, &slot);
                        slot.clone_from(&settled);
                        settled
                    }
                    Err(_) => found,
                };
                // ⛔ **Written to disk before the flag drops**, so a *Rescan*
                // that starts the instant this one ends cannot read a
                // half-written cache.
                finished(&settled);
                if let Ok(mut slot) = scan.progress.lock() {
                    *slot = None;
                }
                running.store(false, Ordering::Release);
            })
            .is_ok();
        if !started {
            // ⚠ A thread that would not start leaves the flag set for ever,
            // and *Rescan* never works again. Undo it rather than hoping.
            self.running.store(false, Ordering::Release);
        }
        started
    }

    /// ⛔⛔ **A PLUGIN THE PRODUCER POINTED AT BY HAND** — CRT4, *Locate…*.
    ///
    /// ▶ `device_locate` verified the file and committed the rebound device —
    /// and never told the scan, so `identity::resolve` still found nothing: the
    /// card stayed *Missing* and *Open* still refused, over a file the producer
    /// had just pointed at and Wavelyne had just described.
    ///
    /// ⚠ **Three things, each for a reason:**
    ///
    /// - Any entry for the same plugin in the same format is **replaced**, not
    ///   joined: `resolve` takes the first format-and-uid match, so a stale
    ///   entry at the old path would keep winning.
    /// - A block on the file is **lifted**. It has just described cleanly,
    ///   and a blocked file is one the next walk skips — which would drop it.
    /// - Its folder joins the user's own **when no folder already walked holds
    ///   it**, so the next *Rescan* finds it again rather than settling it
    ///   away as gone. ⚠ A full folder list, or a folder already listed, is not
    ///   a failure: the entry is in the index either way, and the caller
    ///   persists both.
    pub fn insert_located(&self, path: &std::path::Path, found: &[DeviceDescriptor]) {
        if found.is_empty() {
            return;
        }
        let display = path.display().to_string();
        // ⚠ A key the file system would not give is zeros — conservatively
        // stale, so the next walk describes the file again rather than trusting
        // an entry it cannot match.
        let key = scan::CacheKey::read(path).unwrap_or_else(|| scan::CacheKey {
            path: display.clone(),
            modified: 0,
            size: 0,
        });
        if let Ok(mut index) = self.index.lock() {
            index.plugins.retain(|existing| {
                !found.iter().any(|descriptor| {
                    same_plugin(&existing.descriptor, descriptor)
                        || existing.descriptor.path == descriptor.path
                })
            });
            index
                .plugins
                .extend(found.iter().map(|descriptor| scan::ScannedPlugin {
                    descriptor: descriptor.clone(),
                    key: key.clone(),
                }));
            index.unblock(&display);
        }
        let walked = self
            .paths
            .lock()
            .map(|paths| paths.to_scan())
            .unwrap_or_default();
        // ⚠ `walk` lists a folder at depth 0 and descends to `MAX_SCAN_DEPTH`,
        // so a file is reached when it is at most one more component down.
        let reached = walked.iter().any(|folder| {
            path.strip_prefix(folder)
                .is_ok_and(|rest| rest.components().count() <= scan::MAX_SCAN_DEPTH + 1)
        });
        if !reached {
            if let Some(folder) = path.parent() {
                let _ = self.add_folder(folder);
            }
        }
    }
}

/// The same plugin, for the index's purposes: the pair `identity::resolve`
/// matches on first.
fn same_plugin(a: &DeviceDescriptor, b: &DeviceDescriptor) -> bool {
    a.format == b.format && a.identity.uid == b.identity.uid
}

/// ⛔⛔ **WHAT A FINISHED WALK LEAVES IN THE INDEX** — CRT6.
///
/// ▶ The walk runs from `previous` — a copy of the index, blocklist and all,
/// taken when it started — and its result used to REPLACE the live index
/// wholesale. So a *Try again* pressed during the scan was reverted the moment
/// it finished, and a plugin *Locate…* put in during it was wiped.
///
/// ⚠ **The walk's answer wins for everything it was asked about**, because a
/// plugin that has genuinely gone must go. What survives from `live` is
/// exactly what changed while the walk ran:
///
/// - an entry that is in neither `previous` nor `found` arrived mid-walk —
///   *Locate…* — and is kept, replacing the walk's entry for the same plugin
///   as [`PluginScan::insert_located`] would have;
/// - a block that was in `previous` and is gone from `live` was lifted
///   mid-walk, and stays lifted.
fn settle(mut found: PluginIndex, previous: &PluginIndex, live: &PluginIndex) -> PluginIndex {
    let lifted: Vec<&str> = previous
        .blocked
        .iter()
        .map(|entry| entry.path.as_str())
        .filter(|path| !live.blocked.iter().any(|entry| entry.path == *path))
        .collect();
    found
        .blocked
        .retain(|entry| !lifted.contains(&entry.path.as_str()));

    let same_entry = |a: &scan::ScannedPlugin, b: &scan::ScannedPlugin| {
        a.descriptor.identity.uid == b.descriptor.identity.uid
            && a.descriptor.path == b.descriptor.path
    };
    let arrived: Vec<scan::ScannedPlugin> = live
        .plugins
        .iter()
        .filter(|plugin| !previous.plugins.iter().any(|old| same_entry(plugin, old)))
        .filter(|plugin| !found.plugins.iter().any(|new| same_entry(plugin, new)))
        .cloned()
        .collect();
    for plugin in arrived {
        found
            .plugins
            .retain(|existing| !same_plugin(&existing.descriptor, &plugin.descriptor));
        found.plugins.push(plugin);
    }
    found
}

// ─────────────────────────────────────────────────────────────────────────────
// The device rack
// ─────────────────────────────────────────────────────────────────────────────

/// One card in the rack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DeviceCard {
    /// Which device.
    pub id: DeviceId,
    /// What to show.
    pub name: String,
    /// Who made it. Empty for a stock device.
    pub vendor: String,
    /// ⛔ `STOCK`, `CLAP` or `VST3` — untranslated, because they are names of
    /// formats rather than English words.
    pub badge: String,
    /// What it consumes and produces.
    pub domain: String,
    /// Whether it is switched on.
    pub enabled: bool,
    /// Its preset, where it has one.
    pub preset_name: Option<String>,
    /// ⛔ **Whether that preset was edited since it was put on** — TASK-679C: `Some(true)` for a
    /// device that wears a preset of its own factory library and no longer reads as that preset
    /// set it (`crate::factory::worn`); nothing otherwise.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_edited: Option<bool>,
    /// Its reported delay, in frames.
    pub latency_samples: u32,
    /// ⛔ The same delay in milliseconds, at the session's rate.
    ///
    /// ⚠ Computed here rather than in the front end, so the number a producer
    /// reads and the number the compensation applies come from one place —
    /// Build Philosophy § 5.
    pub latency_ms: f64,
    /// ⛔ The plugin is not on this machine. The card greys and offers *Locate…*.
    pub missing: bool,
    /// ⚠ It was found by name and vendor rather than by id — a guess, and the
    /// card says so.
    pub found_by_name: bool,
    /// Whether it can show a window of its own.
    pub has_editor: bool,
    /// ⛔⛔ **WHAT THIS DEVICE LOOKS LIKE** — TASK-101, declared by the device
    /// itself. ⚠ A hosted plugin has no spec and gets [`Face::default`], which
    /// is a plain face: Wavelyne knows nothing about a stranger's controls, and
    /// inventing a picture for one would be drawing an animation.
    pub face: wavelyne_dsp::face::Face,
    /// ⛔ **Which producer-defined group it is in** — TASK-102, or `None`.
    /// ⚠ The rack draws one header over each run; see `wavelyne_project::groups`.
    #[ts(type = "number | null")]
    pub group: Option<u32>,
    /// ⛔⛔ **THE CONTROLS THE CARD ITSELF CARRIES.**
    ///
    /// ▶ Owner instruction, 2026-09-02: *"ensure that they have any 'knobs'
    /// that they need for the plugin itself on the cards"*.
    ///
    /// ⚠ **A few, not all of them.** A card holding a compressor's twenty
    /// controls is the panel, and the panel already exists one click away — the
    /// point of a knob on the card is the tweak a producer makes without
    /// stopping to open anything. See [`CARD_KNOBS`].
    ///
    /// ⚠ **Empty for a hosted plugin**, and that is an answer rather than a
    /// gap: a VST3's parameters are the vendor's, its window is the vendor's,
    /// and drawing our own knobs over them would be a second opinion about the
    /// plugin's state — the same reason `Open` sends a hosted plugin to its own
    /// window instead of a panel of ours.
    pub knobs: Vec<CardKnob>,
    /// ⛔⛔ **Whether the running plugin has a side-chain input** — TASK-361H,
    /// and so whether the card offers *Sidechain from*.
    ///
    /// ⚠ **The running plugin's own answer** — its layout as it loaded — so
    /// `None` until it is loaded: the scan's description of a plugin carries no
    /// buses, and guessing from a name would put a picker on a reverb that
    /// cannot hear a key. Filled by the application, which holds the running
    /// plugins (`main.rs`'s `device_rack`).
    ///
    /// ⛔ **And `Some(true)` for a stock device with a side-chain input** —
    /// TASK-416, `Wavelyne Ducker`: the roster's own answer
    /// (`wavelyne_dsp::registry::takes_key`, pinned to the device's), filled
    /// here. Every other stock device carries `None`, as before.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidechain: Option<bool>,
    /// ⛔⛔ **Which of Wavelyne's own devices it is** — TASK-679C: the card draws a device's
    /// picture in small and lists its factory library, and both are the type's. `None` for a
    /// hosted plugin.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
}

/// ⛔⛔ **ONE KNOB ON A CARD, WITH THE INDEX THAT ADDRESSES IT.**
///
/// ⚠ **The index is the point of this type, and leaving it out was a real
/// bug.** The first draft sent a bare `Vec<PanelParam>` and the card used each
/// knob's *position in that list* as the parameter index. That is only correct
/// while every control before it is also a knob — and [`card_knobs`] skips
/// choices, so on any device whose panel opens with a mode selector (`Wavelyne EQ`
/// opens with one) every knob on the card moved the wrong parameter.
///
/// ▶ Caught by `a_knob_reads_the_value_the_device_actually_has`, which was
/// written to check something else entirely.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CardKnob {
    /// ⛔ **Where this control sits in the DEVICE's own parameter list**, which
    /// is what `device_set_param` addresses — not where it sits on the card.
    pub at: u32,
    /// The control itself.
    pub param: crate::panel::PanelParam,
}

/// ⛔ **How many controls a card carries.**
///
/// ▶ Four, which is the number of knobs that fit on a card in a 280px rail
/// without the name above them wrapping — and the same number the sound rack
/// above the keyboard carries, so the two read as one idea.
///
/// ⚠ **The FIRST four continuous controls in panel order, and that order is
/// authored.** Every `DeviceSpec` in the registry lists its controls the way its
/// panel lays them out, headline first — `cutoff` before `keytrack`, `threshold`
/// before `knee`. So "the first four" is not arbitrary; it is the specification's
/// own opinion about which controls matter, already written down in every device's spec.
///
/// ⚠ **Choices are skipped.** A dropdown is not a knob, and a card with a mode
/// selector on it is a card that has become a panel.
const CARD_KNOBS: usize = 4;

/// ⛔⛔ **THE CONTROLS A LOOK DEVICE'S CARD CARRIES, NAMED BY ITS FACE** — TASK-679C (the look
/// samples). ▶ The owner, 2026-11-14: the card is *the face in small*, so it carries the face's
/// main controls, not whatever its list starts with (Wavelyne Reverb's starts Size, Decay,
/// Pre-Delay, Diffusion — and its Mix, the knob a card is turned for, is twelfth). Each entry
/// the device's own ids, in the card's order; a choice among them rides with the knob before it
/// (the Delay's Sync under its Time). ⚠ The face's `look/layouts.ts` draws the same ids;
/// `a_look_device_carries_its_faces_main_controls` holds this list to the device.
/// Every other device's card takes its headline, as before.
///
/// ⛔ TASK-991, the looks written by hand for the large devices: where a face's main row is not
/// the first of the device's list, its card names the main row's own. An amp's list opens
/// Input, Output, Gain, and its card is turned for its Gain and its tone stack; a channel
/// strip's for its four band gains; a saturator's for its Drive, Tone, Dynamics and Mix (its
/// list goes on to its harmonics). A drum machine's fourth headline knob is pad 1's level and
/// a groove's third and fourth the kick's and the snare's push: each belongs to its unit, so
/// the card stops at the device's own. ⚠ The page's roster carries each card's ids
/// (`lookview::tests::roster_now`), and its tests hold every card to its face's main row.
pub const CARD_CONTROLS: &[(&str, &[&str])] = &[
    // ⛔ No Size: retired 2026-12-05 (no live patent in any app).
    ("reverb", &["decay", "predelay", "damping", "mix"]),
    ("delay", &["time", "sync", "feedback", "high_cut", "mix"]),
    ("amp_head", &["gain", "bass", "mid", "treble"]),
    ("guitar_amp", &["gain", "bass", "mid", "treble"]),
    (
        "channel_strip",
        &["low_gain", "low_mid_gain", "high_mid_gain", "high_gain"],
    ),
    ("saturator", &["drive", "tone", "dynamics", "mix"]),
    ("drum_machine", &["root", "choke_fade", "level"]),
    ("groove", &["blend", "depth"]),
];

/// ⛔ **One gap in the chain, and whether a device may be dropped into it.**
///
/// ⚠ **The refusal is a SENTENCE, computed in Rust** — § F-34: a control that
/// will not accept something explains why. Computing it in the front end would
/// be a second implementation of § 2.4a's rule, and the one that was wrong
/// would be the one a producer was looking at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GapRule {
    /// Which gap. `0` is before everything; `cards.len()` is after everything.
    pub index: u32,
    /// Why a device of this domain may not go here, or `null` if it may.
    pub refusal: Option<String>,
}

/// Every gap, for one kind of device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DomainDrops {
    /// `note`, `instrument` or `audio` — the same words [`domain_name`] writes.
    pub domain: String,
    /// One entry per gap, in order.
    pub gaps: Vec<GapRule>,
}

/// The whole rack for one track.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RackView {
    /// Which track this is.
    pub track: Option<TrackId>,
    /// Its devices, in render order.
    pub cards: Vec<DeviceCard>,
    /// ⛔ The whole chain's delay, in frames — what the strip is compensated by.
    pub total_latency_samples: u32,
    /// The same, in milliseconds.
    pub total_latency_ms: f64,
    /// ⚠ **Collapsed past a few devices.** A rack of twelve at full height is a
    /// scroll, and the thing a producer looks at the rack *for* is the order.
    pub collapsed: bool,
    /// ⛔⛔ **THE PRODUCER'S OWN GROUPS OVER THIS CHAIN** — TASK-102.
    ///
    /// ⚠ In CHAIN order, which is the order the headers are drawn in. ⛔ Empty
    /// for every project written before this and for every track nobody has
    /// grouped anything on — which is most of them.
    pub groups: Vec<wavelyne_project::track::DeviceGroup>,
    /// ⛔ **Which gaps will take which kind of device, and why not.**
    ///
    /// ⚠ Carried with the rack rather than asked for per drag: a drag reports a
    /// new target several times a second, and a round trip per gap crossed is a
    /// gesture that lags behind the pointer.
    pub drops: Vec<DomainDrops>,
    /// ⛔⛔ **Whose audio this track's plugins hear on their side chain** —
    /// TASK-361H, the track's `InputRouting::key_from`, for the card's
    /// *Sidechain from*. ⚠ Absent when nothing keys the track — ⛔ and when
    /// the key it names is not wired: one to a track that is gone, or one the
    /// projection dropped for closing a loop (A2-3's follow-up; see
    /// `mixer::wired_key`). A card that named it would promise a key the
    /// plugin never hears.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_from: Option<TrackId>,
    /// ⛔⛔ **The key the track names is a track that is gone** — TASK-416.
    ///
    /// ▶ The key is kept by the source's id, so deleting the source leaves the
    /// track naming a track the project no longer has (and an undo of the
    /// deletion brings the key back with it). The engine hears no key — a
    /// ducker passes the sound untouched — and the card SAYS why, rather than
    /// showing *None* as though nobody had ever chosen one. ⚠ `Some(true)`
    /// only then; absent otherwise, including for a key dropped for closing a
    /// loop, which is not gone.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_gone: Option<bool>,
}

/// ⚠ Past this many devices the rack draws collapsed.
pub const COLLAPSE_ABOVE: usize = 4;

/// ⛔ **Build the rack for one track.**
#[must_use]
pub fn rack(project: &Project, track: TrackId, index: &PluginIndex, sample_rate: u32) -> RackView {
    let Some(found) = project.track(track) else {
        return RackView::default();
    };
    let cards: Vec<DeviceCard> = found
        .chain
        .devices
        .iter()
        .map(|device| card(device, index, sample_rate))
        .collect();
    // ⚠ **In CHAIN order, not in the order they were made.** The rack draws a
    // header where a run starts, so a list in creation order would put the
    // second group's header above the first group's devices.
    let mut groups: Vec<wavelyne_project::track::DeviceGroup> = found.device_groups.clone();
    groups.sort_by_key(|group| {
        found
            .chain
            .devices
            .iter()
            .position(|device| device.group == Some(group.id))
            .unwrap_or(usize::MAX)
    });
    let total: u64 = found
        .chain
        .devices
        .iter()
        .map(|device| u64::from(device.latency_samples))
        .sum();
    let total_samples = u32::try_from(total).unwrap_or(u32::MAX);
    let drops = [Domain::Note, Domain::Instrument, Domain::Audio]
        .into_iter()
        .map(|domain| DomainDrops {
            domain: domain_name(domain).to_owned(),
            gaps: (0..=found.chain.devices.len())
                .filter_map(|index| {
                    Some(GapRule {
                        index: u32::try_from(index).ok()?,
                        refusal: chain::drop_refusal_at(&found.chain, domain, index)
                            .map(|refusal| refusal.to_string()),
                    })
                })
                .collect(),
        })
        .collect();

    RackView {
        track: Some(track),
        collapsed: cards.len() > COLLAPSE_ABOVE,
        total_latency_samples: total_samples,
        total_latency_ms: milliseconds(total_samples, sample_rate),
        cards,
        groups,
        drops,
        key_from: crate::mixer::wired_key(project, track),
        key_gone: found
            .input
            .key_from
            .is_some_and(|source| project.track(source).is_none())
            .then_some(true),
    }
}

/// ⛔ **Whether `kind` is a stock device with a side-chain input** — TASK-416:
/// the roster's answer, read without building one.
fn takes_key(kind: &DeviceKind) -> bool {
    matches!(kind, DeviceKind::Stock { type_id } if wavelyne_dsp::registry::takes_key(type_id))
}

/// One device, as a card.
#[must_use]
pub fn card(device: &Device, index: &PluginIndex, sample_rate: u32) -> DeviceCard {
    let resolution = identity::resolve(&device.kind, index);
    let (missing, found_by_name, has_editor) = match &resolution {
        Some(Resolution::Found {
            descriptor,
            by_name,
        }) => (
            false,
            *by_name,
            // ⛔⛔ **AND WHETHER WAVELYNE CAN SHOW ONE, NOT ONLY WHETHER THE PLUGIN
            // HAS ONE.** The card's `Open` used to be enabled from the plugin's
            // claim alone; clicking it attached a view nothing pumped, into a
            // window belonging to another process, and **froze the DAW**. ⚠ A
            // button that cannot work should not look like one that can — see
            // `Embedding::can_show_editors` and TASK-100.
            descriptor.has_editor && wavelyne_host::editor::Embedding::can_show_editors(),
        ),
        Some(Resolution::Missing { .. }) => (true, false, false),
        // ⚠ A stock device is never missing: it is Wavelyne's own code, and it
        // has an editor from Phase 7 onwards.
        None => (false, false, true),
    };
    DeviceCard {
        knobs: card_knobs(device),
        face: card_face(device),
        group: device.group,
        id: device.id,
        name: device_name(&device.kind),
        vendor: device_vendor(&device.kind),
        badge: badge(&device.kind).to_owned(),
        domain: domain_name(device.domain).to_owned(),
        enabled: device.enabled,
        preset_name: device.preset_name.clone(),
        preset_edited: crate::factory::worn(device)
            .filter(|worn| worn.edited)
            .map(|_| true),
        latency_samples: device.latency_samples,
        latency_ms: milliseconds(device.latency_samples, sample_rate),
        missing,
        found_by_name,
        has_editor,
        // ⚠ A hosted plugin's is the running plugin's answer, filled by the
        // application; a stock device's is the roster's — see the field.
        sidechain: takes_key(&device.kind).then_some(true),
        type_id: match &device.kind {
            DeviceKind::Stock { type_id } => Some(type_id.clone()),
            _ => None,
        },
    }
}

/// ⛔ **The handful of controls a card draws**, or nothing.
///
/// ⚠ **The spec's parameters and the device's stored values — no device is
/// built.** `panel::device_panel` constructs the device to ask it for its
/// response curve, which costs microseconds and is fine for one open panel; a
/// rack of twelve cards would pay it twelve times on every refresh. A knob needs
/// only its range, its taper and its value, and all three are already here.
/// ⛔⛔ **THE FACE A DEVICE DECLARED** — TASK-101.
///
/// ⚠ **The same two-step `card_knobs` makes**: the 248 factory instruments are
/// not device specs — they resolve through `secretarium` onto `Wavelyne Modelled Synth`'s — and
/// a lookup that asked `registry::find` alone came back empty for every one of
/// them. ▶ That defect cost 248 cards their knobs once already.
fn card_face(device: &Device) -> wavelyne_dsp::face::Face {
    let DeviceKind::Stock { type_id } = &device.kind else {
        // ⚠ A hosted plugin's controls are its own; Wavelyne has no picture of them
        // and says so with a plain face rather than guessing at one.
        return wavelyne_dsp::face::Face::default();
    };
    wavelyne_dsp::registry::find(type_id)
        .or_else(|| {
            wavelyne_dsp::secretarium::find(type_id)
                .and_then(|_| wavelyne_dsp::registry::find("modelled_synth"))
        })
        .map_or_else(wavelyne_dsp::face::Face::default, |spec| spec.face)
}

fn card_knobs(device: &Device) -> Vec<CardKnob> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return Vec::new();
    };
    // ⛔⛔ **A FACTORY INSTRUMENT IS NOT ITS OWN SPEC, AND THAT COST 248 CARDS
    // THEIR KNOBS.**
    //
    // ▶ `registry::find` knows the roster's device specs. The 248 instruments are not
    // among them — `registry::build` resolves `factory.cello` through
    // `secretarium::find` and hands it **`Wavelyne Modelled Synth`'s** spec with a patch
    // installed. A lookup that only asked `find` came back empty for every one
    // of them, so every instrument card drew a name and nothing to turn.
    //
    // ⚠ Caught by `a_factory_instrument_gets_one_too`. The same two-step is
    // written out in `registry::build`; this is the read-only half of it.
    let spec = wavelyne_dsp::registry::find(type_id).or_else(|| {
        wavelyne_dsp::secretarium::find(type_id)
            .and_then(|_| wavelyne_dsp::registry::find("modelled_synth"))
    });
    let Some(spec) = spec else {
        return Vec::new();
    };
    // ⛔⛔ **HOW MANY IS THE DEVICE'S OWN DECLARATION** — TASK-101, and it is
    // the difference between a Limiter's card showing its threshold and showing
    // whatever happened to be third in its list. ⚠ Bounded by `CARD_KNOBS` all
    // the same: `headline` is a claim about layout, and a card that filled a
    // rack row with eleven knobs would be a claim about the rack.
    // ⛔ TASK-679C: a look device's card carries its face's main controls, by id.
    if let Some((_, ids)) = CARD_CONTROLS.iter().find(|(id, _)| id == type_id) {
        return ids
            .iter()
            .filter_map(|id| {
                let index = spec.params.iter().position(|param| param.id == *id)?;
                let param = &spec.params[index];
                let value = device.params.get(index).copied().unwrap_or(param.default);
                Some(CardKnob {
                    at: u32::try_from(index).unwrap_or(u32::MAX),
                    param: crate::panel::panel_param(param, value),
                })
            })
            .collect();
    }
    let headline = usize::from(spec.face.headline).min(CARD_KNOBS);
    // ⚠ A device whose parameters were never written reads its defaults,
    // which is what a device a producer has not touched actually is.
    let values: Vec<f64> = spec
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| device.params.get(index).copied().unwrap_or(param.default))
        .collect();
    spec.params
        .iter()
        .enumerate()
        // ⛔ A retired control is on no card (`ParamSpec::retired`).
        .filter(|(_, param)| param.choices.is_empty() && !param.retired)
        .take(headline)
        .map(|(index, param)| {
            let mut param = crate::panel::panel_param(param, values[index]);
            // ⛔⛔ **A headline knob its device says does nothing is drawn disabled here too**
            // (the owner's rule: no control may be dead) — asked of the registry, from the
            // settings alone, because a card is never built (above).
            if let Some(idle) = wavelyne_dsp::registry::idle(type_id, &values, index) {
                param.idle_key = Some(idle.key.to_owned());
                param.idle = Some(idle.english.to_owned());
            }
            CardKnob {
                at: u32::try_from(index).unwrap_or(u32::MAX),
                param,
            }
        })
        .collect()
}

/// ⛔ **Which gaps a device of this domain may be dropped into, and why not.**
///
/// The `Err` is a sentence the drop target shows — § F-34.
#[must_use]
pub fn drop_positions(project: &Project, track: TrackId, domain: Domain) -> Vec<u32> {
    project.track(track).map_or_else(Vec::new, |track| {
        chain::droppable_positions(&track.chain, domain)
            .into_iter()
            .filter_map(|index| u32::try_from(index).ok())
            .collect()
    })
}

/// Why a drop at `index` would be refused, or `None`.
#[must_use]
pub fn drop_refusal(
    project: &Project,
    track: TrackId,
    domain: Domain,
    index: usize,
) -> Option<String> {
    let track = project.track(track)?;
    chain::drop_refusal_at(&track.chain, domain, index).map(|refusal| refusal.to_string())
}

/// Frames as milliseconds, at a rate.
///
/// ⚠ `f64` because the interesting differences are tenths of a millisecond and
/// `f32` has about seven significant digits — the same argument
/// `wavelyne_audio::latency` makes for the round-trip figure.
#[must_use]
pub fn milliseconds(frames: u32, sample_rate: u32) -> f64 {
    if sample_rate == 0 {
        return 0.0;
    }
    f64::from(frames) * 1_000.0 / f64::from(sample_rate)
}

/// What a device calls itself.
#[must_use]
pub fn device_name(kind: &DeviceKind) -> String {
    match kind {
        // ⛔⛔ **THE DEVICE'S NAME, NOT ITS ID.**
        //
        // ▶ This returned the `type_id`, so every card in every rack was
        // labelled `eq`, `compressor`, `factory.cello` — an internal identifier
        // in the one place a producer reads to know what is on their track. A
        // hosted plugin beside it showed `Example Reverb` from its own
        // descriptor, so the rack disagreed with itself about what a name is.
        //
        // ⚠ **Two lookups, in the order `registry::build` uses**: the roster of
        // devices first, then the 248 factory instruments, which are not `ALL`
        // entries and resolve through `secretarium`. Falling back to the id is
        // what a device this build does not have already draws as — a named
        // placeholder that keeps its position and its state.
        DeviceKind::Stock { type_id } => wavelyne_dsp::registry::find(type_id)
            .map(|spec| spec.name.to_owned())
            .or_else(|| wavelyne_dsp::secretarium::find(type_id).map(|found| found.name.to_owned()))
            .unwrap_or_else(|| type_id.clone()),
        // ⚠ `display_name`, so the rack card and the plugin's own window agree
        // about what the plugin is called — see `PluginIdentity::display_name`.
        DeviceKind::Vst3 { identity } | DeviceKind::Clap { identity } => identity.display_name(),
    }
}

/// Who made it.
#[must_use]
pub fn device_vendor(kind: &DeviceKind) -> String {
    match kind {
        DeviceKind::Stock { .. } => String::new(),
        DeviceKind::Vst3 { identity } | DeviceKind::Clap { identity } => identity.vendor.clone(),
    }
}

/// The badge a card shows.
#[must_use]
pub const fn badge(kind: &DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Stock { .. } => PluginFormat::Stock.badge(),
        DeviceKind::Vst3 { .. } => PluginFormat::Vst3.badge(),
        DeviceKind::Clap { .. } => PluginFormat::Clap.badge(),
    }
}

/// What the front end switches on for a device's domain.
///
/// ⚠ Named rather than numbered — a UI switching on `1` is a UI whose meaning
/// lives in two files. The same rule `mixer::kind_name` follows.
#[must_use]
pub const fn domain_name(domain: Domain) -> &'static str {
    match domain {
        Domain::Note => "note",
        Domain::Instrument => "instrument",
        Domain::Audio => "audio",
    }
}

/// ⛔ **Build the project device a scanned plugin becomes when it is dropped.**
#[must_use]
pub fn device_from(descriptor: &wavelyne_host::device::DeviceDescriptor) -> Device {
    Device {
        id: DeviceId::new(),
        // ⚠ A plugin the producer has just dropped is in no group — TASK-102.
        // It joins one by being grouped, which is a separate gesture.
        group: None,
        kind: match descriptor.format {
            PluginFormat::Vst3 => DeviceKind::Vst3 {
                identity: descriptor.identity.clone(),
            },
            PluginFormat::Clap => DeviceKind::Clap {
                identity: descriptor.identity.clone(),
            },
            PluginFormat::Stock => DeviceKind::Stock {
                type_id: descriptor.identity.uid.clone(),
            },
        },
        domain: descriptor.domain,
        enabled: true,
        // ⛔ **Empty, and NOT the plugin's defaults.** A device that has never
        // been opened has no state, and inventing one here would be a preset
        // the plugin did not write.
        state: Vec::new(),
        // ⛔ **A STOCK device's defaults ARE known, and they go in here.**
        //
        // ⚠ **This is not the same decision as `state` above and the
        // difference matters.** A plugin's state is opaque and only the plugin
        // can write one, so inventing it would be a lie. A stock device's
        // controls are `DeviceSpec::params`, which this build compiled in — so
        // writing them is recording what the producer will actually see and
        // hear, and leaving them empty would make the first parameter move
        // look like a change from zero.
        params: stock_defaults(descriptor),
        // ⛔ **Sized to the device's slots and every one empty**, so a sampler
        // added to a track has somewhere to put a sound before it has one. ⚠ A
        // list sized here rather than grown on the first drop means the panel
        // can draw sixteen pads on an `Wavelyne Drum Machine` a producer has not touched, which
        // is what a pad grid IS.
        samples: stock_sample_slots(descriptor),
        preset_name: None,
        // ⛔ **A STOCK device's latency is known NOW, and Phase Gate 6 is why
        // this line exists.** `chain::set_latency` was the write-back for a
        // plugin's reported figure and it had no callers, so plugin-delay
        // compensation had never once happened in the shipped application. A
        // stock device does not need to be asked: the registry can build one
        // and it declares its latency straight away, so the compensation is
        // right from the block it is added on rather than from the block after.
        latency_samples: stock_latency(descriptor),
    }
}

/// ⛔⛔ **ONE OF WAVELYNE'S OWN DEVICES, OR A FACTORY PRESET OF ONE, AS A
/// PROJECT DEVICE** — the one road a drop (`smf_import`), a factory chain
/// (`chains`) and the browser's add all take.
///
/// ⛔ **A preset is its own device**: its instrument's descriptor under the
/// preset's own id, so its controls are the PRESET's defaults
/// (`panel::defaults_of`) — the engine its patch plays on included, which is
/// what a Pizzicato moves — and its name rides on the card
/// (`Device::preset_name`), so a Cello that is *"Cinematic Dark Cello Legato
/// 02"* says which Cello it is.
#[must_use]
pub fn stock_device(type_id: &str) -> Option<Device> {
    let variant = wavelyne_dsp::secretarium::find(type_id).filter(|row| !row.is_signature());
    let listed = variant
        .and_then(wavelyne_dsp::secretarium::Instrument::signature)
        .map_or(type_id, |row| row.id.as_str());
    let descriptor = stock_descriptor(listed)?;
    let Some(variant) = variant else {
        return Some(device_from(descriptor));
    };
    let mut descriptor = descriptor.clone();
    descriptor.identity.uid = type_id.to_owned();
    let mut device = device_from(&descriptor);
    device.preset_name = Some(variant.preset_name());
    Some(device)
}

/// Whether `device` is the stock device `type_id`.
#[must_use]
pub(crate) fn is_stock(device: &Device, type_id: &str) -> bool {
    matches!(&device.kind, DeviceKind::Stock { type_id: held } if held == type_id)
}

/// The device `device` on `track`, or the sentence that says it is not.
pub(crate) fn device_in(
    track: &wavelyne_project::track::Track,
    device: DeviceId,
) -> Result<&Device, String> {
    track
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .ok_or_else(|| "that device is not on this track".to_owned())
}

/// ⛔ **The stock `type_id` device `device` on `track`** — or the sentence that says it is not on
/// the track, or `not_it` when it is another device.
pub(crate) fn stock_device_in<'a>(
    track: &'a wavelyne_project::track::Track,
    device: DeviceId,
    type_id: &str,
    not_it: &str,
) -> Result<&'a Device, String> {
    let found = device_in(track, device)?;
    if is_stock(found, type_id) {
        Ok(found)
    } else {
        Err(not_it.to_owned())
    }
}

/// ⛔ **The device an add makes of `uid`**, which the scanned index lists as
/// `listed` — the plugin itself, or a factory preset's instrument.
///
/// ⛔ R4-6, M3's closeout (2026-10-31): **a preset goes [`stock_device`]'s
/// road.** ▶ The add found it by its instrument and kept the INSTRUMENT's
/// controls under the preset's id, with no name: a Pizzicato Cello came in on
/// the bowed engine, and its card said only *Cello*.
#[must_use]
pub fn added_device(listed: &wavelyne_host::device::DeviceDescriptor, uid: &str) -> Device {
    if listed.identity.uid == uid {
        return device_from(listed);
    }
    stock_device(uid).unwrap_or_else(|| {
        // ⚠ Not a preset this build can make: the listed device under the id
        // asked for, as before.
        let mut device = device_from(listed);
        device.kind = DeviceKind::Stock {
            type_id: uid.to_owned(),
        };
        device
    })
}

/// ⛔ **How many devices Wavelyne itself offers.**
///
/// ⚠ **Two lists, and both belong here.** `registry::ALL` is the named
/// devices; Secretarium's 1,648 instruments are a separate catalogue precisely
/// so they do not go through the roster's gate suite — see
/// `wavelyne_dsp::secretarium`. A gate that counted only the first would go green
/// the day the second stopped being merged, which is how the whole roster was
/// unreachable once already.
#[must_use]
pub fn own_device_count() -> usize {
    wavelyne_dsp::registry::ALL.len() + wavelyne_dsp::secretarium::catalogue().len()
}

/// ⛔ **Wavelyne's own devices, as the browser needs to see them.**
///
/// ▶ Every entry in `registry::ALL`, including the twenty-one that are declared
/// and not built — the specification's own instruction is that they appear
/// *"named and greyed, with no controls at all"*, and a device missing from the
/// browser is not greyed, it is absent.
///
/// ⚠ **The `CacheKey` is a placeholder and the path is empty**, because there is
/// no file: a stock device lives in this binary. Nothing reads either for a
/// stock entry — `describe_one` refuses to scan one by name — and
/// [`PluginScan::scanned`] keeps them out of the cache that would.
#[must_use]
fn stock_plugins() -> Vec<wavelyne_host::scan::ScannedPlugin> {
    // ⚠ The clone is the caller's: `index()` hands out an owned `PluginIndex`
    // and callers mutate it. Building the roster is what was expensive, not
    // copying it — see [`roster`].
    roster().to_vec()
}

/// ⛔ **One of Wavelyne's own devices, as the browser lists it**, by its uid
/// — borrowed from the roster, never cloned with it.
///
/// ▶ For a caller that wants one stock descriptor and nothing else: a song
/// drop's or the intake's instrument (`smf_import::device_for`). It used to
/// build the whole [`PluginScan::index`] for that — a copy of the producer's
/// scan, a look on disk for the bundled plugins, and a clone of every roster
/// entry — to find one row the roster already holds.
#[must_use]
pub(crate) fn stock_descriptor(uid: &str) -> Option<&'static DeviceDescriptor> {
    roster()
        .iter()
        .find(|plugin| plugin.descriptor.identity.uid == uid)
        .map(|plugin| &plugin.descriptor)
}

/// ⚠ Wavelyne's own roster, as [`stock_plugins`] hands out copies of it.
fn roster() -> &'static [wavelyne_host::scan::ScannedPlugin] {
    // ⛔⛔ **BUILT ONCE FOR THE LIFE OF THE PROCESS.**
    //
    // ⚠ **Wavelyne's own roster is a property of the BUILD.** It cannot change
    // while the application runs, and it was being reconstructed — one thousand
    // seven hundred and twenty-three `ScannedPlugin`s, six owned `String`s each
    // — on **every** read of the index. The settings panel polls that index every 250 ms while
    // a scan runs, and the browser now re-reads it as the scan streams, so what
    // used to be a startup cost became a per-poll one.
    static ROSTER: std::sync::OnceLock<Vec<wavelyne_host::scan::ScannedPlugin>> =
        std::sync::OnceLock::new();
    ROSTER.get_or_init(build_stock_plugins)
}

/// ⚠ The body of [`roster`], run exactly once. Split out so the `OnceLock`
/// above reads as one line.
fn build_stock_plugins() -> Vec<wavelyne_host::scan::ScannedPlugin> {
    wavelyne_dsp::registry::ALL
        .iter()
        .map(|spec| wavelyne_host::scan::ScannedPlugin {
            descriptor: wavelyne_host::device::DeviceDescriptor {
                identity: wavelyne_project::track::PluginIdentity {
                    // ⛔ The `type_id`, because that is what
                    // `DeviceKind::Stock` carries and what a `.wavelyne` file
                    // holds for ever.
                    uid: spec.type_id.to_owned(),
                    name: spec.name.to_owned(),
                    vendor: STOCK_VENDOR.to_owned(),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                },
                format: PluginFormat::Stock,
                path: String::new(),
                domain: domain_of(spec.domain),
                // ⚠ A stock device's panel is drawn inside the rack; it has no
                // window of its own to open.
                has_editor: false,
                // ⛔ **What the browser's search is FOR.** Seventy-five
                // evocative names are worse than seventy-five generic ones
                // unless a producer who types "compressor" finds `Wavelyne Compressor`.
                what_it_is: spec.what_it_is.to_owned(),
            },
            // ⚠ A key over nothing: there is no file to have changed, and
            // `fresh` is only ever asked about paths the scanner walked.
            key: wavelyne_host::scan::CacheKey {
                path: String::new(),
                modified: 0,
                size: 0,
            },
        })
        .chain(secretarium_plugins())
        .collect()
}

/// ⛔⛔ **SECRETARIUM'S INSTRUMENTS, SO THEY CAN BE PUT ON A TRACK.**
///
/// ▶ Owner: *"go ahead and finish wiring all 197 so i can play them"*. They
/// were listed in the browser and **could not be added to anything**:
/// `device_add` looks a uid up in this index, and they were not in it — so
/// clicking *Add* on `Violin` answered *"no scanned plugin has the id bowed.0"*.
///
/// ⚠ **Not in `registry::ALL`, deliberately.** The gate suite builds every
/// entry there at four block sizes; 1,648 more devices that differ by one integer
/// would multiply that for nothing. They are one device — `Wavelyne Modelled Synth`, the
/// imported engine — with the engine *and the kind inside it* pinned, and
/// `registry::build` dispatches their ids.
fn secretarium_plugins() -> impl Iterator<Item = wavelyne_host::scan::ScannedPlugin> {
    wavelyne_dsp::secretarium::all()
        .into_iter()
        .map(|instrument| wavelyne_host::scan::ScannedPlugin {
            descriptor: wavelyne_host::device::DeviceDescriptor {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: instrument.id,
                    name: instrument.name.to_owned(),
                    vendor: STOCK_VENDOR.to_owned(),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                },
                format: PluginFormat::Stock,
                path: String::new(),
                domain: Domain::Instrument,
                has_editor: false,
                // ⚠ The family, so the browser's search finds `Cello` by
                // typing *strings* as well as by its name.
                what_it_is: instrument.family.name().to_owned(),
            },
            key: wavelyne_host::scan::CacheKey {
                path: String::new(),
                modified: 0,
                size: 0,
            },
        })
}

/// ⛔ **The two `Domain`s, converted at the one place they meet.**
///
/// ⚠ `wavelyne_dsp` and `wavelyne_project` each have their own and neither depends on
/// the other — `wavelyne-dsp/tests/domains_agree.rs` holds them in step, and this
/// is the seam where a value crosses.
pub(crate) const fn domain_of(domain: wavelyne_dsp::device::Domain) -> Domain {
    match domain {
        wavelyne_dsp::device::Domain::Note => Domain::Note,
        wavelyne_dsp::device::Domain::Instrument => Domain::Instrument,
        wavelyne_dsp::device::Domain::Audio => Domain::Audio,
    }
}

/// What the browser shows in the vendor column for Wavelyne's own.
const STOCK_VENDOR: &str = "Wavelyne";

/// The compiled-in defaults of a stock device, or empty for a hosted plugin.
fn stock_defaults(descriptor: &wavelyne_host::device::DeviceDescriptor) -> Vec<f64> {
    if descriptor.format != PluginFormat::Stock {
        return Vec::new();
    }
    // ⛔⛔ CRAPP5 / IA5 — **what the built device holds, the factory library's
    // included.** This asked `registry::find`, which misses every `factory.*`
    // id, so the 1,648 instruments were added with NO params — and the first
    // knob turn `resize`d the list with zeros, writing Engine 0: a Cello became
    // a default Wavetable, and undo put back only the knob. See
    // `panel::defaults_of`, which answers without priming an `Wavelyne Modelled Synth`.
    crate::panel::defaults_of(&descriptor.identity.uid)
}

/// ⛔ **One empty place per sample slot**, and none for a hosted plugin.
///
/// ⚠ A hosted plugin keeps its samples inside its own opaque state, which is
/// the plugin's business and not something this seam can or should reach into.
fn stock_sample_slots(
    descriptor: &wavelyne_host::device::DeviceDescriptor,
) -> Vec<Option<wavelyne_project::id::AudioSourceId>> {
    if descriptor.format != PluginFormat::Stock {
        return Vec::new();
    }
    wavelyne_dsp::registry::find(&descriptor.identity.uid)
        .map_or_else(Vec::new, |spec| vec![None; spec.samples.len()])
}

/// The declared latency of a stock device, or zero for a hosted plugin.
///
/// ⛔⛔ **BUILT AT MOST ONCE PER DEVICE, PER PROCESS.**
///
/// ▶ **Owner, 2026-09-10:** *"i would like the additions of instruments to be as
/// close to instantaneous as possible."*
///
/// ⛔ **The old note said this "happens once, when a producer drops the device
/// on a track", and that was the mistake.** Once *per drop* is not once —
/// measured in the shipped 0.5.5 build, this line cost **1,622 ms** of an add,
/// every time, including the fifth time the same instrument was added. ⚠ A
/// device's latency is a property of the device, not of the gesture, so the
/// answer is the same for ever and there is no reason to pay for it twice.
///
/// ⚠ **Constructing really is the only honest way to ask** — `DeviceSpec` does
/// not declare a latency, and inventing a table here would be a second source
/// for a number whose whole purpose is that the graph and the compensation
/// agree. So the *asking* is kept and the *repeating* is removed.
///
/// ⛔ **The lock is never held across the build.** Holding it would turn the
/// first add of each of the 248 factory instruments into a queue, which is the
/// freeze this is meant to end, moved somewhere less obvious. ⚠ Two threads
/// racing the same id both build and both write the same answer — wasteful once,
/// and correct.
fn stock_latency(descriptor: &wavelyne_host::device::DeviceDescriptor) -> u32 {
    if descriptor.format != PluginFormat::Stock {
        return 0;
    }
    latency_of_stock(&descriptor.identity.uid)
}

/// ⛔⛔ **THE 248 FACTORY INSTRUMENTS ARE ONE ANSWER, NOT 248.**
///
/// ⚠ **Because they are one device.** `registry::build` resolves every
/// `factory.*` id to an `Wavelyne Modelled Synth` with an authored patch installed — the comment
/// there says so: *"They are not `ALL` entries … the same imported engine with
/// an authored patch installed."* A patch chooses oscillators and envelopes; it
/// does not add lookahead, so the latency of `factory.closedhat606` is the
/// latency of `modelled_synth`. ⛔ Measured, not assumed, and pinned by
/// `every_factory_instrument_has_crucibles_latency` below — the day a patch can
/// add a delay, that gate goes red rather than the compensation going quietly
/// wrong.
///
/// ⚠ So the whole library shares one cache slot, and the **first** add of any
/// instrument is the only one that ever pays. [`warm_stock_latency`] makes even
/// that one free.
fn latency_of_stock(uid: &str) -> u32 {
    static KNOWN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, u32>>> =
        std::sync::OnceLock::new();
    let known = KNOWN.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));

    // ⚠ One key for the whole factory library. See the note above.
    let key = if wavelyne_dsp::secretarium::find(uid).is_some() {
        "modelled_synth"
    } else {
        uid
    };

    if let Some(answer) = known.lock().ok().and_then(|held| held.get(key).copied()) {
        return answer;
    }

    let latency = wavelyne_dsp::registry::build(key, 48_000.0, 512)
        .map_or(0, |device| device.latency_samples());
    if let Ok(mut held) = known.lock() {
        held.insert(key.to_owned(), latency);
    }
    latency
}

/// ⛔⛔ **PAY FOR THE FIRST BUILD AT LAUNCH, WHERE NOBODY IS WAITING.**
///
/// ▶ **Owner, 2026-09-10:** *"i would like the additions of instruments to be as
/// close to instantaneous as possible."*
///
/// ⚠ **Constructing an `Wavelyne Modelled Synth` costs about 1.6 seconds** — `SynthEngine::prime`
/// builds all 32 voices so the audio thread never allocates, which is the right
/// trade and an expensive one. [`latency_of_stock`] needs the answer once; this
/// asks for it during startup so the producer's first add does not.
///
/// ⛔ **Call it on a thread of its own.** Called inline it would move the
/// second-and-a-half onto the splash instead of onto the add, which is not a
/// fix. ⚠ Nothing waits on it: an add that arrives first simply computes the
/// same answer, and both write the same number.
pub fn warm_stock_latency() {
    std::thread::spawn(|| {
        let _ = latency_of_stock("modelled_synth");
    });
}

#[cfg(test)]
mod browser {
    //! ⛔⛔ **CAN A PRODUCER REACH WAVELYNE'S OWN DEVICES?**
    //!
    //! ▶ This is the gate that was missing while fifty-four devices, their
    //! panels, their curves and their recipe strings were all built, all tested
    //! and **not one of them in the browser**. Every other gate asked whether a
    //! device *worked*; none asked whether anybody could get to one.
    //!
    //! ⚠ *"What calls this?"* — the question the last four instances of this
    //! defect were all found by.

    use super::{PluginScan, STOCK_VENDOR};
    use wavelyne_host::device::PluginFormat;

    /// ⛔ **A scan on a machine without the installer** — no bundled plugin
    /// under any root (TASK-368B). ⚠ The gates below count what the browser
    /// lists, and the owner's PC has Freally MIDI Master, Flipcopy and
    /// Takelight in Common Files: a count that read it would be green on a
    /// runner and red there. `bundled` in the `tests` module is the gate that
    /// puts them in a folder of its own.
    fn bare() -> PluginScan {
        PluginScan::new().with_bundled_root(None)
    }

    #[test]
    fn the_panel_sees_the_roster_through_the_command_it_actually_calls() {
        // ⛔⛔ **THE SIXTH INSTANCE, AND THE GATE THAT WOULD HAVE CAUGHT IT.**
        //
        // ▶ Every gate below asks `PluginScan::index()`. That function was
        // correct. `PluginsState`, which is what `plugins_state` returns and
        // what the browser panel is drawn from, cloned the raw scan instead —
        // so five green gates sat above a panel with nothing in it, and a
        // producer typing `compressor` into the filter got no result.
        //
        // ⚠ **This one goes through `state()` on purpose.** A gate that knocks
        // on a different door than the user does is a gate that can be green
        // over a broken product, which is the failure this whole module exists
        // to record. ⛔ If a seventh layer is ever added between `state()` and
        // the panel, this gate moves down to it rather than a new one being
        // written above it.
        let state = bare().state();
        for spec in wavelyne_dsp::registry::ALL {
            assert!(
                state
                    .index
                    .plugins
                    .iter()
                    .any(|plugin| plugin.descriptor.identity.uid == spec.type_id),
                "{} is not in what the panel is handed",
                spec.name
            );
        }
        // ⚠ And the count, so a future merge that dropped the scan would show
        // up here as well as in `the_roster_comes_first_and_the_scan_is_not_lost`.
        assert_eq!(
            state.index.plugins.len(),
            crate::plugins::own_device_count(),
            "a default scan has found nothing, so the panel should hold exactly \
             the roster: every named device AND Secretarium's 1,648 instruments"
        );
    }

    #[test]
    fn every_device_in_the_roster_is_in_the_browser() {
        // ⛔ **Including the twenty-one that are declared and not built.** The
        // specification says they appear *"named and greyed, with no controls at
        // all"* — and a device missing from the browser is not greyed, it is
        // absent.
        let index = bare().index();
        for spec in wavelyne_dsp::registry::ALL {
            let found = index
                .plugins
                .iter()
                .find(|plugin| plugin.descriptor.identity.uid == spec.type_id);
            let found = found.unwrap_or_else(|| panic!("{} is not in the browser", spec.name));
            assert_eq!(found.descriptor.identity.name, spec.name);
            assert_eq!(found.descriptor.format, PluginFormat::Stock);
            assert_eq!(found.descriptor.identity.vendor, STOCK_VENDOR);
        }
    }

    #[test]
    fn a_stock_device_can_actually_be_added_to_a_track() {
        // ⛔⛔ **THE WHOLE POINT.** `device_add` looks a uid up in this index and
        // refuses what it cannot find — it used to answer *"no scanned plugin
        // has the id hilt"* for every one of the seventy-five. This walks the
        // same path the command does.
        let index = bare().index();
        let found = index
            .plugins
            .iter()
            .find(|plugin| plugin.descriptor.identity.uid == "channel_strip")
            .expect("Wavelyne Channel Strip is in the roster");
        let device = super::device_from(&found.descriptor);
        match &device.kind {
            wavelyne_project::track::DeviceKind::Stock { type_id } => {
                assert_eq!(type_id, "channel_strip")
            }
            other => panic!("a stock device became {other:?}"),
        }
        // ⚠ And it arrives with its controls, so the first knob move is not a
        // change from zero — see `stock_defaults`.
        assert!(!device.params.is_empty());
    }

    #[test]
    fn the_roster_comes_first_and_the_scan_is_not_lost() {
        // ⚠ Wavelyne's own are the ones that are always there; a producer looking
        // for a compressor should not scroll past somebody else's to find
        // `Wavelyne Compressor`. And merging must not drop what the scan found.
        let scanner = bare();
        let index = scanner.index();
        assert_eq!(
            index.plugins.len(),
            crate::plugins::own_device_count() + scanner.scanned().plugins.len()
        );
        assert_eq!(
            index.plugins[0].descriptor.identity.uid,
            wavelyne_dsp::registry::ALL[0].type_id
        );
    }

    #[test]
    fn the_cache_never_carries_the_roster() {
        // ⛔ **The stock roster is a property of the BUILD, not of the machine.**
        // A cache written by one version and read by another would resurrect
        // devices that no longer exist, and the browser would offer one
        // `registry::build` answers `None` for.
        let scanner = bare();
        assert!(
            scanner.scanned().plugins.is_empty(),
            "the cache picked up the roster"
        );
    }

    #[test]
    fn a_producer_who_types_compressor_finds_compressor() {
        // ⛔⛔ **§ 1: *"the search index over that column is not optional — it is
        // the only thing making an evocative name usable, and shipping the names
        // without it makes the whole set worse than generic ones."*** `Wavelyne Compressor` is
        // a compressor and nothing about the word says so.
        let index = bare().index();
        let found: Vec<&str> = index
            .plugins
            .iter()
            .filter(|plugin| {
                plugin
                    .descriptor
                    .what_it_is
                    .to_lowercase()
                    .contains("compressor")
            })
            .map(|plugin| plugin.descriptor.identity.uid.as_str())
            .collect();
        assert!(
            found.contains(&"compressor"),
            "typing compressor found {found:?}"
        );
    }

    #[test]
    fn every_device_says_what_it_is() {
        // ⚠ An empty column is a device the search cannot reach — which for an
        // evocative name is a device nobody will find.
        let index = bare().index();
        for plugin in index
            .plugins
            .iter()
            .filter(|plugin| plugin.descriptor.format == PluginFormat::Stock)
        {
            assert!(
                !plugin.descriptor.what_it_is.trim().is_empty(),
                "{} says nothing about what it is",
                plugin.descriptor.identity.name
            );
        }
    }

    #[test]
    fn a_stock_device_has_no_window_of_its_own_to_open() {
        // ⚠ Its panel is drawn inside the rack. A `has_editor` of `true` would
        // put an *Open* button on a card that has nothing to open — the
        // control-less feature Phase Gate 4 found four of.
        let index = bare().index();
        for plugin in index
            .plugins
            .iter()
            .filter(|plugin| plugin.descriptor.format == PluginFormat::Stock)
        {
            assert!(
                !plugin.descriptor.has_editor,
                "{} claims a window",
                plugin.descriptor.identity.name
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_host::device::DeviceDescriptor;
    use wavelyne_host::scan::{CacheKey, ScannedPlugin};
    use wavelyne_project::track::{PluginIdentity, TrackKind};

    /// ⛔⛔ **R4-6 — A FACTORY PRESET ADDED FROM THE BROWSER IS ITS OWN
    /// DEVICE.** ▶ The add found the preset by its instrument and kept the
    /// INSTRUMENT's controls and no name: a Pizzicato Cello came in on the
    /// bowed engine, and its card said only *Cello*. A drop, a factory chain
    /// and a saved sound already made it the preset's own way
    /// (`smf_import::factory_device`); this is the same road.
    #[test]
    fn a_factory_preset_added_from_the_browser_is_its_own_device() {
        let variant = "factory.cello@0.0.6.0";
        assert_ne!(
            crate::panel::defaults_of(variant),
            crate::panel::defaults_of("factory.cello"),
            "the preset's controls are its instrument's — the fixture proves nothing"
        );
        let listed = stock_descriptor("factory.cello").expect("the Cello is on the roster");
        let device = added_device(listed, variant);
        assert_eq!(
            device.kind,
            DeviceKind::Stock {
                type_id: variant.to_owned()
            }
        );
        assert_eq!(
            device.params,
            crate::panel::defaults_of(variant),
            "⛔ the preset came in with its instrument's controls"
        );
        assert!(
            device
                .preset_name
                .as_deref()
                .is_some_and(|name| name.contains("Cello")),
            "⛔ the preset came in with no name of its own: {:?}",
            device.preset_name
        );
        let cello = added_device(listed, "factory.cello");
        assert_eq!(cello.preset_name, None, "an instrument is not a preset");
    }

    fn descriptor(name: &str, uid: &str, format: PluginFormat) -> DeviceDescriptor {
        DeviceDescriptor {
            identity: PluginIdentity {
                uid: uid.to_owned(),
                name: name.to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
            format,
            path: format!("/plugins/{name}"),
            domain: Domain::Audio,
            has_editor: true,
            what_it_is: String::new(),
        }
    }

    fn index_of(descriptors: Vec<DeviceDescriptor>) -> PluginIndex {
        PluginIndex {
            plugins: descriptors
                .into_iter()
                .map(|descriptor| ScannedPlugin {
                    key: CacheKey {
                        path: descriptor.path.clone(),
                        modified: 1,
                        size: 1,
                    },
                    descriptor,
                })
                .collect(),
            blocked: Vec::new(),
        }
    }

    fn project_with(devices: Vec<Device>) -> (Project, TrackId) {
        let mut project = Project::new(wavelyne_project::id::AuthorId::new(), "Test", 0);
        let track = wavelyne_project::Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(wavelyne_project::ops::add_track(track), 0)
            .expect("a fresh track is valid")
            .expect("and it changed something");
        if !devices.is_empty() {
            let mut with = project.track(id).expect("just added").clone();
            with.chain.devices = devices;
            project
                .commit(wavelyne_project::ops::replace_track(with), 1)
                .expect("a valid chain")
                .expect("and it changed something");
        }
        (project, id)
    }

    fn hosted(name: &str, uid: &str, latency: u32) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Clap {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: uid.to_owned(),
                    name: name.to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1".to_owned(),
                },
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            preset_name: None,
            group: None,
            latency_samples: latency,
        }
    }

    #[test]
    fn a_card_shows_its_latency_in_samples_and_in_milliseconds() {
        // ⚠ No host shows this well, and a producer tracking vocals needs to
        // know which device is costing them 40 ms.
        let device = hosted("Nova", "com.example.nova", 1_920);
        let card = card(&device, &index_of(vec![]), 48_000);
        assert_eq!(card.latency_samples, 1_920);
        assert!((card.latency_ms - 40.0).abs() < 1e-9, "{}", card.latency_ms);
    }

    #[test]
    fn the_milliseconds_come_from_one_place_and_survive_a_rate_change() {
        assert!((milliseconds(480, 48_000) - 10.0).abs() < 1e-9);
        assert!((milliseconds(441, 44_100) - 10.0).abs() < 1e-9);
        assert_eq!(milliseconds(480, 0), 0.0, "no rate, no readout, no NaN");
    }

    #[test]
    fn a_card_carries_the_badge_that_says_whether_the_project_travels() {
        // ⛔ So a producer can tell at a glance which of their devices will
        // survive moving the project to a machine that does not have it.
        let clap = hosted("Surge", "org.surge", 0);
        assert_eq!(card(&clap, &index_of(vec![]), 48_000).badge, "CLAP");

        let stock = Device {
            kind: DeviceKind::Stock {
                type_id: "wavelyne.reverb".to_owned(),
            },
            ..clap.clone()
        };
        assert_eq!(card(&stock, &index_of(vec![]), 48_000).badge, "STOCK");
    }

    /// ⛔ TASK-679C: **a look device's card carries its face's main controls**, by id, each at
    /// the index that addresses it, and names its type; a hosted plugin's names none.
    #[test]
    fn a_look_device_carries_its_faces_main_controls() {
        for (type_id, ids) in CARD_CONTROLS {
            let spec = wavelyne_dsp::registry::find(type_id).expect("on the roster");
            let device = stock_device(type_id).expect("built");
            let made = card(&device, &index_of(vec![]), 48_000);
            assert_eq!(made.type_id.as_deref(), Some(*type_id));
            let carried: Vec<&str> = made
                .knobs
                .iter()
                .map(|knob| knob.param.id.as_str())
                .collect();
            assert_eq!(&carried, ids, "{type_id}'s card");
            for knob in &made.knobs {
                let at = usize::try_from(knob.at).expect("an index");
                assert_eq!(
                    spec.params[at].id, knob.param.id,
                    "{type_id}: {} at {at}",
                    knob.param.id
                );
            }
        }
        let hosted = hosted("Supermassive", "com.valhalla.super", 0);
        assert_eq!(card(&hosted, &index_of(vec![]), 48_000).type_id, None);
    }

    #[test]
    fn a_plugin_that_is_not_on_this_machine_makes_a_missing_card_with_its_name_on_it() {
        let device = hosted("Supermassive", "com.valhalla.super", 0);
        let card = card(&device, &index_of(vec![]), 48_000);
        assert!(card.missing);
        assert_eq!(card.name, "Supermassive", "the card keeps its name");
        assert_eq!(card.vendor, "Example");
    }

    #[test]
    fn a_plugin_that_is_here_is_not_missing() {
        let device = hosted("Nova", "com.example.nova", 0);
        let index = index_of(vec![descriptor(
            "Nova",
            "com.example.nova",
            PluginFormat::Clap,
        )]);
        let card = card(&device, &index, 48_000);
        assert!(!card.missing);
        assert!(!card.found_by_name);
        // ⛔⛔ **THE CARD ANSWERS “CAN WAVELYNE OPEN ONE”, NOT “DOES THE PLUGIN HAVE
        // ONE”.** The descriptor says yes; `Embedding::can_show_editors` says the
        // sandbox has no window of its own to draw into yet, and a button that
        // cannot work must not look like one that can — clicking it froze the
        // DAW. ⚠ This assertion follows the capability deliberately, so it goes
        // green again the moment TASK-100 makes editors real.
        assert_eq!(
            card.has_editor,
            wavelyne_host::editor::Embedding::can_show_editors(),
            "the card's Open must track what Wavelyne can actually do"
        );
    }

    #[test]
    fn a_plugin_found_by_name_says_so_on_the_card() {
        let device = hosted("Nova", "com.example.old", 0);
        let index = index_of(vec![descriptor(
            "Nova",
            "com.example.new",
            PluginFormat::Clap,
        )]);
        assert!(card(&device, &index, 48_000).found_by_name);
    }

    #[test]
    fn a_stock_device_is_never_missing() {
        // ⚠ It is Wavelyne's own code. Offering *Locate…* for a file that never
        // existed would be nonsense.
        let device = Device {
            kind: DeviceKind::Stock {
                type_id: "wavelyne.reverb".to_owned(),
            },
            ..hosted("x", "y", 0)
        };
        assert!(!card(&device, &index_of(vec![]), 48_000).missing);
    }

    #[test]
    fn a_rack_adds_up_every_devices_delay_including_the_bypassed_ones() {
        // ⛔ Bypass keeps the latency in the graph — see `wavelyne_project::chain`.
        let mut first = hosted("A", "a", 512);
        first.enabled = false;
        let second = hosted("B", "b", 256);
        let (project, track) = project_with(vec![first, second]);
        let view = rack(&project, track, &index_of(vec![]), 48_000);
        assert_eq!(view.total_latency_samples, 768);
        assert!((view.total_latency_ms - 16.0).abs() < 1e-9);
        assert_eq!(view.cards.len(), 2);
        assert!(!view.cards[0].enabled, "and the card says it is bypassed");
    }

    #[test]
    fn a_rack_of_more_than_a_few_draws_collapsed() {
        // ⚠ A rack of twelve at full height is a scroll, and the thing a
        // producer looks at the rack for is the order.
        let devices: Vec<Device> = (0..=COLLAPSE_ABOVE)
            .map(|index| hosted(&format!("d{index}"), &format!("d{index}"), 0))
            .collect();
        let (project, track) = project_with(devices);
        assert!(rack(&project, track, &index_of(vec![]), 48_000).collapsed);
    }

    #[test]
    fn a_short_rack_draws_open() {
        let (project, track) = project_with(vec![hosted("A", "a", 0)]);
        assert!(!rack(&project, track, &index_of(vec![]), 48_000).collapsed);
    }

    /// ⛔⛔ **THE CARD'S *SIDECHAIN FROM* IS WHAT THE ENGINE WAS GIVEN** — A2-3's
    /// follow-up.
    ///
    /// ▶ The projection drops a key that closes a loop (a file's Vocal keyed
    /// from Drums and folded into it), and the card went on reading the
    /// project's: *Sidechain from Drums* over a plugin whose key input was
    /// silent. ⚠ A dropped key reads as none, so the producer can choose again;
    /// one that closes no loop is still shown.
    #[test]
    fn a_key_the_mixer_dropped_reads_as_none_on_the_card() {
        use wavelyne_project::id::AuthorId;
        use wavelyne_project::ops;
        use wavelyne_project::track::Track;

        let mut project = Project::new(AuthorId::new(), "Keys", 0);
        let drums = Track::new(TrackKind::Group, "Drums");
        let beat = Track::new(TrackKind::Audio, "Beat");
        let mut vocal = Track::new(TrackKind::Audio, "Vocal");
        let (drums_id, beat_id, vocal_id) = (drums.id, beat.id, vocal.id);
        vocal.input.key_from = Some(drums_id);
        vocal.parent_id = Some(drums_id);
        for (at, track) in [drums, beat, vocal].into_iter().enumerate() {
            project
                .commit(ops::add_track(track), i64::try_from(at).unwrap_or(0))
                .expect("the track is valid")
                .expect("and it changed something");
        }
        assert_eq!(
            rack(&project, vocal_id, &index_of(vec![]), 48_000).key_from,
            None,
            "⛔ the card names a key the engine dropped for closing a loop"
        );

        let mut keyed = project.track(vocal_id).expect("the vocal").clone();
        keyed.input.key_from = Some(beat_id);
        project
            .commit(ops::replace_track(keyed), 9)
            .expect("valid")
            .expect("changed");
        assert_eq!(
            rack(&project, vocal_id, &index_of(vec![]), 48_000).key_from,
            Some(beat_id),
            "a key that closes no loop is not shown"
        );
    }

    /// ⛔⛔ **WAVELYNE DUCKER'S CARD OFFERS *SIDECHAIN FROM* — AND SAYS WHEN ITS
    /// KEY IS GONE** — TASK-416.
    ///
    /// ▶ The key is the track's, chosen by name and kept by id: a rename of
    /// the key track leaves it named; deleting the key track leaves the bass
    /// naming a track that is not there, and the rack says so (`key_gone`)
    /// rather than drawing *None* as though nobody had chosen; an undo of the
    /// deletion brings the key back. ⚠ Only a device with a side-chain input
    /// offers the picker: the ducker does, the doubler beside it does not.
    #[test]
    fn the_duckers_card_offers_its_key_and_says_when_it_is_gone() {
        use wavelyne_project::id::AuthorId;
        use wavelyne_project::ops;
        use wavelyne_project::track::Track;

        let stock = |type_id: &str| Device {
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            ..hosted("Stock", "stock", 0)
        };
        let mut project = Project::new(AuthorId::nil(), "Keys", 0);
        let kick = Track::new(TrackKind::Audio, "Kick");
        let mut bass = Track::new(TrackKind::Audio, "Bass");
        let (kick_id, bass_id) = (kick.id, bass.id);
        bass.chain.devices = vec![stock("ducker"), stock("doubler")];
        bass.input.key_from = Some(kick_id);
        for (at, track) in [kick, bass].into_iter().enumerate() {
            project
                .commit(ops::add_track(track), i64::try_from(at).unwrap_or(0))
                .expect("the track is valid")
                .expect("and it changed something");
        }
        let view = |project: &Project| rack(project, bass_id, &index_of(vec![]), 48_000);

        let keyed = view(&project);
        assert_eq!(
            keyed.cards[0].sidechain,
            Some(true),
            "⛔ the ducker's card does not offer Sidechain from"
        );
        assert_eq!(
            keyed.cards[1].sidechain, None,
            "the doubler cannot hear a key and its card offers one"
        );
        assert_eq!(keyed.key_from, Some(kick_id));
        assert_eq!(keyed.key_gone, None);

        // ⚠ A rename: the key is the same track under its new name.
        project
            .commit(ops::rename_track(kick_id, "Kick (808)"), 5)
            .expect("valid")
            .expect("changed");
        assert_eq!(
            view(&project).key_from,
            Some(kick_id),
            "⛔ renaming the key track lost the key"
        );

        // ⛔ The key track deleted: no key wired, and the rack says it is gone.
        let removal = project
            .commit(ops::remove_track(&project, kick_id), 6)
            .expect("valid")
            .expect("changed");
        let gone = view(&project);
        assert_eq!(
            gone.key_from, None,
            "a key to a deleted track reads as wired"
        );
        assert_eq!(
            gone.key_gone,
            Some(true),
            "⛔ the ducker's key track is gone and the rack does not say so"
        );
        assert_eq!(
            gone.cards[0].sidechain,
            Some(true),
            "the picker left with the key, so the producer cannot choose again"
        );

        // ⚠ And an undo of the deletion brings the key back with the track.
        let inverse = removal.undoing(AuthorId::nil(), removal.lamport + 1_000, 7);
        project.apply(&inverse).expect("the undo applies");
        let back = view(&project);
        assert_eq!(
            back.key_from,
            Some(kick_id),
            "the undo did not bring the key back"
        );
        assert_eq!(back.key_gone, None);
    }

    #[test]
    fn a_rack_for_a_track_that_is_not_there_is_empty_rather_than_a_panic() {
        let (project, _) = project_with(vec![]);
        let view = rack(&project, TrackId::new(), &index_of(vec![]), 48_000);
        assert!(view.cards.is_empty());
        assert!(view.track.is_none());
    }

    #[test]
    fn the_rack_carries_a_refusal_for_every_gap_and_every_kind_of_device() {
        // ⛔ § F-34, and it is carried WITH the rack rather than asked for per
        // drag: a drag reports a new target several times a second, and a round
        // trip per gap crossed is a gesture that lags behind the pointer.
        let mut synth = hosted("Synth", "synth", 0);
        synth.domain = Domain::Instrument;
        let (project, track) = project_with(vec![synth]);
        let view = rack(&project, track, &index_of(vec![]), 48_000);

        assert_eq!(view.drops.len(), 3, "one entry per domain");
        for entry in &view.drops {
            assert_eq!(entry.gaps.len(), 2, "one device makes two gaps");
        }

        let notes = view
            .drops
            .iter()
            .find(|entry| entry.domain == "note")
            .expect("note is one of the three");
        assert!(
            notes.gaps[0].refusal.is_none(),
            "before the instrument is fine"
        );
        let refusal = notes.gaps[1].refusal.as_deref().expect("after it is not");
        assert!(refusal.contains("before the instrument"), "{refusal}");

        let instruments = view
            .drops
            .iter()
            .find(|entry| entry.domain == "instrument")
            .expect("instrument is one of the three");
        // ⛔⛔ **EVERY GAP IS OPEN, BECAUSE A SECOND INSTRUMENT IS A SWAP.**
        //
        // ⚠ **This asserted the opposite until TASK-103**, and it was the last
        // thing still claiming the old rule: `rack()` asks `drop_refusal_at`,
        // which knows `add_device` replaces the instrument already there rather
        // than inserting beside it. A rack that greys out every gap is exactly
        // the defect the owner reported twice.
        assert!(
            instruments.gaps.iter().all(|gap| gap.refusal.is_none()),
            "a second instrument replaces the first, so no gap refuses it"
        );
    }

    #[test]
    fn the_drop_target_says_why_it_will_not_take_something() {
        // ⛔ § F-34: a control that will not accept something explains why.
        let mut synth = hosted("Synth", "synth", 0);
        synth.domain = Domain::Instrument;
        let (project, track) = project_with(vec![synth]);

        assert_eq!(drop_positions(&project, track, Domain::Note), vec![0]);
        let refusal = drop_refusal(&project, track, Domain::Note, 1).expect("that drop is refused");
        assert!(refusal.contains("before the instrument"), "{refusal}");
        assert!(
            drop_refusal(&project, track, Domain::Note, 0).is_none(),
            "and this one is not"
        );
    }

    #[test]
    fn a_dropped_plugin_becomes_a_device_with_no_state_and_no_preset() {
        // ⛔ Inventing a state here would be a preset the plugin did not write.
        let made = device_from(&descriptor("Nova", "com.example.nova", PluginFormat::Vst3));
        assert!(made.state.is_empty());
        assert!(made.preset_name.is_none());
        assert_eq!(made.latency_samples, 0);
        assert!(made.enabled);
        match made.kind {
            DeviceKind::Vst3 { identity } => assert_eq!(identity.uid, "com.example.nova"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn two_dropped_plugins_are_two_devices() {
        // ⚠ The same plugin twice on one track is ordinary — two instances of
        // the same EQ — and they must not share an id, or automation on one
        // moves the other.
        let found = descriptor("Nova", "com.example.nova", PluginFormat::Vst3);
        assert_ne!(device_from(&found).id, device_from(&found).id);
    }

    #[test]
    fn a_scan_answers_at_once_and_a_second_press_does_not_start_a_second_walk() {
        let scan = Arc::new(PluginScan::new());
        assert!(scan.start(Duration::from_millis(200), |_| {}));
        // ⚠ Whether the first has finished by now is a race; what must be true
        // is that a *running* scan refuses a second. Poll briefly for the
        // window where it is running.
        let mut refused_while_running = false;
        for _ in 0..200 {
            if scan.is_running() {
                refused_while_running = !scan.start(Duration::from_millis(200), |_| {});
                break;
            }
            std::thread::yield_now();
        }
        // ⚠ A scan of an empty machine can finish before the loop looks, and
        // that is not a failure — it is the same code path. Assert only what is
        // deterministic: it either was refused while running, or it had already
        // finished.
        assert!(refused_while_running || !scan.is_running());
    }

    #[test]
    fn a_finished_scan_hands_its_index_over_to_be_written() {
        // ⛔ **The write-back that was missing.** Nothing wrote `INDEX_FILE`, so
        // a producer who scanned four hundred plugins and quit waited for the
        // whole walk again on the next launch — with the cache key, the
        // restore path and `Plugins::restored` all in place and correct.
        use std::sync::mpsc;

        let scan = Arc::new(PluginScan::new());
        let (sender, receiver) = mpsc::channel();
        assert!(scan.start(Duration::from_millis(200), move |index| {
            let _ = sender.send(index.plugins.len());
        }));
        // ⚠ A generous wait: the point is that it is called at all, and a scan
        // of a machine with no plugin folders is nearly instant.
        let called = receiver.recv_timeout(Duration::from_secs(30));
        assert!(
            called.is_ok(),
            "a finished scan must hand its index over, or the cache never reaches the disk"
        );
    }

    #[test]
    fn the_state_says_how_many_folders_are_left() {
        let scan = PluginScan::new();
        assert_eq!(
            scan.state().folders_remaining,
            wavelyne_host::paths::MAX_USER_FOLDERS as u32
        );
        scan.add_folder(std::path::Path::new("/plugins/mine"))
            .expect("added");
        assert_eq!(
            scan.state().folders_remaining,
            wavelyne_host::paths::MAX_USER_FOLDERS as u32 - 1
        );
    }

    #[test]
    fn a_standard_folder_can_be_switched_off_and_not_removed() {
        let scan = PluginScan::new();
        let standard = scan
            .state()
            .folders
            .first()
            .map(|folder| folder.path.clone())
            .expect("this platform has defaults");
        assert!(scan.set_folder_enabled(&standard, false));
        assert!(!scan.remove_folder(&standard));
        let state = scan.state();
        let row = state
            .folders
            .iter()
            .find(|folder| folder.path == standard)
            .expect("still listed");
        assert!(!row.enabled);
    }

    /// ⛔⛔ **CRT6 — AN UNBLOCK MADE WHILE A SCAN RAN IS NOT UNDONE WHEN IT
    /// FINISHES.**
    ///
    /// ▶ The walk copies the blocklist when it starts and the finished index
    /// replaced the live one wholesale — so *Try again* pressed during a scan
    /// was silently reverted the moment the scan ended.
    #[test]
    fn an_unblock_made_while_a_scan_ran_is_not_undone_when_it_finishes() {
        let mut previous = PluginIndex::default();
        for _ in 0..wavelyne_host::scan::FAILURES_BEFORE_BLOCK {
            previous.record_failure("/plugins/Flaky.clap", "crashed");
            previous.record_failure("/plugins/Broken.clap", "crashed");
        }
        // The walk started from `previous` and skipped both as blocked.
        let found = PluginIndex {
            plugins: Vec::new(),
            blocked: previous.blocked.clone(),
        };
        // While it ran, the producer pressed *Try again* on one of them.
        let mut live = previous.clone();
        assert!(live.unblock("/plugins/Flaky.clap"));

        let settled = settle(found, &previous, &live);
        assert!(
            !settled.is_blocked("/plugins/Flaky.clap"),
            "the unblock pressed during the scan was undone when it finished"
        );
        assert!(
            settled.is_blocked("/plugins/Broken.clap"),
            "a block nobody touched must survive"
        );
    }

    /// ⛔ **CRT4 × CRT6 — A PLUGIN LOCATED WHILE A SCAN RAN SURVIVES IT**, and
    /// one that has genuinely gone does not.
    #[test]
    fn a_plugin_located_while_a_scan_ran_survives_it() {
        let previous = index_of(vec![descriptor("Old", "old", PluginFormat::Clap)]);
        let found = index_of(vec![descriptor("New", "new", PluginFormat::Clap)]);
        // The live index during the walk: old ∪ what the walk pushed ∪ what
        // *Locate…* put in.
        let mut live = previous.clone();
        live.plugins.extend(found.plugins.iter().cloned());
        live.plugins
            .extend(index_of(vec![descriptor("Located", "located", PluginFormat::Vst3)]).plugins);

        let settled = settle(found, &previous, &live);
        let uids: Vec<&str> = settled
            .plugins
            .iter()
            .map(|plugin| plugin.descriptor.identity.uid.as_str())
            .collect();
        assert!(uids.contains(&"new"), "{uids:?}");
        assert!(
            uids.contains(&"located"),
            "a plugin located during the scan was wiped when it finished: {uids:?}"
        );
        assert!(
            !uids.contains(&"old"),
            "a plugin that is gone stayed: {uids:?}"
        );
    }

    /// ⛔⛔ **CRT4 — *LOCATE…* PUTS THE FILE IN THE INDEX.**
    ///
    /// ▶ `device_locate` committed the rebound device and never told the scan,
    /// so `identity::resolve` still found nothing: the card stayed *Missing*
    /// and *Open* still refused, over a file the producer had just pointed at.
    /// ⚠ And a stale entry for the same plugin elsewhere is replaced, or
    /// `resolve` would keep finding the old path first.
    #[test]
    fn a_located_plugin_is_in_the_index_and_replaces_a_stale_entry() {
        let mut stale = descriptor("Rev", "rev", PluginFormat::Clap);
        stale.path = "/old/place/Rev.clap".to_owned();
        let scan = PluginScan::restored(ScanPaths::default(), index_of(vec![stale]));

        let at = std::env::temp_dir()
            .join("wavelyne-located")
            .join("Rev.clap");
        let mut located = descriptor("Rev", "rev", PluginFormat::Clap);
        located.path = at.display().to_string();
        scan.insert_located(&at, &[located]);

        let scanned = scan.scanned();
        let matches: Vec<&str> = scanned
            .plugins
            .iter()
            .filter(|plugin| plugin.descriptor.identity.uid == "rev")
            .map(|plugin| plugin.descriptor.path.as_str())
            .collect();
        assert_eq!(
            matches,
            vec![at.display().to_string().as_str()],
            "the located file is not the one the index resolves to"
        );
        // ⚠ And the folder is walked from now on, so a rescan finds it again.
        let parent = at.parent().map(|dir| dir.display().to_string());
        assert!(
            scan.paths()
                .folders()
                .iter()
                .any(|folder| Some(&folder.path) == parent.as_ref()),
            "the located plugin's folder is not scanned, so the next rescan forgets it"
        );
    }

    #[test]
    fn a_restored_scan_keeps_the_folders_and_the_cache() {
        let mut paths = ScanPaths::default();
        paths
            .add(std::path::Path::new("/plugins/mine"))
            .expect("added");
        let index = index_of(vec![descriptor("Nova", "nova", PluginFormat::Clap)]);
        let scan = PluginScan::restored(paths, index).with_bundled_root(None);
        let state = scan.state();
        // ⛔⛔ **THIS ASSERTION USED TO READ `1`, AND THAT IS THE WHOLE STORY.**
        // It was written against `state()` cloning the raw scan, so it locked
        // in the defect: the panel showing ONLY what was scanned looked correct
        // to this gate for a whole phase. ⚠ The roster comes first and the
        // scan is kept, so what the panel is handed is both.
        assert_eq!(
            state.index.plugins.len(),
            own_device_count() + 1,
            "the panel should be handed the roster AND the one scanned plugin"
        );
        assert!(state
            .index
            .plugins
            .iter()
            .any(|plugin| plugin.descriptor.identity.uid == "nova"));
        assert!(state
            .folders
            .iter()
            .any(|folder| folder.path.contains("mine")));
    }

    /// ⛔ A Common Files of the gate's own, holding the `.clap` of each bundled
    /// plugin named — what the installer leaves, and nothing a scan opens.
    fn common_files(label: &str, names: &[&str]) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "wavelyne-plugins-bundled-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("CLAP")).expect("makes CLAP");
        for name in names {
            std::fs::write(
                root.join("CLAP").join(format!("{name}.clap")),
                b"a bundled build",
            )
            .expect("writes it");
        }
        root
    }

    /// ⛔⛔ **TASK-368B — A FRESH PROFILE LISTS THE BUNDLED PLUGINS IT FINDS, AND
    /// ONLY THOSE.**
    ///
    /// ▶ TASK-361A taught the scan to know Freally MIDI Master, Flipcopy and
    /// Takelight from what the installer put down, with no scan — and nothing
    /// asked it: the index the browser lists held the roster and the cache, so a
    /// first launch offered none of the three. ⚠ An empty cache is a fresh
    /// profile; the root is the gate's own, so the machine's own Common Files
    /// cannot decide the answer.
    #[test]
    fn a_fresh_profile_lists_the_bundled_plugins_it_finds_and_only_those() {
        let three = scan::bundled();
        assert_eq!(three.len(), 3, "the lock names three: {three:?}");
        // ⚠ Two of the three, so "only those present" is a claim with a
        // counter-example in it.
        let root = common_files(
            "fresh",
            &[three[1].file_name.as_str(), three[2].file_name.as_str()],
        );
        let scan = PluginScan::restored(ScanPaths::default(), PluginIndex::default())
            .with_bundled_root(Some(root.clone()));

        let listed = scan.state().index;
        let bundled: Vec<&str> = listed
            .plugins
            .iter()
            .filter(|plugin| scan::is_bundled(&plugin.descriptor))
            .map(|plugin| plugin.descriptor.identity.uid.as_str())
            .collect();
        assert_eq!(
            bundled,
            vec![three[1].uid.as_str(), three[2].uid.as_str()],
            "⛔ a fresh profile does not list the bundled plugins the installer put down — \
             or lists one it did not"
        );
        assert_eq!(
            listed.plugins.len(),
            own_device_count() + 2,
            "the roster and the two found, and nothing else"
        );
        // ⚠ Beside the roster, before anybody else's: they are Wavelyne's own.
        assert_eq!(
            listed.plugins[own_device_count()].descriptor.identity.uid,
            three[1].uid
        );
        // ⛔ **And never into the cache**: they are what the installer put down,
        // and a cache that carried them would offer one a later uninstall took
        // away.
        assert!(
            scan.scanned().plugins.is_empty(),
            "the bundled plugins reached the cache: {:?}",
            scan.scanned().plugins
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⛔ **A bundled plugin the browser lists is one a project can FIND** —
    /// the index `identity::resolve` reads holds it, beside what the scan
    /// found, and not the roster.
    ///
    /// ⚠ The browser lists from `index()` and a load resolves against the scan;
    /// a fresh profile's cache has none of the three, so a resolve against the
    /// cache alone would find the plugin it had just let the producer add
    /// *Missing*.
    #[test]
    fn a_listed_bundled_plugin_is_one_a_device_resolves_to() {
        let takelight = &scan::bundled()[2];
        let root = common_files("resolvable", &[takelight.file_name.as_str()]);
        let index = index_of(vec![descriptor("Nova", "nova", PluginFormat::Clap)]);
        let scan =
            PluginScan::restored(ScanPaths::default(), index).with_bundled_root(Some(root.clone()));

        let resolvable = scan.resolvable();
        let uids: Vec<&str> = resolvable
            .plugins
            .iter()
            .map(|plugin| plugin.descriptor.identity.uid.as_str())
            .collect();
        assert_eq!(
            uids,
            vec![takelight.uid.as_str(), "nova"],
            "⛔ the index a device is resolved against is not the scan and the bundled plugins"
        );

        let device = device_from(&resolvable.plugins[0].descriptor);
        assert!(
            matches!(
                identity::resolve(&device.kind, &resolvable),
                Some(Resolution::Found { .. })
            ),
            "⛔ a bundled plugin added from the browser is Missing to the index a load reads"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    // -------------------------------------------------------------------
    // EXP-05 - section 9 gate 14, and it is Phase Gate 7's defect
    // -------------------------------------------------------------------

    /// EVERY DEVICE A CATEGORY LISTS CAN BE ADDED TO A TRACK FROM IT.
    ///
    /// `build-explorer-prompts.md` section 9 gate 14, written out in full
    /// because the count is the argument:
    ///
    /// > *"This is Phase Gate 7's defect written as a gate: fifty-four devices,
    /// > their panels and their curves, all built and all tested, and a producer
    /// > could not add one - because every gate asked whether a device WORKED
    /// > and none asked whether anybody could REACH one. A category that lists a
    /// > device nothing can add is that defect with a new screen on it."*
    ///
    /// `device_add` resolves a row by looking its `uid` up in the scan index.
    /// So "listed" and "addable" are two different lists, and this is the
    /// assertion that they are the same one.
    #[test]
    fn every_device_the_browser_lists_is_in_the_index_that_adds_it() {
        use std::collections::HashSet;

        let addable: HashSet<String> = crate::plugins::stock_plugins()
            .into_iter()
            .map(|plugin| plugin.descriptor.identity.uid)
            .collect();

        let mut unreachable: Vec<String> = Vec::new();
        for place in crate::preview::Place::ALL {
            for row in crate::preview::devices_in(*place) {
                if !addable.contains(&row.type_id) {
                    unreachable.push(format!("{} ({})", row.name, row.type_id));
                }
            }
        }
        unreachable.sort();

        assert!(
            unreachable.is_empty(),
            "{} device(s) are listed in the browser and cannot be added to a track. The first \
             few: {:?}",
            unreachable.len(),
            &unreachable[..unreachable.len().min(5)]
        );
    }

    /// The 248 are the ones this is really about, so they are counted by name.
    ///
    /// A gate over the whole roster passes if the instruments are merely absent
    /// from the browser as well as from the index - which would be a different
    /// bug wearing this one's clothes.
    #[test]
    fn the_factory_instruments_are_both_listed_and_addable() {
        use std::collections::HashSet;

        let listed = crate::preview::devices_in(crate::preview::Place::Instruments);
        assert!(
            listed.len() > 200,
            "the Instruments category lists {} devices - the factory library is not reaching the \
             browser at all, which is a different defect from this gate's",
            listed.len()
        );

        let addable: HashSet<String> = crate::plugins::stock_plugins()
            .into_iter()
            .map(|plugin| plugin.descriptor.identity.uid)
            .collect();

        let missing = listed
            .iter()
            .filter(|row| !addable.contains(&row.type_id))
            .count();
        assert_eq!(
            missing,
            0,
            "{missing} of the {} instruments a producer can see cannot be added to a track",
            listed.len()
        );
    }

    /// An instrument arrives on the INSTRUMENT domain, not as an audio effect.
    ///
    /// Being in the index is not enough: `chain::add_device` refuses by domain,
    /// so a factory instrument entered as `Audio` would be listed, found, and
    /// then refused by the rule that orders a rack - which reads to a producer
    /// exactly like the button being broken.
    #[test]
    fn a_factory_instrument_is_entered_as_an_instrument() {
        let plugins = crate::plugins::stock_plugins();
        let cello = plugins
            .iter()
            .find(|plugin| plugin.descriptor.identity.uid == "factory.cello")
            .expect("factory.cello is in the index");

        assert_eq!(cello.descriptor.domain, Domain::Instrument);
        assert_eq!(cello.descriptor.format, PluginFormat::Stock);
        // The producer-facing name, never the id: `factory.cello` in a browser
        // row is an internal identifier leaking onto a screen.
        assert_eq!(cello.descriptor.identity.name, "Cello");
    }
}

/// ⛔ **What a recalled chain preset came back with** — TASK-084A.
///
/// ⚠ **The warnings travel WITH the state, not beside it.** A recall that
/// returned the new project and left the warnings to a second call would show a
/// rack that had already changed before saying what could not be promised about
/// it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PresetRecall {
    /// What the producer called it when they saved it.
    pub name: String,
    /// ⛔ One sentence per device whose plugin is at a different version than
    /// the preset was saved against. ⚠ Empty is the ordinary case.
    pub warnings: Vec<String>,
    /// The project after the recall.
    pub state: crate::SeamState,
}
