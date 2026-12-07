//! ⛔ **The plugin scanner** — TASK-070, FR-041.
//!
//! ## The three promises, and how each is kept
//!
//! 1. ⛔ **A plugin is opened in a throwaway process, never in Wavelyne.**
//!    [`describe_one`] spawns `wavelyne-hostproc --describe`, which loads the
//!    shared library, prints what it found and exits. A plugin that crashes the
//!    scanner crashes *that* process, and the scan carries on to the next file.
//!    ⚠ This is not the same sandbox a *loaded* plugin runs in; it is a shorter
//!    -lived one with no audio path at all.
//!
//! 2. ⛔ **The UI never blocks.** Nothing here draws; [`scan`] takes a progress
//!    callback and reports **by name** as it goes, so the panel can say what it
//!    is looking at while the producer keeps working. ⚠ The callback is called
//!    on the scanning thread — it must not do work.
//!
//! 3. ⛔ **Anything that crashed the scanner twice is blocked by path.** Once is
//!    a bad day; twice is a plugin that will do it again, and a scan that
//!    retried it every time would be a scan a producer learns not to run. The
//!    block names the file and is visible, never silent — [`PluginIndex::blocked`].
//!
//! ## ⚠ The cache key, and why it is what it is
//!
//! **Path + modified time + size.** Not a hash: hashing a two-hundred-megabyte
//! sampler on every scan costs more than loading it. Not path alone: an update
//! that replaces a plugin in place must be noticed. The triple is what every
//! host uses and it is cheap enough to compute for a whole folder.
//!
//! ⛔ **A rescan walks every enabled path every time** — see
//! [`crate::paths::ScanPaths::to_scan`]. The cache makes an unchanged folder
//! cheap; it does not make it skippable.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::device::{DeviceDescriptor, DeviceError, PluginFormat};

/// How long one plugin gets to describe itself before it is called hung.
///
/// ⚠ Generous, for the same reason the sandbox's watchdog is: a large sampler
/// really does take seconds to open, and a timeout that fires on a working
/// plugin quarantines it.
pub const DEFAULT_SCAN_TIMEOUT: Duration = Duration::from_secs(15);

/// ⛔ **How deep a scan walks below a folder.**
///
/// ⚠ A bound rather than a preference. A plugin folder that is a symlink into a
/// home directory is an unbounded walk, and the standard layouts put plugins at
/// most two or three levels down — vendor folder, then bundle.
pub const MAX_SCAN_DEPTH: usize = 6;

/// ⛔ **How many times a plugin may kill the scanner before it is blocked.**
pub const FAILURES_BEFORE_BLOCK: u32 = 2;

/// What makes a scanned file the same file as last time.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CacheKey {
    /// Where it is.
    pub path: String,
    /// Seconds since the epoch, as the file system reported them.
    ///
    /// ⚠ `0` when the platform would not say, which makes the entry
    /// conservatively stale rather than wrongly fresh.
    ///
    /// ⛔ **`number` on the wire, and it fits.** Tauri IPC is JSON, so a `u64`
    /// arrives as a JavaScript `number` — 53 bits of integer. Seconds since
    /// 1970 needs 31, and will until long after this product is gone.
    #[ts(type = "number")]
    pub modified: u64,
    /// How big it is.
    ///
    /// ⛔ **`number`, and 53 bits is nine petabytes.** The same reasoning as
    /// [`Self::modified`]: it is a file's size, not a hash, and a plugin
    /// larger than that is not a case worth a string for.
    #[ts(type = "number")]
    pub size: u64,
}

impl CacheKey {
    /// Read the key for a file, or `None` when it cannot be read at all.
    ///
    /// ⛔ **A bundle is measured by what is INSIDE it.** A `.vst3` is a
    /// directory: its own `len()` is zero on Windows and its mtime does not
    /// move when `Contents/x86_64-win/Reverb.vst3` is overwritten in place. So
    /// a plugin update produced an identical key, hit the cache, and was never
    /// re-described — with no way for a producer to force it. The size and the
    /// newest mtime of every file within are what actually change.
    #[must_use]
    pub fn read(path: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        let (modified, size) = if metadata.is_dir() {
            walk_bundle(path, 0)
        } else {
            (seconds(&metadata), metadata.len())
        };
        Some(Self {
            path: path.display().to_string(),
            modified,
            size,
        })
    }
}

/// A file's mtime, in seconds since the epoch.
///
/// ⚠ `0` when the platform would not say, which makes an entry conservatively
/// stale rather than wrongly fresh.
fn seconds(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs())
}

/// The newest mtime and the total size of everything inside a bundle.
///
/// ⚠ Bounded by [`MAX_SCAN_DEPTH`] like the folder walk, and for the same
/// reason: a bundle containing a symlink to a home directory is otherwise an
/// unbounded walk on every scan.
fn walk_bundle(path: &Path, depth: usize) -> (u64, u64) {
    if depth > MAX_SCAN_DEPTH {
        return (0, 0);
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    let mut newest = 0_u64;
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            let (inner_time, inner_size) = walk_bundle(&entry.path(), depth + 1);
            newest = newest.max(inner_time);
            total = total.saturating_add(inner_size);
        } else {
            newest = newest.max(seconds(&metadata));
            total = total.saturating_add(metadata.len());
        }
    }
    (newest, total)
}

/// One plugin the scan found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ScannedPlugin {
    /// What it is.
    pub descriptor: DeviceDescriptor,
    /// What made it the same file as last time.
    pub key: CacheKey,
}

/// One plugin the scan will not touch again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct BlockedPlugin {
    /// The file.
    pub path: String,
    /// How many times it has killed the scanner.
    pub failures: u32,
    /// ⛔ What happened, in words, so the row can say why.
    pub reason: String,
}

/// Everything a scan produced, and the cache for the next one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PluginIndex {
    /// Every plugin, in the order it was found.
    pub plugins: Vec<ScannedPlugin>,
    /// ⛔ Every file that crashed or hung the scanner, and how often.
    pub blocked: Vec<BlockedPlugin>,
}

impl PluginIndex {
    /// The entry for a file, if the last scan produced one and it still
    /// matches.
    #[must_use]
    pub fn fresh(&self, key: &CacheKey) -> Vec<&ScannedPlugin> {
        self.plugins
            .iter()
            .filter(|plugin| &plugin.key == key)
            .collect()
    }

    /// Whether this file has earned its way onto the blocklist.
    #[must_use]
    pub fn is_blocked(&self, path: &str) -> bool {
        self.blocked
            .iter()
            .any(|entry| entry.path == path && entry.failures >= FAILURES_BEFORE_BLOCK)
    }

    /// Record one failure against a file.
    pub fn record_failure(&mut self, path: &str, reason: &str) {
        if let Some(entry) = self.blocked.iter_mut().find(|entry| entry.path == path) {
            entry.failures = entry.failures.saturating_add(1);
            entry.reason = reason.to_owned();
        } else {
            self.blocked.push(BlockedPlugin {
                path: path.to_owned(),
                failures: 1,
                reason: reason.to_owned(),
            });
        }
    }

    /// ⛔⛔ **FORGET BLOCKS THAT WERE NEVER THE PLUGIN'S FAULT.**
    ///
    /// ▶ **Phase 7 shipped an application whose sandbox binary was in no
    /// installer.** Every plugin a producer owned failed with
    /// `…wavelyne-hostproc.exe: The system cannot find the file specified. (os
    /// error 2)`, twice each, and every one of them earned a place on the
    /// blocklist. ⛔ **A blocked file is skipped by later scans** — that is what
    /// a blocklist is for — so fixing the packaging fixed nothing a producer
    /// could see: their whole collection stayed set aside, with an error beside
    /// it, for ever.
    ///
    /// ⚠ **The distinction is whose fault it was.** A plugin that crashed the
    /// scanner earned its block and keeps it. A plugin that could not be
    /// scanned because *this application* could not start its own sandbox never
    /// misbehaved at all, and the record of it is a record of our bug.
    ///
    /// ⚠ **Matched on the sandbox binary's name**, because that is what the
    /// error carries. A reason that merely mentions a missing file is not
    /// enough — a plugin whose own `.dll` is missing is a broken installation
    /// and the producer should be told so.
    ///
    /// Answers how many were forgiven, so a caller can say so.
    pub fn forgive_host_failures(&mut self) -> usize {
        let before = self.blocked.len();
        self.blocked
            .retain(|entry| !entry.reason.contains(crate::sandbox::HOST_BINARY));
        before - self.blocked.len()
    }

    /// ⛔ **Let a blocked plugin be tried again** — the *Try again* the panel
    /// offers beside a blocked row.
    ///
    /// ⚠ It has to be possible. A plugin that crashed because a licence server
    /// was down is a plugin that will work tomorrow, and a permanent block with
    /// no way out is a support question with no answer.
    pub fn unblock(&mut self, path: &str) -> bool {
        let before = self.blocked.len();
        self.blocked.retain(|entry| entry.path != path);
        self.blocked.len() != before
    }
}

/// Where a scan has got to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ScanProgress {
    /// How many candidates have been dealt with.
    pub done: u32,
    /// How many there are.
    pub total: u32,
    /// ⛔ **What is being looked at right now, by name.**
    ///
    /// ⚠ The file's name rather than the plugin's: the plugin's name is not
    /// known until it has opened, and the one a producer needs to see is the
    /// one that is about to hang.
    pub current: String,
}

/// One candidate found by walking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The `.clap` or `.vst3` on disk.
    pub path: PathBuf,
    /// Which format its extension says it is.
    pub format: PluginFormat,
}

/// ⛔ **Walk the folders and find every `.clap` and `.vst3`.**
///
/// ⚠ **A bundle is not descended into.** A `.vst3` is a directory on every
/// platform and a `.clap` may be one on macOS; walking *inside* one finds the
/// binary and offers it as a second plugin. The extension is where the walk
/// stops.
#[must_use]
pub fn candidates(folders: &[PathBuf]) -> Vec<Candidate> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for folder in folders {
        walk(folder, 0, &mut found, &mut seen);
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    found
}

fn walk(folder: &Path, depth: usize, found: &mut Vec<Candidate>, seen: &mut HashSet<PathBuf>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        // ⚠ A folder that cannot be read is skipped rather than failing the
        // scan. A permission-denied system folder is ordinary on macOS and
        // Linux, and one of them must not cost a producer the other nine.
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match format_of(&path) {
            Some(format) => {
                if seen.insert(path.clone()) {
                    found.push(Candidate { path, format });
                }
            }
            None => {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    walk(&path, depth + 1, found, seen);
                }
            }
        }
    }
}

/// Which format a file's extension says it is.
#[must_use]
pub fn format_of(path: &Path) -> Option<PluginFormat> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "clap" => Some(PluginFormat::Clap),
        "vst3" => Some(PluginFormat::Vst3),
        _ => None,
    }
}

/// ⛔ **Ask a throwaway process what is inside one file.**
///
/// # Errors
/// [`DeviceError::TimedOut`] when the child did not finish in `timeout` — which
/// is a hung plugin and is what the blocklist counts — or
/// [`DeviceError::NotLoadable`] carrying whatever it said.
pub fn describe_one(
    candidate: &Candidate,
    timeout: Duration,
) -> Result<Vec<DeviceDescriptor>, DeviceError> {
    let binary = crate::sandbox::hostproc_binary()?;
    let format = match candidate.format {
        PluginFormat::Clap => "clap",
        PluginFormat::Vst3 => "vst3",
        PluginFormat::Stock => {
            return Err(DeviceError::NotLoadable {
                path: candidate.path.display().to_string(),
                reason: "a stock device is not scanned".to_owned(),
            })
        }
    };
    let mut command = Command::new(&binary);
    // ⛔⛔ **NO CONSOLE, AND THIS IS THE ONE THAT SHOWS.** `sandbox.rs` got this
    // flag first, but a sandbox is spawned once per plugin the producer OPENS —
    // this is spawned once per plugin they OWN. A first scan of a real library is
    // dozens of console windows flashing past.
    //
    // ▶ Owner, 2026-09-04: *"no terminal windows should open when i rescan or do
    // the first scanning of my plugins"*.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(crate::CREATE_NO_WINDOW);
    }
    let mut child = command
        // ⚠ A working directory of its own, exactly as a real sandbox gets.
        .current_dir(std::env::temp_dir())
        .arg("--describe")
        .arg(format)
        .arg(&candidate.path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| DeviceError::NotFound(format!("{}: {error}", binary.display())))?;

    let stdout = child.stdout.take();
    let (sender, receiver) = std::sync::mpsc::channel();
    // ⚠ A thread, because there is no `wait_timeout` in the standard library
    // and a blocking read from a hung child is exactly the hang this guards.
    std::thread::spawn(move || {
        let text = stdout.map(read_description).unwrap_or_default();
        let _ = sender.send(text);
    });

    match receiver.recv_timeout(timeout) {
        Ok(text) => {
            let _ = child.wait();
            parse_description(&text, &candidate.path)
        }
        Err(_) => {
            // ⛔ Hung. Kill it and say so — this is what the blocklist counts.
            let _ = child.kill();
            let _ = child.wait();
            Err(DeviceError::timed_out(timeout))
        }
    }
}

/// What `--describe` prints.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Description {
    /// The plugins inside the file.
    Found {
        /// Every one of them.
        plugins: Vec<DeviceDescriptor>,
    },
    /// It would not open, and why.
    Failed {
        /// What the loader said.
        reason: String,
    },
}

impl Description {
    /// ⛔ **The one line a `--describe` process prints.**
    ///
    /// ⚠ Here rather than in the sandbox binary so that the writer and
    /// [`parse_description`] — the reader — cannot disagree about the encoding.
    /// They disagreed once about `EVENT_BYTES` and that is what this avoids.
    ///
    /// # Errors
    /// The value could not be written, which in practice cannot happen for
    /// these shapes and is returned rather than unwrapped anyway.
    pub fn encode(&self) -> Result<String, DeviceError> {
        serde_json::to_string(self).map_err(|error| DeviceError::NotLoadable {
            path: String::new(),
            reason: error.to_string(),
        })
    }

    /// Whether this description is a refusal.
    #[must_use]
    pub fn is_failure(&self) -> bool {
        matches!(self, Self::Failed { .. })
    }
}

/// Read what a `--describe` process printed.
///
/// # Errors
/// [`DeviceError::NotLoadable`] for a refusal or for output this build does not
/// understand — which is what a *crashed* child looks like, because a process
/// that died mid-write leaves a truncated line.
pub fn parse_description(text: &str, path: &Path) -> Result<Vec<DeviceDescriptor>, DeviceError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(DeviceError::NotLoadable {
            path: path.display().to_string(),
            reason: "the scanner process died without saying anything".to_owned(),
        });
    }
    match serde_json::from_str::<Description>(trimmed) {
        Ok(Description::Found { plugins }) => Ok(plugins),
        Ok(Description::Failed { reason }) => Err(DeviceError::NotLoadable {
            path: path.display().to_string(),
            reason,
        }),
        Err(error) => Err(DeviceError::NotLoadable {
            path: path.display().to_string(),
            reason: format!("the scanner process printed something unreadable: {error}"),
        }),
    }
}

/// ⛔ **Scan every folder and produce a fresh index.**
///
/// `previous` is last run's index: entries whose file has not changed are
/// carried over without opening the plugin, and the blocklist is carried over
/// whole.
///
/// ⚠ `progress` is called on this thread, before each candidate. It must not do
/// work — post a message and return.
///
/// ⛔⛔ **`found` IS CALLED THE MOMENT A PLUGIN IS KNOWN**, not at the end.
///
/// ▶ Owner, 2026-09-04: *"the plugins should load into the list as they're
/// found not all after"*. The whole `PluginIndex` used to be handed back once,
/// on return, so a producer with a real library watched a progress bar crawl
/// for minutes over an empty list and then got everything at once.
///
/// ⚠ **One plugin at a time, by reference.** The obvious shape — handing the
/// partial index to `progress` — clones a growing `Vec` once per candidate,
/// which is quadratic over a scan: six hundred plugins is a hundred and eighty
/// thousand descriptor clones to deliver six hundred facts. This is `O(1)` each.
///
/// ⚠ It runs on the scan thread like `progress`, and has the same duty: take
/// the value and return.
pub fn scan(
    folders: &[PathBuf],
    previous: &PluginIndex,
    timeout: Duration,
    mut progress: impl FnMut(ScanProgress),
    mut found: impl FnMut(&ScannedPlugin),
) -> PluginIndex {
    let candidates = candidates(folders);
    let total = u32::try_from(candidates.len()).unwrap_or(u32::MAX);
    let mut index = PluginIndex {
        plugins: Vec::new(),
        // ⛔ The blocklist survives a rescan. A plugin that crashed the scanner
        // twice yesterday is the same plugin today.
        blocked: previous.blocked.clone(),
    };
    // ⛔⛔ **EXCEPT THE ONES THAT WERE OUR FAULT.**
    //
    // ▶ Phase 7 shipped an application whose sandbox binary was in no
    // installer, so every plugin a producer owned failed twice and earned a
    // block. ⚠ **A blocked file is skipped below**, so packaging the binary
    // fixed nothing they could see — their whole collection stayed set aside
    // with an error beside it. A rescan is the gesture that should clear that,
    // and now it does.
    let forgiven = index.forgive_host_failures();
    if forgiven > 0 {
        // ⚠ Said out loud rather than done silently: a producer whose blocked
        // list just emptied should be able to find out why.
        eprintln!("scan: forgave {forgiven} block(s) earned while the sandbox binary was missing");
    }

    // ⚠ **Built once, not scanned per candidate.** `PluginIndex::fresh` walks
    // the whole previous index, so calling it inside the loop is quadratic — a
    // thousand plugins is a million string comparisons before a single process
    // has been spawned. The same shape `mixer::to_graph` carries a note about.
    let mut cached: std::collections::HashMap<&CacheKey, Vec<&ScannedPlugin>> =
        std::collections::HashMap::new();
    for plugin in &previous.plugins {
        cached.entry(&plugin.key).or_default().push(plugin);
    }

    for (position, candidate) in candidates.iter().enumerate() {
        let name = candidate
            .path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        progress(ScanProgress {
            done: u32::try_from(position).unwrap_or(u32::MAX),
            total,
            current: name,
        });

        let display = candidate.path.display().to_string();
        if index.is_blocked(&display) {
            continue;
        }
        let Some(key) = CacheKey::read(&candidate.path) else {
            continue;
        };

        if let Some(hits) = cached.get(&key) {
            // ⚠ **Announced too**, and this is the branch that makes a rescan
            // feel instant: an unchanged plugin never opens a process, so these
            // arrive as fast as the disk can be walked.
            for plugin in hits {
                let plugin = (*plugin).clone();
                found(&plugin);
                index.plugins.push(plugin);
            }
            continue;
        }

        match describe_one(candidate, timeout) {
            Ok(described) => {
                for descriptor in described {
                    let plugin = ScannedPlugin {
                        descriptor,
                        key: key.clone(),
                    };
                    found(&plugin);
                    index.plugins.push(plugin);
                }
                // ⚠ A file that loads clears whatever it had earned. An update
                // that fixed the crash must not stay blocked.
                index.unblock(&display);
            }
            Err(error) => index.record_failure(&display, &error.to_string()),
        }
    }

    progress(ScanProgress {
        done: total,
        total,
        current: String::new(),
    });
    index
}

// ─────────────────────────────────────────────────────────────────────────────
// The three plugins Wavelyne's installer carries — TASK-361A
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **`bundled-plugins.lock`, compiled in** — which build of Freally MIDI
/// Master, Flipcopy and Takelight the installer carries (TASK-361B).
///
/// ▶ Owner, 2026-10-27/28: the three ship inside Wavelyne's installer, and
/// Wavelyne lists them in its browser as stock plugins. ⚠ A first launch has
/// no `plugins.json` and has run no scan, so what Wavelyne knows of them comes
/// from the one file that says which builds the installer put down — the lock
/// the installer was built from — and never from opening them.
const BUNDLED_LOCK: &str = include_str!("../../../bundled-plugins.lock");

/// One of the three plugins Wavelyne's installer carries — TASK-361A.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundledPlugin {
    /// ⛔ The name it installs under: `<name>.clap` in Common Files' `CLAP`,
    /// `<name>.vst3` in its `VST3`.
    pub file_name: String,
    /// The version the installer carries — the pin's.
    pub version: String,
    /// Its CLAP id, which is what a scan of its `.clap` reports as the uid.
    pub uid: String,
    /// What its CLAP calls itself.
    pub name: String,
    /// Who its CLAP says made it.
    pub vendor: String,
    /// What its CLAP's own features make it — `clap.rs`' `domain_from_features`.
    pub domain: wavelyne_project::track::Domain,
}

/// The parts of the lock this crate reads; the rest is the installer's.
#[derive(Deserialize)]
struct BundledLock {
    plugins: Vec<BundledPin>,
}

#[derive(Deserialize)]
struct BundledPin {
    name: String,
    version: String,
    clap: BundledClap,
}

#[derive(Deserialize)]
struct BundledClap {
    id: String,
    name: String,
    vendor: String,
    domain: wavelyne_project::track::Domain,
}

/// ⛔ **The three, in the lock's order.**
///
/// ⚠ Empty only for a lock that does not parse — which the gate
/// (`scripts/check-bundled-pins.mjs`) refuses and `tests/bundled_plugins.rs`
/// fails on. Never a panic in a producer's application.
#[must_use]
pub fn bundled() -> &'static [BundledPlugin] {
    static BUNDLED: std::sync::OnceLock<Vec<BundledPlugin>> = std::sync::OnceLock::new();
    BUNDLED.get_or_init(|| {
        serde_json::from_str::<BundledLock>(BUNDLED_LOCK).map_or_else(
            |_| Vec::new(),
            |lock| {
                lock.plugins
                    .into_iter()
                    .map(|pin| BundledPlugin {
                        file_name: pin.name,
                        version: pin.version,
                        uid: pin.clap.id,
                        name: pin.clap.name,
                        vendor: pin.clap.vendor,
                        domain: pin.clap.domain,
                    })
                    .collect()
            },
        )
    })
}

/// ⛔ **Where the installer puts them**: Common Files, through the one read of
/// it ([`crate::paths::common_program_files`]). `None` anywhere but Windows: the
/// installers that carry them are NSIS and WiX.
#[must_use]
pub fn bundled_root() -> Option<PathBuf> {
    if cfg!(windows) {
        crate::paths::common_program_files()
    } else {
        None
    }
}

/// ⛔⛔ **THE BUNDLED PLUGINS UNDER `root`, KNOWN WITHOUT A SCAN** — what a
/// fresh profile lists before anything has been opened.
///
/// ⚠ **Only those whose `.clap` is there.** A build from source has none, and
/// a row whose *Add* can only fail to load is worse than no row. Whether a file
/// is there is a `stat`, not a scan: nothing is opened, no process is spawned.
///
/// ⚠ **Only those `scanned` has not found**, by CLAP id: once a scan has
/// described the real file, the real description wins — it may be a newer
/// build the installer kept rather than downgraded.
///
/// ⛔ **Never the key a real file reads as** (`modified` and `size` are `0`,
/// the "conservatively stale" key), so a cache that ever held one of these
/// cannot make a scan skip describing the file for real.
///
/// ⚠ The version is the pin's, the build the installer carries; a newer copy
/// it kept is named correctly by the first scan.
#[must_use]
pub fn bundled_plugins(root: &Path, scanned: &PluginIndex) -> Vec<ScannedPlugin> {
    bundled()
        .iter()
        .filter(|plugin| {
            !scanned.plugins.iter().any(|found| {
                found.descriptor.format == PluginFormat::Clap
                    && found.descriptor.identity.uid == plugin.uid
            })
        })
        .filter_map(|plugin| {
            let path = root.join("CLAP").join(format!("{}.clap", plugin.file_name));
            if !path.is_file() {
                return None;
            }
            let display = path.display().to_string();
            Some(ScannedPlugin {
                descriptor: DeviceDescriptor {
                    identity: wavelyne_project::track::PluginIdentity {
                        uid: plugin.uid.clone(),
                        name: plugin.name.clone(),
                        vendor: plugin.vendor.clone(),
                        // ⛔ **No version until a scan reads the file**
                        // (M2's review). The installer keeps a newer copy it
                        // did not put down, and nothing here opens the binary,
                        // so the pin's version would name a build that may
                        // not be the one on disk: unknown, never wrong.
                        version: String::new(),
                    },
                    format: PluginFormat::Clap,
                    path: display.clone(),
                    domain: plugin.domain,
                    // ⚠ The offer every scanned CLAP makes — see `clap.rs`:
                    // the window is asked for when the device is loaded.
                    has_editor: true,
                    what_it_is: String::new(),
                },
                key: CacheKey {
                    path: display,
                    modified: 0,
                    size: 0,
                },
            })
        })
        .collect()
}

/// ⛔ **Is this one of the three — its CLAP, by id?** The one mark the browser
/// draws them as stock by. ⚠ `src/state/bundledPlugins.ts` is its twin, held
/// to the lock by `bundled.test.tsx`; a VST3 carries a class id of its own and
/// stays a VST3.
#[must_use]
pub fn is_bundled(descriptor: &DeviceDescriptor) -> bool {
    descriptor.format == PluginFormat::Clap
        && bundled()
            .iter()
            .any(|plugin| plugin.uid == descriptor.identity.uid)
}

/// ⛔ The most a describe process may print (Gemini's review, S-14): it was read to
/// its end, so a plugin printing without end grew the host's memory without end.
const MAX_DESCRIPTION_BYTES: u64 = 4 * 1024 * 1024;

/// What a describe process printed, at most [`MAX_DESCRIPTION_BYTES`] of it.
fn read_description(reader: impl std::io::Read) -> String {
    use std::io::Read;
    let mut text = String::new();
    let _ = reader.take(MAX_DESCRIPTION_BYTES).read_to_string(&mut text);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), S-14: a describe process is read no further
    /// than the cap, whatever it prints.
    #[test]
    fn a_describe_process_is_read_no_further_than_the_cap() {
        use std::io::Read;
        let printed = std::io::repeat(b'x').take(MAX_DESCRIPTION_BYTES + 1_000);
        assert!(read_description(printed).len() as u64 <= MAX_DESCRIPTION_BYTES);
    }

    fn descriptor(name: &str, uid: &str) -> DeviceDescriptor {
        DeviceDescriptor {
            identity: wavelyne_project::track::PluginIdentity {
                uid: uid.to_owned(),
                name: name.to_owned(),
                vendor: "Example".to_owned(),
                version: "1.0".to_owned(),
            },
            format: PluginFormat::Clap,
            path: format!("/plugins/{name}.clap"),
            domain: wavelyne_project::track::Domain::Audio,
            has_editor: true,
            what_it_is: String::new(),
        }
    }

    fn key(path: &str) -> CacheKey {
        CacheKey {
            path: path.to_owned(),
            modified: 1_000,
            size: 4_096,
        }
    }

    #[test]
    fn the_extension_decides_the_format() {
        assert_eq!(
            format_of(Path::new("/x/Surge XT.clap")),
            Some(PluginFormat::Clap)
        );
        assert_eq!(
            format_of(Path::new("/x/TDR Nova.vst3")),
            Some(PluginFormat::Vst3)
        );
        assert_eq!(
            format_of(Path::new("/x/Surge XT.CLAP")),
            Some(PluginFormat::Clap),
            "a shouted extension is the same extension"
        );
        assert_eq!(format_of(Path::new("/x/readme.txt")), None);
    }

    #[test]
    fn a_bundle_is_not_descended_into() {
        // ⛔ A `.vst3` is a directory. Walking inside it finds the binary and
        // offers it as a second plugin — which is a duplicate row for every
        // plugin on the machine.
        let root = std::env::temp_dir().join("wavelyne-scan-bundle-test");
        let _ = std::fs::remove_dir_all(&root);
        let bundle = root.join("Reverb.vst3").join("Contents").join("x86_64-win");
        std::fs::create_dir_all(&bundle).expect("makes it");
        std::fs::write(bundle.join("Reverb.vst3"), b"binary").expect("writes");

        let found = candidates(std::slice::from_ref(&root));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].path.ends_with("Reverb.vst3"));
        assert!(!found[0].path.to_string_lossy().contains("Contents"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bundle_whose_binary_changed_is_not_the_same_file() {
        // ⛔ **The cache key of a `.vst3` comes from what is inside it.** The
        // directory's own size is zero on Windows and its mtime does not move
        // when the binary within is overwritten in place — so a plugin update
        // produced an identical key, hit the cache and was never re-described.
        let root = std::env::temp_dir().join("wavelyne-scan-bundle-key");
        let _ = std::fs::remove_dir_all(&root);
        let inside = root.join("Contents").join("x86_64-win");
        std::fs::create_dir_all(&inside).expect("makes it");
        let binary = inside.join("Reverb.vst3");
        std::fs::write(&binary, b"version one").expect("writes");

        let before = CacheKey::read(&root).expect("readable");
        std::fs::write(&binary, b"version two, which is longer").expect("writes");
        let after = CacheKey::read(&root).expect("readable");

        assert_ne!(
            before, after,
            "an update that replaced the binary in place has to be noticed"
        );
        assert!(before.size > 0, "a bundle's size is what is inside it");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_that_cannot_be_read_does_not_fail_the_scan() {
        let missing = std::env::temp_dir().join("wavelyne-scan-no-such-folder");
        let _ = std::fs::remove_dir_all(&missing);
        assert!(candidates(&[missing]).is_empty(), "no panic, no error");
    }

    #[test]
    fn the_same_file_reached_through_two_folders_is_found_once() {
        let root = std::env::temp_dir().join("wavelyne-scan-dedupe");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("makes it");
        std::fs::write(root.join("Thing.clap"), b"binary").expect("writes");
        let found = candidates(&[root.clone(), root.clone()]);
        assert_eq!(found.len(), 1, "{found:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_block_earned_because_our_own_sandbox_was_missing_is_forgiven() {
        // ⛔⛔ **THE ONE A PRODUCER ACTUALLY HIT.** Phase 7 shipped an
        // application whose sandbox binary was in no installer; every plugin
        // they owned failed twice with `os error 2` and earned a block, and a
        // blocked file is skipped by every later scan. Packaging the binary
        // fixed the cause and left the whole collection set aside.
        //
        // ⚠ Forward slashes: this is about the reason string, not the path
        // syntax, and a Windows literal here is four escapes of noise.
        let mut index = PluginIndex {
            plugins: Vec::new(),
            blocked: Vec::new(),
        };
        let ours = "/VST3/Serum.vst3";
        let theirs = "/VST3/Broken.vst3";
        for _ in 0..FAILURES_BEFORE_BLOCK {
            index.record_failure(
                ours,
                "plugin not found: /Wavelyne/wavelyne-hostproc.exe: The system cannot \
                 find the file specified. (os error 2)",
            );
            // ⚠ A plugin that genuinely crashed the scanner. It keeps its block.
            index.record_failure(theirs, "the scanner exited with SIGSEGV");
        }
        assert!(index.is_blocked(ours));
        assert!(index.is_blocked(theirs));

        assert_eq!(index.forgive_host_failures(), 1);
        assert!(
            !index.is_blocked(ours),
            "a plugin blocked because OUR sandbox binary was missing is still set aside, so \
             packaging it fixed nothing a producer can see"
        );
        assert!(
            index.is_blocked(theirs),
            "a plugin that crashed the scanner had its block forgiven too, which makes the \
             blocklist useless"
        );
    }

    #[test]
    fn two_failures_block_and_one_does_not() {
        let mut index = PluginIndex::default();
        index.record_failure("/plugins/bad.vst3", "crashed");
        assert!(!index.is_blocked("/plugins/bad.vst3"), "once is a bad day");
        index.record_failure("/plugins/bad.vst3", "crashed again");
        assert!(index.is_blocked("/plugins/bad.vst3"), "twice is a plugin");
        assert_eq!(index.blocked.len(), 1, "one row, two failures");
        assert_eq!(index.blocked[0].failures, 2);
    }

    #[test]
    fn a_block_says_why_and_can_be_lifted() {
        let mut index = PluginIndex::default();
        index.record_failure(
            "/plugins/bad.vst3",
            "the plugin did not answer within 15000 ms",
        );
        index.record_failure(
            "/plugins/bad.vst3",
            "the plugin did not answer within 15000 ms",
        );
        assert!(index.blocked[0].reason.contains("did not answer"));
        assert!(index.unblock("/plugins/bad.vst3"));
        assert!(!index.is_blocked("/plugins/bad.vst3"));
        assert!(
            !index.unblock("/plugins/bad.vst3"),
            "lifting twice is a no-op"
        );
    }

    #[test]
    fn a_file_that_has_not_changed_is_taken_from_the_cache() {
        let mut previous = PluginIndex::default();
        previous.plugins.push(ScannedPlugin {
            descriptor: descriptor("Reverb", "com.example.reverb"),
            key: key("/plugins/Reverb.clap"),
        });
        let hits = previous.fresh(&key("/plugins/Reverb.clap"));
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn a_file_whose_size_changed_is_not_the_same_file() {
        let mut previous = PluginIndex::default();
        previous.plugins.push(ScannedPlugin {
            descriptor: descriptor("Reverb", "com.example.reverb"),
            key: key("/plugins/Reverb.clap"),
        });
        let mut updated = key("/plugins/Reverb.clap");
        updated.size += 1;
        assert!(previous.fresh(&updated).is_empty());
    }

    #[test]
    fn a_file_whose_timestamp_changed_is_not_the_same_file() {
        let mut previous = PluginIndex::default();
        previous.plugins.push(ScannedPlugin {
            descriptor: descriptor("Reverb", "com.example.reverb"),
            key: key("/plugins/Reverb.clap"),
        });
        let mut updated = key("/plugins/Reverb.clap");
        updated.modified += 1;
        assert!(
            previous.fresh(&updated).is_empty(),
            "an update that replaces a plugin in place has to be noticed"
        );
    }

    #[test]
    fn one_file_holding_several_plugins_produces_several_rows() {
        // ⚠ Surge XT ships one `.clap` with four plugins in it. A scanner that
        // reported the file would offer a producer one entry where there are
        // four.
        let mut previous = PluginIndex::default();
        for name in ["Surge XT", "Surge XT Effects"] {
            previous.plugins.push(ScannedPlugin {
                descriptor: descriptor(name, name),
                key: key("/plugins/Surge XT.clap"),
            });
        }
        assert_eq!(previous.fresh(&key("/plugins/Surge XT.clap")).len(), 2);
    }

    #[test]
    fn a_scanner_that_printed_nothing_reads_as_a_crash_and_not_as_no_plugins() {
        let error = parse_description("", Path::new("/plugins/bad.vst3")).expect_err("refused");
        assert!(
            error.to_string().contains("without saying anything"),
            "{error}"
        );
    }

    #[test]
    fn a_truncated_line_reads_as_a_crash_rather_than_as_an_empty_result() {
        // ⛔ A process that died mid-write leaves half a line, and half a line
        // that parsed as "no plugins" would quietly delete a producer's plugin
        // from the list.
        let error = parse_description("{\"found\":{\"plu", Path::new("/plugins/bad.vst3"))
            .expect_err("refused");
        assert!(error.to_string().contains("unreadable"), "{error}");
    }

    #[test]
    fn a_description_round_trips_through_the_scanner_process_boundary() {
        let found = Description::Found {
            plugins: vec![descriptor("Reverb", "com.example.reverb")],
        };
        let text = serde_json::to_string(&found).expect("serialises");
        let back = parse_description(&text, Path::new("/plugins/Reverb.clap")).expect("parses");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].identity.name, "Reverb");
    }

    #[test]
    fn a_refusal_keeps_the_loaders_own_words() {
        let failed = Description::Failed {
            reason: "the bundle is for another architecture".to_owned(),
        };
        let text = serde_json::to_string(&failed).expect("serialises");
        let error =
            parse_description(&text, Path::new("/plugins/Reverb.clap")).expect_err("refused");
        assert!(
            error.to_string().contains("another architecture"),
            "{error}"
        );
    }

    #[test]
    fn a_scan_reports_by_name_and_finishes_at_the_total() {
        let root = std::env::temp_dir().join("wavelyne-scan-progress");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("makes it");
        std::fs::write(root.join("Alpha.clap"), b"not a plugin").expect("writes");
        std::fs::write(root.join("Beta.vst3"), b"not a plugin").expect("writes");

        let mut seen = Vec::new();
        let index = scan(
            std::slice::from_ref(&root),
            &PluginIndex::default(),
            // ⚠ Short: neither file is a plugin, so both fail fast.
            Duration::from_secs(10),
            |progress| seen.push(progress),
            |_| {},
        );

        assert!(
            seen.iter().any(|step| step.current == "Alpha.clap"),
            "{seen:?}"
        );
        assert!(
            seen.iter().any(|step| step.current == "Beta.vst3"),
            "{seen:?}"
        );
        let last = seen.last().expect("at least one");
        assert_eq!(last.done, last.total, "a scan finishes at its total");
        assert!(index.plugins.is_empty(), "neither file is a plugin");
        assert_eq!(
            index.blocked.len(),
            2,
            "and both earned a failure: {:?}",
            index.blocked
        );
        assert!(
            !index.is_blocked(&root.join("Alpha.clap").display().to_string()),
            "one failure is not a block"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⛔⛔ **A PLUGIN IS ANNOUNCED THE MOMENT IT IS KNOWN, NOT AT THE END.**
    ///
    /// ▶ Owner, 2026-09-04: *"the plugins should load into the list as they're
    /// found not all after"*.
    ///
    /// ⚠ **The assertion is the INTERLEAVING, not the count.** Announcing all of
    /// them in a loop after the walk delivers exactly the same plugins and is
    /// exactly the bug — so this checks that each one arrives *between* the
    /// candidate that produced it and the next candidate being opened.
    ///
    /// ⚠ Order-agnostic about which file comes first, because that is the
    /// directory walk's business and not this gate's.
    #[test]
    fn a_plugin_is_announced_the_moment_it_is_known_and_not_at_the_end() {
        let root = std::env::temp_dir().join("wavelyne-scan-streams");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("makes it");
        let alpha = root.join("Alpha.clap");
        let beta = root.join("Beta.clap");
        std::fs::write(&alpha, b"not a plugin").expect("writes");
        std::fs::write(&beta, b"not a plugin").expect("writes");

        // ⚠ **Both are cache hits**, so neither opens a process: this gate is
        // about *when* a plugin is handed over, and spawning two sandboxes to
        // find that out would make it slow and flaky for no extra coverage.
        let previous = PluginIndex {
            plugins: vec![
                ScannedPlugin {
                    descriptor: descriptor("Alpha", "com.example.alpha"),
                    key: CacheKey::read(&alpha).expect("a key"),
                },
                ScannedPlugin {
                    descriptor: descriptor("Beta", "com.example.beta"),
                    key: CacheKey::read(&beta).expect("a key"),
                },
            ],
            blocked: Vec::new(),
        };

        // ⚠ **A `RefCell`, because two `FnMut` closures cannot both borrow one
        // `Vec` mutably** — and the whole point of this gate is that the two
        // callbacks write into a single ordered record.
        let timeline: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
        let index = scan(
            std::slice::from_ref(&root),
            &previous,
            Duration::from_secs(10),
            |progress| {
                if !progress.current.is_empty() {
                    timeline
                        .borrow_mut()
                        .push(format!("opening {}", progress.current));
                }
            },
            |plugin| {
                timeline
                    .borrow_mut()
                    .push(format!("found {}", plugin.descriptor.identity.name));
            },
        );

        assert_eq!(
            index.plugins.len(),
            2,
            "both came back: {:?}",
            index.plugins
        );
        let timeline = timeline.into_inner();
        assert_eq!(timeline.len(), 4, "{timeline:?}");
        for (position, entry) in timeline.iter().enumerate() {
            let expected = if position % 2 == 0 {
                "opening "
            } else {
                "found "
            };
            assert!(
                entry.starts_with(expected),
                "step {position} should start with {expected:?}: {timeline:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_blocked_file_is_not_opened_again() {
        let root = std::env::temp_dir().join("wavelyne-scan-blocked");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("makes it");
        let bad = root.join("Bad.clap");
        std::fs::write(&bad, b"not a plugin").expect("writes");

        let mut previous = PluginIndex::default();
        let display = bad.display().to_string();
        previous.record_failure(&display, "crashed");
        previous.record_failure(&display, "crashed");

        let index = scan(
            std::slice::from_ref(&root),
            &previous,
            Duration::from_secs(10),
            |_| {},
            |_| {},
        );
        assert_eq!(
            index.blocked[0].failures, 2,
            "it was skipped, not tried a third time"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
