//! ⛔⛔ **THE PERFORMANCE METER'S READINGS** — TASK-638, the titlebar's meter
//! (the owner, 2026-11-12: *"put a ram usage/cpu usage/out of total … to the
//! left of the toggles … like a more detailed one than Ableton has"*).
//!
//! What the meter shows, worked out off the audio thread on one worker once a
//! second (`src-tauri`'s `perf.rs` owns the worker and the window; this owns
//! every figure):
//!
//! - **the audio thread**: the engine's own block load (`BlockLoad`, G-1) — mean,
//!   peak and budget a block, the late blocks of the last second — beside the
//!   status bar's xrun counter (one source), the buffer as it arrives, the rate
//!   and the latency the plugins add;
//! - **Wavelyne's CPU and memory**: the application, every process it started
//!   (each plugin sandbox, named by the plugin it hosts, MixSir's sidecar, the
//!   Room, the interface's web view where it is a child), against the machine's
//!   total, out of all its threads;
//! - **the machine**: each thread's load; memory used, available and committed;
//! - **the last 60 s** of each of the three;
//! - **the heaviest tracks and devices**, while the detail is open
//!   (`wavelyne_audio::profile`).
//!
//! ⛔⛔ **THE OS FIGURES COME THROUGH `sysinfo`** (MIT, `default-features =
//! false`, `system` only). ⚠ The lighter road was the platform's own calls —
//! but on Windows and macOS every one of them is an FFI call, and each would be
//! a new `unsafe` site in this workspace, which only the owner approves
//! (`Cargo.toml`'s registry). `sysinfo` makes the same calls, is tested by its
//! authors on all three systems, and costs two small crates (`ntapi` on
//! Windows, `objc2-io-kit` on macOS).
//!
//! ⚠ **Committed memory is honest about what each system tells.** Linux keeps a
//! commit charge (`Committed_AS`), read exactly. Windows' reaches us only where
//! it exceeds the installed memory (`sysinfo` reports the page file's share of
//! it), so below that the figure is said as *under* the installed memory rather
//! than guessed. macOS keeps none, and says so.

use std::collections::VecDeque;

use serde::Serialize;
use ts_rs::TS;

/// ⛔ **How many seconds of history each figure keeps** — the popover's graphs.
pub const HISTORY_SECONDS: usize = 60;

/// ⛔ **How many heaviest tracks and devices the detail lists.**
pub const HEAVIEST: usize = 5;

/// ⛔⛔ **EVERYTHING THE METER SHOWS, ONCE A SECOND.**
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfReading {
    /// ⚠ `None` while no device renders — never a zero that reads as an idle
    /// thread.
    pub audio: Option<PerfAudio>,
    /// Wavelyne's CPU against the machine's.
    pub cpu: PerfCpu,
    /// Wavelyne's memory against the machine's.
    pub memory: PerfMemory,
    /// ⛔ Every process Wavelyne runs, by name, heaviest CPU first — the app
    /// itself first of all.
    pub processes: Vec<PerfProcess>,
    /// ⛔ Each of the machine's threads, its load from 0 to 1.
    pub threads: Vec<f32>,
    /// The last [`HISTORY_SECONDS`] of each of the three.
    pub history: PerfHistory,
    /// ⛔ The heaviest tracks and devices on the audio thread — only while the
    /// detail is open, and only once a block has been timed.
    pub heaviest: Option<PerfHeaviest>,
}

/// ⛔ **The audio thread**, as the engine measured it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfAudio {
    /// ⛔ The last second's blocks — mean, peak and budget, and how many were
    /// late, and the buffer as it arrived. ⚠ `None` until the first second.
    pub load: Option<crate::AudioLoad>,
    /// ⛔ The dropouts since the producer last cleared them — the status bar's
    /// counter, one source.
    pub xruns: u32,
    /// The rate the device opened at.
    pub sample_rate: u32,
    /// ⛔ The delay the devices and plugins add to the output, in frames.
    pub latency_frames: u32,
}

/// ⛔ **The CPU**, each a share of the whole machine from 0 to 1.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfCpu {
    /// ⛔ Wavelyne's own — the app and every process it started — out of all
    /// the machine's threads.
    pub app: f32,
    /// The whole machine's.
    pub machine: f32,
    /// How many threads the machine has.
    pub threads: u32,
}

/// ⛔ **The memory**, in bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfMemory {
    /// ⛔ Wavelyne's own — the app and every process it started, resident.
    #[ts(type = "number")]
    pub app: u64,
    /// What the machine has in use.
    #[ts(type = "number")]
    pub used: u64,
    /// What it could hand out without paging anything.
    #[ts(type = "number")]
    pub available: u64,
    /// What it has installed.
    #[ts(type = "number")]
    pub total: u64,
    /// ⛔ What it has promised the programs running on it — see the module
    /// header. ⚠ `None` where the system keeps no such figure (macOS).
    #[ts(type = "number | null")]
    pub committed: Option<u64>,
    /// ⚠ `false` when [`Self::committed`] is a bound rather than the figure:
    /// Windows' commit charge, below the installed memory, is said as *under*
    /// it.
    pub committed_exact: bool,
}

/// ⛔ **What a process is to Wavelyne.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum PerfProcessKind {
    /// The application itself.
    #[default]
    App,
    /// ⛔ A plugin's sandbox, `wavelyne-hostproc`.
    Plugin,
    /// The interface's web view, where the system runs it as a child.
    Interface,
    /// MixSir's sidecar, `wavelyne-mixsir`.
    Mixsir,
    /// The Room's sidecar, `wavelyne-room`.
    Room,
    /// Anything else the application started.
    Other,
}

/// ⛔ **One process**, by name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfProcess {
    /// What it is.
    pub kind: PerfProcessKind,
    /// ⛔ A plugin sandbox's plugin, or the executable's name for anything the
    /// application did not name. ⚠ Empty for the kinds the page names itself.
    pub name: String,
    /// The operating system's id for it.
    pub pid: u32,
    /// Its CPU, a share of the whole machine from 0 to 1.
    pub cpu: f32,
    /// Its resident memory, in bytes.
    #[ts(type = "number")]
    pub memory: u64,
}

/// ⛔ **The last [`HISTORY_SECONDS`]**, oldest first, each figure a share from
/// 0 to 1. ⚠ `null` where there was nothing to measure — no device rendering.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfHistory {
    /// The audio thread's mean block against its length.
    pub audio_mean: Vec<Option<f32>>,
    /// Its longest block against its length.
    pub audio_peak: Vec<Option<f32>>,
    /// Wavelyne's CPU against the machine's whole.
    pub cpu_app: Vec<f32>,
    /// The machine's CPU.
    pub cpu_machine: Vec<f32>,
    /// Wavelyne's memory against the machine's installed memory.
    pub ram_app: Vec<f32>,
    /// The machine's memory in use against its installed memory.
    pub ram_used: Vec<f32>,
}

/// ⛔ **The heaviest on the audio thread**, heaviest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfHeaviest {
    /// Tracks: each what its devices and its instrument took together.
    pub tracks: Vec<PerfTimed>,
    /// Devices, each with the track it is on.
    pub devices: Vec<PerfTimed>,
}

/// ⛔ **One timed track or device.**
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PerfTimed {
    /// The track's name, or the device's.
    pub name: String,
    /// ⚠ For a device, the track it is on.
    pub track: Option<String>,
    /// ⛔ What it takes of a block, in microseconds, at the buffer as it
    /// arrives.
    pub mean_us: f32,
    /// ⛔ What it takes of the audio thread's time, from 0 to 1.
    pub share: f32,
}

/// ⛔ **The heaviest tracks and devices**, from what the engine timed — each
/// nanoseconds-a-frame turned into a block's microseconds at `frames` and the
/// thread's share at `rate`.
#[must_use]
pub fn heaviest(
    taken: &wavelyne_audio::profile::Taken,
    rate: u32,
    frames: u32,
) -> Option<PerfHeaviest> {
    if taken.frames == 0 {
        return None;
    }
    let timed = |heavy: &wavelyne_audio::profile::Heavy| {
        #[allow(clippy::cast_possible_truncation)]
        let mean_us = (heavy.nanos_per_frame * f64::from(frames) / 1_000.0) as f32;
        #[allow(clippy::cast_possible_truncation)]
        let share = (heavy.nanos_per_frame * f64::from(rate) / 1e9) as f32;
        PerfTimed {
            name: heavy.name.clone(),
            track: heavy.track.clone(),
            mean_us,
            share,
        }
    };
    Some(PerfHeaviest {
        tracks: taken.tracks.iter().map(timed).collect(),
        devices: taken.devices.iter().map(timed).collect(),
    })
}

/// ⛔ **What an executable is to Wavelyne**, by its name — for a process the
/// application started and did not name itself.
#[must_use]
pub fn kind_of(executable: &str) -> PerfProcessKind {
    let lower = executable.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    match stem {
        wavelyne_host::sandbox::HOST_BINARY => PerfProcessKind::Plugin,
        "wavelyne-mixsir" => PerfProcessKind::Mixsir,
        "wavelyne-room" => PerfProcessKind::Room,
        // ⚠ The web view, where the system starts it as a child: WebView2 on
        // Windows, WebKitGTK on Linux. (macOS's runs under the system's own
        // launcher, not under Wavelyne.)
        "msedgewebview2" | "webkitwebprocess" | "webkitnetworkprocess" | "webkitgpuprocess" => {
            PerfProcessKind::Interface
        }
        _ => PerfProcessKind::Other,
    }
}

/// ⛔ **A process the application knows by name** — a plugin sandbox, named by
/// the plugin it hosts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// Its process id.
    pub pid: u32,
    /// What it is.
    pub kind: PerfProcessKind,
    /// What to call it.
    pub name: String,
}

/// ⛔ **The machine's side of one reading.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MachineSample {
    /// The whole machine's CPU, 0 to 1.
    pub cpu: f32,
    /// Each thread's, 0 to 1.
    pub threads: Vec<f32>,
    /// The machine's memory — and Wavelyne's, summed over its processes.
    pub memory: PerfMemory,
    /// Wavelyne's processes.
    pub processes: Vec<PerfProcess>,
}

/// ⛔ **Parses `/proc/meminfo`'s commit charge** — `Committed_AS`, in bytes.
/// ⚠ A pure function so the parse is tested on every system, not only Linux.
#[must_use]
pub fn committed_as(meminfo: &str) -> Option<u64> {
    meminfo.lines().find_map(|line| {
        let rest = line.strip_prefix("Committed_AS:")?;
        let mut parts = rest.split_whitespace();
        let value: u64 = parts.next()?.parse().ok()?;
        let unit = parts.next().unwrap_or("kB");
        Some(match unit {
            "kB" => value.saturating_mul(1_024),
            _ => value,
        })
    })
}

/// ⛔⛔ **THE MACHINE, READ** — the OS layer, over `sysinfo`.
///
/// ⚠ Kept between readings: a CPU figure is the difference of two, so the
/// first reading's CPU is zero and every one after is the second it covered.
pub struct Machine {
    system: sysinfo::System,
    me: sysinfo::Pid,
    /// ⛔ The processes found descended from the application, refreshed in
    /// full every [`Self::FIND_EVERY`] readings and cheaply in between.
    family: Vec<sysinfo::Pid>,
    readings: u64,
    /// ⛔⛔ **Each process's CPU time when it was last read, and when** — so its
    /// share is the CPU it took over the wall time since, out of every thread.
    /// ▶ `sysinfo`'s own per-process figure, the second time a process is
    /// read, is its whole life's average (its first difference is taken from
    /// zero), so a sandbox that just started read as whatever it had averaged
    /// since launch. ⚠ A process seen for the first time reads zero.
    cpu_seen: std::collections::HashMap<u32, (u64, std::time::Instant)>,
}

impl std::fmt::Debug for Machine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Machine")
            .field("me", &self.me)
            .field("family", &self.family)
            .finish_non_exhaustive()
    }
}

impl Machine {
    /// ⚠ Every this many readings the whole process table is read to find what
    /// the application has started since; in between only the family is read.
    /// A sandbox the application names itself is read from its first second.
    pub const FIND_EVERY: u64 = 5;

    /// The machine, with nothing read yet. `None` where the system cannot be
    /// read at all.
    #[must_use]
    pub fn new() -> Option<Self> {
        let system = sysinfo::System::new().ok()?;
        Some(Self {
            system,
            me: sysinfo::Pid::from_u32(std::process::id()),
            family: Vec::new(),
            readings: 0,
            cpu_seen: std::collections::HashMap::new(),
        })
    }

    /// ⛔⛔ **One reading.** `known`: the processes the application can name —
    /// each plugin sandbox, by its plugin. Off the audio thread; it reads the
    /// system and allocates.
    pub fn sample(&mut self, known: &[Known]) -> MachineSample {
        use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate};
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();

        // ⛔ The family: found in the whole table now and then, and always
        // including what the application names.
        if self.readings.is_multiple_of(Self::FIND_EVERY) {
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().without_tasks(),
            );
            self.family = descendants(
                self.me,
                self.system
                    .processes()
                    .iter()
                    .map(|(pid, process)| (*pid, process.parent())),
            );
        }
        self.readings = self.readings.wrapping_add(1);
        let mut wanted: Vec<Pid> = self.family.clone();
        wanted.push(self.me);
        for named in known {
            let pid = Pid::from_u32(named.pid);
            if !wanted.contains(&pid) {
                wanted.push(pid);
            }
        }
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&wanted),
            true,
            ProcessRefreshKind::nothing()
                .without_tasks()
                .with_cpu()
                .with_memory(),
        );

        let threads: Vec<f32> = self
            .system
            .cpus()
            .iter()
            .map(|cpu| (cpu.usage() / 100.0).clamp(0.0, 1.0))
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let cores = threads.len().max(1) as f64;
        let now = std::time::Instant::now();
        let mut seen: std::collections::HashMap<u32, (u64, std::time::Instant)> =
            std::collections::HashMap::with_capacity(wanted.len());
        let mut processes: Vec<PerfProcess> = wanted
            .iter()
            .filter_map(|pid| {
                let process = self.system.process(*pid)?;
                // ⛔ CPU-milliseconds since it was last read, over the wall
                // time since, out of every thread.
                let took = process.accumulated_cpu_time();
                let share = self.cpu_seen.get(&pid.as_u32()).map_or(0.0, |&(was, at)| {
                    let wall = now.saturating_duration_since(at).as_secs_f64() * 1_000.0;
                    #[allow(clippy::cast_precision_loss)]
                    let busy = took.saturating_sub(was) as f64;
                    if wall > 0.0 {
                        busy / wall / cores
                    } else {
                        0.0
                    }
                });
                seen.insert(pid.as_u32(), (took, now));
                let named = known.iter().find(|named| named.pid == pid.as_u32());
                let executable = process.name().to_string_lossy();
                let (kind, name) = if *pid == self.me {
                    (PerfProcessKind::App, String::new())
                } else if let Some(named) = named {
                    (named.kind, named.name.clone())
                } else {
                    match kind_of(&executable) {
                        PerfProcessKind::Other => (PerfProcessKind::Other, executable.into_owned()),
                        kind => (kind, String::new()),
                    }
                };
                #[allow(clippy::cast_possible_truncation)]
                let cpu = share.clamp(0.0, 1.0) as f32;
                Some(PerfProcess {
                    kind,
                    name,
                    pid: pid.as_u32(),
                    cpu,
                    memory: process.memory(),
                })
            })
            .collect();
        // ⚠ Only what is still running is remembered.
        self.cpu_seen = seen;
        // ⚠ The app first, then the heaviest.
        processes.sort_by(|a, b| {
            (b.kind == PerfProcessKind::App)
                .cmp(&(a.kind == PerfProcessKind::App))
                .then(b.cpu.total_cmp(&a.cpu))
        });

        let total = self.system.total_memory();
        let used = self.system.used_memory();
        let (committed, committed_exact) = committed(&self.system, total);
        MachineSample {
            cpu: (self.system.global_cpu_usage() / 100.0).clamp(0.0, 1.0),
            threads,
            memory: PerfMemory {
                app: processes.iter().map(|process| process.memory).sum(),
                used,
                available: self.system.available_memory(),
                total,
                committed,
                committed_exact,
            },
            processes,
        }
    }
}

/// ⛔ **The commit charge, as Linux tells it** — `Committed_AS`, exactly. See
/// the module header.
#[cfg(target_os = "linux")]
fn committed(_: &sysinfo::System, _: u64) -> (Option<u64>, bool) {
    match std::fs::read_to_string("/proc/meminfo") {
        Ok(text) => (committed_as(&text), true),
        Err(_) => (None, false),
    }
}

/// ⛔ **The commit charge, as Windows lets it be read without a new `unsafe`
/// site.** `sysinfo` reports the charge beyond the installed memory as the page
/// file in use; at or below it, nothing — so it is said as a bound, *under* the
/// installed memory, never guessed.
#[cfg(target_os = "windows")]
fn committed(system: &sysinfo::System, total: u64) -> (Option<u64>, bool) {
    let beyond = system.used_swap();
    if beyond > 0 {
        (Some(total.saturating_add(beyond)), true)
    } else {
        (Some(total), false)
    }
}

/// ⛔ **No commit charge** — macOS keeps none.
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn committed(_: &sysinfo::System, _: u64) -> (Option<u64>, bool) {
    (None, false)
}

/// ⛔ **Every process descended from `root`**, from a table of each process and
/// its parent — children, their children, and so on, never `root` itself.
#[must_use]
pub fn descendants<P: Copy + PartialEq>(
    root: P,
    table: impl Iterator<Item = (P, Option<P>)>,
) -> Vec<P> {
    let table: Vec<(P, Option<P>)> = table.collect();
    let mut found: Vec<P> = Vec::new();
    let mut frontier = vec![root];
    while let Some(parent) = frontier.pop() {
        for (pid, of) in &table {
            if *of == Some(parent) && *pid != root && !found.contains(pid) {
                found.push(*pid);
                frontier.push(*pid);
            }
        }
    }
    found
}

/// ⛔⛔ **THE LAST [`HISTORY_SECONDS`] OF EACH FIGURE**, a reading at a time.
#[derive(Clone, Debug, Default)]
pub struct History {
    audio_mean: VecDeque<Option<f32>>,
    audio_peak: VecDeque<Option<f32>>,
    cpu_app: VecDeque<f32>,
    cpu_machine: VecDeque<f32>,
    ram_app: VecDeque<f32>,
    ram_used: VecDeque<f32>,
}

/// One value onto a history, the oldest let go past [`HISTORY_SECONDS`].
fn push<T>(series: &mut VecDeque<T>, value: T) {
    if series.len() == HISTORY_SECONDS {
        series.pop_front();
    }
    series.push_back(value);
}

impl History {
    /// ⛔ **Adds one second.** `audio` is the engine's load, or `None` while no
    /// device renders.
    pub fn push(&mut self, audio: Option<&crate::AudioLoad>, cpu: &PerfCpu, memory: &PerfMemory) {
        #[allow(clippy::cast_possible_truncation)]
        let share = |load: &crate::AudioLoad, us: u32| {
            (f64::from(us) / f64::from(load.budget_us.max(1))) as f32
        };
        push(
            &mut self.audio_mean,
            audio.map(|load| share(load, load.mean_us)),
        );
        push(
            &mut self.audio_peak,
            audio.map(|load| share(load, load.peak_us)),
        );
        push(&mut self.cpu_app, cpu.app);
        push(&mut self.cpu_machine, cpu.machine);
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let of_total = |bytes: u64| (bytes as f64 / memory.total.max(1) as f64) as f32;
        push(&mut self.ram_app, of_total(memory.app));
        push(&mut self.ram_used, of_total(memory.used));
    }

    /// Lets every series go — a meter nobody looked at for a while starts its
    /// graphs again rather than joining two afternoons with a line.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// ⛔ The series, oldest first.
    #[must_use]
    pub fn snapshot(&self) -> PerfHistory {
        PerfHistory {
            audio_mean: self.audio_mean.iter().copied().collect(),
            audio_peak: self.audio_peak.iter().copied().collect(),
            cpu_app: self.cpu_app.iter().copied().collect(),
            cpu_machine: self.cpu_machine.iter().copied().collect(),
            ram_app: self.ram_app.iter().copied().collect(),
            ram_used: self.ram_used.iter().copied().collect(),
        }
    }
}

/// ⛔⛔ **ONE READING, PUT TOGETHER** — the machine's sample, the engine's
/// audio figures and the heaviest, with the history moved on a second.
#[must_use]
pub fn reading(
    audio: Option<PerfAudio>,
    machine: MachineSample,
    history: &mut History,
    heaviest: Option<PerfHeaviest>,
) -> PerfReading {
    let threads = u32::try_from(machine.threads.len()).unwrap_or(u32::MAX);
    let cpu = PerfCpu {
        app: machine
            .processes
            .iter()
            .map(|process| process.cpu)
            .sum::<f32>()
            .clamp(0.0, 1.0),
        machine: machine.cpu,
        threads,
    };
    history.push(
        audio.as_ref().and_then(|audio| audio.load.as_ref()),
        &cpu,
        &machine.memory,
    );
    PerfReading {
        audio,
        cpu,
        memory: machine.memory,
        processes: machine.processes,
        threads: machine.threads,
        history: history.snapshot(),
        heaviest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(mean_us: u32, peak_us: u32) -> crate::AudioLoad {
        crate::AudioLoad {
            mean_us,
            peak_us,
            budget_us: 1_000,
            blocks: 375,
            late: 0,
            frames: 48,
        }
    }

    /// ⚠ What the child below holds, in megabytes, and how long.
    const CHILD_HOLDS_MB: usize = 192;
    const CHILD_ENV: &str = "WAVELYNE_PERF_CHILD_HOLDS_MB";

    /// ⛔ **The known process the OS layer is measured against**: this test
    /// binary, run again as a child of the test below, holding
    /// [`CHILD_HOLDS_MB`] touched megabytes until it is killed. ⚠ Ignored, and
    /// it does nothing without its variable, so no other run ever holds the
    /// memory.
    #[test]
    #[ignore = "the child the OS layer's test starts; it does nothing on its own"]
    fn a_child_that_holds_memory() {
        let Some(megabytes) = std::env::var(CHILD_ENV)
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
        else {
            return;
        };
        let mut held = vec![0_u8; megabytes * 1024 * 1024];
        for page in held.chunks_mut(4_096) {
            page[0] = 1;
        }
        std::hint::black_box(&held);
        std::thread::sleep(std::time::Duration::from_secs(20));
        std::hint::black_box(&held);
    }

    #[test]
    fn the_os_layer_reads_a_known_process_by_its_memory() {
        // ⛔⛔ **Against a known process.** A child Wavelyne starts is part
        // of Wavelyne — so a child of this test, holding a known amount of
        // memory, must be found among its family and read at that amount, and
        // counted in what the meter calls Wavelyne's own. ⚠ A child, not this
        // process: the other tests here allocate and free beside it.
        let mut child = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([
                "--exact",
                "perf::tests::a_child_that_holds_memory",
                "--ignored",
            ])
            .env(CHILD_ENV, CHILD_HOLDS_MB.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("the child starts");
        let mut machine = Machine::new().expect("the system can be read");
        let started = std::time::Instant::now();
        let mut seen = None;
        while started.elapsed() < std::time::Duration::from_secs(15) {
            let sample = machine.sample(&[]);
            let found = sample
                .processes
                .iter()
                .find(|process| process.pid == child.id())
                .cloned();
            if let Some(found) = found {
                if found.memory >= (CHILD_HOLDS_MB as u64 - 32) * 1024 * 1024 {
                    seen = Some((found, sample));
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        let _ = child.kill();
        let _ = child.wait();
        let Some((found, sample)) = seen else {
            panic!("⛔ the child holding {CHILD_HOLDS_MB} MB was never read at it");
        };
        assert_eq!(found.kind, PerfProcessKind::Other, "{found:?}");
        assert!(
            !found.name.is_empty(),
            "⛔ an unnamed child is not named by its executable"
        );
        assert!(
            sample.memory.app >= found.memory,
            "⛔ the child's memory is not counted as Wavelyne's: {sample:?}"
        );
        let me = sample
            .processes
            .iter()
            .find(|process| process.kind == PerfProcessKind::App)
            .expect("the meter finds the process it runs in");
        assert_eq!(me.pid, std::process::id());
        assert!(me.memory > 0, "{sample:?}");
    }

    /// ⛔ **How many threads the machine has, asked another way than the meter asks.**
    ///
    /// ⚠ Never `available_parallelism` on Linux: it answers how many threads THIS PROCESS may
    /// use, so under a CPU quota (ci:linux's container: 12 of the VM's 32, 2026-11-15) it said
    /// 12 while the meter rightly read 32 loads, one per thread of the machine.
    fn the_machines_threads() -> usize {
        #[cfg(target_os = "linux")]
        {
            std::fs::read_to_string("/proc/cpuinfo")
                .expect("/proc/cpuinfo can be read")
                .lines()
                .filter(|line| line.starts_with("processor"))
                .count()
        }
        #[cfg(not(target_os = "linux"))]
        {
            std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
        }
    }

    #[test]
    fn the_os_layer_reads_the_machine_as_a_machine() {
        let mut machine = Machine::new().expect("the system can be read");
        let _ = machine.sample(&[]);
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        let after = machine.sample(&[]);
        assert!(after.memory.total > 0);
        assert!(after.memory.used > 0 && after.memory.used <= after.memory.total);
        assert!(after.memory.available <= after.memory.total);
        assert!(after.memory.app <= after.memory.total);
        assert_eq!(
            after.threads.len(),
            the_machines_threads(),
            "⛔ the meter does not read one load per thread"
        );
        assert!(after.threads.iter().all(|load| (0.0..=1.0).contains(load)));
        #[cfg(target_os = "linux")]
        assert!(after
            .memory
            .committed
            .is_some_and(|committed| committed > 0));
        #[cfg(target_os = "windows")]
        assert!(after
            .memory
            .committed
            .is_some_and(|committed| committed >= after.memory.total));
    }

    /// ⚠ A clock: it spins one thread for 1.5 s and reads this process's share of the machine.
    /// In the lanes, beside every other test binary, the spinning thread got less than a core
    /// (GitHub's Windows runner, 2026-12-07: 0.065 of the machine where one thread is 0.075),
    /// so it runs alone, its bound untouched.
    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn the_os_layer_sees_this_process_working() {
        // ⛔ A thread spun for a second and a half shows as Wavelyne's CPU.
        let mut machine = Machine::new().expect("the system can be read");
        let _ = machine.sample(&[]);
        let started = std::time::Instant::now();
        let mut spin = 0_u64;
        while started.elapsed() < std::time::Duration::from_millis(1_500) {
            spin = std::hint::black_box(spin.wrapping_add(1));
        }
        let sample = machine.sample(&[]);
        let me = sample
            .processes
            .iter()
            .find(|process| process.kind == PerfProcessKind::App)
            .expect("the meter finds the process it runs in");
        #[allow(clippy::cast_precision_loss)]
        let one_thread = 1.0 / sample.threads.len().max(1) as f32;
        assert!(
            me.cpu >= one_thread * 0.3,
            "⛔ a thread spun for 1.5 s and the meter read {} of the machine (one thread is {one_thread})",
            me.cpu
        );
        assert!(
            sample.cpu >= me.cpu * 0.5,
            "the machine is busier than Wavelyne alone: {sample:?}"
        );
    }

    #[test]
    fn a_process_the_application_names_is_read_by_that_name() {
        // ⛔ A plugin sandbox is named by the plugin it hosts. This test's own
        // process stands in for one: it is the only process sure to exist.
        let mut machine = Machine::new().expect("the system can be read");
        machine.me = sysinfo::Pid::from_u32(u32::MAX - 1);
        let sample = machine.sample(&[Known {
            pid: std::process::id(),
            kind: PerfProcessKind::Plugin,
            name: "Pro Reverb".to_owned(),
        }]);
        let named = sample
            .processes
            .iter()
            .find(|process| process.pid == std::process::id())
            .expect("the named process is read");
        assert_eq!(named.kind, PerfProcessKind::Plugin);
        assert_eq!(named.name, "Pro Reverb");
    }

    #[test]
    fn every_process_below_the_application_is_family_and_nothing_else_is() {
        let table = [
            (1, None),
            (10, Some(1)),
            (11, Some(10)),
            (12, Some(11)),
            (20, Some(1)),
            (30, Some(99)),
            (99, None),
        ];
        let mut found = descendants(10, table.iter().copied());
        found.sort_unstable();
        assert_eq!(found, [11, 12]);
        assert!(descendants(30, table.iter().copied()).is_empty());
    }

    #[test]
    fn each_sidecar_is_known_by_its_executable() {
        assert_eq!(kind_of("wavelyne-hostproc.exe"), PerfProcessKind::Plugin);
        assert_eq!(kind_of("wavelyne-hostproc"), PerfProcessKind::Plugin);
        assert_eq!(kind_of("wavelyne-mixsir.exe"), PerfProcessKind::Mixsir);
        assert_eq!(kind_of("wavelyne-room"), PerfProcessKind::Room);
        assert_eq!(kind_of("msedgewebview2.exe"), PerfProcessKind::Interface);
        assert_eq!(kind_of("WebKitWebProcess"), PerfProcessKind::Interface);
        assert_eq!(kind_of("notepad.exe"), PerfProcessKind::Other);
    }

    #[test]
    fn linuxs_commit_charge_is_read_in_bytes() {
        let meminfo = "MemTotal:       16314172 kB\nMemFree:  1000 kB\nCommitLimit:    12345 kB\nCommitted_AS:   9876543 kB\nVmallocTotal: 1 kB\n";
        assert_eq!(committed_as(meminfo), Some(9_876_543 * 1_024));
        assert_eq!(committed_as("MemTotal: 1 kB\n"), None);
    }

    #[test]
    fn the_history_keeps_sixty_seconds_oldest_first() {
        let mut history = History::default();
        let memory = PerfMemory {
            app: 1,
            used: 2,
            total: 4,
            ..PerfMemory::default()
        };
        for second in 0..75_u16 {
            let cpu = PerfCpu {
                app: f32::from(second) / 100.0,
                machine: 0.5,
                threads: 4,
            };
            let audio = (second % 2 == 0).then(|| load(250, 500));
            history.push(audio.as_ref(), &cpu, &memory);
        }
        let shown = history.snapshot();
        assert_eq!(shown.cpu_app.len(), HISTORY_SECONDS);
        assert_eq!(shown.audio_mean.len(), HISTORY_SECONDS);
        // ⚠ Seconds 15 to 74 are left: the oldest is 15.
        assert!((shown.cpu_app[0] - 0.15).abs() < 1e-6);
        assert!((shown.cpu_app[HISTORY_SECONDS - 1] - 0.74).abs() < 1e-6);
        // ⚠ A second with no device is a gap, never a zero.
        assert_eq!(shown.audio_mean[0], None);
        assert_eq!(shown.audio_mean[1], Some(0.25));
        assert_eq!(shown.audio_peak[1], Some(0.5));
        assert!((shown.ram_app[0] - 0.25).abs() < 1e-6);
        assert!((shown.ram_used[0] - 0.5).abs() < 1e-6);
        history.clear();
        assert!(history.snapshot().cpu_app.is_empty());
    }

    #[test]
    fn oscillates_share_is_every_process_it_runs_together() {
        let mut history = History::default();
        let machine = MachineSample {
            cpu: 0.31,
            threads: vec![0.5; 32],
            memory: PerfMemory {
                app: 1_400,
                used: 9_800,
                total: 16_000,
                ..PerfMemory::default()
            },
            processes: vec![
                PerfProcess {
                    kind: PerfProcessKind::App,
                    cpu: 0.04,
                    memory: 1_000,
                    ..PerfProcess::default()
                },
                PerfProcess {
                    kind: PerfProcessKind::Plugin,
                    name: "Pro Reverb".to_owned(),
                    cpu: 0.02,
                    memory: 400,
                    ..PerfProcess::default()
                },
            ],
        };
        let audio = PerfAudio {
            load: Some(load(30, 90)),
            xruns: 2,
            sample_rate: 48_000,
            latency_frames: 480,
        };
        let shown = reading(Some(audio.clone()), machine, &mut history, None);
        assert!((shown.cpu.app - 0.06).abs() < 1e-6, "{shown:?}");
        assert!((shown.cpu.machine - 0.31).abs() < 1e-6);
        assert_eq!(shown.cpu.threads, 32);
        assert_eq!(shown.audio, Some(audio));
        assert_eq!(shown.history.audio_mean, [Some(0.03)]);
        assert_eq!(shown.processes.len(), 2);
    }

    #[test]
    fn the_heaviest_read_in_a_blocks_microseconds_and_the_threads_share() {
        use wavelyne_audio::profile::{Heavy, Taken};
        let taken = Taken {
            frames: 4_800,
            tracks: vec![Heavy {
                name: "Keys".to_owned(),
                track: None,
                nanos_per_frame: 2_083.333,
            }],
            devices: vec![Heavy {
                name: "Crucible".to_owned(),
                track: Some("Keys".to_owned()),
                nanos_per_frame: 1_041.666_5,
            }],
        };
        let shown = heaviest(&taken, 48_000, 256).expect("timed");
        // ⛔ 2,083 ns a frame is 533 µs of a 256-frame block, a tenth of the
        // thread at 48 kHz.
        assert!(
            (shown.tracks[0].mean_us - 533.333).abs() < 0.01,
            "{shown:?}"
        );
        assert!((shown.tracks[0].share - 0.1).abs() < 1e-4);
        assert_eq!(shown.devices[0].track.as_deref(), Some("Keys"));
        assert!((shown.devices[0].share - 0.05).abs() < 1e-4);
        assert_eq!(heaviest(&Taken::default(), 48_000, 256), None);
    }

    #[test]
    fn a_reading_crosses_the_seam_with_numbers_where_the_page_reads_them() {
        let shown = PerfReading {
            memory: PerfMemory {
                app: 1_500_000_000,
                committed: None,
                ..PerfMemory::default()
            },
            ..PerfReading::default()
        };
        let json = serde_json::to_value(&shown).expect("serialises");
        assert_eq!(json["memory"]["app"], 1_500_000_000_u64);
        assert!(json["memory"]["committed"].is_null());
        assert_eq!(json["memory"]["committedExact"], false);
        assert!(json["audio"].is_null());
        assert_eq!(
            serde_json::to_value(PerfProcessKind::Mixsir).expect("serialises"),
            "mixsir"
        );
    }
}
