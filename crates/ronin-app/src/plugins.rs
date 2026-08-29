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
//! is not laziness — `ronin-what-a-green-suite-hid` records that Tauri's event
//! API needs `core:event:allow-listen` and this product grants no capabilities,
//! so an emit *runs, returns `Ok`, and does nothing*. A poll is the shape that
//! works.
//!
//! ## ⛔ What a card shows, and where each part comes from
//!
//! | On the card | Where it comes from |
//! |---|---|
//! | Name and badge | `Device.kind` — ⛔ so a producer can see at a glance which devices survive moving the project to another machine |
//! | Bypass | `Device.enabled`, and it keeps the latency — `ronin_project::chain` |
//! | Latency, in samples **and** milliseconds | `Device.latency_samples` at the session's rate. ⚠ No host shows this well and a producer tracking vocals needs to know which device is costing them 40 ms |
//! | Preset name | `Device.preset_name` |
//! | Missing | `ronin_host::identity::resolve` against the scan |
//! | Crashed | The supervisor's fault, which is FR-042's greyed card |

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use ronin_host::device::PluginFormat;
use ronin_host::identity::{self, Resolution};
use ronin_host::paths::{PathError, PluginFolder, ScanPaths};
use ronin_host::scan::{self, PluginIndex, ScanProgress};
use ronin_project::chain;
use ronin_project::id::{DeviceId, TrackId};
use ronin_project::track::{Device, DeviceKind, Domain};
use ronin_project::Project;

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
}

impl Default for PluginScan {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginScan {
    /// A scan with nothing found and the standard folders switched on.
    #[must_use]
    pub fn new() -> Self {
        Self {
            paths: Mutex::new(ScanPaths::default()),
            index: Mutex::new(PluginIndex::default()),
            progress: Mutex::new(None),
            running: Arc::new(AtomicBool::new(false)),
        }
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

    /// Everything the panel draws.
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
                ronin_host::paths::MAX_USER_FOLDERS.saturating_sub(used),
            )
            .unwrap_or(0),
            index: self
                .index
                .lock()
                .map(|index| index.clone())
                .unwrap_or_default(),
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

    /// The index, for writing to disk.
    #[must_use]
    pub fn index(&self) -> PluginIndex {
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
            limit: ronin_host::paths::MAX_USER_FOLDERS,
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
            .name("ronin-plugin-scan".to_owned())
            .spawn(move || {
                let folders = scan
                    .paths
                    .lock()
                    .map(|paths| paths.to_scan())
                    .unwrap_or_default();
                let previous = scan.index();
                let found = scan::scan(&folders, &previous, timeout, |progress| {
                    if let Ok(mut slot) = scan.progress.lock() {
                        *slot = Some(progress);
                    }
                });
                // ⛔ **Written to disk before the flag drops**, so a *Rescan*
                // that starts the instant this one ends cannot read a
                // half-written cache.
                finished(&found);
                if let Ok(mut slot) = scan.index.lock() {
                    *slot = found;
                }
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
}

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
    /// ⛔ **Which gaps will take which kind of device, and why not.**
    ///
    /// ⚠ Carried with the rack rather than asked for per drag: a drag reports a
    /// new target several times a second, and a round trip per gap crossed is a
    /// gesture that lags behind the pointer.
    pub drops: Vec<DomainDrops>,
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
                        refusal: chain::refusal_at(&found.chain, domain, index)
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
        drops,
    }
}

/// One device, as a card.
#[must_use]
pub fn card(device: &Device, index: &PluginIndex, sample_rate: u32) -> DeviceCard {
    let resolution = identity::resolve(&device.kind, index);
    let (missing, found_by_name, has_editor) = match &resolution {
        Some(Resolution::Found {
            descriptor,
            by_name,
        }) => (false, *by_name, descriptor.has_editor),
        Some(Resolution::Missing { .. }) => (true, false, false),
        // ⚠ A stock device is never missing: it is Ronin's own code, and it
        // has an editor from Phase 7 onwards.
        None => (false, false, true),
    };
    DeviceCard {
        id: device.id,
        name: device_name(&device.kind),
        vendor: device_vendor(&device.kind),
        badge: badge(&device.kind).to_owned(),
        domain: domain_name(device.domain).to_owned(),
        enabled: device.enabled,
        preset_name: device.preset_name.clone(),
        latency_samples: device.latency_samples,
        latency_ms: milliseconds(device.latency_samples, sample_rate),
        missing,
        found_by_name,
        has_editor,
    }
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
    chain::refusal_at(&track.chain, domain, index).map(|refusal| refusal.to_string())
}

/// Frames as milliseconds, at a rate.
///
/// ⚠ `f64` because the interesting differences are tenths of a millisecond and
/// `f32` has about seven significant digits — the same argument
/// `ronin_audio::latency` makes for the round-trip figure.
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
        DeviceKind::Stock { type_id } => type_id.clone(),
        DeviceKind::Vst3 { identity } | DeviceKind::Clap { identity } => identity.name.clone(),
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
pub fn device_from(descriptor: &ronin_host::device::DeviceDescriptor) -> Device {
    Device {
        id: DeviceId::new(),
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

/// The compiled-in defaults of a stock device, or empty for a hosted plugin.
fn stock_defaults(descriptor: &ronin_host::device::DeviceDescriptor) -> Vec<f64> {
    if descriptor.format != PluginFormat::Stock {
        return Vec::new();
    }
    ronin_dsp::registry::find(&descriptor.identity.uid)
        .map(ronin_dsp::device::DeviceSpec::defaults)
        .unwrap_or_default()
}

/// The declared latency of a stock device, or zero for a hosted plugin.
///
/// ⚠ Built and dropped: constructing one is the only honest way to ask, and
/// this happens once, when a producer drops the device on a track.
fn stock_latency(descriptor: &ronin_host::device::DeviceDescriptor) -> u32 {
    if descriptor.format != PluginFormat::Stock {
        return 0;
    }
    ronin_dsp::registry::build(&descriptor.identity.uid, 48_000.0, 512)
        .map_or(0, |device| device.latency_samples())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ronin_host::device::DeviceDescriptor;
    use ronin_host::scan::{CacheKey, ScannedPlugin};
    use ronin_project::track::{PluginIdentity, TrackKind};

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
        let mut project = Project::new(ronin_project::id::AuthorId::new(), "Test", 0);
        let track = ronin_project::Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(ronin_project::ops::add_track(track), 0)
            .expect("a fresh track is valid")
            .expect("and it changed something");
        if !devices.is_empty() {
            let mut with = project.track(id).expect("just added").clone();
            with.chain.devices = devices;
            project
                .commit(ronin_project::ops::replace_track(with), 1)
                .expect("a valid chain")
                .expect("and it changed something");
        }
        (project, id)
    }

    fn hosted(name: &str, uid: &str, latency: u32) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Clap {
                identity: PluginIdentity {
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
            preset_name: None,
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
                type_id: "ronin.reverb".to_owned(),
            },
            ..clap.clone()
        };
        assert_eq!(card(&stock, &index_of(vec![]), 48_000).badge, "STOCK");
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
        assert!(card.has_editor);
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
        // ⚠ It is Ronin's own code. Offering *Locate…* for a file that never
        // existed would be nonsense.
        let device = Device {
            kind: DeviceKind::Stock {
                type_id: "ronin.reverb".to_owned(),
            },
            ..hosted("x", "y", 0)
        };
        assert!(!card(&device, &index_of(vec![]), 48_000).missing);
    }

    #[test]
    fn a_rack_adds_up_every_devices_delay_including_the_bypassed_ones() {
        // ⛔ Bypass keeps the latency in the graph — see `ronin_project::chain`.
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
        assert!(
            instruments.gaps.iter().all(|gap| gap.refusal.is_some()),
            "a track has one instrument and this one already has it"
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
            ronin_host::paths::MAX_USER_FOLDERS as u32
        );
        scan.add_folder(std::path::Path::new("/plugins/mine"))
            .expect("added");
        assert_eq!(
            scan.state().folders_remaining,
            ronin_host::paths::MAX_USER_FOLDERS as u32 - 1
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

    #[test]
    fn a_restored_scan_keeps_the_folders_and_the_cache() {
        let mut paths = ScanPaths::default();
        paths
            .add(std::path::Path::new("/plugins/mine"))
            .expect("added");
        let index = index_of(vec![descriptor("Nova", "nova", PluginFormat::Clap)]);
        let scan = PluginScan::restored(paths, index);
        let state = scan.state();
        assert_eq!(state.index.plugins.len(), 1);
        assert!(state
            .folders
            .iter()
            .any(|folder| folder.path.contains("mine")));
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
