//! # Freally Wavelyne
//!
//! The application binary, and the Tauri seam itself: the `#[tauri::command]`
//! wrappers and the window. What the commands *answer* lives in `wavelyne-app`,
//! which has no `tauri` dependency and can be tested without a window.
//!
//! ⚠ **The commands are private on purpose.** `#[tauri::command]` generates a
//! macro carrying the function's name and re-exports it; a `pub fn` in a
//! library crate makes that name be defined twice in the macro namespace —
//! `error[E0255]`, with a message about "reimported here" that names the
//! function and explains nothing. Private commands in the crate that also calls
//! `generate_handler!` is the shape that works.
//!
//! ⛔ **The window controls are commands, not the `@tauri-apps/api/window`
//! module.** Minimise, maximise, close and start-dragging are *core* commands
//! and every one of them needs a capability entry to be reachable from the
//! front end; a wrapper here needs none, because a command this crate registers
//! is always callable. That keeps the permission surface at nothing, and it
//! keeps the rule in `wavelyne-app`'s doc comment true — the front end talks to
//! this seam and to nothing else.

// ⛔ Windows: without this, a release build opens a console window behind the
// app. `debug_assertions` keeps the console in dev builds, where `println!` from
// a Tauri command is how you find out what the front end asked for.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// ⛔⛔ A shown device's own readings, for its face — TASK-635 (Phase M12's faces).
mod face_readings;
// ⛔⛔ Phase M13's faces — the Phaser's and the Filter's modulation block, TASK-654.
mod device_faces;
// ⛔⛔ Wavelyne Echo Reverb's face — its network's wiring and Hold to freeze, played and never
// recorded, TASK-654.
mod echo_reverb_face;
// ⛔⛔ The Final check window's commands — Phase M6, TASK-417–419, TASK-422.
mod finalcheck;
// ⛔⛔ The flagship faces' views and gestures — Wavelyne EQ, Resonance, Compressor, Bus
// Compressor and Limiter, TASK-635.
mod flagship;
// ⛔⛔ Wavelyne Grain Layers — its layers' files, its budget, its embedding and presets, TASK-466.
mod grain_layers;
/// ⛔ Headphone correction on what is heard (TASK-868): its setting, its commands, and the
/// correction every live plan is given.
mod headphones;
mod hosting;
// ⛔⛔ The look samples' pictures — a time device's own answer to a hit, TASK-679C.
mod look_faces;
// ⛔⛔ The low-end pair — Wavelyne Sub and Wavelyne Width linked, their factory libraries and
// Sub's live face, TASK-607, TASK-610–612.
mod lowend_pair;
// ⛔⛔ The faces of Wavelyne Reverb, Plate, Room and Voice Changer — their curves, the scale and
// the impulse-file match, TASK-654.
mod m13b_faces;
// ⛔⛔ Wavelyne Stutter's face — its bank as a grid and the editor's moves, TASK-654.
mod m13c_faces;
// ⛔⛔ The titlebar's performance meter — its worker, its reading and the detail's timing,
// TASK-638.
mod perf;
// ⛔⛔ MixSir paired — the phone's commands and its sidecar, TASK-437.
mod phone;
// ⛔⛔ Every window's web view, quiet — WebView2's own background networking off, TASK-679A.
mod quiet_window;
// ⛔⛔ Wavelyne Retro Record — its commands, its save and its opt-in triggers,
// TASK-481–483.
mod retro;
mod room;
mod score;
// ⛔⛔ Wavelyne Shaper's face — its block, its curves traced and edited, TASK-654.
mod shaper_face;
// ⛔⛔ The explorer's Find Similar — its scan, its search and its A/B audition, TASK-484–485.
mod similar;
// ⛔⛔ Wavelyne Storm — its map, its presets and its three layers rendered, TASK-467–469.
mod storm;
mod suggest;
// ⛔⛔ Device wave 1's commands: Kick and Bass Match, and Wavelyne Groove's library and print —
// TASK-444, TASK-447.
mod wave1;
// ⛔⛔ Wavelyne Chord Trigger's pads and library, Wavelyne Glide's lane, and the scan's MIDI
// switches — TASK-448, TASK-449.
mod wave1_notes;
// ⛔⛔ Wavelyne Siren's block and presets, and Wavelyne Dispersion Delay's curve — TASK-461–463.
mod wave2_siren;
// ⛔⛔ Wavelyne Wavetable's face and its wavetable editor — TASK-674, TASK-663.
mod wavetable;
// ⛔⛔ **THE NATIVE macOS SPLASH — TASK-134A.** It replaces the webview splash on
// macOS alone, which is what let `macos-private-api` go. Windows and Linux keep
// the webview one: two implementations of one screen is a real cost and it is
// only worth paying where the private API was.
// ⚠ NOT `#[cfg(target_os = "macos")]` on the module itself: the leap's arc and
// its two constants compile everywhere so that `cargo test` on Windows and
// Linux actually runs them. Only the AppKit half inside is gated.
mod splash_macos;
mod webview;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use wavelyne_app::auditions::{Auditions, Heard, Rendered, Sounded, Ticket};
use wavelyne_app::crash::{self, CrashKind, CrashReport};
use wavelyne_app::masking::MaskingView;
use wavelyne_app::session::{self, ProjectSummary, RecoveryOffer, Session};
use wavelyne_app::store;
use wavelyne_app::window::{DisplayBounds, FocusTarget, WindowGeometry};
use wavelyne_app::BuildInfo;
use wavelyne_audio::engine::{Controls, Engine};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::Mixer;
use wavelyne_audio::record::{Arm, SampleRing, TakeSession};
use wavelyne_audio::schedule;
use wavelyne_audio::transport::Transport;
// ⚠ The trait, for `activate` and `latency_samples` on a `Sandbox`. ⛔ Its
// methods are the interface a stock device will implement too, from Phase 7 —
// which is the point of there being one.
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use wavelyne_host::device::Device as _;

/// How many channels the meter bank holds.
///
/// ⛔ **The maximum, allocated once.** It was `2` — sized for a stereo device
/// buffer — which is what made every track's meter dead: `Mixer::to_graph`
/// meters each channel at its own index, so a bank of two had no slot for
/// anything past the first track and latched `overflowed` for ever.
///
/// ⚠ A slot is about 24 bytes, so the whole bank is a few tens of kilobytes.
/// Sizing it to the session instead would mean reallocating while the audio
/// thread reads it, which is the one thing it must never do.
const METER_CHANNELS: usize = wavelyne_audio::meter::MAX_METER_CHANNELS;

/// ⛔ **What the seam holds on behalf of PLUGIN HOSTING** — Phase 6.
///
/// ⚠ **The scan and the loaded sandboxes, and nothing else.** The plugin
/// *loaders* are not in this binary at all: they sit behind `wavelyne-host`'s
/// `hosting` feature, which only `wavelyne-hostproc` turns on. So the application
/// a producer runs cannot open somebody else's shared library — it can only ask
/// a process that can.
struct Plugins {
    /// The scan, its folders and its cache.
    scan: Arc<wavelyne_app::plugins::PluginScan>,
    /// ⛔ One sandbox per loaded device instance, by the device's project id.
    ///
    /// ⛔⛔ **LOCK ORDER: ONE DEVICE'S ENTRY, THEN THIS MAP, THEN
    /// [`Self::voices`] — ALWAYS, AND NEVER AN ENTRY WHILE THIS IS HELD.**
    /// `load_device` takes the voices under the entry it is holding, and the
    /// map only for the moment it takes to find that entry; `release_sandbox`
    /// takes the map, lets it go, then takes the voices, and never an entry.
    /// ⚠ `/code-review` once read an AB-BA deadlock here — there was none — but
    /// the hazard is one line away, so the order is written down rather than
    /// left to be re-derived by the next caller.
    ///
    /// ⛔⛔ **CRT1 — THE MAP IS HELD FOR A MOMENT, NEVER ACROSS A PLUGIN.** See
    /// `hosting::SandboxMap`: this was one lock held across `Sandbox::spawn`
    /// and every editor round trip, and `device_remove` (main thread) waited
    /// on it — for ever, when a spawn's own `Drop` hung.
    ///
    /// ⚠ Keyed by `DeviceId` rather than by plugin: the same reverb twice on
    /// one track is two instances with two states, and a map keyed by plugin
    /// would silently make them one.
    hosted: hosting::SandboxMap,
    /// ⛔⛔ **THE AUDIO HALF OF EVERY LOADED PLUGIN — WHAT THE GRAPH RUNS.**
    ///
    /// ▶ **Separate from `hosted`, and the separation is the point.** That map
    /// is the CONTROL half: editors, parameters, state, shutdown, all on the UI
    /// thread. This one is what `Mixer::to_graph_hosting` reaches for, and it is
    /// an `Arc` because the audio-device thread rebuilds the plan on its own
    /// after a reopen and cannot borrow Tauri state to do it.
    ///
    /// ⚠ See `hosting::VoiceMap` for why the value is a cell rather than the
    /// voice itself.
    voices: Arc<hosting::VoiceMap>,
    /// ⛔ **Where each plugin's own window was left** — TASK-071.
    ///
    /// ⚠ **For the life of the session, not of the project**, and the
    /// difference is worth being exact about. The roadmap asks for "position
    /// remembered per project"; what is wired is the size the plugin reported
    /// and the placement it was given, clamped to the displays that are
    /// actually plugged in. Writing it into the `.wavelyne` file is the other
    /// half and it waits on a host-side container to position a child window
    /// in — see `wavelyne_host::editor`, which says the same thing.
    editors: Mutex<wavelyne_host::editor::EditorLayout>,
    /// ⛔⛔ **THE LIVE STATE OF A PLUGIN AN EDIT TOOK AWAY** — H1, review item
    /// 12. See `hosting::Parked`: Undo, Redo and a peer's removal ask a plugin
    /// for its state before letting it go, so the edit that brings it back
    /// brings its sound back.
    parked: hosting::Parked,
    /// ⛔⛔ **THE LAST STATE THE PROJECT STORED FOR EACH HOSTED DEVICE** —
    /// final review B, item 7. See `hosting::Remembered`: a device a peer's
    /// Undo brings back EMPTY gets this machine's state back, whether or not
    /// its plugin runs here.
    remembered: hosting::Remembered,
    /// ⛔⛔ **ONE RECONCILE AT A TIME** — H1, review item 13. See
    /// `hosting::reconcile_serially`. ⚠ Held across a whole reconcile, on the
    /// reconcile's own thread — never on the main thread, and never while the
    /// session, the map or the voices are held.
    reconciling: Mutex<()>,
    /// ⛔ **The watch that activates plugins again when the engine's rate
    /// moves** — H1, review item 16. Started once, by the first reconcile.
    rate_watch: std::sync::Once,
}

impl Plugins {
    /// The scan restored from what was written last time.
    ///
    /// ⚠ **`voices` is handed in rather than made here**, because the audio
    /// side made it first and both must be the same map — see `Self::voices`.
    fn restored(voices: Arc<hosting::VoiceMap>) -> Self {
        let paths = wavelyne_app::store::read_document(wavelyne_app::plugins::PATHS_FILE)
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        // ⚠ A corrupt cache is *discarded*, never repaired: it is a cache, and
        // the next scan rebuilds it. A corrupt folder list would be a user's
        // setting and is why the two are separate documents.
        let index = wavelyne_app::store::read_document(wavelyne_app::plugins::INDEX_FILE)
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            scan: Arc::new(wavelyne_app::plugins::PluginScan::restored(paths, index)),
            hosted: Mutex::new(std::collections::HashMap::new()),
            voices,
            editors: Mutex::new(wavelyne_host::editor::EditorLayout::default()),
            parked: hosting::Parked::new(),
            remembered: hosting::Remembered::new(),
            reconciling: Mutex::new(()),
            rate_watch: std::sync::Once::new(),
        }
    }

    /// Write the folders and the cache back to disk.
    ///
    /// ⚠ Both, on every change. They are small and `store::write_document` is
    /// atomic; a "write it at shutdown" scheme loses a scan to the one crash it
    /// was most likely to cause.
    fn persist(&self) {
        if let Ok(text) = serde_json::to_string(&self.scan.paths()) {
            let _ = wavelyne_app::store::write_document(wavelyne_app::plugins::PATHS_FILE, &text);
        }
        // ⛔ `scanned()`, not `index()`: the stock roster is a property of this
        // build and must never be cached — see `Scanner::scanned`.
        if let Ok(text) = serde_json::to_string(&self.scan.scanned()) {
            let _ = wavelyne_app::store::write_document(wavelyne_app::plugins::INDEX_FILE, &text);
        }
    }
}

/// ⛔ **A baked one-shot, by instrument id, with the rate it was baked at.**
///
/// ⚠ `Arc<[f32]>` so handing it to the preview voice is a pointer copy: the
/// audio thread must not be waiting on an allocation, and a clip is ~250 kB.
/// ⛔ `load_preview` takes the `Arc` itself for exactly this reason — it used
/// to take a slice and copy it into a fresh one, on every hit.
type OneShotCache = std::collections::HashMap<String, (Arc<[f32]>, f64)>;

/// What the seam holds on behalf of the audio engine.
///
/// ⛔ **The `Engine` is NOT here, and that is forced rather than chosen.**
/// `cpal::Stream` is not `Send`, so it cannot live in Tauri state — which
/// requires `Send + Sync + 'static`. It is owned by a thread of its own, which
/// is where it has to be anyway: TASK-035's hot-plug means stopping and
/// reopening the device without touching anything else, and that needs a thread
/// that owns the stream and can be told to restart.
///
/// ⚠ What crosses the seam is only what is genuinely shareable: two atomics
/// bundles and a status the audio thread never touches.
struct Audio {
    controls: Arc<Controls>,
    meters: Arc<Meters>,
    /// ⛔ **The masking radar's tap bank** — TASK-123, § F-16.
    ///
    /// ⚠ Beside `meters` because it is the same journey: the audio thread writes,
    /// a reader outside it looks. The difference is what crosses — a meter slot
    /// is a peak and an RMS, and a band-energy FFT needs the samples themselves.
    /// ⛔ Off until the producer opens the Radar, because it costs CPU.
    taps: Arc<wavelyne_audio::taps::Taps>,
    /// ⛔ **The radar's analysis state**, or `None` while it is switched off.
    ///
    /// ⚠ **`Option`, and built on the first press rather than at startup.** One
    /// analyser per watched slot is five vectors of 4,096 doubles; thirty-two of
    /// them is several megabytes held for the life of a process whose producer
    /// may never open the panel. § F-16 says the radar is off by default, and
    /// this is what "off" actually costs.
    masking: Arc<std::sync::Mutex<Option<MaskingRun>>>,
    /// ⛔ **The master's loudness measurement** — TASK-124, or `None` when the
    /// panel is closed. ⚠ It reads the SAME tap bank the radar does, at the
    /// master's own meter slot, which is § F-17's "one source, one reader".
    loudness: Arc<std::sync::Mutex<Option<LoudnessMeasure>>>,
    /// ⛔ **A copy of what the preview is playing**, for the waveform.
    ///
    /// ⚠ Held here rather than read back off the audio thread: the voice
    /// owns its buffer and the app must not reach into it while it is
    /// being mixed. A second copy is a megabyte and a half; a lock shared
    /// with the audio thread is a dropout.
    preview_held: Mutex<PreviewHeld>,
    /// ⛔ **The folders the producer chose in a native dialog.**
    ///
    /// ⚠ This is the record `preview_file` and `preview_browse` are checked
    /// against — see `wavelyne_app::preview::Roots`. Nothing outside one of these
    /// is reachable from the page.
    preview_roots: Mutex<wavelyne_app::preview::Roots>,
    /// ⛔⛔ **RENDERED AUDITIONS, KEPT.**
    ///
    /// ▶ Rendering one is not cheap and the cost is wildly uneven — measured in
    /// release, at 48 kHz: `Wavelyne Section Player` **8,886 ms**, `Wavelyne Instrument Rack` **5,238 ms**,
    /// `Wavelyne Modelled Synth` **1,006 ms**, while `Wavelyne Cymbals`, `Wavelyne Drums` and `Wavelyne FM Percussion` are 5–8 ms.
    /// A section of twelve players is twelve voices with their own detuning and
    /// timing, so it costs what twelve instruments cost.
    ///
    /// ⚠ **Without this, every click pays that again.** A producer comparing
    /// two instruments clicks back and forth, and the second hearing of a device
    /// must be instant or the comparison is not one.
    preview_cache: Mutex<OneShotCache>,
    /// ⛔⛔ **WHAT THE INDEXING PASS IS DOING RIGHT NOW** — TASK-092.
    ///
    /// ⛔⛔ **HELD HERE BECAUSE THE EVENT IT USED TO RIDE REACHED NOBODY.**
    /// `preview_index` published each file with `app.emit("preview://indexing")`,
    /// which needs `core:event:allow-listen` — a capability this product grants
    /// nowhere. ▶ So the bar could never have moved, on top of nothing ever
    /// starting a pass. Both were found on 2026-09-05.
    ///
    /// ⚠ **A poll, and that is the right answer HERE.** `invoke` is a queue and
    /// the meters take the snapshot to avoid it — but a progress line read at a
    /// glance is not a meter, and 250 ms of lateness in *"4 000 of 11 000"* is
    /// invisible. ▶ The snapshot carries what must be true *this frame*; this is
    /// not that, and it carries a **file name**, which a fixed-size header cannot.
    indexing: Mutex<wavelyne_explorer::index::Indexing>,
    /// ⛔ **TASK-035.** Set by *Resume*; the device thread takes it and reopens.
    reopen: Arc<AtomicBool>,
    /// Which channel is armed, and where it punches. ⚠ One, at Phase 2 — see
    /// `record_arm`.
    arm: Arc<Arm>,
    /// The ring the audio callback pushes captured samples into.
    ///
    /// ⚠ Allocated once and shared with every `Engine` the device thread opens,
    /// so a reopen does not lose a take in progress.
    take_ring: Arc<SampleRing>,
    /// The take being written, if one is.
    take: Mutex<Option<TakeSession>>,
    /// ⛔⛔ TASK-900: **the shape of the take being written** — its own samples
    /// folded into peaks by the take's writer thread as it writes them
    /// (`TakeSession::start_heard`), read by `record_shape`. ⚠ Emptied when a
    /// take opens and kept after it closes: the page draws it until the clip
    /// has landed, and asks for nothing after.
    take_shape: Arc<Mutex<wavelyne_explorer::peaks::Fold>>,
    /// ⛔⛔ **The track Record was pressed on** — R2, the M4 code review
    /// (398.2, 2026-11-02). ▶ Record is refused at the press on a locked
    /// track, so this one was unlocked then; its take lands on it at Stop past
    /// a lock that came mid-take (`Session::commit_take`). ⚠ Written at every
    /// press before the take opens, and taken by `stop_take`.
    take_track: Mutex<Option<wavelyne_project::TrackId>>,
    /// What the last finished take was. ⚠ So the UI can name the file.
    ///
    /// ⚠ `Arc`, because the thread that closes the file writes into it — see
    /// `record_stop`, which must not join on the UI thread.
    last_take: Arc<Mutex<wavelyne_app::RecordStatus>>,
    /// Is a take still being closed? ⚠ The window between *Stop* and the file
    /// being on disk, which on a stalled disk is not instant.
    finishing: Arc<AtomicBool>,
    /// ⛔ **The file is still being closed and the writer joined.**
    ///
    /// ⛔ **Narrower than `finishing`, and the difference is a defect this
    /// caused.** `finishing` covers the whole worker: close the file, scan it,
    /// place the clip, reproject. Scanning reads every byte and hashes it, so on
    /// a long take that is *seconds* — and `start_take` refused a new take for
    /// all of it, so pressing Record again straight after Stop recorded
    /// **nothing**. Owner's report, 2026-08-27.
    ///
    /// ⚠ Only the close genuinely conflicts: it is still draining the ring
    /// that a new take would `clear()`. Once the writer is joined, placing the
    /// old clip and recording a new take share nothing at all.
    closing: Arc<AtomicBool>,
    /// ⛔ Which strip is armed, if any.
    ///
    /// ⚠ **Held here rather than on the channel** because the engine's `Arm` is
    /// one tap, so "armed" is a property of the session, not of a strip. The
    /// strip's `armed` flag is this answer projected onto it.
    ///
    /// ⛔ **An atomic, not a `Mutex`** — TASK-034. A hardware MIDI port reads it
    /// on `midir`'s thread for every key, and the on-screen keyboard reads the
    /// same one, so the two doors cannot disagree about which track is played.
    ///
    /// ⛔⛔ **By ID, with the lane each channel is drained from beside it** — H2
    /// item 1. It held `ChannelId.0` and the engine drains by POSITION, so
    /// after a track removal or a project open both keyboards and the piano
    /// roll's audition played the wrong track or nothing. `sync_arm` re-reads
    /// the lanes from the mixer after every rebuild; see `live::Target`.
    armed_channel: Arc<wavelyne_audio::live::Target>,
    /// ⛔⛔ **THE NOTE THE PIANO ROLL IS AUDITIONING RIGHT NOW** — B5-7.
    ///
    /// ▶ **Remembered because deriving it twice can fail the second time.**
    /// `editor_note_off` used to re-derive the channel from the clip — and if
    /// the clip or its track had gone between press and release (an undo, a
    /// peer, a second window), it derived `None`, sent nothing, and the voice
    /// **sounded until the process was restarted**. `note_all_off` could not
    /// rescue it either: that reaches only the ARMED channel, and an audition
    /// plays on the clip's own.
    ///
    /// ⚠ The re-derivation's stated justification was wrong as well —
    /// `Projection` is *"stable across rebuilds"*, so reordering tracks does not
    /// move a channel. Re-deriving bought nothing and cost the deletion case.
    ///
    /// ⚠ The `u32` is the channel's ID (`ChannelId.0`), never its lane: the
    /// lane is resolved at the push (`midiin::audition`), because a removal
    /// between press and release moves it. H2 item 1.
    auditioning: Mutex<Option<(u32, u8)>>,
    /// ⛔ Which take this is, within this run. **Monotonic — unlike a clock.**
    ///
    /// ⚠ The take name needs something that cannot repeat and cannot go
    /// backwards. A wall clock does both. See `record_start`.
    take_seq: AtomicU64,
    /// ⚠ So *Resume* wakes the thread rather than waiting for its next poll.
    device_thread: Mutex<Option<std::thread::Thread>>,
    /// ⛔ **The mixer, and the seam owns it.** A `Mutex` is correct here and
    /// only here: the UI thread reads and edits it, and the audio thread never
    /// touches it — what reaches the callback is a `RenderPlan` built from it
    /// and handed over by `schedule`, which is the whole point of that module.
    ///
    /// ⚠ `Arc`, because the device thread reads it too: every reopen rebuilds
    /// the plan from whatever the mixer currently says, which is what makes
    /// *Resume* pick up where the session left off rather than at unity.
    mixer: Arc<Mutex<Mixer>>,
    /// Publishes rebuilt plans. ⚠ On the UI thread, never the audio one.
    ///
    /// ⛔ **`Option`, and replaced on every reopen.** A `schedule` channel is
    /// bound to one `AudioSide`, and reopening the device makes a new one — so
    /// the scheduler the seam publishes into has to be swapped with it, or every
    /// fader move after a reconnect would post plans into a channel nothing
    /// reads. `None` is the window while the device is closed.
    scheduler: Arc<Mutex<Option<schedule::Scheduler<wavelyne_audio::graph::RenderPlan>>>>,
    /// ⛔ **The project's tempo map and metre map, on their way to the
    /// transport.**
    ///
    /// ⛔ **Nothing carried these across until Phase 5, and the gap was
    /// invisible.** The transport has `set_tempo` and `set_signatures`, both
    /// marked *off the audio thread*, and not one caller anywhere ever called
    /// either — so the engine ran at its default 120 BPM in 4/4 whatever the
    /// project said. The arrangement's tempo field changed a number that
    /// reached nothing. See `wavelyne_app::timing`.
    ///
    /// ⚠ Its own channel rather than a field on the render plan: the plan is
    /// the graph, and a transport that could only learn the tempo when the
    /// *mixer* changed would be a coupling nobody could predict.
    timing: Arc<Mutex<Option<schedule::Scheduler<wavelyne_audio::transport::Timing>>>>,
    /// ⛔ **The clip streams the graph's player nodes drain** — TASK-053A.
    ///
    /// ⛔ **Shared, and it outlives the render plan.** A fader move rebuilds
    /// the plan; throwing the read-ahead away with it would make every gesture
    /// in the mixer a dropout. ⚠ Rebuilt only when the number of audio tracks
    /// changes, for the same reason.
    players: Arc<Mutex<Arc<wavelyne_audio::player::PlayerBank>>>,
    /// ⛔ **The note streams the arrangement's MIDI clips fill** — TASK-053A's
    /// other half. ⚠ Beside the players and grown the same way, because a track
    /// has one of each.
    notes: Arc<Mutex<Arc<wavelyne_audio::notes::NoteBank>>>,
    /// ⛔⛔ **WHAT IS AHEAD OF THE PLAYHEAD, PER TRACK** — the other half of
    /// Phase 7's structural advantage.
    ///
    /// ▶ `wavelyne_dsp::device::Lookahead` existed from the start of the phase and
    /// **nothing ever filled one in**, so `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay`
    /// read all-`None` every block. ⚠ Beside the players and the notes because
    /// it is the same kind of thing: rebuilt when the project changes, shared
    /// with a plan the audio thread may still be rendering, never shrunk under
    /// one.
    arrangement: Arc<Mutex<Arc<wavelyne_audio::arrangement::ArrangementIndex>>>,
    /// ⛔⛔ **NOTES PLAYED BY HAND** — the virtual keyboard and every MIDI port.
    ///
    /// ▶ **Wavelyne could not sound a note before this.** `wavelyne_audio::midi` was
    /// built, tested and referenced by no crate outside `wavelyne-audio`, so
    /// nothing ever opened a port; `NoteBank` is filled only by the playback
    /// worker, from clips. ⚠ Eighth instance of a mechanism correct with nothing
    /// calling it.
    ///
    /// ⛔ **One queue for both doors.** A key on screen and a key on a
    /// controller are the same event arriving differently; two paths would be
    /// two answers to what velocity means and two all-notes-off rules. See
    /// `wavelyne_audio::live`.
    live: Arc<wavelyne_audio::live::LiveNotes>,
    /// ⛔ **The on-screen keyboard's door** — the same `Keys` a MIDI port plays
    /// through, so a release goes to the track the note was played on. See
    /// `wavelyne_app::midiin`.
    keys: wavelyne_app::midiin::Keys,
    /// ⛔⛔ **THE HARDWARE MIDI INPUT** — TASK-034: the chosen port, opened,
    /// watched for hot-plug, remembered in `midi.json`.
    midi_in: Arc<wavelyne_app::midiin::MidiIn>,
    /// ⛔ **Which output the producer chose** — TASK-097B. `None` is "whatever
    /// the system would pick", which is what a fresh install has.
    chosen_device: Arc<Mutex<Option<String>>>,
    /// ⛔⛔ **WHAT THE ARMED TRACK HEARD, ON ITS WAY TO A CLIP** — TASK-089.
    ///
    /// ⚠ **Held here rather than inside the take**, because the plan holds an
    /// `Arc` of it and a plan outlives any one take: a fader moved mid-take
    /// rebuilds the plan, and a capture that lived in the take would be
    /// disconnected the moment it did.
    note_capture: Arc<wavelyne_audio::capture::NoteCapture>,
    /// ⛔⛔ **THE THREADS THE TRACKS RENDER ON** — TASK-384A. Every plan
    /// `publish_plan` publishes gets it; one pool for the life of the app.
    render_pool: Arc<wavelyne_audio::pool::RenderPool>,
    /// ⛔⛔ **THE AUDIO ↔ MIDI SLIDER, AS THE LIVE PLAN HEARS IT** —
    /// TASK-393B. Written from the project on every reproject; read by the
    /// audio thread once a block, so a drag is heard with no rebuild.
    balance: Arc<wavelyne_audio::balance::Balance>,
    /// ⛔⛔ **THE HEADPHONE CORRECTION, AS THE LIVE PLAN HEARS IT** — TASK-868.
    /// The machine's setting, and what `publish_plan` builds every live plan's
    /// correction from; an export never asks it for one.
    headphones: Arc<headphones::Headphones>,
    /// ⛔⛔ **THE LOADED PLUGINS' AUDIO HALVES.**
    ///
    /// ▶ **Here as well as in `Plugins` because both threads build plans.** The
    /// audio-device thread republishes on its own after a reopen and cannot
    /// borrow Tauri state to do it; a plan it built without these would drop
    /// every hosted plugin out of the mix the first time an interface was
    /// unplugged and put back. ⚠ Both fields are clones of one `Arc` — see
    /// `Plugins::voices`.
    voices: Arc<hosting::VoiceMap>,
    /// ⛔ **The worker that fills them**, off the audio thread.
    ///
    /// ⚠ It plans under the project's lock and reads files without it — see
    /// `wavelyne_app::playback`. A worker holding `with_session` across a disk read
    /// would stall every command a producer pressed for as long as the disk took.
    playback: Arc<Mutex<wavelyne_app::playback::Playback>>,
    /// ⛔⛔ **THE PATTERN / SONG SWITCH, AND THE COPY PATTERN MODE PLAYS** —
    /// TASK-387C (FL Studio's PAT/SONG).
    ///
    /// ⚠ Here, for the life of the app, and never in the project: *"the switch
    /// remembered for the session"*, and *"pattern mode is a way of listening,
    /// not an edit"*. ⛔ **Lock order: after the session, the mixer and the
    /// projection; before `playback`** — `reproject_with` takes them in that
    /// order and the playback worker takes the session, this, then `playback`.
    /// See `wavelyne_app::patternplay`.
    listening: Arc<Mutex<wavelyne_app::patternplay::Listening>>,
    /// The last timing published, so a device that reopens gets it too.
    ///
    /// ⚠ Held beside the mixer and for the same reason: the device thread
    /// rebuilds everything the engine needs on every reopen, and it has no
    /// access to the project.
    last_timing: Arc<Mutex<wavelyne_audio::transport::Timing>>,
    /// ⚠ A `Mutex`, and it is fine here: only the UI thread and the engine
    /// thread's setup touch it. ⛔ The audio callback never does — that is the
    /// whole reason `Controls` is atomics instead.
    health: Arc<Mutex<Health>>,
    /// ⛔ **Which mixer channel draws which project track** — TASK-045B.
    ///
    /// ⚠ **Held beside the mixer rather than inside it**, because it belongs to
    /// neither half: `wavelyne_audio` knows nothing about a `TrackId` and
    /// `wavelyne_project` knows nothing about a `ChannelId`. It is the seam, which
    /// is exactly what this struct is.
    ///
    /// ⚠ It must outlive every rebuild — a channel's id decides its meter slot,
    /// so re-minting them on every commit would make every meter in the rack
    /// jump on every fader move. See `wavelyne_app::mixer::Projection`.
    projection: Arc<Mutex<wavelyne_app::mixer::Projection>>,
    /// ⛔ **The drawn shape of every audio source that has been asked for.**
    ///
    /// ⚠ **Held rather than recomputed**, because a scan reads a whole file:
    /// three minutes of stereo at 48 kHz is 17 million frames, and the
    /// arrangement asks for it every time a clip comes back on screen. ⛔ Keyed
    /// by source, not by clip and not by zoom — thirty-two placements of one
    /// take share one entry, and a cache keyed by zoom is a cache that is thrown
    /// away on every scroll wheel notch.
    peaks: Arc<Mutex<wavelyne_explorer::index::PeakCache>>,
}

/// ⛔⛔ **THE PLAYBACK WORKER'S BELL** — TASK-679D. It slept twenty
/// milliseconds whatever it found, and took the project's lock on every pass:
/// fifty a second with the transport stopped and every stream full. ⚠ Now it
/// sleeps while there is nothing to do (`wavelyne_app::pacing::Pacer`) and
/// every request to the transport ([`ask_transport`]) and every change to what
/// the engine plays ([`reproject_with`]) rings it.
static PLAYBACK_WAKE: wavelyne_app::pacing::Waker = wavelyne_app::pacing::Waker::new();

/// ⛔ **Wakes the playback worker**: the transport or the project moved, and
/// the streams follow now rather than at the worker's next look.
fn wake_playback() {
    PLAYBACK_WAKE.wake();
}

/// ⛔⛔ **EVERY REQUEST TO THE TRANSPORT, AND THE PLAYBACK WORKER WOKEN FOR IT**
/// — TASK-679D. ⚠ The one caller of `Controls::play`, `stop`, `record` and
/// `locate` in this crate (`tests/the_workers_sleep_until_rung.rs`): a request
/// that did not ring would leave a sleeping worker a quarter of a second late
/// to top the streams up behind the playhead.
pub(crate) fn ask_transport(audio: &Audio, request: impl FnOnce(&Controls)) {
    request(&audio.controls);
    wake_playback();
}

/// ⛔ **The master's running loudness**, and which slot it is reading.
struct LoudnessMeasure {
    run: wavelyne_app::loudness::LoudnessRun,
    slot: usize,
}

/// ⛔⛔ **THE TAP BANK IS SHARED, SO IT IS ON WHEN *EITHER* PANEL WANTS IT.**
///
/// ⚠ Two features read the same rings. A `set_enabled(false)` from whichever one
/// closed last would silently stop feeding the other — the panel would stay open,
/// drawing numbers that never moved again, which is the worst kind of wrong. This
/// asks both and is the only place the switch is thrown.
fn refresh_taps(audio: &Audio) {
    let wanted = audio.masking.lock().is_ok_and(|guard| guard.is_some())
        || audio.loudness.lock().is_ok_and(|guard| guard.is_some());
    audio.taps.set_enabled(wanted);
}

/// ⛔ **The radar's running analysis** — the worker and the smoothed scores.
///
/// ⚠ Held together because they must advance together: a worker stepped without
/// its radar produces spectra nobody scores, and a radar advanced without its
/// worker smooths yesterday's numbers towards themselves.
///
/// ⛔ **It does NOT hold a copy of the matrix.** It used to: the thread built a
/// `MaskingView` every tick and the command handed back the copy. That is a
/// second home for a fact — ten views a second built for a panel that reads
/// five — and this project has a recorded defect for every one of those it has
/// shipped. [`wavelyne_app::masking::MaskingWorker::view`] is a pure function of
/// the worker and the radar, so the command computes it when somebody asks.
struct MaskingRun {
    worker: wavelyne_app::masking::MaskingWorker,
    radar: wavelyne_dsp::analysis::masking::Radar,
}

/// ⚠ Ten times a second. Far inside the tap ring's ~171 ms of history, so the
/// worker never falls behind, and slow enough that the transforms cost little.
const MASKING_TICK_MS: u64 = 100;

/// ⛔ **Turns the radar on or off** — § F-16's "off by default, because it costs
/// CPU".
///
/// ▶ Switching on builds the analysers and flips the tap bank, so the audio
/// thread starts capturing. Switching off drops them, so the memory goes back and
/// the audio thread returns to one atomic load per block.
///
/// ⚠ The sample rate is the device's, re-read here: a reopen at a different rate
/// would otherwise leave every band edge in the wrong place.
#[tauri::command]
fn masking_enable(on: bool, audio: tauri::State<'_, Audio>) -> Result<MaskingView, String> {
    let mut guard = audio
        .masking
        .lock()
        .map_err(|_| "the radar is wedged".to_owned())?;
    if on {
        if guard.is_none() {
            let slots = audio.taps.slots();
            // ⚠ The rate the STREAM actually opened at, not a nominal one: a
            // reopen after an unplug can come back at a different rate, and a
            // band table built against the wrong one puts every edge in the
            // wrong place. `session_rate` falls back to 48 kHz when no stream is
            // up, which is the same default the mixer takes.
            let rate = f64::from(session_rate(&audio));
            *guard = Some(MaskingRun {
                worker: wavelyne_app::masking::MaskingWorker::new(slots, rate),
                radar: wavelyne_dsp::analysis::masking::Radar::new(slots),
            });
        }
    } else {
        *guard = None;
    }
    // ⛔ The tap is thrown AFTER the worker exists or is dropped, and it asks the
    // other panel too — see `refresh_taps`.
    drop(guard);
    refresh_taps(&audio);
    // ⛔ TASK-679D: and the analysis thread, parked while the radar was off.
    if on {
        MASKING_WAKE.wake();
    }
    // ⚠ One reader, so switching on and polling cannot ever disagree about what
    // the radar is doing.
    masking_state(audio)
}

/// ⛔ **The matrix, from the scores the analysis thread has smoothed.**
///
/// ⚠ **Reading this cannot make the transforms run.** The FFTs happen on the
/// analysis thread and nowhere else; this reduces scores that thread has
/// already produced into cells, which is arithmetic over a matrix already in
/// memory. A panel that polled ten times faster would get the same numbers ten
/// times, never ten times the CPU.
#[tauri::command]
fn masking_state(audio: tauri::State<'_, Audio>) -> Result<MaskingView, String> {
    let guard = audio
        .masking
        .lock()
        .map_err(|_| "the radar is wedged".to_owned())?;
    Ok(guard.as_ref().map_or_else(MaskingView::off, |run| {
        run.worker.view(&audio.taps, &run.radar)
    }))
}

/// ⛔ TASK-679D: the masking radar's thread's bell — rung by `masking_enable`.
static MASKING_WAKE: wavelyne_app::pacing::Waker = wavelyne_app::pacing::Waker::new();

/// ⛔⛔ **THE ANALYSIS THREAD — NEVER THE AUDIO THREAD.** § F-16.
///
/// ▶ When the radar is on it pulls one window per watched slot, transforms it,
/// and advances the smoothed scores by the WALL-CLOCK time that actually
/// passed — not by a frame count, so the ~1 s smoothing means the same thing on
/// a busy machine.
///
/// ⛔ TASK-679D: **parked while the radar is off** — it woke ten times a second
/// for the life of the application, for a panel most sessions never open — and
/// `masking_enable` rings it ([`MASKING_WAKE`]).
fn start_masking(app: tauri::AppHandle) {
    use tauri::Manager;
    let _ = std::thread::Builder::new()
        .name("wavelyne-masking".to_owned())
        .spawn(move || {
            wavelyne_app::pacing::tick_while_on(
                &MASKING_WAKE,
                std::time::Duration::from_millis(MASKING_TICK_MS),
                |since| {
                    let audio = app.state::<Audio>();
                    // ⚠ A wedged lock keeps ticking, as it did: never parked
                    // for ever on a failure nobody rings for.
                    let Ok(mut guard) = audio.masking.lock() else {
                        return Some(true);
                    };
                    let Some(run) = guard.as_mut() else {
                        return Some(false);
                    };
                    run.worker
                        .step(&audio.taps, &mut run.radar, since.as_secs_f64());
                    Some(true)
                },
            );
        });
}

/// ⛔ **Turns the master loudness measurement on or off** — TASK-124.
///
/// ⚠ `slot` is the master strip's own meter slot, which the mixer already knows:
/// the panel passes what it is drawing rather than the backend guessing which
/// channel is the master. ⛔ Getting that wrong would meter a track and label it
/// the master, which is exactly the kind of confident-and-wrong number § F-17
/// exists to prevent.
#[tauri::command]
fn loudness_enable(
    on: bool,
    slot: u32,
    audio: tauri::State<'_, Audio>,
) -> Result<wavelyne_app::loudness::LoudnessView, String> {
    {
        let mut guard = audio
            .loudness
            .lock()
            .map_err(|_| "the loudness meter is wedged".to_owned())?;
        if on {
            let rate = f64::from(session_rate(&audio));
            let mut run =
                wavelyne_app::loudness::LoudnessRun::new(rate, wavelyne_app::masking::WINDOW)?;
            // ⛔⛔ **THE MEASUREMENT BEGINS HERE, NOT AT THE FIRST TICK.** The tap
            // bank outlives any one meter and its counter never resets, so a
            // meter opened after the Radar had been running found a ring
            // millions of samples in and reported all of it as audio it had
            // missed — `complete: false` for the whole session on a meter that
            // had missed nothing.
            run.start(&audio.taps, slot as usize);
            *guard = Some(LoudnessMeasure {
                run,
                slot: slot as usize,
            });
        } else {
            *guard = None;
        }
    }
    refresh_taps(&audio);
    // ⛔ TASK-679D: and the meter's thread, parked while it was off.
    if on {
        LOUDNESS_WAKE.wake();
    }
    loudness_state(audio)
}

/// ⛔ **The master's figures, from the state the meter thread has folded.**
///
/// ⚠ Built here rather than kept as a copy on [`LoudnessMeasure`]: the panel
/// polls every 250 ms and the thread ticks every 100, so a cached view was the
/// platform table deep-cloned ten times a second to be read four — and a second
/// home for a fact, which is the shape this project keeps finding defects in.
#[tauri::command]
fn loudness_state(
    audio: tauri::State<'_, Audio>,
) -> Result<wavelyne_app::loudness::LoudnessView, String> {
    let guard = audio
        .loudness
        .lock()
        .map_err(|_| "the loudness meter is wedged".to_owned())?;
    Ok(guard
        .as_ref()
        .map_or_else(wavelyne_app::loudness::LoudnessView::off, |measure| {
            measure.run.view(true)
        }))
}

/// ⛔ TASK-679D: the loudness meter's thread's bell — rung by `loudness_enable`.
static LOUDNESS_WAKE: wavelyne_app::pacing::Waker = wavelyne_app::pacing::Waker::new();

/// ⛔ **The master's loudness, on its own thread.**
///
/// ⚠ Separate from the radar's because the two are switched independently: a
/// producer watching LUFS should not have to pay for a masking matrix, and the
/// radar's tick is chosen for transforms rather than for a meter.
///
/// ⛔ TASK-679D: **parked while the meter is off**, as the radar's is, and
/// `loudness_enable` rings it ([`LOUDNESS_WAKE`]).
fn start_loudness(app: tauri::AppHandle) {
    use tauri::Manager;
    let _ = std::thread::Builder::new()
        .name("wavelyne-loudness".to_owned())
        .spawn(move || {
            wavelyne_app::pacing::tick_while_on(
                &LOUDNESS_WAKE,
                std::time::Duration::from_millis(MASKING_TICK_MS),
                |_| {
                    let audio = app.state::<Audio>();
                    let Ok(mut guard) = audio.loudness.lock() else {
                        return Some(true);
                    };
                    let Some(measure) = guard.as_mut() else {
                        return Some(false);
                    };
                    measure.run.step(&audio.taps, measure.slot);
                    Some(true)
                },
            );
        });
}

/// ⛔ The sample worker's inbox — see [`start_sample_worker`].
static SAMPLES_WANTED: std::sync::OnceLock<
    std::sync::mpsc::Sender<Vec<wavelyne_app::samples::Wanted>>,
> = std::sync::OnceLock::new();

/// ⛔ **Hand the files a plan found cold to the sample worker** — never
/// decoded here: the caller has just given back the session's lock and may be
/// on the window's thread (R4-1).
fn warm_soon(cold: Vec<wavelyne_app::samples::Wanted>) {
    if cold.is_empty() {
        return;
    }
    // ⛔ F2-4: a worker gone is said, never a request dropped in silence —
    // once, so a project full of cold files does not fill the console.
    static SAID: AtomicBool = AtomicBool::new(false);
    let sent = SAMPLES_WANTED
        .get()
        .is_some_and(|inbox| inbox.send(cold).is_ok());
    if !sent && !SAID.swap(true, Ordering::Relaxed) {
        eprintln!("⛔ the sample worker is not running; a sampler's cold files will stay silent");
    }
}

/// ⛔⛔ **THE SAMPLE WORKER — A SAMPLER'S FILES DECODED WITH NO LOCK HELD**
/// (R4-1, M3's closeout, 2026-10-31).
///
/// ▶ The projection decoded a cold file where it stood, under the session's,
/// the mixer's and the projection's locks: a project opened with long WAVs on
/// its samplers — or a file brought back by undo, or by a peer's snapshot —
/// held every command for seconds. Now `reproject_with` names what is cold
/// ([`warm_soon`]) and this thread decodes it, off every lock and off the audio
/// thread, then plans once more so the samplers hear their files. ⚠ It plans
/// again only when something it was asked for is decoded now — by it, or by
/// an export's or a drag's own warm in the meantime (`mixer::hear_every_file`,
/// R4-1's second round) — so a file still missing costs a look, never a loop;
/// and the newest batch is the whole truth (`SampleCache::work`, F2-4: each
/// source once, a failure looked at again only after a while, a plan as it
/// goes, a panic survived).
///
/// ⛔ An offline render never waits on this thread: it warms on its own
/// before its first block, or a sampler the worker had not reached yet was
/// written into the file as silence.
fn start_sample_worker(app: tauri::AppHandle) {
    use tauri::Manager;
    let (inbox, asked) = std::sync::mpsc::channel::<Vec<wavelyne_app::samples::Wanted>>();
    if SAMPLES_WANTED.set(inbox).is_err() {
        return;
    }
    let started = std::thread::Builder::new()
        .name("wavelyne-samples".to_owned())
        .spawn(move || {
            wavelyne_app::samples::shared().work(&asked, || {
                let _ = reproject(&app.state::<Audio>(), &app.state::<Project>());
            });
        });
    if let Err(error) = started {
        eprintln!("⛔ the sample worker did not start: {error}");
    }
}

/// ⛔ **Keeps every track's playback stream full** — TASK-053A.
///
/// ⛔ **The stage that made an arrangement audible.** Before it, the render
/// plan was built from mixer channels alone: nothing read a clip into the audio
/// graph, so a clip a producer had recorded, placed, drawn, saved and undone was
/// **silent by construction**.
///
/// ⛔ **It plans under the project's lock and reads files without it.** Every
/// command a producer presses goes through `with_session`; a worker holding that
/// across a disk read would freeze the window for as long as the disk took, and
/// Wavelyne draws its own titlebar — there is no OS chrome to fall back on. See
/// `wavelyne_app::playback::Playback::plan`.
///
/// ⛔⛔ TASK-679D: **it sleeps while there is nothing to do** — the transport
/// stopped, every stream full, nothing moved — and a request to the transport
/// or a change to what plays rings it ([`PLAYBACK_WAKE`]). It ticks at
/// `pacing::TICK` while the transport rolls, while a pass had work and for a
/// moment after every ring. See `wavelyne_app::pacing::Pacer`.
fn start_playback(app: tauri::AppHandle) {
    let _ = std::thread::Builder::new()
        .name("wavelyne-playback".to_owned())
        .spawn(move || {
            PLAYBACK_WAKE.adopt();
            let mut pacer = wavelyne_app::pacing::Pacer::new();
            let mut wait = wavelyne_app::pacing::TICK;
            loop {
                if PLAYBACK_WAKE.sleep(Some(wait)) {
                    pacer.woken();
                }
                wait = playback_pass(&app, &mut pacer);
            }
        });
}

/// ⛔ **What one pass reads before it plans** — the transport's one reading,
/// the bank and the rate: anything that can move without a ring.
type PlaybackSeen = (wavelyne_audio::engine::Observed, usize, u32);

/// ⛔ **One pass of the playback worker**; answers how long it may sleep.
fn playback_pass(
    app: &tauri::AppHandle,
    pacer: &mut wavelyne_app::pacing::Pacer<PlaybackSeen>,
) -> std::time::Duration {
    use tauri::Manager;
    use wavelyne_app::pacing::{IDLE, TICK};
    let audio = app.state::<Audio>();
    let project = app.state::<Project>();

    let Ok(bank) = audio.players.lock().map(|bank| Arc::clone(&bank)) else {
        return TICK;
    };
    // ⚠ No stream at all: nothing to plan until a track comes, and a
    // track comes through `reproject_with`, which rings.
    if bank.is_empty() {
        return IDLE;
    }

    // ⚠ Where the engine says the playhead ACTUALLY is, in frames.
    // Subticks through the project's own tempo map, so a session at 174
    // BPM reads its clips from where they really are.
    //
    // ⛔⛔ **AND EVERY RING'S CLOCK AT THAT SAME MOMENT, PLUS THE JUMPS
    // AND THE LOOP** — CRAPP8, CRPA11. Read through `observe`, which
    // retries until no audio block ran in between: a seek stamped with
    // a clock from a different block than the playhead lands a block
    // early or late. The worker used to learn of a locate only by the
    // playhead drifting half a second, and of a loop not at all.
    let (seen, clocks) = audio.controls.observe(|| bank.clocks());
    let position = seen.position;
    // ⚠ The device's rate, re-read each pass: a reopen after an
    // unplug can come back at a different one.

    // ⛔ **The lock is held for the planning and given back before a
    // single byte is read.** See the note on this function.
    //
    // ⛔ **THE PROJECT FIRST, THEN PLAYBACK — and that order is the whole
    // of it.** `reproject` takes the project's lock and then `playback`;
    // this took them the other way round, which is an ABBA deadlock. Any
    // mixer or arrangement command overlapping one of these twenty-
    // millisecond ticks would have wedged the IPC thread for ever — and
    // Wavelyne draws its own titlebar, so there is no OS chrome left to
    // close the window with. Found by the Phase Gate review.
    //
    // ⚠ A plain `let` and a `match`, not a `let ... else` over a block:
    // a `let-else` extends the block's temporaries — the `MutexGuard`
    // among them — to the end of the enclosing statement, which holds
    // the project's lock across the read this whole shape exists to
    // avoid.
    // ⚠ **Where the playhead is AND what to play, under one acquisition
    // of each lock.** This used to take the project's lock to convert the
    // position and again to plan, and `playback` three separate times —
    // fifty times a second, on a worker whose whole design note is about
    // not contending with the IPC thread. The conversion needs the same
    // `session` the planning does.
    let rate = session_rate(&audio);
    let planned = with_session(&project, |session| {
        // ⛔⛔ **WHAT PLAY PLAYS** — TASK-387C. The song, or in pattern
        // mode the copy that holds the open pattern at bar 1 and loops
        // it (`patternplay::Listening::heard`): the same worker, the
        // same rings, the tracks' own instruments and chains. ⚠ Taken
        // before `playback`, the order `reproject_with` takes them in.
        let listening = audio.listening.lock();
        let heard = match &listening {
            Ok(listening) => listening.heard(session.project()),
            Err(_) => session.project(),
        };
        plan_pass(&audio, heard, &bank, position, &seen, clocks, rate)
    });
    let Ok(Some(wanted)) = planned else {
        return TICK;
    };

    // ⚠ The semicolon is load-bearing: as the block's tail expression
    // this match's temporaries would outlive the locals above it, and
    // the guard borrows `audio`.
    match audio.playback.lock() {
        Ok(mut playback) => playback.render(&wanted, &bank),
        Err(_) => return TICK,
    };

    automate_pass(&audio, &project);

    // ⛔ TASK-437S: the launcher's follow actions and its recorded take.
    let launching = launcher_pass(&audio, &project);

    // ⛔⛔ **A CARRIED DEVICE WHOSE NEW CONTROLS MOVED ITS LATENCY** —
    // ST1. The plan was compensated with the latency it had before the
    // swap applied them; the audio thread reads the new figure back,
    // and this is the one more plan that puts it into the compensation.
    // ⚠ Also a carry that could not be completed, which the next plan
    // builds fresh. See `wavelyne_audio::rack`.
    //
    // ⛔ **IT4 — and a HOSTED plugin whose delay moved on its own** (a
    // VST 3 `restartComponent(kLatencyChanged)`). ⚠ After the scheduler's
    // lock is let go — `is_ok_and` consumes the guard — and without the
    // cell's lock the audio thread `try_lock`s. See
    // `hosting::latency_moved`.
    let moved = audio.scheduler.lock().is_ok_and(|slot| {
        slot.as_ref()
            .is_some_and(schedule::Scheduler::latency_moved)
    }) || hosting::latency_moved(&audio.voices);
    if moved {
        republish(&audio);
    }

    // ⛔ TASK-679D: how long it may sleep — see `pacing::Pacer`.
    let worked = !wanted.is_empty() || launching || moved;
    pacer.after(
        (seen, Arc::as_ptr(&bank).addr(), rate),
        seen.rolling,
        worked,
    )
}

/// ⛔ **One pass of the playback worker's planning, under the project's lock**
/// — what [`start_playback`] does each tick, over `project`: the song, or the
/// copy pattern mode plays (TASK-387C).
fn plan_pass(
    audio: &Audio,
    project: &wavelyne_project::Project,
    bank: &wavelyne_audio::player::PlayerBank,
    position: u64,
    seen: &wavelyne_audio::engine::Observed,
    clocks: Vec<u64>,
    rate: u32,
) -> Option<Vec<wavelyne_app::playback::Wanted>> {
    match audio.playback.lock() {
        Ok(mut playback) => {
            // ⚠ The device's rate, re-read each pass: a reopen after an
            // unplug can come back at a different one.
            playback.set_sample_rate(rate);
            // ⚠ The one conversion from the playhead's subticks to a timeline
            // frame, sub-tick fraction included — see
            // `playback::frame_of_subtick`.
            let frame = wavelyne_app::playback::frame_of_subtick(project, position, rate);
            let notes = audio.notes.lock().ok().map(|bank| Arc::clone(&bank));
            // ⛔⛔ **WHAT THE TRANSPORT DID SINCE THE LAST PASS, FIRST.** A jump
            // seeks every stream, audio and notes, stamped with the clocks read
            // beside the playhead; a new loop re-reads whatever was buffered
            // past its end. See `Playback::follow`.
            playback.follow(
                project,
                bank,
                notes.as_deref(),
                &wavelyne_app::playback::Playhead {
                    frame,
                    subtick: position,
                    jumps: seen.jumps,
                    looping: seen.looping,
                    // ⛔ R1 (review item 1): the pass the notes are stamped
                    // with — see `Playhead::laps`.
                    laps: seen.laps,
                    clocks,
                },
            );
            // ⛔ **The notes for this window, pushed under the same lock** —
            // TASK-053A's other half. ⚠ A beat ahead, like the automation and
            // for the same reason: a pass that runs late must still find events
            // the callback has not reached.
            if let Some(notes) = notes.as_deref() {
                let ahead = position.saturating_add(
                    u64::from(project.ppq()) * wavelyne_audio::transport::SUBTICKS_PER_TICK,
                );
                playback.plan_notes(project, notes, position, ahead);
            }
            Some(playback.plan(project, bank, frame))
        }
        Err(_) => None,
    }
}

/// ⛔ **AUTOMATION, for the span this pass covers** — TASK-058.
///
/// ⛔ **In the playback worker rather than in a command handler**, because a
/// curve is read while the transport ROLLS: there is no gesture to hang it on.
/// The worker already knows the playhead, so this costs one extra pass over the
/// tracks per tick.
///
/// ⚠ **One beat ahead.** A span that ended exactly where the next pass began
/// would leave the audio thread reading a curve that had run out whenever a pass
/// ran late — which at twenty milliseconds it sometimes will. The overlap is
/// thrown away by the next publish.
///
/// ⚠ **Only while rolling.** A stopped transport has nothing to sweep, and
/// republishing the plan fifty times a second over a session nobody is playing
/// is work for nothing.
///
/// ⛔⛔ **AND ONLY WHEN A CURVE CHANGED** — ST1 / SP24. ▶ This built and
/// published a whole plan every pass whether or not one track had a lane, and
/// every build reset every stock device in the session: fifty resets a second of
/// every reverb tail and held voice for as long as the transport rolled.
/// `automate` now says whether anything moved, and the plan is built AFTER the
/// project's lock is given back — through `republish`, which carries the running
/// devices over and is the one door to the audio thread.
///
/// ⛔ **Swept over what Play plays** — TASK-387C: in pattern mode that is the
/// copy, whose tracks carry no lanes (`Track::to_listen`), so the faders stand
/// where the mixer holds them; the song's curves come back with *Song*.
fn automate_pass(audio: &Audio, project: &tauri::State<'_, Project>) {
    if !audio.controls.state().is_rolling() {
        return;
    }
    let position = audio.controls.position();
    let changed = with_session(project, |session| {
        match (audio.mixer.lock(), audio.projection.lock()) {
            (Ok(mut mixer), Ok(bridge)) => {
                // ⚠ After the mixer and the projection — `reproject_with`'s
                // order.
                let listening = audio.listening.lock();
                let heard = match &listening {
                    Ok(listening) => listening.heard(session.project()),
                    Err(_) => session.project(),
                };
                // ⚠ **One beat ahead**, in the project's own ticks — no tempo
                // arithmetic, and generous enough that a pass running late
                // still finds curve to read.
                let ahead = position.saturating_add(
                    u64::from(heard.ppq()) * wavelyne_audio::transport::SUBTICKS_PER_TICK,
                );
                bridge.automate(heard, &mut mixer, position, ahead)
            }
            _ => false,
        }
    });
    if matches!(changed, Ok(true)) {
        republish(audio);
    }
}

/// ⛔ **The rate this session is running at.**
///
/// ⚠ **The device's answer, asked once and passed down.** Three places used
/// to carry their own `48_000`: the take writer's WAV header, the playback
/// worker's frame arithmetic, and the transport itself. On 44.1 kHz hardware all
/// three were wrong in the same direction and none of them said so.
fn session_rate(audio: &Audio) -> u32 {
    audio
        .health
        .lock()
        .ok()
        .map(|health| health.sample_rate)
        .filter(|rate| *rate > 0)
        .unwrap_or(48_000)
}

/// Whether the device opened, and why not if it did not.
#[derive(Clone, Debug, Default)]
struct Health {
    /// ⛔ **The period a low-latency stream is really running at**, in frames,
    /// or `None` when the ordinary path is playing — TASK-097C.
    ///
    /// ⚠ **What the driver TOOK.** `negotiate` says what the ladder decided;
    /// this says what happened, and Settings ▸ Audio reports this one.
    low_latency_period: Option<u32>,
    /// ⛔⛔ **THE RUNG THE RUNNING ENGINE IS ACTUALLY ON.**
    ///
    /// ⚠ **`None` when nothing is playing.** For a device that IS open this is
    /// the answer; `device::negotiate` is a prediction, used only for devices
    /// that are not.
    granted: Option<wavelyne_audio::device::Granted>,
    running: bool,
    failure: Option<String>,
    /// What the device is called, for the banner.
    device: Option<String>,
    /// The rate it opened at.
    sample_rate: u32,
    /// ⚠ How many inputs it has, so the picker cannot offer one it lacks.
    input_channels: u16,
    /// ⛔ TASK-405: what the input device is called, for live listening to name
    /// the input a lesson hears (`None`: no input opened).
    input_device: Option<String>,
}

/// Opens the device on a thread of its own and leaves it running.
///
/// ⛔ **A failure here is not fatal and must never be.** A laptop with its
/// audio driver mid-update, a container with no ALSA, a Mac that has not been
/// given permission — all of them still get an application window, with a
/// banner, rather than a process that refuses to start.
fn start_audio() -> Audio {
    let meters = Arc::new(Meters::new(METER_CHANNELS));
    // ⛔ Built once and never rebuilt: the device thread reopens the stream on
    // every interface change, and a bank rebuilt there would strand the reader
    // that is already holding this one.
    // ⛔ TASK-414: and the live device faces' bank, the product's one
    // (`FaceBank::global`) — only the live stream's taps carry it.
    let taps = Arc::new(
        wavelyne_audio::taps::Taps::new().with_faces(wavelyne_audio::faces::FaceBank::global()),
    );
    let masking = Arc::new(std::sync::Mutex::new(None));
    let loudness = Arc::new(std::sync::Mutex::new(None));
    let controls = Arc::new(Controls::default());
    // ⛔ A lesson's keys are stamped with where this transport is (TASK-401).
    wavelyne_app::score::lessons::keys::attach_clock(Arc::clone(&controls));
    // ⛔ **The interface sounds' switch, as this machine left it** — read out
    // of the stored document before anything can ask for a sound; every later
    // change arrives through `preferences_write`.
    controls.ui_sounds.set_on(wavelyne_app::uisfx::on_in(
        store::read_document(store::PREFERENCES_FILE).as_deref(),
    ));
    let health = Arc::new(Mutex::new(Health::default()));
    // ⛔⛔ TASK-405: **live listening, on this engine's input** — the lessons
    // and Handscore's `listen_*` commands hear through it. ⚠ What is open is
    // asked of the device thread's health each time (a reopen changes it), and
    // a device that is not running has no input to hear.
    let health_for_listening = Arc::clone(&health);
    wavelyne_app::score::listen::attach(Arc::new(wavelyne_app::score::listen::Listening::new(
        Arc::clone(&controls),
        // ⚠ The four facts read under the lock, not the whole health cloned
        // out of it; a poisoned lock answers no input at all.
        move || {
            health_for_listening
                .lock()
                .map(|health| wavelyne_app::score::listen::InputInfo {
                    device: health.input_device.clone().filter(|_| health.running),
                    channels: if health.running {
                        health.input_channels
                    } else {
                        0
                    },
                    rate: health.sample_rate,
                    output: health.device.clone(),
                })
                .unwrap_or_default()
        },
        store::data_dir(),
    )));
    let mixer = Arc::new(Mutex::new(Mixer::new()));
    let projection = Arc::new(Mutex::new(wavelyne_app::mixer::Projection::new()));
    let peaks = Arc::new(Mutex::new(wavelyne_explorer::index::PeakCache::new()));
    let scheduler: Arc<Mutex<Option<schedule::Scheduler<wavelyne_audio::graph::RenderPlan>>>> =
        Arc::new(Mutex::new(None));
    let timing: Arc<Mutex<Option<schedule::Scheduler<wavelyne_audio::transport::Timing>>>> =
        Arc::new(Mutex::new(None));
    let last_timing: Arc<Mutex<wavelyne_audio::transport::Timing>> =
        Arc::new(Mutex::new(wavelyne_audio::transport::Timing::default()));
    let players: Arc<Mutex<Arc<wavelyne_audio::player::PlayerBank>>> = Arc::new(Mutex::new(
        Arc::new(wavelyne_audio::player::PlayerBank::new(0)),
    ));
    let notes: Arc<Mutex<Arc<wavelyne_audio::notes::NoteBank>>> = Arc::new(Mutex::new(Arc::new(
        wavelyne_audio::notes::NoteBank::new(0),
    )));
    // ⛔ **What is ahead of the playhead**, rebuilt on every reproject. ⚠ An
    // empty one is the honest starting state: before a project is open there is
    // no future to read, which is exactly what `Lookahead::default()` says.
    let arrangement: Arc<Mutex<Arc<wavelyne_audio::arrangement::ArrangementIndex>>> =
        Arc::new(Mutex::new(Arc::new(
            wavelyne_audio::arrangement::ArrangementIndex::default(),
        )));
    // ⛔ **Sized to the meter bank**, which is the same ceiling every other
    // per-channel table in the seam uses. ⚠ Never re-sized while a session is
    // open: it is shared with a plan the audio thread may still be rendering,
    // exactly as the player and note banks are.
    let live = Arc::new(wavelyne_audio::live::LiveNotes::new(METER_CHANNELS));
    // ⛔⛔ **WHERE A NOTE PLAYED BY HAND GOES** — the armed channel, as one atomic
    // both doors read. ⚠ It was a `Mutex` only the UI thread could reach, and a
    // MIDI port plays on `midir`'s thread, which must not wait on a lock. See
    // `wavelyne_audio::live::Target`.
    // ⛔ Sized to the queue, so no lane it answers is one the queue refuses.
    let armed_channel = Arc::new(wavelyne_audio::live::Target::for_notes(&live));
    // ⛔⛔ **THE HARDWARE MIDI INPUT — TASK-034.** Nothing in the product had
    // ever opened a port. ⚠ The choice is read from `midi.json` here, and OPENED
    // by the watcher's first pass on its own thread: a driver that is slow to
    // open a port must not hold up the window. A port that is not plugged in is
    // "disconnected" in Settings ▸ MIDI, never an error at startup.
    let midi_in = Arc::new(wavelyne_app::midiin::MidiIn::on_this_machine(
        Arc::clone(&live),
        Arc::clone(&armed_channel),
    ));
    // ⛔ TASK-381: and how the keyboard plays — transpose, bend range,
    // velocity curve and Chords — from the same document.
    let saved_midi = wavelyne_app::midiin::read();
    midi_in.restore_playing(saved_midi.playing);
    // ⛔ TASK-380C: and the pad controller — the learned map, the layout and
    // the fingers.
    midi_in.restore_pads(saved_midi.pads);
    midi_in.restore(saved_midi.input);
    if let Err(problem) = wavelyne_app::midiin::MidiIn::watch(&midi_in) {
        // ⚠ Not fatal: the keyboard still works once chosen again in Settings,
        // it simply will not come back by itself after an unplug.
        eprintln!("⛔ the MIDI input watcher did not start: {problem}");
    }
    // ⛔ **The on-screen keyboard's door**, through the same `Keys` the port
    // uses, onto the port's own queue and armed channel — `MidiIn::screen`, the
    // constructor the `note_all_off` gate builds it with.
    let keys = midi_in.screen();
    let playback: Arc<Mutex<wavelyne_app::playback::Playback>> =
        Arc::new(Mutex::new(wavelyne_app::playback::Playback::new(48_000)));
    let reopen = Arc::new(AtomicBool::new(false));
    // ⛔⛔ **WHICH OUTPUT THE PRODUCER CHOSE** — TASK-097B, and until Settings ▸
    // Audio existed there was nowhere to choose one. ⚠ A name rather than an
    // index: indices move when something is plugged in, and a session that
    // opened the wrong interface after a reboot is a bug nobody can reproduce.
    let chosen_device: Arc<Mutex<Option<String>>> =
        Arc::new(Mutex::new(wavelyne_app::audio::read().device));
    let chosen_for_thread = Arc::clone(&chosen_device);
    let arm = Arc::new(Arm::default());
    // ⛔⛔ TASK-481: **Wavelyne Retro Record, on this engine's input** — the
    // last minutes kept in memory, OFF until the producer presses it on. ⚠ The
    // input is asked of the device thread's health each time (a reopen changes
    // it), and the arm of the record tap, for its *while armed* mode. Its MIDI
    // is the hardware keyboard's, heard at the port's door before it plays.
    let health_for_retro = Arc::clone(&health);
    let arm_for_retro = Arc::clone(&arm);
    let retro = wavelyne_app::retro::RetroRecord::on_this_machine(
        Arc::clone(&controls),
        move || {
            health_for_retro
                .lock()
                .map(|health| wavelyne_app::retro::InputHost {
                    device: health.input_device.clone().filter(|_| health.running),
                    channels: if health.running {
                        health.input_channels
                    } else {
                        0
                    },
                    rate: health.sample_rate,
                })
                .unwrap_or_default()
        },
        move || arm_for_retro.armed(),
    );
    retro.start_worker();
    let retro_for_midi = Arc::clone(&retro);
    // ⛔ TASK-448: the same message heard as a switch for Wavelyne Chord Trigger's scan —
    // atomics only, on the port's thread (`wavelyne_app::scanswitch`).
    midi_in.listen_raw(move |data| {
        retro_for_midi.hear_midi(data);
        wavelyne_app::scanswitch::hear(data);
    });
    wavelyne_app::retro::attach(retro);
    // ⚠ Half a second of eight channels at 48 kHz. Big enough that a disk
    // stalling for a few hundred milliseconds costs nothing; small enough that
    // the latency it can hide is bounded.
    let take_ring = Arc::new(SampleRing::new(1 << 18));

    let meters_for_thread = Arc::clone(&meters);
    // ⛔ **The bank must reach the device thread too.** That thread rebuilds the
    // plan on every reopen; a tap bank left behind here is a radar that goes dead
    // after an interface is unplugged, with every test still green.
    let taps_for_thread = Arc::clone(&taps);
    let controls_for_thread = Arc::clone(&controls);
    let health_for_thread = Arc::clone(&health);
    let mixer_for_thread = Arc::clone(&mixer);
    let scheduler_for_thread = Arc::clone(&scheduler);
    let timing_for_thread = Arc::clone(&timing);
    let last_timing_for_thread = Arc::clone(&last_timing);
    let reopen_for_thread = Arc::clone(&reopen);
    let arm_for_thread = Arc::clone(&arm);
    let ring_for_thread = Arc::clone(&take_ring);
    // ⚠ **The banks go to the device thread too.** It publishes the first plan
    // of every open and the rebuild after it, and a plan without them is inert —
    // see `publish_plan`.
    let players_for_thread = Arc::clone(&players);
    let notes_for_thread = Arc::clone(&notes);
    // ⚠ **And the arrangement, for the same reason.** A device that comes back
    // after an unplug republishes its plan from this thread, and a plan without
    // the index is one whose look-ahead devices go inert until some unrelated
    // gesture happens to republish.
    let arrangement_for_thread = Arc::clone(&arrangement);
    // ⚠ And the live notes, for the same reason: a device that comes back after
    // an unplug republishes its plan from this thread, and a plan without the
    // queue is one whose keyboard has gone silent.
    let live_for_thread = Arc::clone(&live);
    // ⛔⛔ **AND THE HOSTED PLUGINS.** A plan this thread rebuilds without them
    // is a mix with every VST 3 and CLAP silently dropped out of it — which is
    // exactly the defect `hosting.rs` exists to have fixed, coming back through
    // the one code path that builds a plan out of sight of the UI.
    let voices: Arc<hosting::VoiceMap> = Arc::new(Mutex::new(std::collections::HashMap::new()));
    let voices_for_thread = Arc::clone(&voices);
    // ⛔ **And the note capture** — TASK-089. The device thread republishes on
    // its own after a reopen, and a plan without this drops the rest of a take
    // on the floor.
    let note_capture: Arc<wavelyne_audio::capture::NoteCapture> =
        Arc::new(wavelyne_audio::capture::NoteCapture::new());
    let capture_for_thread = Arc::clone(&note_capture);
    // ⛔ TASK-384A: the render pool, which the device thread's plans need too.
    let render_pool = Arc::new(wavelyne_audio::pool::RenderPool::new(
        wavelyne_audio::pool::RenderPool::default_workers(),
    ));
    let pool_for_thread = Arc::clone(&render_pool);
    // ⛔ TASK-393B: the Audio ↔ MIDI slider, which every live plan reads — the
    // device thread's after a reopen too.
    let balance = Arc::new(wavelyne_audio::balance::Balance::new());
    let balance_for_thread = Arc::clone(&balance);
    // ⛔ TASK-868: the headphone correction, which every live plan is given —
    // the device thread's after a reopen too.
    let headphones = Arc::new(headphones::Headphones::open());
    let headphones_for_thread = Arc::clone(&headphones);

    let handle = std::thread::Builder::new()
        .name("wavelyne-audio-device".to_owned())
        .spawn(move || {
            // ⛔ **A loop, not a park.** TASK-035: an interface that is
            // unplugged must be reopenable without restarting the application,
            // and cpal's `Stream` is not `Send` — so the thread that owns it is
            // the only thing that can close and reopen it.
            loop {
                // A fresh channel per attempt: an `AudioSide` belongs to one
                // stream, so reopening makes a new pair.
                let (fresh, audio_side) = schedule::channel();
                if let Ok(mixer) = mixer_for_thread.lock() {
                    if let Ok(plan) = mixer.to_graph(
                        wavelyne_audio::graph::MAX_BLOCK_FRAMES,
                        &mut hosting::HostedVoices {
                            voices: &voices_for_thread,
                        },
                    ) {
                        // ⛔ **Through the one door.** This published a bare plan
                        // — no players, no notes — so a device that came back
                        // after an unplug played nothing at all until some
                        // unrelated gesture happened to republish.
                        //
                        // ⛔ **Live keys pressed while no device was open are
                        // dropped, not played.** Nothing drains the live lanes
                        // without a running stream, so up to 256 presses per lane
                        // would otherwise sound at frame 0 the moment the device
                        // came back. Safe here: this plan is a fresh `to_graph`
                        // (nothing carried), so no held voice can be stranded.
                        live_for_thread.clear();
                        publish_plan(
                            &players_for_thread,
                            &notes_for_thread,
                            &arrangement_for_thread,
                            &live_for_thread,
                            &capture_for_thread,
                            &pool_for_thread,
                            &balance_for_thread,
                            &headphones_for_thread,
                            &fresh,
                            plan,
                        );
                        forget_published();
                    }
                }

                // ⛔ **The project's timing, republished on every reopen.**
                // The transport is new with every stream and starts at its own
                // 120 BPM default, so a device that comes back after being
                // unplugged would otherwise be in the wrong tempo for the rest
                // of the session — with the arrangement still drawing the right
                // one. ⚠ The thread has no access to the project, so the seam
                // keeps the last one it published, exactly as it keeps the mixer.
                let (fresh_timing, timing_side) = schedule::channel();
                if let Ok(current) = last_timing_for_thread.lock() {
                    fresh_timing.publish(Box::new(current.clone()));
                }

                // ⛔ **Cleared BEFORE the stream opens, not after.** Clearing it
                // afterwards discards an error the device raised during the open
                // — and the park loop below then never exits, so `running` stays
                // true, `AudioStatus.stopped` stays false, and the status bar
                // draws a healthy device while the application is silent, with
                // no *Resume* button offered. There is no recovery from that
                // short of a restart.
                controls_for_thread.clear_stopped();

                // ⚠ Read per attempt, not once: a reopen is how a device
                // change takes effect, so the choice has to be re-read here.
                let wanted = chosen_for_thread
                    .lock()
                    .ok()
                    .and_then(|chosen| chosen.clone());
                // ⛔⛔ **AND WHICH RUNG THE PRODUCER ASKED FOR** — TASK-097C.
                // ⚠ Read per attempt, like the device: a reopen is how a change
                // in Settings ▸ Audio takes effect.
                let mode = wavelyne_app::audio::read().share_mode();
                let engine = Engine::start(
                    audio_side,
                    timing_side,
                    Transport::new(48_000),
                    Arc::clone(&meters_for_thread),
                    Arc::clone(&taps_for_thread),
                    Arc::clone(&controls_for_thread),
                    Arc::clone(&arm_for_thread),
                    Arc::clone(&ring_for_thread),
                    wanted.as_deref(),
                    mode,
                );

                match engine {
                    Ok(engine) => {
                        if let Ok(mut guard) = health_for_thread.lock() {
                            guard.input_channels = engine.input_channels();
                            guard.input_device = engine.input_name().map(str::to_owned);
                            guard.running = true;
                            guard.failure = None;
                            guard.device = Some(engine.device_name().to_owned());
                            // ⛔⛔ **WHAT THE STREAM ACTUALLY TOOK** — TASK-097C.
                            //
                            // ▶ **Flipping `LOW_LATENCY_STREAM_IS_BUILT` re-opened
                            // the lie one layer up.** `negotiate` now grants the
                            // low-latency rung on any driver fast enough — and if
                            // `wasapi::acquire` then refuses (an older Windows, a
                            // format that is not float), `Engine` falls back to
                            // `cpal` while the panel would still say *"Low
                            // latency, shared"*. ⚠ So the panel reads THIS, which
                            // is `None` unless a low-latency stream is really
                            // playing.
                            guard.low_latency_period = engine.low_latency_period();
                            // ⛔ **What it took**, for the panel to report
                            // rather than re-derive.
                            guard.granted = Some(engine.granted());
                            guard.sample_rate = engine.sample_rate();
                        }
                        // ⛔ **The interface sounds at the rate the device
                        // ACTUALLY opened at** — decoded and resampled here, on
                        // this thread, once per rate; the stream takes them on
                        // its next block. See `wavelyne_audio::uisfx`.
                        controls_for_thread
                            .ui_sounds
                            .load(wavelyne_app::uisfx::bank_at(engine.sample_rate()));
                        // ⚠ The seam can publish again only now that a live
                        // channel exists.
                        if let Ok(mut slot) = scheduler_for_thread.lock() {
                            *slot = Some(fresh);
                        }
                        if let Ok(mut slot) = timing_for_thread.lock() {
                            *slot = Some(fresh_timing);
                        }

                        // ⛔ **Rebuilt from the mixer AFTER the device is open.**
                        // `Engine::start` blocks for as long as the driver takes
                        // — half a second to two seconds is normal — and
                        // `republish` no-ops while the scheduler slot is `None`.
                        // So a fader dragged during that window was kept by the
                        // mixer and never reached the plan: the device came back
                        // playing at the old gain while the strip showed the new
                        // one, until some other control happened to republish.
                        if let Ok(mut mixer) = mixer_for_thread.lock() {
                            // ⛔ **The rate the device ACTUALLY opened at, not
                            // the one that was asked for** — Phase 7. A stock
                            // device's filters are designed when it is built,
                            // so a mixer that had not been told would put every
                            // EQ band and every delay time at the wrong
                            // frequency on any machine that is not 48 kHz —
                            // and it would sound almost right, which is worse.
                            mixer.set_sample_rate(f64::from(engine.sample_rate()));
                            if let Ok(slot) = scheduler_for_thread.lock() {
                                if let Some(scheduler) = slot.as_ref() {
                                    if let Ok(plan) = mixer.to_graph(
                                        wavelyne_audio::graph::MAX_BLOCK_FRAMES,
                                        &mut hosting::HostedVoices {
                                            voices: &voices_for_thread,
                                        },
                                    ) {
                                        // ⛔ The same door, for the same reason.
                                        publish_plan(
                                            &players_for_thread,
                                            &notes_for_thread,
                                            &arrangement_for_thread,
                                            &live_for_thread,
                                            &capture_for_thread,
                                            &pool_for_thread,
                                            &balance_for_thread,
                                            &headphones_for_thread,
                                            scheduler,
                                            plan,
                                        );
                                        forget_published();
                                    }
                                }
                            }
                        }
                        // ⛔ TASK-679D: a device open, perhaps at another rate,
                        // and the playback worker re-plans the streams for it now.
                        wake_playback();

                        // ⛔ Hold the stream until it fails or *Resume* asks for
                        // a reopen. `park_timeout` rather than `park`, so a
                        // stream that dies without anyone unparking us is still
                        // noticed — a missed unpark would otherwise leave the
                        // application silent with no banner.
                        // ⛔ **Whether the exit was ASKED FOR is remembered.**
                        // Both this loop and the wait below used to consume
                        // `reopen`, and this one tests before it ever parks — so
                        // a *Resume* pressed at any point during `Engine::start`
                        // (half a second to two, and the status bar shows the
                        // banner for all of it) was eaten here. The device that
                        // had just opened was torn straight back down, and the
                        // wait below then found `reopen` already false and parked
                        // for ever. One press guaranteed a second was needed, and
                        // impatient clicking never converged.
                        let mut asked_to_reopen = false;
                        while !controls_for_thread.stopped() {
                            if reopen_for_thread.swap(false, Ordering::AcqRel) {
                                asked_to_reopen = true;
                                break;
                            }
                            std::thread::park_timeout(std::time::Duration::from_millis(250));
                        }

                        // ⚠ The scheduler goes first: publishing into a channel
                        // whose `AudioSide` is about to be dropped would leak the
                        // plan.
                        if let Ok(mut slot) = scheduler_for_thread.lock() {
                            *slot = None;
                        }
                        if let Ok(mut slot) = timing_for_thread.lock() {
                            *slot = None;
                        }
                        drop(engine);
                        if let Ok(mut guard) = health_for_thread.lock() {
                            guard.running = false;
                            // ⚠ Cleared with it: a period from a stream that is
                            // gone is a readout that can lie.
                            guard.low_latency_period = None;
                            guard.granted = None;
                        }

                        // ⛔ **Wait to be asked, exactly like the failed-open
                        // branch.** Falling straight back to the top reopens a
                        // device that just failed, with no pause and no cap — a
                        // Bluetooth headset that idles out, or an interface
                        // another application holds exclusively, would be opened
                        // and closed about three times a second for the life of
                        // the session, climbing the xrun count and flickering the
                        // status bar between the device name and the banner.
                        //
                        // ⚠ It is also what TASK-035 asks for: an unplugged
                        // interface offers *Resume*, it does not silently
                        // reconnect on its own.
                        // ⚠ Skipped when the user has already asked — see
                        // `asked_to_reopen` above. Waiting here after an explicit
                        // *Resume* is what made one press cost two.
                        while !asked_to_reopen && !reopen_for_thread.swap(false, Ordering::AcqRel) {
                            std::thread::park_timeout(std::time::Duration::from_millis(500));
                        }
                    }
                    Err(error) => {
                        if let Ok(mut guard) = health_for_thread.lock() {
                            guard.running = false;
                            // ⚠ Cleared with it: a period from a stream that is
                            // gone is a readout that can lie.
                            guard.low_latency_period = None;
                            guard.granted = None;
                            guard.failure = Some(error.to_string());
                            guard.device = None;
                            guard.sample_rate = 0;
                        }
                        drop(fresh);
                        // ⚠ Wait to be asked again rather than spinning on a
                        // device that is not there. A retry loop with no pause
                        // is a core at 100 % on a laptop with no sound card.
                        while !reopen_for_thread.swap(false, Ordering::AcqRel) {
                            std::thread::park_timeout(std::time::Duration::from_millis(500));
                        }
                    }
                }
            }
        })
        .ok();

    Audio {
        taps,
        masking,
        loudness,
        controls,
        meters,
        preview_held: Mutex::default(),
        // ⛔ **The library is READ from disk, not started empty.** A folder a
        // producer added and found gone on the next launch is not a library.
        // ⚠ Clamped at `MAX_ROOTS_CARRIED` on the way in and NOT written back
        // — see `Roots::from_stored`.
        preview_roots: Mutex::new(wavelyne_app::preview::read_roots()),
        preview_cache: Mutex::default(),
        indexing: Mutex::default(),
        mixer,
        scheduler,
        timing,
        players,
        notes,
        arrangement,
        live,
        keys,
        midi_in,
        chosen_device,
        voices,
        note_capture,
        render_pool,
        balance,
        headphones,
        playback,
        listening: Arc::default(),
        last_timing,
        health,
        projection,
        peaks,
        reopen,
        arm,
        take_ring,
        take: Mutex::new(None),
        take_shape: Arc::new(Mutex::new(wavelyne_explorer::peaks::Fold::new())),
        take_track: Mutex::new(None),
        last_take: Arc::new(Mutex::new(wavelyne_app::RecordStatus::default())),
        finishing: Arc::new(AtomicBool::new(false)),
        closing: Arc::new(AtomicBool::new(false)),
        take_seq: AtomicU64::new(0),
        armed_channel,
        auditioning: Mutex::new(None),
        device_thread: Mutex::new(handle.map(|handle| handle.thread().clone())),
    }
}

/// Arms or disarms a track for recording.
///
/// ⚠ **One armed track at Phase 2**, and that is a scope statement rather than
/// a design. `Arm` is per-track state and the engine takes one tap; many armed
/// tracks needs the taps carried in the render plan so the callback can walk a
/// variable number without allocating. That is TASK-059's territory (take
/// lanes) and it is recorded on TASK-033.
///
/// ⛔ **It is an `Operation` now** (TASK-045B), so arming is undoable, saved and
/// journalled like everything else — and "arming a second track disarms the
/// first" is one gesture, so one undo press puts both back.
#[tauri::command]
fn record_arm(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    armed: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    let gesture = with_session(&project, |session| {
        wavelyne_app::mixer::arm_gesture(session.project(), id, armed)
    })?;
    // ⚠ The tap moves inside: `reproject` ends in `sync_arm`, so a second call
    // here would only take the same locks to write the same answer.
    commit_and_reproject(&audio, &project, gesture)
}

/// ⛔ **Puts the engine's single record tap where the project says it is.**
///
/// ⚠ Derived from the project rather than held beside it. The armed flag is a
/// track's, so undoing an arm has to move the tap too — and a second copy of
/// "which strip is armed" is a second answer that can disagree with the button.
fn sync_arm(audio: &tauri::State<'_, Audio>, project: &tauri::State<'_, Project>) {
    let armed = with_session(project, |session| {
        wavelyne_app::mixer::armed_track(session.project()).and_then(|track| {
            session
                .project()
                .track(track)
                .map(|found| found.input.device_input.unwrap_or(0))
        })
    })
    .unwrap_or(None);

    audio.arm.set_armed(armed.is_some());
    if let Some(input) = armed {
        // ⚠ The arm captures whatever input the track is patched to, so the two
        // stay in step rather than being two separate settings.
        audio.arm.set_input(input as usize);
    }
    sync_punch(audio, project);
    // ⛔ One table both keyboards read — see `Audio::armed_channel`: the armed
    // channel by ID,
    // ⛔⛔ **AND WHICH LANE IT IS DRAINED FROM, RE-READ FROM THE MIXER** — H2
    // item 1. ▶ This stored `ChannelId.0`, and the engine drains live notes by
    // the channel's POSITION: after any track removal or project open the two
    // differed, and both keyboards and the piano roll's audition played the
    // wrong track or nothing, and a take recorded nothing. ⚠ Here because
    // `reproject` ends in this call, straight after the plan is republished,
    // so the table follows every rebuild. Lock order as `reproject`'s:
    // session, mixer, projection.
    let _ = with_session(project, |session| {
        if let (Ok(mixer), Ok(projection)) = (audio.mixer.lock(), audio.projection.lock()) {
            wavelyne_app::midiin::aim(&audio.armed_channel, session.project(), &projection, &mixer);
        }
        // ⛔ TASK-381: the project's scale, which Chords builds in.
        audio
            .midi_in
            .follow_scale(session.project().settings().scale);
        // ⛔ TASK-380C: whether the armed track plays a drum machine, so a pad
        // controller's pads are its pads.
        audio
            .midi_in
            .follow_pads(wavelyne_app::midiin::plays_pads(session.project()));
    });
}

/// ⛔⛔ **Puts the recorder's punch range where the producer DREW it.**
///
/// ▶ **Owner instruction, 2026-08-29:** *"draw in a blank audio clip that i can
/// use to fill with a recording in a loop so that you don't go over that loop
/// point or the end of the audio clip when recording."*
///
/// ⛔ **`Arm::set_punch` had no callers.** The range, the atomics and
/// `should_write`'s refusal of every frame outside it have been in
/// `wavelyne_audio::record` since Phase 2, with tests — and nothing in the product
/// could set one, so no recording has ever been bounded by anything. ⚠ Sixth
/// instance of the defect this project keeps finding.
///
/// ⚠ **Derived from the project, beside the arm, and for the same reason.**
/// Undoing the drawn clip has to move the punch too, and a second copy of
/// "where the recording stops" is a second answer that can disagree with the
/// rectangle a producer is looking at.
fn sync_punch(audio: &tauri::State<'_, Audio>, project: &tauri::State<'_, Project>) {
    let span = with_session(project, |session| {
        let armed = wavelyne_app::mixer::armed_track(session.project())?;
        // ⚠ From the start of the timeline rather than from the playhead: this
        // runs on an arm, which is a gesture a producer makes *before* they
        // locate. `punch_span` skips spans that have already finished.
        wavelyne_app::mixer::punch_span(session.project(), armed, 0)
    })
    .ok()
    .flatten();

    // ⛔ **Subticks, because the transport counts in subticks.** A punch stored
    // in ticks would be up to half a millisecond out at the top of the tempo
    // range, which is the drift `transport.rs` is arranged to make impossible.
    let punch = span.map(|(start, end)| wavelyne_audio::record::Punch {
        start: start * wavelyne_audio::transport::SUBTICKS_PER_TICK,
        end: end * wavelyne_audio::transport::SUBTICKS_PER_TICK,
    });
    // ⚠ The answer is discarded on purpose: `set_punch` refuses a range whose
    // end is at or before its start, and `punch_span` cannot produce one — a
    // clip's length is what makes the end, and a zero-length clip is not a
    // thing the model holds. Nothing here can act on a refusal anyway.
    let _ = audio.arm.set_punch(punch);
}

/// ⛔⛔ **SOUND ONE NOTE OF THE CLIP THAT IS OPEN** — B5-7.
///
/// ▶ **Owner, 2026-09-16:** *"when you click a 'midi note' in the piano roll
/// that it plays that clip until you let up or until the end of the note if you
/// hold on to it with left click after it has already been drawn in"*, and
/// *"if you start dragging the note up or down, can you ensure that it doesn't
/// play the midi note … or stops playing the midi note"*.
///
/// # ⛔⛔ IT GOES TO THE CLIP'S OWN TRACK, NOT TO THE ARMED ONE
///
/// ⚠ **This is the whole reason it is not [`note_play`].** ▶ A producer editing
/// a bass line while the drum track is armed — or with nothing armed at all,
/// which is the ordinary state — would hear the drums, or silence, and conclude
/// the feature does not work. The channel is derived from the **clip's** track
/// through the same `Projection::channel_of` the arm uses, so there is one
/// answer to *"which channel is this track"* rather than two.
///
/// ⛔ **The channel is remembered, not only derived.** A note that sounds is
/// stored in `Audio::auditioning`, and the matching [`editor_note_off`] derives
/// the channel again from the clip and falls back to that stored one — because
/// a clip or track deleted mid-press derives nothing, and the note would then
/// sound until the process was restarted. See `Audio::auditioning`.
///
/// # ⛔ AND RUST SAYS HOW LONG THE NOTE IS, BECAUSE ONLY RUST CAN
///
/// ⚠ *"until the end of the note"* is a length in TICKS, and turning ticks into
/// milliseconds needs the project's tempo map at the clip's own position. ▶ The
/// front end has neither, and a page that multiplied by a single BPM would be a
/// second opinion about where a tick falls — the exact thing Build Philosophy
/// § 5 is written against. So the answer carries `hold_ms`, measured by
/// `timeline::seconds_at`, the one function that converts a tick in this
/// product.
///
/// ⚠ Answers `None` when the clip, its note, its track or its channel is not
/// there. Not an error — the roll simply made no sound, and there is nothing a
/// producer could do about a race with their own deletion.
///
/// ⛔ **Or a Pattern Rack row's PART** (TASK-387B): `part` instead of `clip` —
/// the notes of a row with nothing placed, sounded through the row's track (the
/// roll open on a part, and a step switched on in the rack).
#[tauri::command]
fn editor_note_on(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: Option<String>,
    part: Option<wavelyne_app::editor::EditorPart>,
    note: String,
) -> Option<wavelyne_app::editor::Auditioned> {
    let channel = editor_channel(&audio, &project, clip.as_deref(), part.as_ref())?;
    let sounding = with_session(&project, |session| match (&clip, &part) {
        (Some(clip), _) => wavelyne_app::editor::audition(session.project(), clip, &note),
        (None, Some(part)) => {
            wavelyne_app::editor::audition_part(session.project(), &part.source, &part.track, &note)
        }
        (None, None) => None,
    })
    .ok()
    .flatten()?;
    // ⛔ H2 item 1: through the lane table both keyboards use — the channel is
    // an ID, and the engine drains by POSITION.
    let sent = wavelyne_app::midiin::audition(
        &audio.live,
        &audio.armed_channel,
        channel,
        wavelyne_audio::midi::Message::note_on(sounding.pitch, sounding.velocity),
    );
    if sent {
        // ⛔ **Remembered, so the release cannot fail to find it.** See
        // `Audio::auditioning`. ⚠ By ID, which a track removed mid-press
        // cannot move onto another track.
        if let Ok(mut slot) = audio.auditioning.lock() {
            *slot = Some((channel.0, sounding.pitch));
        }
    }
    sent.then_some(sounding)
}

/// ⛔ **Let that note up again** — B5-7.
///
/// ⚠ **The PITCH, not the note id**, and the roll was told which pitch it
/// started by [`editor_note_on`]'s answer. ▶ Looking the note up again would let
/// an edit between the press and the release — a transpose, a delete — silence a
/// different pitch and leave the sounding one hanging.
///
/// ⛔⛔ **AND THE CHANNEL IS THE REMEMBERED ONE, NOT A FRESH DERIVATION.**
///
/// ▶ Deriving it again from the clip fails when the clip or its track has gone
/// between press and release — an undo, a peer, a second window — and the note
/// then **sounds until the program is restarted**, because `note_all_off`
/// reaches only the armed channel. ⚠ The clip is still taken as an argument and
/// still preferred when it resolves, so an ordinary release is unchanged; the
/// remembered channel is what makes the unlucky one survivable.
#[tauri::command]
fn editor_note_off(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: Option<String>,
    part: Option<wavelyne_app::editor::EditorPart>,
    pitch: u8,
) -> bool {
    let remembered = audio
        .auditioning
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .and_then(|(channel, held)| {
            (held == pitch.min(127)).then_some(wavelyne_audio::mixer::ChannelId(channel))
        });
    let Some(channel) =
        editor_channel(&audio, &project, clip.as_deref(), part.as_ref()).or(remembered)
    else {
        return false;
    };
    wavelyne_app::midiin::audition(
        &audio.live,
        &audio.armed_channel,
        channel,
        wavelyne_audio::midi::Message::NoteOff {
            note: pitch.min(127),
            velocity: 0,
        },
    )
}

/// Which mixer channel a clip's track is drawn by, if it has one — by ID.
/// ⚠ An id is not a lane: `midiin::audition` resolves it at the push.
/// ⛔ TASK-387B: or a part's — the row's track, named with it.
fn editor_channel(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    clip: Option<&str>,
    part: Option<&wavelyne_app::editor::EditorPart>,
) -> Option<wavelyne_audio::mixer::ChannelId> {
    let track = match (clip, part) {
        (Some(clip), _) => {
            let id = wavelyne_project::ClipId::parse(clip)?;
            with_session(project, |session| {
                session.project().clip(id).map(|found| found.track_id)
            })
            .ok()
            .flatten()?
        }
        (None, Some(part)) => wavelyne_project::TrackId::parse(&part.track)?,
        (None, None) => return None,
    };
    audio
        .projection
        .lock()
        .ok()
        .and_then(|projection| projection.channel_of(track))
}

/// ⛔⛔ **PLAY A NOTE BY HAND** — the virtual keyboard's door, through the same
/// `Keys` every MIDI port plays through (TASK-034).
///
/// ▶ **It goes to the ARMED track**, because that is the track a producer is
/// working on and the one whose instrument they are choosing a sound from. ⚠ A
/// note with nothing armed is not an error and not a silent failure: it answers
/// `false`, and the keyboard draws itself as having nowhere to play.
///
/// ⚠ **Velocity is 1–127** — `Keys::press` clamps it. A note-on of velocity
/// zero is a note-*off* in MIDI, and `decode` says the same about the wire.
#[tauri::command]
fn note_play(audio: tauri::State<'_, Audio>, note: u8, velocity: u8) -> bool {
    audio.keys.press(note, velocity)
}

/// ⛔ **Let a note up — on the track it was PLAYED on.**
///
/// ⛔ **It used to derive the armed channel again here**, and the comment said
/// that was so a re-arm mid-note would not leave one sounding. It did the
/// opposite: the release went to the NEW track and the note on the old one
/// sounded until the process was restarted. `Keys` remembers where each note
/// went — see `wavelyne_app::midiin`.
#[tauri::command]
fn note_release(audio: tauri::State<'_, Audio>, note: u8) -> bool {
    audio.keys.release(note)
}

/// ⛔ **Everything the keyboard is holding, released**, where it was played.
///
/// ⚠ For a closed panel, a moved octave range or a changed arm. ⛔ **It no
/// longer clears the whole queue**: that threw away a hardware keyboard's
/// note-off waiting in the same block, so closing an on-screen panel could hang
/// a note on the controller. The releases queue behind anything still waiting
/// instead, so a note-on not yet sounded is let go straight after it.
#[tauri::command]
fn note_all_off(audio: tauri::State<'_, Audio>) {
    audio.keys.all_off();
}

/// ⛔⛔ **EVERY MIDI INPUT THIS MACHINE HAS** — Settings ▸ MIDI's list, TASK-034.
///
/// ⚠ `async`, so asking the MIDI stack never runs on the UI thread.
#[tauri::command(async)]
fn midi_inputs(audio: tauri::State<'_, Audio>) -> Vec<wavelyne_app::midiin::MidiPort> {
    audio.midi_in.inputs()
}

/// ⛔⛔ **CHOOSE A MIDI INPUT, OR NONE** — TASK-034.
///
/// ⛔ The old port is closed and quietened first, the choice is written to
/// `midi.json`, and the new one is opened. ⚠ `async`: opening a port is a
/// driver call, and a slow one must not freeze the window.
#[tauri::command(async)]
fn midi_input_select(
    audio: tauri::State<'_, Audio>,
    name: Option<String>,
) -> wavelyne_app::midiin::MidiStatus {
    audio.midi_in.select(name)
}

/// ⛔ **What became of the chosen MIDI input**, and how many notes it has
/// delivered — Settings ▸ MIDI polls this for its activity dot.
///
/// ⚠ `async`: the hot-plug watcher holds the same lock while it lists the
/// ports, and the UI thread must not wait for that.
#[tauri::command(async)]
fn midi_input_status(audio: tauri::State<'_, Audio>) -> wavelyne_app::midiin::MidiStatus {
    audio.midi_in.status()
}

/// ⛔⛔ **HOW THE HARDWARE KEYBOARD PLAYS** — Settings ▸ MIDI's transpose,
/// bend range, velocity curve and Chords (TASK-381). Applied for the next key
/// and written to `midi.json` with the port; answers the status, whose
/// `playing` is what the backend now holds.
///
/// ⚠ `async`: it waits its turn behind a port being opened.
#[tauri::command(async)]
fn midi_input_play_as(
    audio: tauri::State<'_, Audio>,
    playing: wavelyne_app::midiin::MidiPlaying,
) -> wavelyne_app::midiin::MidiStatus {
    audio.midi_in.play_as(playing)
}

/// ⛔⛔ **THE PAD CONTROLLER** — TASK-380C: the map Learned in Settings ▸
/// MIDI, the layout and the fingers. Applied at once and written to
/// `midi.json` with the port; answers the status, whose `pads` is what the
/// backend now holds. ⚠ `async`: it waits its turn behind a port being opened.
#[tauri::command(async)]
fn midi_input_pads(
    audio: tauri::State<'_, Audio>,
    pads: wavelyne_app::midiin::MidiPads,
) -> wavelyne_app::midiin::MidiStatus {
    audio.midi_in.set_pads(pads)
}

/// ⛔ **What the controller last struck, and how many it has** — Learn's
/// counter (TASK-380C), read every 40 ms while Learn asks. ⚠ An atomic read.
#[tauri::command(async)]
fn midi_last_struck(audio: tauri::State<'_, Audio>) -> wavelyne_app::midiin::MidiStruck {
    audio.midi_in.last_struck()
}

/// ⛔⛔ **THE NOTES EVERY KEYBOARD HOLDS DOWN ON THE ARMED TRACK, AND WHERE THE
/// HARDWARE KEYBOARD'S WHEELS ARE** — TASK-381's stage half, for the stage
/// (`src/stage/liveKeys.ts`, asked every 33 ms while it plays live).
///
/// - The keys: the on-screen door's (the stage's mouse, the roll's board and
///   its typing bed) and the hardware keyboard's, as they sound — transposed, a
///   Chords key's whole chord — sorted, each once (`midiin::Keys::held`).
/// - The wheels: the pitch wheel in semitones, the mod wheel and pressure as a
///   share of their travel, for the stage's readout.
///
/// ⛔ TASK-679D: **one answer**, where the stage asked two questions a poll,
/// sixty a second. ⚠ Atomics read, nothing locked: `async` only so a poll never
/// waits on the UI thread.
#[tauri::command(async)]
fn live_keys(audio: tauri::State<'_, Audio>) -> (Vec<u8>, wavelyne_app::midiin::MidiWheels) {
    let mut held = audio.keys.held();
    held.extend(audio.midi_in.held());
    held.sort_unstable();
    held.dedup();
    (held, audio.midi_in.wheels())
}

// ─────────────────────────────────────────────────────────────────────────────
// The browser's preview player
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **What the preview is holding**, kept so the panel can draw it without
/// asking the audio thread to hand the samples back.
#[derive(Default)]
struct PreviewHeld {
    /// The samples currently loaded, interleaved stereo.
    samples: Vec<f32>,
    /// What they are at.
    sample_rate: f64,
}

/// ⛔⛔ **SOUND A STOCK DEVICE THAT IS ON NO TRACK.**
///
/// ▶ The whole point of the browser preview: hearing `Wavelyne Modelled Synth` before deciding
/// to use it. ⚠ Answers `false` when the device cannot demonstrate itself — a
/// sampler with nothing loaded, or an effect, which has no note to play — and
/// the panel says which rather than showing a button that does nothing.
///
/// ⛔⛔ **AND IT DOES NOT RENDER ON THE MAIN THREAD.**
///
/// ▶ A synchronous `#[tauri::command]` runs on the **UI thread**. Rendering an
/// audition builds a whole synth engine and renders seconds of audio, and the
/// cost is wildly uneven — measured in release at 48 kHz:
///
/// | device     | render |
/// |------------|--------|
/// | `Wavelyne Section Player`   | **8,886 ms** |
/// | `Wavelyne Instrument Rack`   | **5,238 ms** |
/// | `Wavelyne Modelled Synth` | 1,006 ms |
/// | `Wavelyne Cymbals`, `Wavelyne Drums`, `Wavelyne FM Percussion` | 5–8 ms |
///
/// ⛔ **So clicking ▶ on `Wavelyne Section Player` froze the entire application for nine
/// seconds, and clicking again queued another nine.** That is what the owner
/// reported as *"the instruments load really slow"* and *"I keep clicking the
/// button to play it and it eventually crashes"* — one cause, not two: a
/// starved message pump, repeatedly.
///
/// ⚠ **`async` is the fix, not an optimisation.** A Tauri async command runs on
/// the runtime rather than the UI thread, and the render goes to a blocking
/// worker so it does not tie up a runtime thread either. ⚠ The cache is the
/// other half — the *second* hearing of a device has to be instant, or
/// comparing two instruments is not a comparison.
#[tauri::command]
async fn preview_device(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    type_id: String,
) -> Result<Sounded, ()> {
    // ⛔ A stock id or nothing (Gemini's review, S-7): see `is_stock_id`.
    if !is_stock_id(&type_id) {
        return Ok(Sounded::Heard(false));
    }
    // ⛔ An instrument's own note is an audition too: a slower render through
    // a track still in flight must not land over it (TASK-382, `AUDITIONS`).
    let ticket = AUDITIONS.claim();
    // ⚠ Already read once? Then the voice is handed the cached buffer itself —
    // a pointer copy, which is what `OneShotCache` is for.
    let hit = audio
        .preview_cache
        .lock()
        .ok()
        .and_then(|cache| cache.get(&type_id).cloned());
    if let Some((samples, rate)) = hit {
        return Ok(land_preview(&audio, ticket, samples, rate).into());
    }

    // ⛔ **Off the UI thread even so.** A file read is milliseconds, not
    // seconds — but a disk that has gone to sleep is neither, and the UI thread
    // is not the place to find out.
    let id = type_id.clone();
    let read = tauri::async_runtime::spawn_blocking(move || read_oneshot(&app, &id))
        .await
        .map_err(|_| ())?;

    let Some((samples, rate)) = read else {
        return Ok(Sounded::Heard(false));
    };
    let samples: Arc<[f32]> = Arc::from(samples);
    if let Ok(mut cache) = audio.preview_cache.lock() {
        cache.insert(type_id, (Arc::clone(&samples), rate));
    }
    Ok(land_preview(&audio, ticket, samples, rate).into())
}

/// ⛔ **Read one baked clip**, widened to the stereo the preview voice plays.
///
/// ⚠ **Resolved through Tauri rather than from the working directory.** The
/// installed application does not run from the workspace, and a path that only
/// works in `cargo run` is the shape that made the browser show nothing in the
/// shipped build once already.
/// Whether `type_id` is a stock device's id, and so a name in `assets/oneshots`.
///
/// ⛔ Gemini's review (2026-12-01), S-7: parts of lowercase letters, digits, `-` and
/// `_`, joined by single dots (`factory.accordion`), at most 64 bytes. Nothing else
/// can name a file outside the folder (no separator, no `..`, no drive), and every
/// stock id is of this shape: all 1,648 baked clips were checked against it.
fn is_stock_id(type_id: &str) -> bool {
    type_id.len() <= 64
        && type_id.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
        })
}

fn read_oneshot(app: &tauri::AppHandle, type_id: &str) -> Option<(Vec<f32>, f64)> {
    use tauri::Manager;
    let path = app
        .path()
        .resolve(
            format!("assets/oneshots/{type_id}.wav"),
            tauri::path::BaseDirectory::Resource,
        )
        .ok()
        .filter(|p| p.exists())
        // ⚠ The workspace copy, so `npm run tauri dev` works before a bundle
        // has ever been made.
        .or_else(|| {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/oneshots")
                .join(format!("{type_id}.wav"));
            p.exists().then_some(p)
        })?;

    let bytes = std::fs::read(path).ok()?;
    let (rate, mono) = decode_pcm16_mono(&bytes)?;
    let mut stereo = Vec::with_capacity(mono.len() * 2);
    for s in mono {
        stereo.push(s);
        stereo.push(s);
    }
    Some((stereo, f64::from(rate)))
}

/// ⛔ **The canonical 44-byte header this project's own baker writes.**
///
/// ⚠ Deliberately not a general WAV reader: these files are ours, written by
/// `bake-oneshots`, and a parser that accepts anything is a parser that has to
/// be defended. It refuses rather than guessing if the shape is not what was
/// baked.
fn decode_pcm16_mono(bytes: &[u8]) -> Option<(u32, Vec<f32>)> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
    let rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let bits = u16::from_le_bytes([bytes[34], bytes[35]]);
    if channels != 1 || bits != 16 {
        return None;
    }
    let data = &bytes[44..];
    let samples = data
        .chunks_exact(2)
        .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / f32::from(i16::MAX))
        .collect();
    Some((rate, samples))
}

/// ⛔ **Sound a file from the machine.**
///
/// ⚠ Decoded at the session's rate through the same reader the arrangement
/// uses, so a 44.1 kHz sample previewed in a 48 kHz session is at the pitch it
/// will be when it is dropped on a track rather than a semitone off.
#[tauri::command]
fn preview_file(audio: tauri::State<'_, Audio>, path: String) -> Sounded {
    // ⛔ See `AUDITIONS`: a file pressed after a row's render wins over it.
    let ticket = AUDITIONS.claim();
    // ⛔⛔ **THE PAGE HANDED US THIS STRING, SO IT IS NOT TRUSTED.**
    //
    // ▶ `SECURITY.md`: a path from the interface is accepted only if Wavelyne
    // already has a record of it. The record here is a folder the producer
    // picked in a **native dialog**, which a page can neither open nor choose
    // for somebody — the same argument `Session::knows` makes about a project.
    // ⚠ `knows` canonicalises, so `…/samples/../../etc/passwd` and a symlink
    // pointing out of the tree both come back `None`.
    let Some(known) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return Sounded::Heard(false);
    };
    let rate = session_rate(&audio);
    let Ok(mut source) = wavelyne_explorer::stream::Source::open_at(&known, rate) else {
        return Sounded::Heard(false);
    };
    let frames = source.frames_out();
    if frames == 0 {
        return Sounded::Heard(false);
    }
    // ⚠ **Bounded.** A producer clicking a ninety-minute recording should hear
    // the start of it, not wait for the whole thing to decode into memory.
    const MAX_SECONDS: u64 = 30;
    let wanted = usize::try_from(frames.min(u64::from(rate) * MAX_SECONDS)).unwrap_or(0);
    let channels = usize::from(source.channels().max(1));
    let mut interleaved = vec![0.0_f32; wanted * channels];
    let Ok(read) = source.read_at(0, &mut interleaved) else {
        return Sounded::Heard(false);
    };

    // ⚠ Widened to stereo, because that is the one shape the preview voice
    // plays — see `PREVIEW_CHANNELS`. A mono file is heard on both sides rather
    // than only on the left.
    let mut samples = Vec::with_capacity(read * 2);
    for frame in 0..read {
        let base = frame * channels;
        let left = interleaved.get(base).copied().unwrap_or(0.0);
        let right = if channels > 1 {
            interleaved.get(base + 1).copied().unwrap_or(left)
        } else {
            left
        };
        samples.push(left);
        samples.push(right);
    }
    land_preview(&audio, ticket, Arc::from(samples), f64::from(rate)).into()
}

/// ⛔⛔ **PLAY A `.mid` THROUGH THE DEFAULT INSTRUMENT.**
///
/// ▶ `build-explorer-prompts.md` § 4A. A `.mid` carries notes and no sound at
/// all, so previewing one means choosing an instrument for it — and the choice
/// is named once, in `wavelyne_app::preview::MIDI_DEFAULT_INSTRUMENT`.
///
/// ⛔⛔ **A SEPARATE COMMAND FROM `preview_file`, AND THAT IS THE POINT.** ▶ The
/// bug TASK-091 records — *"a `.mid` sounding the previously selected `.wav`"* —
/// is what happens when one command decides what to do from a path it sniffs.
/// Here the **caller** says which kind it selected, from `BrowseEntry::kind`
/// which the listing gave it, so a wrong kind is a wrong command rather than a
/// silently reused buffer.
///
/// ⚠ Answers the music's own length in seconds, which is **shorter than the
/// buffer** by the release tail — see `MIDI_TAIL_SECONDS`. `None` when the file
/// is not readable as MIDI.
#[tauri::command]
async fn preview_midi(audio: tauri::State<'_, Audio>, path: String) -> Result<Rendered, ()> {
    // ⛔ See `AUDITIONS`: a `.mid` pressed after a row's render wins over it.
    let ticket = AUDITIONS.claim();
    // ⛔ The same untrusted-path rule as `preview_file`: a string from the page
    // is accepted only if Wavelyne already has a record of the folder it is in.
    let Some(known) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return Ok(Rendered::Heard(None));
    };
    let rate = f64::from(session_rate(&audio));

    // ⚠ **Off the UI thread.** Reading the file is milliseconds; rendering
    // thirty seconds of piano through a modelled engine is not, and
    // `a_preview_is_a_file_read` is the note that says sync commands here run
    // on the thread that draws the window. ⛔ In its turn, and not at all once
    // a newer audition has overtaken it (`Auditions::render`).
    let rendered = tauri::async_runtime::spawn_blocking(move || {
        AUDITIONS.render(ticket, || midi_preview_of(&known, rate))
    })
    .await
    .map_err(|_| ())?;

    Ok(Rendered::of(
        rendered,
        |(samples, sample_rate, seconds, shape)| {
            (
                land_preview(&audio, ticket, Arc::from(samples), sample_rate),
                wavelyne_app::preview::MidiPreview { seconds, shape },
            )
        },
    ))
}

/// A `.mid` the explorer previews, read and played through the default instrument at `rate`.
///
/// ⛔ VB-5 (488.2): **the read is bounded** — `MAX_MIDI_BYTES`, the cap Find Similar's audition
/// and scan read through (R7-4). ▶ It was `std::fs::read`, whole: a gigabyte named `.mid` in a
/// folder the producer picked was a gigabyte in memory on a press of its row.
fn midi_preview_of(
    known: &std::path::Path,
    rate: f64,
) -> Option<(
    Vec<f32>,
    f64,
    f64,
    wavelyne_explorer::midi_preview::MidiShape,
)> {
    let bytes = wavelyne_explorer::similar::midi::read_bounded(known)?;
    wavelyne_app::preview::render_midi(&bytes, rate)
}

/// ⛔⛔ **THE ONE DOOR INTO THE PREVIEW VOICE** — R4-3, M3's closeout
/// (2026-10-31). Every audition lands here: `Auditions::land` holds its lock
/// across the check that the audition is still the newest AND the load, so
/// whatever was asked for last is what is left playing. ▶ Three auditions
/// loaded with no check, and the one that checked let a newer press in
/// between its check and its load. ⚠ `nothing_slow_holds_the_session.rs`
/// holds every caller of `load_preview` to this one.
fn land_preview(audio: &Audio, ticket: Ticket, samples: Arc<[f32]>, rate: f64) -> Heard<()> {
    AUDITIONS.land(ticket, || load_preview(audio, samples, rate))
}

/// Hand a buffer to the voice, and keep a copy for the waveform.
///
/// ⚠ **The `Arc` itself, not a slice of it.** A cached one-shot reaches the
/// voice as a pointer copy, which is the promise `OneShotCache` makes; this
/// took a slice and copied it into a fresh `Arc` every time, a hit included.
/// The one copy made here is the waveform's — see `Audio::preview_held`.
///
/// ⛔ Called by [`land_preview`] alone.
fn load_preview(audio: &Audio, samples: Arc<[f32]>, rate: f64) -> bool {
    if samples.is_empty() {
        return false;
    }
    if let Ok(mut held) = audio.preview_held.lock() {
        held.sample_rate = rate;
        held.samples.clear();
        held.samples.extend_from_slice(&samples);
    }
    audio.controls.preview.load(samples, rate);
    // ⛔ **Collected here, on the app thread.** The audio thread parks the
    // buffer it finished with rather than freeing it, because freeing is
    // allocating's twin — see `wavelyne_audio::preview`. This is the collection.
    drop(audio.controls.preview.take_retired());
    true
}

/// ⛔⛔ **PLAYS AN INTERFACE SOUND** — a dialog opening or closing, a panel
/// shown, hidden, popped out or back in, or the tick reduced motion plays
/// instead (`src/lib/interfaceSounds.ts`).
///
/// ▶ Owner, 2026-10-06: the Freally family's interface sounds, as Freally
/// Flipcopy plays them. ⛔ **Through the engine's own output, never the
/// webview's `<audio>`**, which would play on the OS default device rather than
/// the one the producer chose, and not at all under an exclusive stream.
///
/// ⚠ One atomic bit and nothing else: the page names the sound — an enum, so a
/// name the engine does not have is refused when the request is read — and the
/// live stream mixes it after the graph, never into a render or a take
/// (`wavelyne_audio::uisfx`). ⚠ **Switched off, it is dropped here**, whatever
/// the page asked: the switch is `interfaceSounds` in the stored document,
/// which [`preferences_write`] reads on every write.
#[tauri::command]
fn ui_sound_play(audio: tauri::State<'_, Audio>, sound: wavelyne_audio::uisfx::UiSound) {
    let _ = audio.controls.ui_sounds.play(sound);
}

/// ⛔⛔ **WHERE THE DRUM PACKS ARE.**
///
/// ▶ Owner instruction, 2026-09-02: *"don't forget the 'Drum Packs' and 'Drum
/// One Shots' libraries"*. Eleven kits and 407 CC0 one-shots, bundled beside the
/// application.
///
/// ⚠ **Resolved through Tauri, then the workspace — the same two steps
/// `read_oneshot` takes, for the same reason.** The installed application does
/// not run from the workspace, and a path that only works under `cargo run` is
/// exactly the shape that made the browser show nothing in the shipped build
/// once already. ⛔ And the resource is declared as `assets/kits/**` rather than
/// `../something`: a `../` in `bundle.resources` puts a literal `_up_`
/// directory in the installed tree, which is how the one-shots went missing.
fn kits_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    use tauri::Manager;
    app.path()
        .resolve("assets/kits", tauri::path::BaseDirectory::Resource)
        .ok()
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/kits"))
}

/// ⛔ **The browser's home screen** — the places, the packs, then the folders.
/// ⚠ `async`: it reads the producer's book off the disk for its counts (R4-2).
#[tauri::command(async)]
fn browser_home(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    plugins: tauri::State<'_, Plugins>,
) -> wavelyne_app::preview::Home {
    let kits = kits_dir(&app);
    // ⛔⛔ **THE SHIPPED ROOT IS RECORDED HERE, AND ONLY FROM OUR OWN PATH.**
    //
    // ▶ `preview_browse` accepts a path only if Wavelyne already has a record of
    // it, and for a producer's folder that record is a native dialog the page
    // cannot open. ⚠ **This does not weaken that**: the record below is the
    // application's own resource directory, computed by the application from its
    // own installation. The page cannot name it, add to it, or influence what is
    // inside it — see `Roots::shipped`, which keeps it out of every other answer
    // `Roots` gives so it is never listed, counted or removable.
    if let Ok(mut roots) = audio.preview_roots.lock() {
        roots.remember_shipped(&kits);
    }
    let roots = audio
        .preview_roots
        .lock()
        .ok()
        .map(|roots| roots.all().to_vec())
        .unwrap_or_default();
    let mut home = wavelyne_app::preview::home(&roots, &kits);
    // ⛔⛔ **AND THE PLUGINS COUNT COMES FROM THE SCANNER — TASK-099.**
    //
    // ⚠ **`home` cannot know this and must not guess.** It is a pure function
    // over the registry and the kit folder; what is installed on this machine is
    // the scanner's answer alone. ▶ `DrumPacks` was already special-cased here
    // for exactly the same reason — *"the packs count themselves"* — and
    // `Plugins` was left at whatever the registry said, which is always nothing.
    // ⚠ **`None`, so the count is what is INSTALLED and not what fits the
    // selected lane.** The number beside *Plugins* answers *"how many do I
    // have"*; the list inside answers *"which can go here"*. Passing the lane
    // would make the count stale the moment a producer clicked another track,
    // because the home screen is not re-read on selection.
    // ⚠ **Counted, not built.** This was `plugin_rows(index()..).len()`, which
    // constructs Wavelyne's whole roster and then a `DeviceRow` per hosted plugin
    // and a full sort, to read one number off the end and drop all of it — on
    // the UI thread, on every read of the home screen. `scanned()` is the
    // machine's plugins alone, which is exactly what "installed" means here.
    let installed = plugins
        .scan
        .scanned()
        .plugins
        .iter()
        .filter(|found| found.descriptor.format != wavelyne_host::device::PluginFormat::Stock)
        .count();
    // ⛔⛔ **AND THE PRODUCER'S STARS AND SOUNDS COUNT THEMSELVES** — TASK-382,
    // for the reason `Plugins` does: `home` is a pure function over the roster,
    // and what this person kept is their book's answer alone.
    let book = wavelyne_app::soundbook::load();
    for row in &mut home.places {
        let count = match row.place {
            wavelyne_app::preview::Place::Plugins => installed,
            wavelyne_app::preview::Place::Starred => book.stars.len(),
            wavelyne_app::preview::Place::Sounds => book.sounds.len(),
            _ => continue,
        };
        row.count = u32::try_from(count).unwrap_or(u32::MAX);
    }
    home
}

/// ⛔⛔ **THE TWO TAG AXES, FOR DRAWING THE FILTER.**
///
/// ▶ TASK-091B. The families that have something in them, and every role.
///
/// ⚠ **Answered once when the panel opens, not per keystroke.** The narrowing
/// itself happens on the page against tags already on each row — see
/// `DeviceRow::family` and `DeviceRow::roles`. This command only says which
/// pills to draw.
#[tauri::command]
fn browser_axes() -> wavelyne_app::tags::Axes {
    wavelyne_app::tags::axes()
}

/// ⛔⛔ **WHAT SETTINGS ▸ EXPORT OFFERS — TASK-097A.**
///
/// ⚠ **The formats, the rates and the depths, from the one place each already
/// lives.** A picker with its own copy of the rate list will offer a rate the
/// engine refuses, and the failure lands at the end of a bounce rather than in
/// the menu.
#[tauri::command]
fn export_options() -> wavelyne_app::exporting::Options {
    wavelyne_app::exporting::options()
}

/// ⛔ **What is inside one place.**
///
/// ⛔⛔ **`Plugins` COMES FROM THE SCANNER, AND UNTIL TASK-099 IT CAME FROM
/// NOWHERE.** This answered empty and said so in a comment — *"that list comes
/// from the scanner, and the panel already has it"* — which was true of Settings
/// ▸ Plugins and false of the browser, where the category sat in the list
/// advertising **0** over a machine with 59 plugins installed.
///
/// ▶ Owner, 2026-09-04: *"it shows i have 0 Plugins, but i have plenty of them
/// that have been scanned"*. ⚠ A category that is drawn must be answered; the
/// alternative was to stop drawing it, and a producer with 59 plugins wants to
/// browse them where they browse everything else.
///
/// ⚠ `async`: the Starred place reads the producer's book off the disk (R4-2).
#[tauri::command(async)]
fn browser_place(
    place: wavelyne_app::preview::Place,
    // ⛔⛔ **WHICH LANE IS SELECTED, OR NOTHING.**
    //
    // ▶ Owner, 2026-09-04: *"it just depends on which lane is selected"*.
    // ⚠ **A parameter rather than something the backend looks up**, because a
    // selection is not a property of the project — `state/across.ts` says so and
    // the `.wavelyne` file does not carry one. The page owns it, so the page sends
    // it.
    lane: Option<wavelyne_project::track::TrackKind>,
    plugins: tauri::State<'_, Plugins>,
) -> Vec<wavelyne_app::preview::DeviceRow> {
    if place == wavelyne_app::preview::Place::Plugins {
        return wavelyne_app::preview::plugin_rows(&plugins.scan.index().plugins, lane);
    }
    // ⛔ **The stars are the producer's book** (TASK-382), each drawn as its
    // shelf's own row. ⚠ `Sounds` answers no device rows: a saved sound is not a
    // device yet, and the page draws the book's sounds itself.
    if place == wavelyne_app::preview::Place::Starred {
        return wavelyne_app::preview::starred_rows(&wavelyne_app::soundbook::load().stars);
    }
    // ⚠ **Wavelyne's own are never filtered out**, only reported as a mismatch —
    // owner: *"you do not have to have the audio effects not show up if you have
    // a MIDI track selected, i just wanted that for 'VST's/CLAP plugins"*.
    wavelyne_app::preview::devices_in(place)
}

// ── ⛔⛔ THE INSTRUMENT BROWSER — TASK-382, FR-102, FR-102A, § 8.13 ──────────
//
// ▶ Owner, 2026-10-28: *"Wavelyne's own UI on `freally-library`'s browser and
// audition"*; 2026-10-30: PACK stays, in the browser — *"up to 25 one-shots
// from any of the 1,648 instruments, auditioned, swapped and exported"*. The
// rules each command keeps live in `wavelyne_app::{preview, soundbook, pack}`;
// these are the doors. ⛔ **None takes a path**: the book is a document in the
// data folder, and the export's folder comes from the operating system's own
// dialog.

/// ⛔ **The PACK rack**, held for the session — `wavelyne_app::pack::Rack`.
#[derive(Default)]
struct Browsing {
    pack: Mutex<wavelyne_app::pack::Rack>,
}

/// ⚠ The rack, whatever a panicking holder left it as: a slot was pushed or
/// it was not, so a poisoned lock still holds whole slots.
fn rack(browsing: &Browsing) -> std::sync::MutexGuard<'_, wavelyne_app::pack::Rack> {
    browsing
        .pack
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// ⛔ **What this producer keeps** — their stars and saved sounds.
///
/// ⛔ **`async`, as is every command of the book** (R4-2, M3's closeout): each
/// reads or writes a document on disk, and a sync command runs on the thread
/// that draws the window.
#[tauri::command(async)]
fn browser_library() -> wavelyne_app::soundbook::Soundbook {
    wavelyne_app::soundbook::load()
}

/// ⛔ **Star an instrument, or lift its star** — the whole book back.
/// ⚠ `async`: it writes the book (R4-2).
#[tauri::command(async)]
fn browser_star(
    type_id: String,
    starred: bool,
) -> Result<wavelyne_app::soundbook::Soundbook, String> {
    wavelyne_app::soundbook::update(|book| wavelyne_app::soundbook::star(book, &type_id, starred))
}

/// ⛔⛔ **SAVE A SOUND** — the selected track's instrument with its settings
/// as they are now, under the name and the folder the producer typed.
///
/// ⚠ **A recipe line** (`recipe::of`), so the book holds what the rack's own
/// *Copy recipe* would: the settings, no state blob, no path. A hosted plugin
/// has no line and is refused by name.
///
/// ⛔⛔ **SP4 — the instrument is cloned out and its line made OUTSIDE the
/// session's lock, off the window's thread** (R4-2, M3's closeout). ▶ The line
/// was made inside `with_session` on the thread that draws the window, and
/// `recipe::of` BUILDS the instrument to read it back — a second and a half for
/// an `Wavelyne Modelled Synth` — so the window froze and every other command waited.
#[tauri::command(async)]
fn sound_save(
    project: tauri::State<'_, Project>,
    track: String,
    name: String,
    category: String,
) -> Result<wavelyne_app::soundbook::Soundbook, String> {
    let track_id = parse_track(&track)?;
    let device = with_session(&project, |session| {
        let found = session
            .project()
            .track(track_id)
            .ok_or_else(|| "that track is not in the project".to_owned())?;
        found
            .chain
            .instrument_index()
            .and_then(|at| found.chain.devices.get(at))
            .cloned()
            .ok_or_else(|| "that track has no instrument to save".to_owned())
    })??;
    let line = wavelyne_app::recipe::of(&device).ok_or_else(|| {
        "only one of Wavelyne's own instruments can be saved as a sound".to_owned()
    })?;
    wavelyne_app::soundbook::update(|book| {
        wavelyne_app::soundbook::save(book, &name, &category, &line).map(|_| ())
    })
}

/// ⛔ **Forget a saved sound** — the book only; nothing on a track changes.
/// ⚠ `async`: it writes the book (R4-2).
#[tauri::command(async)]
fn sound_remove(sound: String) -> Result<wavelyne_app::soundbook::Soundbook, String> {
    wavelyne_app::soundbook::update(|book| {
        wavelyne_app::soundbook::remove(book, &sound);
        Ok(())
    })
}

/// ⛔ **A saved sound's instrument and settings**, read back through the recipe
/// reader — every rule it enforces, on a line from a file.
fn sound_settings(sound: &str) -> Result<(String, Vec<f64>), String> {
    let book = wavelyne_app::soundbook::load();
    let found = wavelyne_app::soundbook::find(&book, sound)
        .ok_or_else(|| "that sound is not in the library".to_owned())?;
    wavelyne_app::recipe::read(&found.recipe)
}

/// ⛔⛔ **PUT A SAVED SOUND ON A TRACK** — the instrument and its settings as
/// ONE undo step: `device_add`'s own road, with the settings on the device
/// before it is committed rather than knob by knob after it.
#[tauri::command]
async fn sound_add(
    app: tauri::AppHandle,
    track: String,
    sound: String,
    at: u32,
) -> Result<wavelyne_app::SeamState, String> {
    let (type_id, settings) = sound_settings(&sound)?;
    // ⚠ Off the runtime that answers commands — see `device_add`'s measurement.
    tauri::async_runtime::spawn_blocking(move || {
        device_add_now(&app, &track, &type_id, at, settings)
    })
    .await
    .map_err(|_| "adding the sound did not finish".to_owned())?
}

/// ⛔ **Where the transport is, in project ticks** — the playhead a phrase
/// starts from.
fn playhead_tick(audio: &Audio) -> u64 {
    audio.controls.position() / wavelyne_audio::transport::SUBTICKS_PER_TICK
}

/// ⛔ **The selected track's phrase from the playhead**, or `None` — read under
/// the session's lock and handed out, so the render runs without it.
fn phrase_of(
    audio: &Audio,
    project: &Project,
    track: &str,
) -> Option<wavelyne_app::preview::Phrase> {
    let track_id = parse_track(track).ok()?;
    let from = playhead_tick(audio);
    with_session(project, |session| {
        wavelyne_app::preview::track_phrase(session.project(), track_id, from)
    })
    .ok()
    .flatten()
}

/// ⛔⛔ **WHICH AUDITION WAS ASKED FOR LAST — THE BACKEND'S HALF OF THE PAGE'S
/// TICKET** (TASK-382).
///
/// ▶ A render through a track takes a moment, and the pointer resting on one
/// row after another starts one per row. They finish in whatever order the
/// renderer's lock is taken, so a slow one for a row the producer has already
/// left could load into the voice AFTER the row they are on — the page's
/// ticket (`state/preview.ts`) keeps the label right, and nothing kept the
/// SOUND right. ⚠ Every audition claims a ticket as it starts; a render runs
/// and loads only if nothing was asked for since — and the check and the load
/// are one step (`wavelyne_app::auditions`, R4-3).
static AUDITIONS: Auditions = Auditions::new();

/// ⛔⛔ **MOVING ONTO AN INSTRUMENT PLAYS THE TRACK'S OWN MIDI THROUGH IT** —
/// FR-102. A stretch of `track`'s own notes from the playhead, rendered through
/// the row's instrument by `freally-library`'s renderer and handed to the
/// preview voice — never added to the track, never on the audio thread.
///
/// ⚠ `null` when the track has nothing to play; the page then plays the
/// instrument's own note, the audition it always had. ⛔ A render a newer
/// audition overtook answers `Overtaken`, never `null` — the page must not
/// fall back over the newer press (R4-3) — and never a refused call either
/// (F2P-1, round two).
#[tauri::command]
async fn preview_on_track(
    app: tauri::AppHandle,
    type_id: String,
    track: String,
) -> Result<Rendered, ()> {
    use tauri::Manager;
    let ticket = AUDITIONS.claim();
    let audio = app.state::<Audio>();
    let project = app.state::<Project>();
    let Some(phrase) = phrase_of(&audio, &project, &track) else {
        return Ok(Rendered::Heard(None));
    };
    let rate = f64::from(session_rate(&audio));
    let preview = wavelyne_app::preview::phrase_preview(&phrase);
    let rendered = tauri::async_runtime::spawn_blocking(move || {
        AUDITIONS.render(ticket, || {
            wavelyne_app::preview::hear_phrase(&type_id, None, &phrase, rate)
        })
    })
    .await
    .map_err(|_| ())?;
    Ok(land_rendered(&audio, ticket, rendered, rate, preview))
}

/// ⛔⛔ **ONE CLIP, HEARD ALONE** — TASK-437S (FL Studio's playback tool, by function): an audio
/// clip's samples from where it starts in its file, or a pattern clip's notes through its
/// track's instrument, into the preview voice — the browser's audition door, never the
/// transport. ⚠ `null` when the clip has nothing to hear (a blank one, a file that has moved).
#[tauri::command]
async fn preview_clip(app: tauri::AppHandle, clip: String) -> Result<Rendered, ()> {
    preview_audition(&app, |song| {
        wavelyne_app::clipaudition::clip_audition(song, &clip).ok()
    })
    .await
}

/// ⛔⛔ **A PICKER ENTRY, HEARD FROM THE LIST** — TASK-437S: `clipaudition::palette_audition`
/// into the preview voice, as [`preview_clip`] does — nothing placed.
#[tauri::command]
async fn preview_palette(
    app: tauri::AppHandle,
    kind: wavelyne_app::palette::PaletteKind,
    id: String,
) -> Result<Rendered, ()> {
    preview_audition(&app, |song| {
        wavelyne_app::clipaudition::palette_audition(song, kind, &id).ok()
    })
    .await
}

/// The body of [`preview_clip`] and [`preview_palette`]: the ticket claimed first, the audition
/// `ask` names read under the session's lock, rendered without it and landed in the preview
/// voice. ⚠ `ask` answering `None` is `Heard(None)`: nothing to hear.
async fn preview_audition<F>(app: &tauri::AppHandle, ask: F) -> Result<Rendered, ()>
where
    F: FnOnce(&wavelyne_project::Project) -> Option<wavelyne_app::clipaudition::ClipAudition>,
{
    use tauri::Manager;
    let ticket = AUDITIONS.claim();
    let audio = app.state::<Audio>();
    let project = app.state::<Project>();
    let Some(asked) = with_session(&project, |session| ask(session.project()))
        .ok()
        .flatten()
    else {
        return Ok(Rendered::Heard(None));
    };
    let rate = f64::from(session_rate(&audio));
    let preview = asked.preview();
    let rendered = tauri::async_runtime::spawn_blocking(move || {
        AUDITIONS.render(ticket, || asked.render(rate))
    })
    .await
    .map_err(|_| ())?;
    Ok(land_rendered(&audio, ticket, rendered, rate, preview))
}

/// ⛔ **A finished audition render into the preview voice**, through
/// [`land_preview`] — unless a newer audition was asked for, which owns the
/// voice now. `Heard(None)`: it rendered nothing to play. ⛔ `Overtaken`: a
/// newer audition overtook it — not *"nothing to play"* (R4-3), and not a
/// refused call (F2P-1, round two).
fn land_rendered(
    audio: &Audio,
    ticket: Ticket,
    rendered: Heard<Vec<f32>>,
    rate: f64,
    preview: wavelyne_app::preview::MidiPreview,
) -> Rendered {
    Rendered::of(rendered, |samples| {
        (
            land_preview(audio, ticket, Arc::from(samples), rate),
            preview,
        )
    })
}

/// ⛔⛔ **HEAR A SAVED SOUND** — through `track`'s own notes when it has some,
/// otherwise on its instrument's own note; with the sound's settings either
/// way. ⚠ No notes in the answer means the latter: the page draws a waveform.
#[tauri::command]
async fn preview_sound(
    app: tauri::AppHandle,
    sound: String,
    track: Option<String>,
) -> Result<Rendered, ()> {
    use tauri::Manager;
    let ticket = AUDITIONS.claim();
    let audio = app.state::<Audio>();
    let project = app.state::<Project>();
    let Ok((type_id, settings)) = sound_settings(&sound) else {
        return Ok(Rendered::Heard(None));
    };
    let phrase = track
        .as_deref()
        .and_then(|track| phrase_of(&audio, &project, track));
    let rate = f64::from(session_rate(&audio));
    let preview = phrase.as_ref().map_or_else(
        wavelyne_app::preview::MidiPreview::default,
        wavelyne_app::preview::phrase_preview,
    );
    let rendered = tauri::async_runtime::spawn_blocking(move || {
        AUDITIONS.render(ticket, || match phrase {
            Some(phrase) => {
                wavelyne_app::preview::hear_phrase(&type_id, Some(&settings), &phrase, rate)
            }
            None => wavelyne_app::preview::hear_alone(&type_id, &settings, rate),
        })
    })
    .await
    .map_err(|_| ())?;
    Ok(land_rendered(&audio, ticket, rendered, rate, preview))
}

/// ⛔ **The PACK rack as the page sees it.**
#[tauri::command]
fn pack_view(browsing: tauri::State<'_, Browsing>) -> wavelyne_app::pack::PackView {
    rack(&browsing).view()
}

/// ⛔⛔ **A ONE-SHOT OF AN INSTRUMENT INTO THE RACK** — rendered off the
/// runtime by MIDI Master's own slot renderer. ⚠ `None` is *"it made no sound
/// to keep"*; a full rack is refused by name before anything is rendered.
#[tauri::command]
async fn pack_add(
    app: tauri::AppHandle,
    type_id: String,
) -> Result<Option<wavelyne_app::pack::PackView>, String> {
    use tauri::Manager;
    let browsing = app.state::<Browsing>();
    rack(&browsing).has_room()?;
    let rate = f64::from(session_rate(&app.state::<Audio>()));
    let slot =
        tauri::async_runtime::spawn_blocking(move || wavelyne_app::pack::render(&type_id, rate))
            .await
            .map_err(|_| "rendering the one-shot did not finish".to_owned())?;
    let Some(slot) = slot else {
        return Ok(None);
    };
    let mut held = rack(&browsing);
    held.push(slot)?;
    Ok(Some(held.view()))
}

/// ⛔⛔ **SWAP** — another take of the slot's own instrument, where it was.
#[tauri::command]
async fn pack_swap(
    app: tauri::AppHandle,
    index: u32,
) -> Result<Option<wavelyne_app::pack::PackView>, String> {
    use tauri::Manager;
    let browsing = app.state::<Browsing>();
    let at = index as usize;
    let (held, was) = {
        let rack = rack(&browsing);
        rack.slot(at)
            .cloned()
            .zip(rack.tag(at))
            .ok_or_else(|| "that slot is not in the pack".to_owned())?
    };
    let rate = f64::from(session_rate(&app.state::<Audio>()));
    let swapped =
        tauri::async_runtime::spawn_blocking(move || wavelyne_app::pack::swapped(&held, rate))
            .await
            .map_err(|_| "rendering the swap did not finish".to_owned())?;
    let Some(swapped) = swapped else {
        return Ok(None);
    };
    let mut current = rack(&browsing);
    // ⚠ The rack may have changed while it rendered (a removal above the
    // slot): the swap lands only on the SLOT it re-rolled — by its tag, never
    // by the preset at the index, which a second slot of the same preset can
    // have moved into (S4-4, M3's closeout).
    if !current.swap(at, &was, swapped) {
        return Err("the pack changed while that slot was being swapped — try again".to_owned());
    }
    Ok(Some(current.view()))
}

/// Take a slot out of the rack.
#[tauri::command]
fn pack_remove(browsing: tauri::State<'_, Browsing>, index: u32) -> wavelyne_app::pack::PackView {
    let mut held = rack(&browsing);
    held.remove(index as usize);
    held.view()
}

/// ⛔ **Audition a slot** through the browser's own preview voice.
#[tauri::command]
fn pack_play(
    audio: tauri::State<'_, Audio>,
    browsing: tauri::State<'_, Browsing>,
    index: u32,
) -> Sounded {
    // ⛔ See `AUDITIONS`: a slot pressed after a row's render wins over it.
    let ticket = AUDITIONS.claim();
    let Some((samples, rate)) = rack(&browsing)
        .slot(index as usize)
        .map(|slot| (Arc::clone(&slot.samples), slot.sample_rate))
    else {
        return Sounded::Heard(false);
    };
    land_preview(&audio, ticket, samples, rate).into()
}

/// ⛔⛔ **EXPORT THE PACK** — every one-shot as a WAV, into a folder the
/// producer picks in the operating system's own dialog. ⚠ It takes no path;
/// it writes beside nothing it did not create (`pack::write_into` never writes
/// over a file that is there). `None` is a cancelled dialog.
///
/// ⛔ **`async` — IT6**: a native dialog is never opened from the main thread.
#[tauri::command(async)]
fn pack_export(
    app: tauri::AppHandle,
    browsing: tauri::State<'_, Browsing>,
) -> Result<Option<u32>, String> {
    // ⚠ The files are made before the dialog, so a cancelled export cost a
    // render of nothing and an empty rack never opens one.
    let files = rack(&browsing).files()?;
    if files.is_empty() {
        return Err("The pack is empty.".to_owned());
    }
    let Some(folder) = pick_folder(&app) else {
        return Ok(None);
    };
    wavelyne_app::pack::write_into(&folder, &files).map(Some)
}

/// ⛔ **Stop browsing a folder**, without touching anything on disk.
/// ⚠ `async`: it answers the home screen, which reads the producer's book off
/// the disk for its counts (R4-2).
#[tauri::command(async)]
fn browser_forget(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    plugins: tauri::State<'_, Plugins>,
    path: String,
) -> wavelyne_app::preview::Home {
    if let Ok(mut roots) = audio.preview_roots.lock() {
        // ⚠ Written back only when a row actually left, so a right-click on
        // something already gone does not rewrite the document.
        if roots.forget(&path) {
            wavelyne_app::preview::write_roots(&roots);
        }
    }
    browser_home(app, audio, plugins)
}

/// ⛔⛔ **CHOOSE A FOLDER TO BROWSE, IN A NATIVE DIALOG.**
///
/// ▶ This is the command that creates the record everything else is checked
/// against. It **takes no path**: a page cannot pick a folder for somebody, and
/// the whole security argument for `preview_browse` and `preview_file` rests on
/// this being the only way a root gets in.
// ⛔ `async` — IT6: it opens a native dialog, which must never be opened from the main thread.
#[tauri::command(async)]
fn preview_pick_root(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    plugins: tauri::State<'_, Plugins>,
) -> wavelyne_app::preview::Home {
    if let Some(chosen) = pick_folder(&app) {
        if let Ok(mut roots) = audio.preview_roots.lock() {
            // ⚠ **`remember` refuses past `MAX_ROOTS_ADDED`**, and answers
            // `None` for that and for a path that is not a directory alike.
            // Nothing is written when nothing was added.
            if roots.remember(&chosen).is_some() {
                wavelyne_app::preview::write_roots(&roots);
            }
        }
    }
    // ⚠ **The home screen, not a listing.** Adding a folder puts its NAME
    // on the home screen; opening it is a separate click — which is what
    // *"it adds just the name of the folder below that button"* describes.
    browser_home(app, audio, plugins)
}

/// ⛔ **List a folder the producer has already reached.**
///
/// ⚠ Gated on the recorded roots exactly as `preview_file` is: a path that does
/// not resolve inside a chosen folder lists nothing.
#[tauri::command]
fn preview_browse(
    audio: tauri::State<'_, Audio>,
    path: String,
) -> wavelyne_app::preview::BrowseListing {
    let known = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path));
    listing_for(&audio, known)
}

/// ⛔⛔ **INDEX A FOLDER'S WAVEFORMS, WITH A BAR THAT IS A NUMBER.**
///
/// ▶ TASK-092: *"a determinate indexing bar with a file count — **never** an
/// indeterminate spinner."* This is the driver for
/// [`wavelyne_explorer::index::Indexing`], and it is what makes the peak cache
/// worth having: without it every waveform is read the first time a producer
/// happens to look at that file, which is the moment they are least willing to
/// wait.
///
/// ⛔⛔ **THE TOTAL IS COUNTED BEFORE ANY FILE IS READ**, which is the whole of
/// the progress rule. The walk that finds the files is a directory listing —
/// microseconds — and the reads that follow are the slow part. Counting first
/// is what makes the bar honest from its first frame instead of growing its own
/// denominator as it goes, which reads as a bar going backwards.
///
/// ⚠ **`async`, so the window does not freeze.** Reading four hundred one-shots
/// is seconds of work, and a synchronous `#[tauri::command]` runs on the UI
/// thread — the same defect that made `device_add` freeze the application for
/// over a second per press.
///
/// ⚠ **Only files Wavelyne already has a record of.** The folder is checked
/// through `Roots::knows` exactly as `preview_browse` is: a path from the page
/// is not a permission.
#[tauri::command(async)]
fn preview_index(
    audio: tauri::State<'_, Audio>,
    path: String,
) -> wavelyne_explorer::index::Indexing {
    let Some(folder) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return wavelyne_explorer::index::Indexing::start(0);
    };

    // ⛔ **The count first.** See the note above.
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| AUDIBLE.contains(&e.to_ascii_lowercase().as_str()))
        })
        .collect();

    let mut progress = wavelyne_explorer::index::Indexing::start(files.len());
    publish_indexing(&audio, &progress);
    for file in files {
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        // ⚠ **A file already cached is still a step.** Skipping it silently
        // would make the bar jump, and the producer cannot tell a fast file
        // from a skipped one — the bar is about the walk, not about the work.
        let cached = audio
            .peaks
            .lock()
            .ok()
            .is_some_and(|mut cache| cache.get(&file).is_some());
        if !cached {
            if let Ok(peaks) = wavelyne_explorer::peaks::scan(&file) {
                if let Ok(mut cache) = audio.peaks.lock() {
                    cache.insert(&file, peaks);
                }
            }
            // ⚠ A file that will not decode is counted and passed over. It is
            // not an error the producer caused, and stopping the whole pass on
            // one bad file would be the worst possible answer to it.
        }

        progress.advance(&name);
        // ⚠ **Written per file so the bar moves**, and read by `preview_indexing`
        // at the page's own rate. See [`Audio::indexing`] for why this is a poll.
        publish_indexing(&audio, &progress);
    }
    progress
}

/// ⛔ **What the indexing pass is doing**, for a bar that is a number.
///
/// ⚠ **Cheap on purpose.** The page asks four times a second while a pass is
/// running and not at all when one is not — see `state/preview.ts`.
#[tauri::command]
fn preview_indexing(audio: tauri::State<'_, Audio>) -> wavelyne_explorer::index::Indexing {
    audio
        .indexing
        .lock()
        .map(|held| held.clone())
        .unwrap_or_default()
}

/// Records where the pass has got to. ⚠ A lock that cannot be taken loses one
/// frame of a progress bar, which is not worth a panic.
fn publish_indexing(
    audio: &tauri::State<'_, Audio>,
    progress: &wavelyne_explorer::index::Indexing,
) {
    if let Ok(mut held) = audio.indexing.lock() {
        *held = progress.clone();
    }
}

/// The file extensions the preview can actually decode.
///
/// ⚠ **What the decoder handles, not what a producer owns.** Listing an `.mp3`
/// that cannot be played would be a row that does nothing, which is worse than
/// not showing it — and `Live-To-Do.md` records that only WAVE is decoded.
const AUDIBLE: &[&str] = &["wav", "wave"];

/// ⛔ **The note files the browser lists.**
///
/// ▶ `build-explorer-prompts.md` § 4A: a `.mid` *"plays with a 'default' sound
/// like in Ableton"*. Before EXP-06 they were not listed at all, so a folder of
/// MIDI loops looked empty — and § 9 gate 19, *"selecting a `.mid` after a
/// `.wav` plays the `.mid`"*, could not fail because there was nothing to
/// select. ⚠ Read by `wavelyne_explorer::smf`, which is Wavelyne's own reader.
const NOTED: &[&str] = &["mid", "midi"];

/// Builds a listing for `folder`, or the empty one.
fn listing_for(
    audio: &tauri::State<'_, Audio>,
    folder: Option<std::path::PathBuf>,
) -> wavelyne_app::preview::BrowseListing {
    let has_root = audio
        .preview_roots
        .lock()
        .ok()
        .is_some_and(|roots| !roots.all().is_empty());
    let Some(folder) = folder else {
        return wavelyne_app::preview::BrowseListing {
            has_root,
            ..wavelyne_app::preview::BrowseListing::default()
        };
    };

    let mut entries: Vec<wavelyne_app::preview::BrowseEntry> = Vec::new();
    if let Ok(read) = std::fs::read_dir(&folder) {
        for item in read.flatten() {
            let path = item.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            // ⚠ Hidden entries stay hidden. A sample library is full of
            // `.DS_Store` and `.git`, and none of it is a sound.
            if name.starts_with('.') {
                continue;
            }
            use wavelyne_app::preview::EntryKind;
            let kind = if item.file_type().is_ok_and(|kind| kind.is_dir()) {
                EntryKind::Folder
            } else {
                let extension = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase)
                    .unwrap_or_default();
                if AUDIBLE.contains(&extension.as_str()) {
                    EntryKind::Audio
                } else if NOTED.contains(&extension.as_str()) {
                    EntryKind::Midi
                } else {
                    continue;
                }
            };
            entries.push(wavelyne_app::preview::BrowseEntry {
                name: name.to_owned(),
                path: path.to_string_lossy().into_owned(),
                kind,
            });
        }
    }
    // ⚠ Folders first, then files, each alphabetically and case-insensitively —
    // a library sorted by byte value puts `Zap` before `apple`.
    entries.sort_by(|a, b| {
        b.kind
            .is_folder()
            .cmp(&a.kind.is_folder())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    // ⚠ The parent is offered only while it is still inside a chosen root, so
    // "up" can never walk out of what the producer picked.
    let parent = folder
        .parent()
        .and_then(|up| {
            audio
                .preview_roots
                .lock()
                .ok()
                .and_then(|roots| roots.knows(up))
        })
        .map(|up| up.to_string_lossy().into_owned());

    wavelyne_app::preview::BrowseListing {
        path: folder.to_string_lossy().into_owned(),
        parent,
        entries,
        has_root,
    }
}

/// Start the preview, from wherever the playhead is.
#[tauri::command]
fn preview_play(audio: tauri::State<'_, Audio>) {
    audio.controls.preview.play();
}

/// ⚠ **Holds where it is** — distinct from stop, which rewinds.
#[tauri::command]
fn preview_pause(audio: tauri::State<'_, Audio>) {
    audio.controls.preview.pause();
}

/// ⛔ **Play from a point on the waveform.** `fraction` is 0…1 across it.
#[tauri::command]
fn preview_seek(audio: tauri::State<'_, Audio>, fraction: f64) {
    audio.controls.preview.seek(fraction);
    audio.controls.preview.play();
}

/// The same without re-triggering, for a drag along the waveform.
#[tauri::command]
fn preview_scrub(audio: tauri::State<'_, Audio>, fraction: f64) {
    audio.controls.preview.scrub(fraction);
}

/// Stop it and rewind.
#[tauri::command]
fn preview_stop(audio: tauri::State<'_, Audio>) {
    stop_preview(&audio.controls.preview);
}

/// ⛔ **The voice stopped and rewound — and a stop is the newest audition**
/// (R5-2, M3's closeout, 2026-10-31). ▶ It claimed nothing, so a render
/// through a track still going when the pointer left its row passed
/// `still_wanted` and loaded after the stop: the row left behind played
/// anyway. ⚠ The page claims its own ticket in `previewStop` for the same.
///
/// ⛔ **And it lands through the landing's lock** (R4-3): a render that had
/// checked it was wanted just before the stop finishes its load first, and the
/// stop then stops it — never the other way round.
fn stop_preview(preview: &wavelyne_audio::preview::Preview) {
    let stop = AUDITIONS.claim();
    let _ = AUDITIONS.land(stop, || {
        preview.stop();
        true
    });
}

/// ⚠ Owner instruction: *"loop button that can be enabled/disabled"*.
#[tauri::command]
fn preview_set_looping(audio: tauri::State<'_, Audio>, looping: bool) {
    audio.controls.preview.set_looping(looping);
}

/// ⚠ Owner instruction: *"Left arrow plays the instrument/sample backwards,
/// Right arrow plays the instrument/sample forwards"*.
#[tauri::command]
fn preview_set_reverse(audio: tauri::State<'_, Audio>, reverse: bool) {
    audio.controls.preview.set_direction(if reverse {
        wavelyne_audio::preview::Direction::Reverse
    } else {
        wavelyne_audio::preview::Direction::Forward
    });
}

/// ⛔ **What it is doing** — the playhead, the coloured fill and the seconds all
/// come from here.
#[tauri::command]
fn preview_state(audio: tauri::State<'_, Audio>) -> wavelyne_app::preview::PreviewState {
    let preview = &audio.controls.preview;
    wavelyne_app::preview::PreviewState {
        playing: preview.is_playing(),
        looping: preview.is_looping(),
        reverse: preview.direction() == wavelyne_audio::preview::Direction::Reverse,
        position: preview.position() as u64,
        frames: preview.frames() as u64,
        sample_rate: preview.sample_rate(),
        generation: preview.generation(),
    }
}

/// ⛔ **The waveform**, at whatever width the panel has.
///
/// ⚠ Computed here rather than shipping the samples to the webview: a
/// four-second stereo buffer is 1.5 MB and four hundred columns of min and max
/// is three kilobytes, and the panel asks again on every resize.
#[tauri::command]
fn preview_shape(
    audio: tauri::State<'_, Audio>,
    columns: u32,
) -> wavelyne_app::preview::PreviewShape {
    let Ok(held) = audio.preview_held.lock() else {
        return wavelyne_app::preview::PreviewShape::default();
    };
    // ⚠ **One reducer, shared with its own tests.** A second copy of the
    // min/max walk here is a second thing to get wrong, and the one with tests
    // on it would not be the one the product used.
    wavelyne_app::preview::PreviewShape::of(
        &held.samples,
        wavelyne_audio::preview::PREVIEW_CHANNELS,
        held.sample_rate,
        columns.clamp(1, 4_096) as usize,
    )
}

/// Turns monitoring on or off for a track.
#[tauri::command]
fn mixer_set_monitor(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    monitor: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    commit_and_reproject(
        &audio,
        &project,
        wavelyne_project::ops::set_track_flag(
            id,
            wavelyne_project::op::TrackField::Monitor,
            monitor,
        ),
    )
}

/// ⛔⛔ **EVERY OUTPUT THIS MACHINE HAS, AND WHAT WAVELYNE WOULD DO WITH IT** —
/// TASK-097B.
///
/// ▶ **The first caller `device::enumerate` has ever had.** Sixty lines that
/// walk every host and every device, describe their rates and their buffer
/// ranges and answer a `DeviceList` — built, gated, and reachable from nothing.
/// The ninth instance of this product's signature defect, and the roadmap
/// refused to tick TASK-097B's box because of it.
///
/// ⚠ **`resolve` is asked here too**, so the panel can say which rung the ladder
/// would grant and **why** — the trade between latency and sharing the device is
/// the producer's to make, and a screen showing only the mode has given them the
/// answer without the question.
#[tauri::command(async)]
fn audio_devices(audio: tauri::State<'_, Audio>) -> wavelyne_app::AudioDevices {
    let settings = wavelyne_app::audio::read();
    let list = wavelyne_audio::device::enumerate();
    let rate = session_rate(&audio);

    // ⚠ The device that is actually open, which is not always the one that was
    // asked for — see `Engine::start`.
    let (running, playing, playing_period) =
        audio.health.lock().map_or((None, None, None), |health| {
            (
                health.device.clone(),
                health.granted,
                health.low_latency_period,
            )
        });

    // ⚠ One list, split by direction here — `DeviceList` carries both because a
    // failure to enumerate is a failure for both.
    let (outputs, inputs): (Vec<_>, Vec<_>) = list
        .devices
        .into_iter()
        .partition(|device| device.direction == wavelyne_audio::device::Direction::Output);

    // ⛔ **What the ladder WOULD grant**, asked of the device that is open.
    let granted = outputs
        .iter()
        .find(|device| running.as_deref() == Some(device.name.as_str()))
        .or_else(|| outputs.iter().find(|device| device.is_default))
        .and_then(|device| {
            wavelyne_audio::device::resolve(
                device,
                rate,
                wavelyne_audio::graph::MAX_BLOCK_FRAMES as u32,
                settings.share_mode(),
                None,
            )
            .ok()
        })
        .map(|stream| stream.granted);

    // ⛔⛔ **A DEVICE THAT IS OPEN IS ASKED; ONLY A CLOSED ONE IS PREDICTED.**
    //
    // ▶ **The first fix here corrected the ladder's answer from the engine, and
    // a correction can only ever SUBTRACT from a prediction it did not make.**
    // It caught *"Low latency, shared"* over an ordinary stream and missed the
    // opposite — which is the case on the development machine: both endpoints
    // advertise a 480-frame minimum against a 128-frame threshold, so
    // `negotiate` predicts `Shared / LowLatencyTooSlow`, and
    // `InitializeSharedAudioStream` opens anyway. The panel called the device
    // shared while a low-latency stream was playing through it.
    //
    // ⛔ **So there is no correction any more.** `Engine::granted` records what
    // happened and wins outright for the running device; `negotiate` keeps
    // exactly one honest job — saying what a device that is **not** open would
    // probably give.
    //
    // ⚠ **And when nothing is playing, the prediction is labelled as one.** With
    // no engine running — the device failed to open, or a reopen is in flight —
    // `negotiate` can still answer `LowLatencyShared / LowLatencyOffered`, and
    // rendering that beside a failure banner reads as *"a low-latency stream is
    // running"* when nothing is. ▶ `LowLatencyUnknown` is the honest reason for
    // a rung nothing has taken. Found by `/code-review`.
    let granted = playing.or_else(|| {
        granted.map(|predicted| {
            if predicted.mode == wavelyne_audio::device::ShareMode::LowLatencyShared {
                wavelyne_audio::device::Granted {
                    mode: wavelyne_audio::device::ShareMode::Shared,
                    reason: wavelyne_audio::device::ModeReason::LowLatencyUnknown,
                    shares_the_device: true,
                }
            } else {
                predicted
            }
        })
    });

    wavelyne_app::AudioDevices {
        outputs,
        inputs,
        // ⚠ Reported so a machine whose host refused to answer says so, rather
        // than showing an empty list that reads as "no sound card".
        failures: list.failures,
        running,
        settings,
        granted,
        // ⚠ **The measured period, for the panel to prefer over the advertised
        // one** whenever a stream is really open at it.
        granted_period_frames: playing_period,
        sample_rate: rate,
    }
}

/// ⛔ **Chooses the output device and how much of it to take** — TASK-097B.
///
/// ⚠ **It reopens the stream**, because that is how a device change takes
/// effect: `Engine::start` reads the choice per attempt, and the device thread
/// is the only thing that can close and reopen a `cpal::Stream`.
///
/// # Errors
/// When the settings cannot be written.
#[tauri::command]
fn audio_set_device(
    audio: tauri::State<'_, Audio>,
    device: Option<String>,
    mode: String,
) -> Result<(), String> {
    let settings = wavelyne_app::audio::AudioSettings { device, mode }.sanitised();
    wavelyne_app::audio::write(&settings).map_err(|error| error.to_string())?;
    if let Ok(mut chosen) = audio.chosen_device.lock() {
        chosen.clone_from(&settings.device);
    }
    // ⛔ **The reopen is what makes the choice real.** Writing the document and
    // not reopening would be a setting that takes effect at the next launch,
    // which is not what a producer means by choosing an output.
    audio.reopen.store(true, Ordering::Release);
    Ok(())
}

/// Chooses which device input a track captures.
///
/// ⚠ A whole-track replace: the routing is a compound field, and `TrackField` is
/// deliberately only the scalars that are dragged — see `op::TrackField`.
#[tauri::command]
fn mixer_set_input(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    input: Option<u16>,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    let gesture = with_session(&project, |session| {
        session.project().track(id).map(|found| {
            let mut replacement = found.clone();
            replacement.input.device_input = input;
            wavelyne_project::ops::replace_track(replacement)
        })
    })?
    .ok_or_else(|| "there is no such track".to_owned())?;
    // ⚠ The arm follows the patch — a producer who re-patches the armed track
    // means the take to come from the new input — and `reproject` is what moves
    // it: it ends in `sync_arm`.
    commit_and_reproject(&audio, &project, gesture)
}

/// ⛔⛔ **POINTS A TRACK AT ANOTHER TRACK'S PLUGIN OUTPUT** — TASK-088C.
///
/// What Live draws as **"MIDI From → track → Plug-in Output"**. ▶ A plugin that
/// generates notes — an arpeggiator, a chord device, Freally MIDI Master — had
/// its output drained, encoded, sent across the process boundary and decoded,
/// and then dropped, because nothing could name a destination for it.
///
/// ⚠ **A whole-track replace**, exactly as `mixer_set_input` is and for the same
/// reason: the routing is a compound field and `TrackField` is deliberately only
/// the scalars that get dragged.
///
/// ⛔⛔ **A CYCLE IS REFUSED HERE, AND IT HAS TO BE.**
///
/// ▶ **This comment used to say the engine refuses it and `commit_and_reproject`
/// reports the failure. Neither was true.** `Mixer::to_graph` does return
/// `BuildError::Cycle` — and `republish` is `if let Ok(plan) = …`, which
/// **discards it silently**. So two tracks pointed at each other committed
/// cleanly, the audio thread kept rendering the stale plan, and **every
/// subsequent edit stopped reaching the engine** with nothing on screen saying
/// why. Worse, the cycle was saved to the `.wavelyne` file, so reopening the
/// project could never build a plan again.
///
/// ⚠ **Found by `/code-review`**, and it is exactly the shape the roadmap warns
/// about: a comment asserting a guarantee that no code provides.
///
/// ⛔ **The engine's check STAYS** — it is the one that guards a corrupt file,
/// which no command can. This one guards the gesture, so a producer gets a
/// sentence instead of a session that has quietly stopped responding.
///
/// # Errors
/// When either track is not in the project, or the route would make a cycle.
#[tauri::command]
fn mixer_set_notes_from(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    source: Option<String>,
) -> Result<wavelyne_app::SeamState, String> {
    set_route(&audio, &project, &track, source, Route::Notes)
}

/// ⛔⛔ **KEYS A TRACK'S PLUGINS FROM ANOTHER TRACK'S AUDIO** — TASK-361H, the
/// card's *Sidechain from*.
///
/// ▶ Freally Takelight hears the key for its *Auto Key* from the beat on its
/// side-chain bus, and nothing could name the beat. ⚠ **A whole-track
/// replace**, exactly as `mixer_set_notes_from` is and for the same reason: the
/// routing is a compound field and `TrackField` is only the dragged scalars.
/// `None` clears the key.
///
/// ⛔ **A loop is refused here, with a sentence** ([`route_closes_loop`]),
/// not discovered by a plan that then fails to build and quietly stops taking
/// edits — `mixer_set_notes_from`'s lesson. The engine's own check stays, for
/// a file no command made.
///
/// # Errors
/// When either track is not in the project, or the key would make a loop.
#[tauri::command]
fn mixer_set_key_from(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    source: Option<String>,
) -> Result<wavelyne_app::SeamState, String> {
    set_route(&audio, &project, &track, source, Route::Key)
}

/// ⛔ **Which of a track's routes from another track a gesture points** — the
/// notes it plays (TASK-088C) or the key its plugins hear (TASK-361H). Each is a
/// field of the track's `InputRouting` and of its strip, and each is an
/// ordering edge the engine's `Mixer::build_order` sorts by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    /// `InputRouting::notes_from`.
    Notes,
    /// `InputRouting::key_from`.
    Key,
}

impl Route {
    /// The project's field.
    fn of(
        self,
        routing: &mut wavelyne_project::track::InputRouting,
    ) -> &mut Option<wavelyne_project::TrackId> {
        match self {
            Self::Notes => &mut routing.notes_from,
            Self::Key => &mut routing.key_from,
        }
    }

    /// The engine's field, on the strip.
    fn on(
        self,
        strip: &mut wavelyne_audio::mixer::Channel,
    ) -> &mut Option<wavelyne_audio::mixer::ChannelId> {
        match self {
            Self::Notes => &mut strip.notes_from,
            Self::Key => &mut strip.key_from,
        }
    }

    /// ⛔ **A track pointed at itself** — the shortest cycle there is, and
    /// worth its own sentence because "that would make a loop" reads oddly when
    /// there is only one track in it.
    const fn to_itself(self) -> &'static str {
        match self {
            Self::Notes => "a track cannot take its notes from itself",
            Self::Key => Self::Key.loops(),
        }
    }

    /// The route would close a loop.
    const fn loops(self) -> &'static str {
        match self {
            // ⚠ One message for the note route's three refusals, because from
            // the producer's side they are the same gesture failing.
            Self::Notes => "that track is not there, or taking its notes would make a loop",
            Self::Key => {
                "a track cannot hear a track that already hears it — that would make a loop"
            }
        }
    }

    /// The track being routed is not there.
    const fn no_track(self) -> &'static str {
        match self {
            Self::Notes => Self::Notes.loops(),
            Self::Key => "that track is not there",
        }
    }

    /// The track it would be routed from is not there.
    const fn no_source(self) -> &'static str {
        match self {
            Self::Notes => Self::Notes.loops(),
            Self::Key => "the track to key from is not there",
        }
    }
}

/// ⛔⛔ **POINT ONE OF A TRACK'S ROUTES AT ANOTHER TRACK, OR CLEAR IT** — the
/// body `mixer_set_notes_from` and `mixer_set_key_from` share: both ids parsed
/// before the session is borrowed (a malformed id is a message rather than a
/// half-applied gesture), both tracks there (a route to a track that is gone is
/// silence in the engine — right for a FILE, wrong for a gesture somebody just
/// made), no loop ([`route_closes_loop`]), and one whole-track replace.
fn set_route(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    track: &str,
    source: Option<String>,
    route: Route,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(track)?;
    let source = source.as_deref().map(parse_track).transpose()?;
    if source == Some(id) {
        return Err(route.to_itself().to_owned());
    }
    commit_planned(audio, project, |session| {
        let found = session
            .project()
            .track(id)
            .ok_or_else(|| route.no_track().to_owned())?;
        if let Some(source) = source {
            if session.project().track(source).is_none() {
                return Err(route.no_source().to_owned());
            }
            // ⚠ The mixer, then its projection — `reproject_with`'s order,
            // under the same session lock — copied, and let go of at once.
            let (mixer, projection) = {
                let (Ok(mixer), Ok(projection)) = (audio.mixer.lock(), audio.projection.lock())
                else {
                    return Err("the mixer is wedged".to_owned());
                };
                (mixer.clone(), projection.clone())
            };
            if route_closes_loop(mixer, projection, session.project(), id, source, route) {
                return Err(route.loops().to_owned());
            }
        }
        let mut replacement = found.clone();
        *route.of(&mut replacement.input) = source;
        Ok(wavelyne_project::ops::replace_track(replacement))
    })
}

/// ⛔⛔ **WOULD POINTING `track`'S ROUTE AT `source` CLOSE A LOOP?** — asked of
/// the ENGINE'S OWN ORDER, `Mixer::orders` (the `build_order` `to_graph` runs),
/// never of a second walk over the project.
///
/// ▶ The key's check was such a walk, over `output.to_track` and the sends —
/// edges the projection never builds — while the group a track is folded into
/// (`parent_id`), which the engine DOES wait on, was not in it. So it refused
/// keys the engine would render and let through loops it would not, and a plan
/// that fails to build is a session that has quietly stopped taking edits.
/// `wavelyne_app::mixer::Projection::apply` warns of exactly that: two checks
/// of one rule "would one day disagree about the same session".
///
/// ⚠ **On a copy**, brought up to `project` (so a commit whose reprojection
/// has not run yet cannot hide a route) and given the route. ⚠ **A loop THIS
/// route closes**: a mixer that already has none and would then have one — so
/// a file that arrived with a loop of its own does not refuse every gesture.
fn route_closes_loop(
    mut mixer: Mixer,
    mut projection: wavelyne_app::mixer::Projection,
    project: &wavelyne_project::Project,
    track: wavelyne_project::TrackId,
    source: wavelyne_project::TrackId,
    route: Route,
) -> bool {
    projection.apply(project, &mut mixer);
    let (Some(channel), Some(from)) = (projection.channel_of(track), projection.channel_of(source))
    else {
        return false;
    };
    let ordered = mixer.orders();
    if let Some(strip) = mixer.get_mut(channel) {
        *route.on(strip) = Some(from);
    }
    ordered && !mixer.orders()
}

#[cfg(test)]
mod route_loops {
    //! ⛔⛔ **TASK-361H, TASK-088C — A ROUTE THAT WOULD CLOSE A LOOP IS REFUSED
    //! AT THE GESTURE, BY THE ENGINE'S OWN ORDER** — and one that would not is
    //! let through.

    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, Project, TrackId};

    use super::{route_closes_loop, Mixer, Route};

    /// A drum bus, a beat folded into it, and a vocal — the bus first, so the
    /// beat's group is there when the beat is added.
    fn a_session() -> (Project, [TrackId; 3]) {
        let mut project = Project::new(wavelyne_project::id::AuthorId::new(), "Keys", 0);
        let bus = Track::new(TrackKind::Group, "Drum bus");
        let mut beat = Track::new(TrackKind::Audio, "Beat");
        beat.parent_id = Some(bus.id);
        let vocal = Track::new(TrackKind::Audio, "Vocal");
        let ids = [beat.id, vocal.id, bus.id];
        for (at, track) in [bus, beat, vocal].into_iter().enumerate() {
            project
                .commit(ops::add_track(track), i64::try_from(at).unwrap_or(0))
                .expect("the track is valid")
                .expect("and it changed something");
        }
        (project, ids)
    }

    fn closes(project: &Project, track: TrackId, source: TrackId, route: Route) -> bool {
        route_closes_loop(
            Mixer::new(),
            wavelyne_app::mixer::Projection::new(),
            project,
            track,
            source,
            route,
        )
    }

    #[test]
    fn a_route_that_would_close_a_loop_is_refused_by_the_engines_own_order() {
        let (mut project, [beat, vocal, bus]) = a_session();
        assert!(
            closes(&project, vocal, vocal, Route::Key),
            "a track keyed from itself"
        );
        assert!(
            !closes(&project, vocal, beat, Route::Key),
            "⛔ the vocal keyed from the beat was refused, and nothing loops"
        );
        assert!(
            !closes(&project, bus, beat, Route::Key),
            "a bus keyed from a track folded into it waits on it already — no loop"
        );
        assert!(
            closes(&project, beat, bus, Route::Key),
            "⛔ the beat keyed from the bus it is folded into — the bus waits on the beat — was \
             let through: the group a track is in is an edge the engine orders by"
        );

        // ⚠ And through another route: the vocal keyed from the beat, then the
        // beat keyed from — or taking its notes from — the vocal.
        let mut keyed = project.track(vocal).expect("there").clone();
        keyed.input.key_from = Some(beat);
        project
            .commit(ops::replace_track(keyed), 9)
            .expect("valid")
            .expect("changed");
        assert!(
            closes(&project, beat, vocal, Route::Key),
            "⛔ two tracks keying each other were let through"
        );
        assert!(
            closes(&project, beat, vocal, Route::Notes),
            "⛔ a note route closing a loop through a key was let through"
        );
    }
}

/// ⛔ **The body of `record_start`, over a plain `&Audio`.**
///
/// ⚠ So `transport_toggle_record` can open the take and roll the transport
/// **inside one command**. Owner's requirement, 2026-08-26: recording has to
/// begin on the press. With the two as separate commands there was a whole IPC
/// round trip and a JavaScript `await` between opening the file and the
/// transport moving, and that gap is what a producer was hearing.
fn start_take(audio: &Audio) -> Result<String, String> {
    if !audio.arm.armed() {
        return Err("nothing is armed".to_owned());
    }
    let Ok(mut slot) = audio.take.lock() else {
        return Err("the recorder is busy".to_owned());
    };
    if slot.is_some() {
        return Err("a take is already being written".to_owned());
    }

    // ⛔ **A take still being closed blocks a new one, and that is deliberate.**
    // `record_stop` hands the session to a writer thread that is still draining
    // the ring and patching the header. Starting here would `clear()` that ring
    // out from under it — losing the tail of the previous performance — and
    // could hand the new take a name the old one is still writing.
    //
    // ⚠ The window is milliseconds on a healthy disk. Refusing with a reason a
    // producer can act on is better than a take that is quietly short.
    //
    // ⛔ **`closing`, not `finishing`.** `finishing` also covers scanning the
    // finished file and placing its clip — every byte read and hashed — which is
    // seconds on a long take. Gating here on that made *"press Record again
    // straight after Stop"* refuse, so the second take recorded nothing at all.
    // Owner's report, 2026-08-27. Once the writer is joined the two share
    // nothing, and only the join is a conflict.
    if audio.closing.load(Ordering::Acquire) {
        return Err("the previous take is still being written".to_owned());
    }

    // ⛔⛔ **A NEW TAKE STARTS WITH AN EMPTY NOTE CAPTURE** — TASK-089.
    //
    // ⚠ **Here, not at Stop.** A producer who rolled the transport before
    // pressing Record has notes in the ring belonging to no take, and opening
    // one must not sweep them in. ⛔ Clearing at Stop instead would be worse
    // still: it would clear the take that was just performed.
    audio.note_capture.clear();

    let dir = wavelyne_app::takes_dir().ok_or_else(|| "no writable takes folder".to_owned())?;

    // ⛔ **The ring is emptied first.** Whatever was still in it when the last
    // take stopped would otherwise be the first thing written to this one — a
    // fragment of the previous performance at the top of every take.
    audio.take_ring.clear();
    // ⛔ TASK-900: and the last take's shape with it.
    if let Ok(mut shape) = audio.take_shape.lock() {
        *shape = wavelyne_explorer::peaks::Fold::new();
    }

    // ⛔ **A clock for the human, a COUNTER for uniqueness.** The comment here
    // used to claim a monotonic counter and the code used a millisecond clock,
    // which is not the same thing: a wall clock can go backwards over an NTP
    // step or a DST change, and two takes inside one millisecond collide.
    //
    // ⚠ That mattered more than it looks. `TakeWriter::create` used
    // `File::create`, which TRUNCATES — so a collision destroyed the take being
    // written rather than failing. Both halves are fixed: the name carries a
    // per-session sequence, and the writer now uses `create_new` so a collision
    // is an error rather than a silent loss. ⚠ Found by the Phase Gate 2
    // security review, which noticed the comment did not describe the code.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);

    // ⛔ **The rate the device actually opened at, not a constant.** This was
    // `48_000` while the input stream opens at `default_input_config()` — so on
    // 44.1 kHz hardware every take was written with a header claiming a rate it
    // was not recorded at: it plays about 8.8 % sharp for ever, and the clip
    // `place_recording` derives from it is the wrong length. Found by the Phase
    // Gate review. ⚠ 48 000 remains the fallback for the window before a
    // device has reported, which is also when there is nothing to record.
    let rate = session_rate(audio);

    let mut opened = None;
    for _ in 0..64 {
        let seq = audio.take_seq.fetch_add(1, Ordering::Relaxed);
        let candidate = dir.join(format!("take-{stamp}-{seq:04}.wav"));
        // ⛔ TASK-900: the writer hands on what it writes, and it is folded into
        // the shape the arrangement draws while the take grows. ⚠ One lane, so a
        // sample is a frame; a poisoned lock skips a run rather than the take.
        let shape = Arc::clone(&audio.take_shape);
        let heard = move |samples: &[f32]| {
            if let Ok(mut fold) = shape.lock() {
                for sample in samples {
                    fold.push(*sample);
                }
            }
        };
        match TakeSession::start_heard(&candidate, 1, rate, Arc::clone(&audio.take_ring), heard) {
            Ok(session) => {
                opened = Some((candidate, session));
                break;
            }
            // ⚠ The name was taken — by an earlier session, or by a take still
            // closing. Step the sequence and try the next one.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }

    let Some((path, session)) = opened else {
        return Err("could not find an unused take name".to_owned());
    };
    *slot = Some(session);
    Ok(path.to_string_lossy().into_owned())
}

/// ⛔⛔ **WHERE THE TAKE BEING WRITTEN BEGINS, IN TICKS** — where Record was
/// pressed, or the punch-in where that is later.
///
/// ⛔ **A PUNCH MOVES THE START, and getting this wrong silently misaligns the
/// take.** `record::should_write` refuses every frame outside the punch, so the
/// FILE begins at the punch-in — not at `record_from`. A clip placed at
/// `record_from` would put the first sample of the take wherever Record was
/// pressed and slide the whole performance late by the distance between the
/// two. ⚠ **The later of the two**, because a producer who presses Record
/// inside a drawn span starts writing there rather than at its beginning.
///
/// ⛔ **One answer for three askers** (TASK-900): the clip the finished take
/// becomes, the growing clip drawn while it is written, and the live waveform
/// inside it. They used to be two sums, and a punched take grew from where
/// Record was pressed and landed at the punch-in.
fn take_start_tick(audio: &Audio) -> u64 {
    let punch_start = audio.arm.punch().map_or(0, |range| {
        range.start / wavelyne_audio::transport::SUBTICKS_PER_TICK
    });
    (audio.controls.record_from() / wavelyne_audio::transport::SUBTICKS_PER_TICK).max(punch_start)
}

/// The body of `record_stop`, over a plain `&Audio`. ⚠ See [`start_take`].
///
/// ⛔ **This is also where a take becomes a clip.** Until Phase 5 it wrote the
/// file, reported its path so the UI could name it, and stopped there — so a
/// producer pressed Record, performed, pressed Stop, and the arrangement stayed
/// empty. Owner's report, 2026-08-26. See [`place_recording`].
fn stop_take(app: &tauri::AppHandle, audio: &Audio) -> Result<(), String> {
    let session = {
        let Ok(mut slot) = audio.take.lock() else {
            return Err("the recorder is busy".to_owned());
        };
        slot.take()
    };
    let Some(session) = session else {
        return Ok(());
    };
    // ⛔ R2: the track Record was pressed on — see `Audio::take_track`.
    let pressed_on = audio
        .take_track
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());

    // ⚠ Latched before the thread starts, so `record_status` reports "still
    // finishing" rather than a take that has not been written yet.
    audio.finishing.store(true, Ordering::Release);
    // ⚠ Both, and they are cleared at different moments — see `Audio::closing`.
    audio.closing.store(true, Ordering::Release);
    let armed = audio.arm.armed();

    // ⛔ **Read HERE, on the press, and not on the worker thread.** The clip
    // starts where Record was pressed — not where the playhead is, which a
    // count-in rolled backwards, and not where it stopped. ⚠ And read before
    // the worker runs, because a producer who presses Record again straight away
    // moves it: owner's requirement, each take is its own clip.
    let start_tick = take_start_tick(audio);
    // ⚠ And the punch itself, for the notes the take keeps (below).
    let punch = audio.arm.punch();
    let track = with_session(&app.state::<Project>(), |session| {
        wavelyne_app::mixer::armed_track(session.project())
    })
    .ok()
    .flatten();

    let last = Arc::clone(&audio.last_take);
    let finishing = Arc::clone(&audio.finishing);
    let closing = Arc::clone(&audio.closing);
    let ring_for_report = Arc::clone(&audio.take_ring);
    // ⛔ **And the notes the armed track heard** — TASK-089.
    let notes_for_take = Arc::clone(&audio.note_capture);
    let handle = app.clone();

    std::thread::Builder::new()
        .name("wavelyne-take-finish".to_owned())
        .spawn(move || {
            let outcome = session.finish();
            // ⛔ **Released the moment the writer is joined**, and before the
            // scan. Everything after this point touches the *finished* file and
            // the project, and a new take conflicts with neither — so a producer
            // who presses Record again straight away gets a take rather than a
            // refusal. See `Audio::closing`.
            closing.store(false, Ordering::Release);
            // ⚠ **Sampled after the drain, not before.** Anything the audio
            // thread had nowhere to put while the writer was catching up belongs
            // in this take's report — and reading it first missed exactly the
            // drops a slow disk causes, which is when it matters most.
            let dropped = ring_for_report.dropped();

            // ⛔ **The take becomes a clip, on the armed track, where recording
            // began.** ⚠ Whatever happens here is reported: a take that reached
            // the disk and not the arrangement is the failure this whole path
            // exists to make impossible to ship again.
            let mut placed_on = None;
            let mut placement_problem = None;
            if let Ok(take) = &outcome {
                let audio_state = handle.state::<Audio>();
                let project_state = handle.state::<Project>();
                match track {
                    Some(track_id) => {
                        match place_recording(
                            &audio_state,
                            &project_state,
                            &take.path,
                            track_id,
                            start_tick,
                            // ⛔ This machine wrote this file, seconds ago, into
                            // its own takes folder. That is the whole warrant.
                            Provenance::Recorded { pressed_on },
                        ) {
                            Ok(()) => {
                                // ⚠ The engine re-reads the project, so the new
                                // clip is in the plan and in the rack's answer.
                                let _ = reproject(&audio_state, &project_state);
                                placed_on = with_session(&project_state, |session| {
                                    session
                                        .project()
                                        .track(track_id)
                                        .map(|found| found.name.clone())
                                })
                                .ok()
                                .flatten();
                            }
                            Err(problem) => placement_problem = Some(problem),
                        }
                    }
                    // ⛔ A take with nothing armed has nowhere to go, and saying
                    // so is the whole point: the file is still on disk.
                    None => {
                        placement_problem = Some(
                            "no track was armed, so the take is on disk and not in the arrangement"
                                .to_owned(),
                        );
                    }
                }
            }

            // ⛔⛔ **AND THE NOTES BECOME A CLIP** — TASK-089, and this is the
            // end of a pipeline that had no end. A plugin emits notes, they are
            // routed to this track (TASK-088C), the audio thread keeps them, and
            // here they become something a producer can edit.
            //
            // ⚠ **Independent of the audio take.** A MIDI track's take is a
            // silent WAV nobody wants; what landed is the pattern. ⛔ So a
            // successful note placement CLEARS the audio placement's complaint —
            // otherwise every MIDI take would report *"a recording can only go
            // on an audio track"* while having recorded perfectly.
            let captured = notes_for_take.drain();
            if let Some(track_id) = track {
                let audio_state = handle.state::<Audio>();
                let project_state = handle.state::<Project>();
                let author = with_session(&project_state, |session| session.project().author())
                    .unwrap_or_else(|_| wavelyne_project::id::AuthorId::new());
                let from_subtick =
                    start_tick.saturating_mul(wavelyne_audio::transport::SUBTICKS_PER_TICK);
                // ⛔⛔ **WHERE THE TRANSPORT STOPPED**, so a note still held at
                // Stop runs to Stop. ▶ Without it `notes_from` took the take's
                // end from the last captured EVENT — and a held note's own
                // note-on is that event, so the final chord of nearly every take
                // came back one tick long. ⚠ Found by `/code-review`.
                let until_subtick = audio_state.controls.position().max(from_subtick);
                // ⛔⛔ **A PUNCH KEEPS ONLY ITS OWN NOTES** — CRPA10. The audio
                // tap writes only the frames inside the punch; the MIDI take
                // kept every note of the pass, and the ones before the punch-in
                // all landed on its first tick. ⚠ And a note held past the
                // punch-out ends at it, as the audio does.
                // ⛔⛔ **AND A TAKE WITHOUT A PUNCH KEEPS NOTHING FROM BEFORE ITS
                // START** — R1 (review item 11) — **except the grace just ahead
                // of it**, F1 (final review of 2026-09-25, item 2): the first
                // note of a phrase, played a few milliseconds early, lands on
                // the downbeat. See `capture::for_take_with_grace`.
                //
                // ⚠ The block is the low-latency period when one is running;
                // on the ordinary path it is unknown here, and the 30 ms floor
                // covers it.
                let rate = session_rate(&audio_state);
                let block = audio_state
                    .health
                    .lock()
                    .ok()
                    .and_then(|health| health.low_latency_period)
                    .unwrap_or(0) as usize;
                let grace = audio_state.last_timing.lock().map_or(0, |timing| {
                    wavelyne_audio::capture::grace(&timing.tempo, start_tick, rate, block)
                });
                let captured = wavelyne_audio::capture::for_take_with_grace(
                    captured,
                    from_subtick,
                    punch.map(|range| (range.start, range.end)),
                    grace,
                );
                let until_subtick = match punch {
                    Some(range) => until_subtick.min(range.end).max(from_subtick),
                    None => until_subtick,
                };
                // ⛔⛔ **PLANNED INSIDE THE LOCK, NEVER OVER A CLONE.**
                //
                // ▶ The first draft cloned the whole `Project` so `take_gesture`
                // could read B5-9's three scalars — on FR-013's project that is
                // 400 000 clips and every note of every pattern, copied under
                // the session lock, on every Stop including a silent one.
                // ⚠ Planning a gesture touches nothing else, so it belongs
                // inside the closure that already holds the lock; the commit
                // below takes it again afterwards.
                //
                // ⛔ **And a lock this cannot take is a take that is NOT PLACED,
                // not an early return.** ▶ The `finishing` flag is cleared and
                // the take's own `RecordStatus` is published *after* this block,
                // so returning here would leave the recorder saying
                // *"finishing"* for the rest of the session — over a take whose
                // samples are safely on the disk.
                let planned = with_session(&project_state, |session| {
                    wavelyne_app::notecapture::take_gesture(
                        session.project(),
                        &captured,
                        from_subtick,
                        until_subtick,
                        start_tick,
                        track_id,
                        "Take",
                        author,
                    )
                });
                let planned = match planned {
                    Ok(planned) => planned,
                    Err(problem) => {
                        placement_problem = Some(problem);
                        None
                    }
                };
                if let Some((gesture, kept)) = planned {
                    // ⛔⛔ R2: past a lock that came mid-take, on the track
                    // Record was pressed on — see `Session::commit_take`.
                    match commit_take_and_reproject(
                        &audio_state,
                        &project_state,
                        gesture,
                        track_id,
                        pressed_on,
                    ) {
                        Ok(_) => {
                            let _ = kept;
                            placement_problem = None;
                            placed_on = with_session(&project_state, |session| {
                                session
                                    .project()
                                    .track(track_id)
                                    .map(|found| found.name.clone())
                            })
                            .ok()
                            .flatten();
                        }
                        // ⛔ Reported, never swallowed. A performance that
                        // reached the audio thread and not the arrangement is
                        // the failure this whole path exists to make impossible.
                        Err(problem) => placement_problem = Some(problem),
                    }
                }
            }

            if let Ok(mut guard) = last.lock() {
                *guard = match outcome {
                    Ok(take) => wavelyne_app::RecordStatus {
                        armed,
                        writing: false,
                        finishing: false,
                        record_from_tick: start_tick,
                        last_take: Some(take.path.to_string_lossy().into_owned()),
                        last_frames: take.frames,
                        truncated_by: take.truncated_by,
                        dropped,
                        placed_on,
                        placement_problem,
                    },
                    // ⛔ A failure to patch the header is reported, not
                    // swallowed — and the samples are still on disk, so
                    // `wav::repair` can recover them.
                    Err(error) => wavelyne_app::RecordStatus {
                        armed,
                        writing: false,
                        finishing: false,
                        record_from_tick: start_tick,
                        last_take: None,
                        last_frames: 0,
                        truncated_by: Some(error.to_string()),
                        dropped,
                        placed_on: None,
                        placement_problem: None,
                    },
                };
            }
            finishing.store(false, Ordering::Release);
        })
        .map_err(|error| {
            audio.finishing.store(false, Ordering::Release);
            audio.closing.store(false, Ordering::Release);
            error.to_string()
        })?;

    Ok(())
}

/// What the recorder is doing.
#[tauri::command]
fn record_status(audio: tauri::State<'_, Audio>) -> wavelyne_app::RecordStatus {
    record_status_of(&audio)
}

/// ⛔⛔ **THE SHAPE OF THE TAKE BEING WRITTEN, FROM PAIR `from` ON** — TASK-900,
/// `wavelyne_app::TakeShape`. The page asks a dozen times a second while a
/// take is open and gets only what is new.
#[tauri::command]
fn record_shape(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    from: u32,
) -> Result<wavelyne_app::TakeShape, String> {
    let rate = session_rate(&audio);
    let (frames, closed, slices) = {
        let Ok(fold) = audio.take_shape.lock() else {
            return Err("the recorder is busy".to_owned());
        };
        (fold.frames(), fold.closed(), fold.since(from as usize))
    };
    // ⚠ Where the take being written begins — the tick `record_status` reports.
    let start_tick = take_start_tick(&audio);
    // ⛔ The sum the finished take's clip is placed by (`place_recording`).
    let length_ticks = with_session(&project, |session| {
        session.project().ticks_covered(start_tick, frames, rate)
    })?;
    let closed = u32::try_from(closed).unwrap_or(u32::MAX);
    Ok(wavelyne_app::TakeShape {
        frames_per_peak: wavelyne_explorer::peaks::PEAK_FRAMES,
        sample_rate: rate,
        frames,
        start_tick,
        length_ticks,
        closed,
        // ⚠ Asked from past the end, it answers from the end.
        from: from.min(closed),
        low: slices.low,
        high: slices.high,
        rms: slices.rms,
    })
}

/// The body of `record_status`, over a plain `&Audio`.
fn record_status_of(audio: &Audio) -> wavelyne_app::RecordStatus {
    let writing = audio
        .take
        .lock()
        .map(|slot| slot.is_some())
        .unwrap_or(false);
    let mut status = audio
        .last_take
        .lock()
        .map(|last| last.clone())
        .unwrap_or_default();
    status.armed = audio.arm.armed();
    status.writing = writing;
    // ⚠ Live, because the take being written is the one the arrangement is
    // drawing — a stale value here draws the growing clip in the wrong bar.
    // ⛔ TASK-900: the punch-in where that is later, as the finished clip is.
    status.record_from_tick = take_start_tick(audio);
    // ⛔ **The clip does not exist until the worker has placed it.** `writing`
    // goes false the instant Stop is pressed, because the take is handed to a
    // thread — a front end that refreshed on `writing` alone would ask for the
    // arrangement before the clip was in it.
    status.finishing = audio.finishing.load(Ordering::Acquire);
    if writing {
        // ⚠ Live, so a gap is visible while it is happening rather than only in
        // the report afterwards.
        status.dropped = audio.take_ring.dropped();
    }
    status
}

/// Rebuilds the render graph and hands it to the audio thread.
///
/// ⛔ **Every mixer change goes through here**, so there is exactly one place
/// that turns the model into a plan. A fader that wrote a gain into the running
/// plan directly would be mutating something the audio thread is reading.
///
/// ⚠ It collects first. The audio thread refuses to swap while the retirement
/// slot is full, so a scheduler that never collected would make every change
/// land one block late — see `schedule::Scheduler::collect`.
///
/// ⛔⛔ **AND THE NEW PLAN TAKES OVER THE RUNNING DEVICES** — ST1. ▶ It built
/// every stock device from scratch, so every edit reset every reverb tail and
/// every held instrument voice in the session, and the factory instrument cost
/// over a second each time. `to_graph_carrying` with the scheduler's own
/// `carry()` builds only what is new; see `wavelyne_audio::rack`. ⚠ The mixer
/// and scheduler locks are held across the build AND the publish, so no other
/// plan can be published between the snapshot and the plan built from it.
fn republish(audio: &Audio) {
    let Ok(mixer) = audio.mixer.lock() else {
        return;
    };
    let Ok(slot) = audio.scheduler.lock() else {
        return;
    };
    // ⚠ `None` while the device is closed. A fader moved with no device open
    // is not an error — the mixer keeps the change and the next reopen builds a
    // plan from it, which is what makes *Resume* pick up where you left off.
    let Some(scheduler) = slot.as_ref() else {
        return;
    };
    scheduler.collect();
    if let Ok(plan) = mixer.to_graph_carrying(
        wavelyne_audio::graph::MAX_BLOCK_FRAMES,
        &mut hosting::HostedVoices {
            voices: &audio.voices,
        },
        scheduler.carry(),
    ) {
        let built_from = PlanInputs::of(audio, &mixer);
        publish_plan(
            &audio.players,
            &audio.notes,
            &audio.arrangement,
            &audio.live,
            &audio.note_capture,
            &audio.render_pool,
            &audio.balance,
            &audio.headphones,
            scheduler,
            plan,
        );
        if let Ok(mut published) = PUBLISHED.lock() {
            *published = built_from;
        }
    }
}

/// ⛔⛔ **WHAT THE LAST PUBLISHED PLAN WAS BUILT FROM** — ST1.
///
/// ▶ **A seam READ republished the plan.** `seam_state` reprojects, and every
/// window re-reads the seam after every edit, so one fader move built two or
/// more plans and a window merely opening built another — each one resetting
/// every device in the session. `reproject` now compares what a plan would be
/// built from against this, and republishes only when something differs.
///
/// ⚠ **Everything a plan is built from, not just the mixer**: the hosted voices
/// (a plugin that finished loading changes the plan without changing the
/// project), and the three shared banks `publish_plan` attaches.
struct PlanInputs {
    mixer: Mixer,
    /// A fingerprint of which hosted plugins are loaded, and at what latency.
    voices: u64,
    players: Arc<wavelyne_audio::player::PlayerBank>,
    notes: Arc<wavelyne_audio::notes::NoteBank>,
    arrangement: Arc<wavelyne_audio::arrangement::ArrangementIndex>,
}

/// ⚠ A leaf lock: taken last, held for a comparison or an assignment.
static PUBLISHED: Mutex<Option<PlanInputs>> = Mutex::new(None);

/// ⛔⛔ **A PLAN WENT OUT THAT `PUBLISHED` DOES NOT DESCRIBE** — R1 (review
/// item 6).
///
/// ▶ The device thread publishes a plan of its own on every open and reopen,
/// from whatever the mixer holds then, and never recorded it; and `republish`
/// gives up while the device is closed without recording anything either. So a
/// fader moved during a reopen reached the reopened plan while `PUBLISHED` still
/// described the plan from before — and an undo back to that old value then
/// matched the stale record, and the plan kept the moved fader under a strip
/// showing the undone one. ⚠ Forgetting is always safe: the next seam read
/// republishes once and records what it built.
fn forget_published() {
    if let Ok(mut published) = PUBLISHED.lock() {
        *published = None;
    }
}

impl PlanInputs {
    /// ⚠ Takes the bank and voice locks briefly, AFTER the mixer's — the order
    /// `republish` and `publish_plan` already take them in.
    fn of(audio: &Audio, mixer: &Mixer) -> Option<Self> {
        use std::hash::{Hash, Hasher};
        let voices = audio.voices.lock().ok().map(|map| {
            // ⚠ Order-free: a sum of per-entry hashes, so the map's iteration
            // order cannot make an unchanged set look changed.
            map.iter().fold(0_u64, |sum, (device, hosted)| {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                device.to_bytes().hash(&mut hasher);
                std::ptr::hash(Arc::as_ptr(hosted), &mut hasher);
                hosted.cell.latency_samples().hash(&mut hasher);
                sum.wrapping_add(hasher.finish())
            })
        })?;
        Some(Self {
            mixer: mixer.clone(),
            voices,
            players: audio.players.lock().ok().map(|bank| Arc::clone(&bank))?,
            notes: audio.notes.lock().ok().map(|bank| Arc::clone(&bank))?,
            arrangement: audio
                .arrangement
                .lock()
                .ok()
                .map(|index| Arc::clone(&index))?,
        })
    }

    /// Would a plan built from `self` be the one built from `other`?
    fn same_as(&self, other: &Self) -> bool {
        wavelyne_audio::rack::builds_the_same_plan(&self.mixer, &other.mixer)
            && self.voices == other.voices
            && Arc::ptr_eq(&self.players, &other.players)
            && Arc::ptr_eq(&self.notes, &other.notes)
            && Arc::ptr_eq(&self.arrangement, &other.arrangement)
    }
}

/// ⛔ **Republish only if what the plan is built from has changed** — ST1. See
/// [`PlanInputs`].
fn republish_if_changed(audio: &Audio) {
    let current = match audio.mixer.lock() {
        Ok(mixer) => PlanInputs::of(audio, &mixer),
        Err(_) => None,
    };
    let unchanged = match (&current, PUBLISHED.lock()) {
        (Some(current), Ok(published)) => published
            .as_ref()
            .is_some_and(|published| published.same_as(current)),
        _ => false,
    };
    if !unchanged {
        republish(audio);
    }
}

/// ⛔ **THE ONE WAY A PLAN REACHES THE AUDIO THREAD.**
///
/// ⛔ **Every plan is handed the streams before it is published**, and this is
/// the only place that is true. A plan without them renders its player nodes as
/// silence and drains no notes.
///
/// ⛔ **This exists because the recipe was written twice and the copy was
/// missing three of its five steps.** TASK-058's automation pass built its own
/// plan on the worker and published it — with no `collect`, no `set_players` and
/// no `set_notes` — fifty times a second **while the transport rolls**. So every
/// clip in the arrangement went silent within twenty milliseconds of pressing
/// Play, and every note stopped being delivered. ⚠ Found by the Phase Gate 5
/// review, in code that compiled and whose whole test suite was green: nothing
/// below the seam ever builds a plan, so nothing below the seam could see it.
// ⚠ One argument per stream the recipe hands every plan (the balance, TASK-393B,
// made it nine; the headphone correction, TASK-868, ten): the list IS the
// recipe, and a bundle of them would be a second place a new stream could be
// left out of.
#[allow(clippy::too_many_arguments)]
fn publish_plan(
    players: &Mutex<Arc<wavelyne_audio::player::PlayerBank>>,
    notes: &Mutex<Arc<wavelyne_audio::notes::NoteBank>>,
    arrangement: &Mutex<Arc<wavelyne_audio::arrangement::ArrangementIndex>>,
    live: &Arc<wavelyne_audio::live::LiveNotes>,
    capture: &Arc<wavelyne_audio::capture::NoteCapture>,
    pool: &Arc<wavelyne_audio::pool::RenderPool>,
    balance: &Arc<wavelyne_audio::balance::Balance>,
    headphones: &headphones::Headphones,
    scheduler: &wavelyne_audio::schedule::Scheduler<wavelyne_audio::graph::RenderPlan>,
    mut plan: wavelyne_audio::graph::RenderPlan,
) {
    if let Ok(players) = players.lock() {
        plan.set_players(Arc::clone(&players));
    }
    if let Ok(notes) = notes.lock() {
        plan.set_notes(Arc::clone(&notes));
    }
    // ⛔⛔ **AND THE ARRANGEMENT, which is the line that makes three devices
    // real.** Without it every plan carried `arrangement: None`, so
    // `Context::lookahead` was `Lookahead::default()` and `Wavelyne Section Compressor`, `Wavelyne Smart Gate`
    // and `Wavelyne Ducking Delay` were an ordinary compressor, gate and delay. ⚠ It belongs
    // in this function for precisely the reason the function exists: the recipe
    // was written twice once already and the copy was missing three of its five
    // steps.
    if let Ok(arrangement) = arrangement.lock() {
        plan.set_arrangement(Arc::clone(&arrangement));
    }
    // ⛔⛔ **AND THE LIVE NOTES.** Without this line a producer's keyboard is
    // silent — which is what shipped, because there was no queue to attach.
    plan.set_live(Arc::clone(live));
    // ⛔⛔ **AND SOMEWHERE TO KEEP AN ARMED TRACK'S NOTES** — TASK-089. ⚠ In
    // THIS function for the reason the function exists: the recipe was written
    // twice once already and the copy was missing three of its five steps.
    plan.set_capture(Arc::clone(capture));
    // ⛔⛔ **AND THE THREADS ITS TRACKS RENDER ON** — TASK-384A. ⚠ Here for
    // the same reason: a plan published without it renders every track on the
    // audio thread, correctly and too slowly, and nothing else would say so.
    plan.set_pool(Some(Arc::clone(pool)));
    // ⛔⛔ **AND THE AUDIO ↔ MIDI SLIDER** — TASK-393B. ⚠ Here, and only
    // here: a live plan hears it; a bounce, a stem or a freeze builds its own
    // plan and never comes through this door, so an export plays every track
    // at its own fader (`wavelyne_audio::balance`).
    plan.set_balance(Arc::clone(balance));
    // ⛔⛔ **AND THE HEADPHONE CORRECTION** — TASK-868. ⚠ Here, and only here, for
    // the balance's own reason: a live plan is heard through it; a bounce, a
    // stem or a freeze builds its own plan and never comes through this door,
    // so what is written to disk is the mix and never what it was listened to
    // with (`wavelyne_audio::correction`; held by
    // `only_the_live_publish_attaches_a_correction`). The equaliser is built
    // here, off the audio thread, for this plan; `None` while no curve is chosen.
    plan.set_correction(headphones.for_plan(&plan));
    // ⛔⛔ **AND ITS TIMING, FOR THE PERFORMANCE METER** — TASK-638. ⚠ Here for
    // the reason the function exists: every plan the audio thread plays comes
    // through this door, so the detail always reads the plan that is playing.
    perf::published(plan.profile());
    scheduler.publish(Box::new(plan));
}

/// ⛔ **Hands the project's tempo map and metre map to the audio thread.**
///
/// ⛔ **Nothing did this before Phase 5.** `Transport` has owned a tempo map
/// and a metre map since Phase 2, with `set_tempo` and `set_signatures` marked
/// *off the audio thread* — and no caller anywhere in the workspace ever called
/// either one. The engine ran at 120 BPM in 4/4 whatever the project said: the
/// playhead moved at the wrong speed, the bar-and-beat readout was wrong, the
/// metronome clicked in a metre nobody had chosen, and the arrangement's tempo
/// field changed a number that reached nothing. ⚠ Every gate was green,
/// because every test on either side set the maps it needed directly.
///
/// ⚠ **The last one is kept**, so a device that reopens after being unplugged
/// comes back in the project's tempo rather than in the engine's default.
fn retime(audio: &tauri::State<'_, Audio>, project: &tauri::State<'_, Project>) {
    let Ok(timing) = with_session(project, |session| {
        // ⛔ **The metronome switch crosses here too, and it had NO crossing
        // at all.** The project has carried `settings.metronome` since Phase 3,
        // `ArrangementEdit::SetMetronome` commits it, `Transport::set_metronome`
        // reads it — and nothing joined the two, so the transport's clicks were
        // collected every block and the switch that gates them was never
        // touched. Same shape as the tempo map above it, found the same way.
        //
        // ⚠ Set before the early return below: the timing may be unchanged
        // while the metronome has just been toggled, and they are two different
        // questions.
        audio
            .controls
            .set_metronome(session.project().settings().metronome);
        // ⛔ **The loop of what Play plays** — TASK-387C: in pattern mode the
        // copy's brace, over the pattern's length; the song's comes back with
        // *Song*. ⚠ The tempo and the metre are the song's either way.
        match audio.listening.lock() {
            Ok(listening) => wavelyne_app::timing::timing_of(listening.heard(session.project())),
            Err(_) => wavelyne_app::timing::timing_of(session.project()),
        }
    }) else {
        return;
    };
    if let Ok(mut last) = audio.last_timing.lock() {
        // ⚠ Nothing to do when it has not moved. A tempo map is republished on
        // every commit, and handing the audio thread an identical pair every
        // time a fader moves is a swap and a free for no change at all.
        if *last == timing {
            return;
        }
        *last = timing.clone();
    }
    let Ok(slot) = audio.timing.lock() else {
        return;
    };
    // ⚠ `None` while the device is closed, exactly like the plan channel. The
    // next reopen republishes from `last_timing`.
    let Some(scheduler) = slot.as_ref() else {
        return;
    };
    scheduler.collect();
    scheduler.publish(Box::new(timing));
}

// ─────────────────────────────────────────────────────────────────────────────
// The mixer — TASK-045B
//
// ⛔ **Every one of these commits an `Operation` and then lets the engine
// re-read the project.** Not one of them writes to `wavelyne_audio::mixer::Mixer`
// directly any more, and that is the whole task: before it, nothing in the
// interface committed an operation at all, so Undo and Redo were permanently
// greyed out, the unsaved marker never appeared and the journal was always
// empty — with a full set of green tests proving the model could do all of it.
//
// ⚠ The answering shape is `MixerState` rather than nothing, so the front end
// gets the rack back from the same round trip that changed it. A solo press
// changes `audible` on every strip in the session; a delete changes the whole
// list. See `wavelyne_app::mixer`.
// ─────────────────────────────────────────────────────────────────────────────

/// A track id from the webview. ⛔ Garbage is an error, never a nil id.
fn parse_track(text: &str) -> Result<wavelyne_project::TrackId, String> {
    wavelyne_project::TrackId::parse(text).ok_or_else(|| "that is not a track id".to_owned())
}

/// ⛔ **Where a conversion lands**: a named track, or a new one of its own.
///
/// ⚠ **`None` is the ordinary case, not an error.** A producer converting a
/// clip usually has nowhere to put the result yet, and the track arrives inside
/// the same gesture — see `wavelyne_project::convert::Beside`.
fn beside(onto: Option<&str>) -> Result<wavelyne_project::convert::Beside, String> {
    match onto {
        Some(id) => Ok(wavelyne_project::convert::Beside::Track(parse_track(id)?)),
        None => Ok(wavelyne_project::convert::Beside::NewTrack),
    }
}

/// The same for a clip. ⚠ A page that has been open across a project change
/// can still hold an id that no longer names anything, so this is a refusal
/// rather than an assumption.
fn parse_clip(text: &str) -> Result<wavelyne_project::ClipId, String> {
    wavelyne_project::ClipId::parse(text).ok_or_else(|| "that is not a clip id".to_owned())
}

/// ⛔ **Makes the engine say what the project says**, and hands back the rack.
///
/// ⚠ **The mixer guard is dropped before `republish`**, which takes it again
/// along with the scheduler's. Holding both across the rebuild is how a lock
/// order becomes a deadlock the first time two commands overlap.
fn reproject(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
) -> Result<wavelyne_app::MixerState, String> {
    reproject_with(audio, project, |_| ()).map(|(mixer, ())| mixer)
}

/// ⛔ [`reproject`], and `also` read from the session **under the same lock**
/// the mixer was built under — #12, sync/session review of 2026-09-25. See
/// `seam_state`, which reads the serial, the summary and the arrangement here.
fn reproject_with<T>(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    also: impl FnOnce(&Session) -> T,
) -> Result<(wavelyne_app::MixerState, T), String> {
    let state = with_session(project, |session| {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return None;
        };
        let Ok(mut projection) = audio.projection.lock() else {
            return None;
        };
        projection.apply(session.project(), &mut mixer);
        // ⛔ TASK-393B: the slider, from the project to the live plan — no
        // rebuild needed, the next block glides to it.
        audio.balance.set(session.project().audio_midi_balance());

        // ⛔⛔ **PATTERN MODE'S COPY, REBUILT FROM WHAT WAS JUST COMMITTED** —
        // TASK-387C. ▶ This is the one path from the model to the engine, so a
        // step toggled while the pattern loops reaches the worker here, and is
        // heard on the next pass. ⚠ Nothing in song mode. Lock order: after the
        // projection, before `playback` — see `Audio::listening`.
        //
        // ⛔⛔ R5B-1: **and where the playhead goes when the commit shortened
        // the loop behind it** — the transport wraps only a playhead inside
        // its loop. Located at the end of this closure.
        //
        // ⛔⛔ R6A-3: **and only if no locate came since the heading was read**
        // — counted here, under the lock every locate is posted under.
        let mut listening = audio.listening.lock();
        let locates = audio.controls.locates();
        let relocated = listening
            .as_mut()
            .ok()
            .and_then(|listening| listening.refresh(session.project(), audio.controls.heading()));
        let heard = match &listening {
            Ok(listening) => listening.heard(session.project()),
            Err(_) => session.project(),
        };

        // ⛔ **Every audio track gets a playback stream, and the channel that
        // draws it is told which.** Without this the graph has no player node
        // and a placed clip is silent — which is exactly what shipped through
        // Phase 4. See `wavelyne_app::playback`.
        if let Ok(mut playback) = audio.playback.lock() {
            playback.reproject(session.project());
            // ⚠ **Through `Projection::wire_streams`, not written out here.**
            // This loop lived in this function and nowhere else, so anything that
            // built a mixer from a project without going through this command got
            // channels with no streams and rendered silence. `bounce` was the
            // first such caller and found it; the recipe now has one copy.
            projection.wire_streams(session.project(), &mut mixer, &playback);
            // ⚠ **Grown, never shrunk while a session is open.** The bank is
            // shared with a plan the audio thread may still be rendering, so a
            // smaller one would pull streams out from under it; and a track
            // removed and re-added keeps its slot.
            if let Ok(mut bank) = audio.players.lock() {
                if playback.slots_needed() > bank.len() {
                    *bank = Arc::new(wavelyne_audio::player::PlayerBank::new(
                        playback.slots_needed(),
                    ));
                    // ⛔ **The streams go back to the playhead with it.** A new
                    // bank is empty, and cursors left where the old read-ahead
                    // had reached would skip that much audio on every track at
                    // once — so adding a track mid-playback dropped most of a
                    // second everywhere. Found by the Phase Gate review.
                    playback.rewind(&bank);
                }
            }
            // ⛔ **The note bank grows with it**, and never shrinks, for exactly
            // the reasons above: it is shared with a plan the audio thread may
            // still be rendering.
            if let Ok(mut bank) = audio.notes.lock() {
                if playback.slots_needed() > bank.len() {
                    *bank = Arc::new(wavelyne_audio::notes::NoteBank::new(
                        playback.slots_needed(),
                    ));
                    // ⚠ A new bank has never been pushed to, so every stream's
                    // high-water mark has to go back to the playhead or the
                    // notes between here and there are never sent.
                    playback.seek_notes(&bank, 0);
                }
            }
        }

        // ⛔⛔ **THE INDEX IS REBUILT HERE, and this line is the whole fix.**
        //
        // ▶ Everything above this — the `Lookahead` type, the three devices
        // that read it, their gates — existed for the whole of Phase 7 and
        // **nothing ever built one**. ⚠ It is rebuilt on every reproject rather
        // than on a narrower signal for exactly the reason `retime` and
        // `sync_arm` are: anything that reprojects has committed an operation,
        // and adding a marker, moving a clip and re-rolling the seed are all
        // operations. A narrower list is the kind that goes stale.
        //
        // ⚠ **After `projection.apply`**, because the index is in the mixer's
        // channel order and that call is what settles it.
        //
        // ⛔ **Over what Play plays** — TASK-387C: in pattern mode the devices
        // that look ahead see the pattern, not the song's bar 1.
        if let Ok(mut slot) = audio.arrangement.lock() {
            let fresh = wavelyne_app::mixer::arrangement_index(heard, &projection, &mixer);
            // ⛔ ST1: a new `Arc` only when the index says something new — an
            // unchanged one is what lets a seam READ leave the plan alone.
            if **slot != fresh {
                *slot = Arc::new(fresh);
            }
        }

        // ⛔⛔ **A SAMPLER'S FILES: NAMED HERE, DECODED ELSEWHERE** (R4-1,
        // M3's closeout). The projection above read the decoded files from the
        // cache alone; what it found cold is named here — as cheaply, no disk —
        // and decoded by the sample worker with no lock held, which plans
        // again when it has. ⚠ And what no device plays any more is let go
        // (S4-2), dropped below once this lock is given back.
        let samples = wavelyne_app::samples::shared();
        let cold = samples.wanted(session.project());
        let let_go = samples.keep_only(session.project());
        // ⛔ R5B-1: the playhead back inside a loop the commit shortened.
        //
        // ⛔⛔ R6A-3: **unless the producer located since** — a click on the
        // ruler between the heading read above and the post was overridden by
        // a relocation worked out from where the playhead had been. ⚠ Under
        // the listening guard the locates were counted under, which every
        // locate is posted under, so none falls between the count and the
        // write.
        //
        // ⛔⛔ R7, the closeout's seventh review round: **and under the
        // session's lock, before this closure gives it back.** ▶ Posted after,
        // two reprojects raced: the older one's relocation landed between the
        // newer one's count and its post, and the newer one's — worked out
        // from the newer project — was the one dropped. ⚠ `Controls::relocate`
        // is atomics and takes no lock, so the lock order (`Audio::listening`)
        // is untouched.
        if let Some(subticks) = relocated {
            audio.controls.relocate(subticks, locates);
        }
        Some((
            (
                projection.state(session.project(), &mixer, METER_CHANNELS),
                also(session),
            ),
            (cold, let_go),
        ))
    })?
    .ok_or_else(|| "the mixer is in an unknown state after an earlier failure".to_owned())?;
    let (state, (cold, let_go)) = state;
    drop(let_go);
    warm_soon(cold);
    // ⛔⛔ **Only when something the plan is built from changed** — ST1. A seam
    // read comes through here too (`seam_state`), and every window re-reads
    // the seam after every edit; each of those used to build and publish a
    // whole plan. See `PlanInputs`.
    republish_if_changed(audio);
    // ⛔ **The timing crosses on the same path as the tracks.** Anything that
    // reprojects has committed an operation, and a tempo or metre change is one
    // of them — putting it anywhere narrower would mean finding every command
    // that can move a tempo mark, which is the kind of list that goes stale.
    retime(audio, project);
    // ⛔ **And so does the record tap, for exactly that reason.** `sync_arm`
    // had three call sites, and `project_undo`, `project_redo`, `project_new`,
    // `project_open`, `project_recovery_accept` and `open_from_argv` all move
    // `track.armed` without being one of them. Arm a track and press Ctrl+Z: the
    // project said nothing was armed and `Arm` still was, so Record wrote a
    // `.wav` and `stop_take` then found no armed track to put it on — the take
    // reached the disk and never became a clip. Found by the Phase Gate review.
    // ⚠ Here, because this is the one path from the model to the engine.
    sync_arm(audio, project);
    // ⛔⛔ TASK-679D: **and the playback worker is rung**, for the same reason:
    // a clip moved, a pattern stepped, a track added or a relocation posted
    // above is heard from its next pass, never a sleeping worker's net later.
    wake_playback();
    Ok(state)
}

/// ⛔ **The one path from a gesture to the model and on to the engine.**
///
/// ⛔ **It answers with the whole seam, and that is not tidiness.** Until Phase
/// Gate 4 it answered with the rack alone, and `MixerState` carries no
/// `summary` — so adding a track through the mixer left `File ▸ Undo` greyed
/// out, left the unsaved-changes dot dark, and left the arrangement's headers
/// showing the tracks from before the edit. ⚠ A producer who spent a session in
/// the mixer and quit was never told they had unsaved work. Found by driving
/// the shipped binary at the gate; no test could see it, because every test
/// asserted on the rack the command returned.
fn commit_and_reproject(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) -> Result<wavelyne_app::SeamState, String> {
    commit(project, gesture)?;
    seam_state(audio, project)
}

/// ⛔⛔ **[`commit_and_reproject`], for a take landing at Stop** — R2, the M4
/// code review (398.2, 2026-11-02). ▶ The take lands on `track` past a lock
/// that came mid-take when Record was pressed on it (`pressed_on`); every
/// other lock is asked as ever. See `Session::commit_take`.
fn commit_take_and_reproject(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    track: wavelyne_project::TrackId,
    pressed_on: Option<wavelyne_project::TrackId>,
) -> Result<wavelyne_app::SeamState, String> {
    with_session(project, |session| {
        session
            .commit_take(gesture, now_ms(), track, pressed_on)
            .map_err(|error| error.to_string())
    })??;
    seam_state(audio, project)
}

/// ⛔ **Plan a gesture under the session's lock, then commit it and read the
/// seam back** — the shape nearly every editing command has, written once.
///
/// ⚠ A plan that refuses is its own sentence, unchanged: the closure's error
/// comes back exactly as a `??` at the call site returned it.
fn commit_planned<E>(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    plan: impl FnOnce(
        &mut Session,
    ) -> Result<(wavelyne_project::OpKind, Vec<wavelyne_project::Edit>), E>,
) -> Result<wavelyne_app::SeamState, String>
where
    String: From<E>,
{
    let gesture = with_session(project, plan)??;
    commit_and_reproject(audio, project, gesture)
}

/// Stamps a gesture into the log and applies it. ⚠ Nothing is read back.
///
/// ⚠ **Split out for the callers with work between the commit and the
/// projection**: `device_add_now` loads the plugin first, so its latency is in
/// the first plan the audio thread is handed; and `load_device` writes a
/// latency back and leaves the one reproject to its caller. (`arrangement_drop`
/// no longer comes through here: since M2's review it plans and commits under
/// one session lock, `drop::plan_in` / `drop::commit_in`.) Everything else goes through [`commit_and_reproject`], which
/// is this and `seam_state` and nothing more.
fn commit(
    project: &tauri::State<'_, Project>,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) -> Result<(), String> {
    // ⛔ **Every other window hears it** — through `with_session`, which
    // publishes the session's own serial whenever a body moved it (IT1). This
    // used to bump the counter here and nowhere else, so an undo, an open or a
    // peer's edit reached no other window.
    with_session(project, |session| {
        let (kind, mut edits) = gesture;
        // ⛔⛔ TASK-610: **the low-end pair follows every local gesture HERE**,
        // under the same hold as the commit — a knob on either face, a pasted
        // recipe, a factory preset, a recalled chain — so a linked Sub's
        // crossover and its Widths' move as one undo step whichever door moved
        // them. ⚠ Cheap for a gesture that reaches neither device, and refused
        // in words for one that switches a Width's Link on with no Sub named.
        wavelyne_app::pair::follow(session.project(), &mut edits)?;
        session
            .commit((kind, edits), now_ms())
            .map_err(|error| error.to_string())
    })??;
    Ok(())
}

/// The rack, as it is right now.
#[tauri::command]
fn mixer_state(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    // ⚠ A read that also reprojects, so a rack opened after a project was
    // recovered or opened from `argv` is right on its first frame rather than
    // after the next edit.
    seam_state(&audio, &project)
}

/// Adds a track.
#[tauri::command]
fn mixer_add_track(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    kind: String,
    name: String,
) -> Result<wavelyne_app::SeamState, String> {
    let kind = match kind.as_str() {
        "midi" => wavelyne_project::TrackKind::Midi,
        "group" => wavelyne_project::TrackKind::Group,
        // ⚠ Audio is the default rather than an error: a front end that sends a
        // name this build does not know should get a track, not a refusal.
        _ => wavelyne_project::TrackKind::Audio,
    };
    commit_and_reproject(
        &audio,
        &project,
        wavelyne_project::ops::add_new_track(kind, name),
    )
}

/// ⛔ **Removes a track** — owner's requirement, TASK-045C.
///
/// ⚠ **Its clips go with it, in the same operation**, so one undo press brings
/// back the track *and* everything that was on it. See `ops::remove_track`.
///
/// ⛔ **The master is not removable and this is not the place that says so.**
/// The master has no `TrackId` at all, so there is no argument this command
/// could be given that would name it.
///
/// ⛔ **`async` — IT3**: the track's plugins are asked for their state before
/// they go, a round trip each, which never happens on the main thread.
#[tauri::command(async)]
fn mixer_remove_track(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    // ⛔ IT3 — the one undo press that brings the track back brings back the
    // sound its plugins had, not the one from the last save.
    capture_states_of(&project, &plugins, hosted_on(&project, id));
    let gesture = with_session(&project, |session| {
        wavelyne_project::ops::remove_track(session.project(), id)
    })?;
    // ⚠ Deleting the armed track would leave the engine's tap pointing at a
    // channel that is gone — which `reproject` prevents, because it ends in
    // `sync_arm`.
    let state = commit_and_reproject(&audio, &project, gesture)?;
    // ⛔ CRT2 — and its plugins' processes and windows go with it. Nothing let
    // them go until the project was replaced.
    sync_hosted_devices(&app, false);
    Ok(state)
}

/// ⛔ **Reorders the rack** — owner's requirement, TASK-045D.
///
/// ⚠ One operation for the whole drag, so one undo press puts the order back.
/// The order is the project's, which is what the arrangement's track headers
/// and the file read too — there is one answer to "what order are the tracks
/// in".
#[tauri::command]
fn mixer_reorder_tracks(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    order: Vec<String>,
) -> Result<wavelyne_app::SeamState, String> {
    let ids: Result<Vec<wavelyne_project::TrackId>, String> =
        order.iter().map(|text| parse_track(text)).collect();
    commit_and_reproject(
        &audio,
        &project,
        wavelyne_project::ops::reorder_tracks(ids?),
    )
}

/// Renames a track.
#[tauri::command]
fn mixer_rename_track(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    name: String,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    commit_and_reproject(
        &audio,
        &project,
        wavelyne_project::ops::rename_track(id, name),
    )
}

/// Moves a fader.
///
/// ⚠ `track` is `None` for the master, which is a project **field** rather than
/// a `Track` — see `op::ProjectField::MasterGainDb`. ⛔ Both are `OpKind::Mix`,
/// so a whole drag coalesces into one undo press.
/// ⚠ **`async`, for the reason `device_set_param` is.** ▶ Owner report,
/// 2026-09-06: *"playing with the knobs for an instrument did nothing and it
/// froze my app."* That was fixed for a device knob and not for a fader, and a
/// fader drag is the same shape — `gesture.tsx` calls this straight out of
/// `onpointermove`, so a synchronous command blocks the window for the length of
/// a reproject, 60 to 120 times a second.
#[tauri::command(async)]
fn mixer_set_gain(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: Option<String>,
    gain_db: f32,
) -> Result<wavelyne_app::SeamState, String> {
    let gesture = match track {
        Some(text) => wavelyne_project::ops::set_track_gain(parse_track(&text)?, gain_db),
        None => wavelyne_project::ops::set_master_gain(gain_db),
    };
    commit_and_reproject(&audio, &project, gesture)
}

/// Moves a pan control. ⚠ See `mixer_set_gain` for the master.
/// ⚠ **`async`, for the reason `device_set_param` is.** ▶ Owner report,
/// 2026-09-06: *"playing with the knobs for an instrument did nothing and it
/// froze my app."* That was fixed for a device knob and not for a fader, and a
/// fader drag is the same shape — `gesture.tsx` calls this straight out of
/// `onpointermove`, so a synchronous command blocks the window for the length of
/// a reproject, 60 to 120 times a second.
#[tauri::command(async)]
fn mixer_set_pan(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: Option<String>,
    pan: f32,
) -> Result<wavelyne_app::SeamState, String> {
    let gesture = match track {
        Some(text) => wavelyne_project::ops::set_track_pan(parse_track(&text)?, pan),
        None => wavelyne_project::ops::set_master_pan(pan),
    };
    commit_and_reproject(&audio, &project, gesture)
}

/// ⛔⛔ **Turns one of a strip's knobs** — Low, Mid, High, Room, Echo, Heat or
/// Pitch Mod (Freally Flipcopy's grid), Granular, or the strip compressor's
/// switch and settings (Freally Handscore's, TASK-423). See
/// `wavelyne_project::track::StripFx`.
///
/// ⚠ **`track` `None` is the master**, and the master has ONE knob, Granular
/// (Handscore's master had it after the sum); any other field asked of it is
/// refused here. ⚠ `field` arrives as the knob's wire name (`eqLowDb` …
/// `compressorMakeupDb`) and anything else is refused before this body runs; a
/// value past the knob's travel, or not a number, is refused by `apply`, as a
/// pan is.
/// ⚠ **`async`, for the reason `mixer_set_pan` is** — a knob drag calls this
/// out of `onpointermove`, 60 to 120 times a second, and the page sends it
/// through `sendLatest`.
#[tauri::command(async)]
fn mixer_set_fx(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: Option<String>,
    field: wavelyne_project::track::StripFxField,
    value: f32,
) -> Result<wavelyne_app::SeamState, String> {
    let gesture = match track {
        Some(text) => wavelyne_project::ops::set_track_fx(parse_track(&text)?, field, value),
        None if field == wavelyne_project::track::StripFxField::Granular => {
            wavelyne_project::ops::set_master_granular(value)
        }
        None => {
            return Err(format!(
                "the master's only knob is its granular, so {} cannot be turned on it",
                field.what()
            ))
        }
    };
    commit_and_reproject(&audio, &project, gesture)
}

/// Presses mute.
#[tauri::command]
fn mixer_set_mute(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    mute: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    commit_and_reproject(
        &audio,
        &project,
        wavelyne_project::ops::set_track_flag(id, wavelyne_project::op::TrackField::Muted, mute),
    )
}

/// Presses solo. `additive` is the `Ctrl`/`Cmd` modifier.
///
/// ⚠ **One operation however many strips change**, because pressing solo is one
/// gesture — see `wavelyne_app::mixer::solo_gesture`.
#[tauri::command]
fn mixer_press_solo(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    additive: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    let gesture = with_session(&project, |session| {
        wavelyne_app::mixer::solo_gesture(session.project(), id, additive)
    })?;
    commit_and_reproject(&audio, &project, gesture)
}

/// ⛔ **Solos `track` alone** — every other solo out, this one in — as one
/// operation, one undo, whatever was soloed (S1-1, the M3 review: the stage's
/// *Backing* turned off). ⚠ Not a press: see
/// `wavelyne_app::mixer::solo_alone_gesture`.
#[tauri::command]
fn mixer_solo_alone(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
) -> Result<wavelyne_app::SeamState, String> {
    let id = parse_track(&track)?;
    // ⛔ F2-9: a track that is gone is refused, never every solo cleared.
    let gesture = with_session(&project, |session| {
        wavelyne_app::mixer::solo_alone_gesture(session.project(), id)
    })??;
    commit_and_reproject(&audio, &project, gesture)
}

/// ⛔ **Which track the rack selects after this one is deleted** — owner's
/// requirement: the NEXT one, falling back to the previous when the last track
/// was the one deleted.
///
/// ⚠ Answered here rather than in the front end, and answered **before** the
/// delete: the order is the project's, and after the removal the deleted track
/// is not in it to have a neighbour.
#[tauri::command]
fn mixer_next_selection(
    project: tauri::State<'_, Project>,
    track: String,
) -> Result<Option<String>, String> {
    let id = parse_track(&track)?;
    with_session(&project, |session| {
        wavelyne_app::mixer::selection_after_removing(session.project(), id)
            .map(|next| next.to_string())
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// The arrangement — TASK-045 to TASK-051
//
// ⛔ **A window, not the project.** FR-013 is 200 tracks × 2 000 clips, which is
// 400 000 of them; sending that through `invoke` is hundreds of megabytes per
// read and it is the exact shape `prd.md` § 2.4 names as the mistake the meter
// path exists to avoid. The front end asks for what is on screen.
//
// ⛔ **One door in.** Every edit the arrangement can make is one variant of
// `ArrangementEdit`, and every variant becomes an `Operation`. See
// `wavelyne_app::arrangement`.
// ─────────────────────────────────────────────────────────────────────────────

/// Everything a single edit can change, read back after it applied.
fn seam_state(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    // ⛔⛔ **THE SERIAL IS THE SESSION'S OWN, READ UNDER THE SAME LOCK AS THE
    // STATE IT NAMES** — IT1, RC review of 2026-09-24.
    //
    // ⛔ **It counts CHANGES, not answers.** A window absorbs an answer and
    // records its serial; the same number rides the meter snapshot, so a window
    // whose copy is behind knows it has missed a change — and the window that
    // MADE it is already equal and does not re-read what it has. ⚠ A per-answer
    // counter would have every window re-reading its own gestures.
    //
    // ▶ It was the meter courier's counter, bumped by `commit` alone, and read
    // here separately from the state — so every answer to an undo, a redo, an
    // open, a save or a peer's edit carried the serial the window already held
    // and `absorb` dropped it. `Session::serial` moves wherever the session
    // does, and it is read in the same `with_session` as the summary and the
    // arrangement, so it is the serial OF this state rather than one taken a
    // moment before it.
    //
    // ⛔⛔ **AND THE MIXER WITH THEM** — #12, sync/session review of 2026-09-25.
    // ▶ The mixer was built under `reproject`'s lock and the rest read under a
    // second one, so a commit in between answered a fresh serial with a stale
    // mixer — and the window then ignored the re-read that would have fixed
    // it, because the serial was the one it already held. ⚠ One lock for all
    // four: `reproject_with` reads the rest where the mixer is built.
    let (mixer, (serial, summary, arrangement)) = reproject_with(audio, project, |session| {
        (
            session.serial(),
            session.summary(),
            // ⚠ The session's own view: it keeps the clip revision and reads
            // only the operations since (M2's /simplify), where
            // `arrangement::view` walked the log on every answer.
            session.arrangement_view(),
        )
    })?;
    let state = wavelyne_app::SeamState {
        serial,
        summary,
        arrangement,
        mixer,
    };

    // ⛔ **EVERY WINDOW HEARS EVERY EDIT** — TASK-063A, FR-008.
    //
    // ⛔ **The bug FR-008 would otherwise ship.** Each webview is its own
    // JavaScript context with its own stores, and without this the only window
    // that learns an edit happened is the one that made it. A detached mixer
    // would show the faders as they stood when it was opened, for ever — and it
    // would look completely normal.
    //
    // ⛔ **The signal rides the METER SNAPSHOT, not a Tauri event.** An event
    // needs `core:event:allow-listen`, which would be this product's first
    // capability grant — and this file's own header says why there are none:
    // *"a wrapper here needs none, because a command this crate registers is
    // always callable. That keeps the permission surface at nothing."* ⚠ The
    // events were written, wired, tested and green, and did nothing at all in
    // the BUILT application. Found by driving the shipped binary at Phase Gate 5.
    //
    // ⚠ What crosses is the SERIAL, four bytes on a channel every window already
    // reads sixty times a second. A window whose copy differs asks the seam for
    // the state — so this stays four bytes however large the change was.
    Ok(state)
}

/// What the ruler, the track headers and the transport's readouts draw from.
#[tauri::command]
fn arrangement_state(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    seam_state(&audio, &project)
}

/// ⛔ **The clips inside the visible window.**
///
/// ⚠ Answered from a per-track index, so the cost is proportional to what is on
/// screen rather than to what is in the project.
#[tauri::command]
fn arrangement_clips(
    project: tauri::State<'_, Project>,
    tracks: Vec<String>,
    from_tick: u64,
    to_tick: u64,
) -> Result<Vec<wavelyne_app::arrangement::ArrangementClip>, String> {
    let ids: Result<Vec<wavelyne_project::TrackId>, String> =
        tracks.iter().map(|text| parse_track(text)).collect();
    let ids = ids?;
    with_session(&project, |session| {
        wavelyne_app::arrangement::clips(session.project(), &ids, from_tick, to_tick)
    })
}

/// ⛔ **Every edit the arrangement can make.** One door, one operation.
#[tauri::command]
fn arrangement_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    edit: wavelyne_app::arrangement::ArrangementEdit,
) -> Result<wavelyne_app::SeamState, String> {
    commit_planned(&audio, &project, |session| {
        wavelyne_app::arrangement::gesture(session.project(), &edit)
    })
}

/// ⛔ **What the arrangement's picker lists** — the rack's patterns, the MIDI
/// patterns and the audio clips a producer can paint (TASK-437O). Read-only.
#[tauri::command]
fn arrangement_palette(
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::palette::ClipPalette, String> {
    with_session(&project, |session| {
        wavelyne_app::palette::palette(session.project())
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// Several arrangements, and the clip launcher — TASK-437S
//
// ⛔ The arrangements are project state: every edit one operation through
// `wavelyne_app::arrangements`. ⛔ A launch is NOT: it is a performance, held
// beside pattern mode's switch (`Audio::listening`) and heard through the same
// copy door (`Listening::heard`); only the scenes are saved and undone.
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **EVERY EDIT OF THE ARRANGEMENTS** — switch, new, copy, rename, delete,
/// merge. One operation each. ⚠ `first_name` names the project's one
/// arrangement when it has no entry yet (the page's words: Rust has no locale);
/// a rename of it gives it that entry first, which is nobody's undo step.
#[tauri::command]
fn arrangements_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    edit: wavelyne_app::arrangements::ArrangementsEdit,
    first_name: Option<String>,
) -> Result<wavelyne_app::SeamState, String> {
    let first = first_name.unwrap_or_default();
    let entry = with_session(&project, |session| {
        wavelyne_app::arrangements::needs_entry(session.project(), &edit, &first)
    })?;
    if let Some(gesture) = entry {
        commit(&project, gesture)?;
    }
    commit_planned(&audio, &project, |session| {
        let made = wavelyne_app::arrangements::gesture(session.project(), &edit)?;
        // ⛔ TASK-437S: a switch or a merge more than a room carries is refused
        // before it is tried, in the producer's language.
        match wavelyne_app::arrangements::room_refusal(&made, session.sharing()) {
            Some(refusal) => Err(refusal),
            None => Ok(made),
        }
    })
}

/// ⛔⛔ **EVERY EDIT OF THE LAUNCHER'S SCENES** — a row made (empty, or
/// captured from the clips under the playhead), renamed, deleted, a slot
/// filled or emptied. One operation each, one undo step.
#[tauri::command]
fn scenes_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    edit: wavelyne_app::launch::SceneEdit,
) -> Result<wavelyne_app::SeamState, String> {
    commit_planned(&audio, &project, |session| {
        wavelyne_app::launch::scene_gesture(session.project(), &edit)
    })
}

/// ⛔ **One change to the performance, on the next boundary** — the body of
/// every launch command. ⚠ Refused in pattern mode, which plays the open
/// pattern; the launched tracks' audio is read again from the playhead while
/// the transport rolls (`Playback::refresh`), so nothing buffered plays past
/// the boundary.
fn launch_change(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    act: impl FnOnce(
        &wavelyne_project::Project,
        &mut wavelyne_app::launch::Performance,
        u64,
    ) -> Result<Vec<wavelyne_project::TrackId>, String>,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    let rolling = audio.controls.state().is_rolling();
    let playhead = playhead_tick(audio);
    let (touched, view) = with_session(project, |session| match audio.listening.lock() {
        Ok(mut listening) => {
            if listening.mode() == wavelyne_app::patternplay::Mode::Pattern {
                return Err(
                    "Switch to Song to launch clips: pattern mode loops the open pattern."
                        .to_owned(),
                );
            }
            let song = session.project();
            let lead = if rolling { u64::from(song.ppq()) } else { 0 };
            let performance = listening.performance_mut();
            // ⛔ TASK-437S: pressed while it rolls with *Record the performance*
            // on, a take begins here if none is open, so this press is in it.
            if rolling {
                performance.begin_take(playhead);
            }
            let at = wavelyne_app::launch::boundary(song, playhead, performance.quantize(), lead);
            let touched = act(song, performance, at)?;
            performance.rebuild(song);
            Ok((touched, performance.view(song, playhead, rolling)))
        }
        Err(_) => Err("the transport is in an unknown state after an earlier failure".to_owned()),
    })??;
    if rolling {
        if let Ok(mut playback) = audio.playback.lock() {
            playback.refresh(&touched);
        }
    }
    // ⛔ The lookahead and the plan follow through the one path from the model
    // to the engine, as pattern mode's switch does.
    reproject(audio, project)?;
    Ok(view)
}

/// ⛔ **What the launcher draws** — every track's playing and queued clip, and
/// every scene. Read-only.
#[tauri::command]
fn launch_view(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    let rolling = audio.controls.state().is_rolling();
    let playhead = playhead_tick(&audio);
    with_session(&project, |session| match audio.listening.lock() {
        Ok(listening) => Ok(listening
            .performance()
            .view(session.project(), playhead, rolling)),
        Err(_) => Err("the transport is in an unknown state after an earlier failure".to_owned()),
    })?
}

/// ⛔⛔ **RECORD THE PERFORMANCE, ON OR OFF** — TASK-437S (FL Studio's
/// performance-mode recording, by function). On while the transport rolls, a
/// take begins at the playhead (otherwise at the next Play); off, the take
/// lands on the current arrangement as ONE operation (`launch::take_gesture`).
/// ⚠ Refused in pattern mode, which plays the open pattern, not the song.
#[tauri::command]
fn launch_record(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    on: bool,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    let rolling = audio.controls.state().is_rolling();
    let playhead = playhead_tick(&audio);
    let ended = match audio.listening.lock() {
        Ok(mut listening) => {
            if on && listening.mode() == wavelyne_app::patternplay::Mode::Pattern {
                return Err(
                    "Switch to Song to record the performance: pattern mode loops the open \
                     pattern."
                        .to_owned(),
                );
            }
            let performance = listening.performance_mut();
            performance.set_recording(on);
            if on {
                if rolling {
                    performance.begin_take(playhead);
                }
                None
            } else {
                performance.end_take(playhead)
            }
        }
        Err(_) => {
            return Err("the transport is in an unknown state after an earlier failure".to_owned())
        }
    };
    land_launcher_take(&audio, &project, ended, !rolling);
    launch_view(audio, project)
}

/// ⛔ **A take of the launcher's performance begins where Play starts the
/// transport** — TASK-437S. ⚠ Only with *Record the performance* on, in song
/// mode, and when none is open.
fn begin_launcher_take(audio: &Audio) {
    let playhead = playhead_tick(audio);
    if let Ok(mut listening) = audio.listening.lock() {
        if listening.mode() == wavelyne_app::patternplay::Mode::Song {
            listening.performance_mut().begin_take(playhead);
        }
    }
}

/// ⛔ **At Stop, the launcher's take lands** — TASK-437S.
fn end_launcher_take(audio: &tauri::State<'_, Audio>, project: &tauri::State<'_, Project>) {
    let playhead = playhead_tick(audio);
    let ended = audio
        .listening
        .lock()
        .ok()
        .and_then(|mut listening| listening.performance_mut().end_take(playhead));
    land_launcher_take(audio, project, ended, true);
}

/// ⛔⛔ **A RECORDED PERFORMANCE, WRITTEN ONTO THE CURRENT ARRANGEMENT** —
/// TASK-437S. ONE operation through the session (one undo; refused, as any
/// step is, in a room past what it carries), what it wrote kept for the
/// launcher to say. ⚠ Landed at a stop (`stopped`), the launcher hands every
/// track back to its arrangement, which now holds the take, so Play again
/// plays what was recorded; landed with the toggle going off while the
/// transport rolls, the performance plays on.
fn land_launcher_take(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    ended: Option<(wavelyne_app::launch::Take, u64)>,
    stopped: bool,
) {
    let Some((take, end)) = ended else {
        return;
    };
    let landed = with_session(project, |session| {
        let mut landing = wavelyne_app::launch::take_gesture(session.project(), &take, end);
        let problem = landing.gesture.take().and_then(|gesture| {
            session
                .commit(gesture, now_ms())
                .err()
                .map(|error| error.to_string())
        });
        (landing, problem)
    });
    let Ok((landing, problem)) = landed else {
        return;
    };
    let wrote = landing.clips > 0 && problem.is_none();
    if let Ok(mut listening) = audio.listening.lock() {
        let performance = listening.performance_mut();
        if landing.clips > 0 || !landing.locked.is_empty() || problem.is_some() {
            performance.reported(&landing, problem);
        }
        if stopped && wrote {
            performance.release();
        }
    }
    let _ = reproject(audio, project);
}

/// ⛔⛔ **THE LAUNCHER'S CLOCK** — TASK-437S, each pass of the playback
/// worker: a scene's follow action that is due is laid a beat before it is
/// needed (`Performance::advance`), and a take the transport stopped under on
/// its own (a marker that stops it, a lesson's cue) lands where it stopped. ⚠
/// The session is taken only while the launcher has something to watch;
/// answers whether it had (TASK-679D: the worker keeps ticking while it has).
fn launcher_pass(audio: &tauri::State<'_, Audio>, project: &tauri::State<'_, Project>) -> bool {
    let busy = audio.listening.lock().is_ok_and(|listening| {
        listening.mode() == wavelyne_app::patternplay::Mode::Song
            && listening.performance().wants_pass()
    });
    if !busy {
        return false;
    }
    let rolling = audio.controls.state().is_rolling();
    let playhead = playhead_tick(audio);
    let outcome = with_session(project, |session| match audio.listening.lock() {
        Ok(mut listening) => {
            let song = session.project();
            let lead = u64::from(song.ppq());
            let performance = listening.performance_mut();
            let ended = performance.watch(playhead, rolling);
            let touched = if rolling {
                performance.advance(song, playhead, lead)
            } else {
                Vec::new()
            };
            if !touched.is_empty() {
                performance.rebuild(song);
            }
            (touched, ended)
        }
        Err(_) => (Vec::new(), None),
    });
    let Ok((touched, ended)) = outcome else {
        return true;
    };
    if !touched.is_empty() {
        // ⚠ As a launch does (`launch_change`): the launched tracks' audio is
        // read again from the playhead, then the one path to the engine.
        if let Ok(mut playback) = audio.playback.lock() {
            playback.refresh(&touched);
        }
        let _ = reproject(audio, project);
    }
    land_launcher_take(audio, project, ended, true);
    true
}

/// ⛔⛔ **LAUNCHES ONE CLIP ON ONE TRACK**, on the next boundary.
#[tauri::command]
fn launch_clip(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    clip: String,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    let track = parse_track(&track)?;
    let clip = parse_clip(&clip)?;
    launch_change(&audio, &project, |song, performance, at| {
        if wavelyne_project::arrangements::find_clip(song, clip).is_none() {
            return Err("that clip is not in this project".to_owned());
        }
        performance.launch(track, clip, at);
        Ok(vec![track])
    })
}

/// ⛔⛔ **LAUNCHES A SCENE** — one row, every track on one boundary.
#[tauri::command]
fn launch_scene(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    scene: u32,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    launch_change(&audio, &project, |song, performance, at| {
        performance.launch_scene(song, scene as usize, at)?;
        Ok(song.tracks().iter().map(|track| track.id).collect())
    })
}

/// ⛔ **STOPS ONE TRACK, or every track** with `track` `None`, on the next
/// boundary.
#[tauri::command]
fn launch_stop(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: Option<String>,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    let track = track.as_deref().map(parse_track).transpose()?;
    launch_change(&audio, &project, |song, performance, at| match track {
        Some(one) => {
            performance.stop(one, at);
            Ok(vec![one])
        }
        None => {
            performance.stop_all(song, at);
            Ok(song.tracks().iter().map(|each| each.id).collect())
        }
    })
}

/// ⛔ **BACK TO THE ARRANGEMENT** — every track plays its timeline again from
/// the next boundary.
#[tauri::command]
fn launch_back(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    launch_change(&audio, &project, |song, performance, at| {
        performance.back_to_song(at);
        Ok(song.tracks().iter().map(|each| each.id).collect())
    })
}

/// ⛔ **Where a launch lands** — `bar`, `beat` or `off`. ⚠ The page's choice
/// for the session, never saved.
#[tauri::command]
fn launch_quantize(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    quantize: String,
) -> Result<wavelyne_app::launch::LaunchView, String> {
    launch_change(&audio, &project, |_, performance, _| {
        performance.set_quantize(wavelyne_app::launch::Quantize::from_word(&quantize));
        Ok(Vec::new())
    })
}

/// ⛔ **What is INSIDE one clip** — TASK-055, the piano roll's view.
///
/// ⚠ The arrangement's `clips` answers where a clip sits; this answers what it
/// contains. A MIDI clip only: an audio clip has its own editor (TASK-055A) and
/// the refusal says so rather than drawing an empty roll.
///
/// ⛔ **Or a Pattern Rack row's PART** (TASK-387B): `part` instead of `clip`, the
/// notes of a row with nothing placed (`editor::part_view`).
#[tauri::command]
fn editor_view(
    project: tauri::State<'_, Project>,
    clip: Option<String>,
    part: Option<wavelyne_app::editor::EditorPart>,
    // ⛔ **B5-1's ghost choice, and it is OPTIONAL on purpose.** ⚠ It is a
    // selection the panel owns, so a caller that has not got one — a test, a
    // probe, an older front end — asks for the roll without shadows rather than
    // being refused. See `GhostSource`.
    ghost_of: Option<wavelyne_app::editor::GhostSource>,
) -> Result<wavelyne_app::editor::EditorView, String> {
    let ghost_of = ghost_of.unwrap_or_default();
    with_session(&project, |session| match (&clip, &part) {
        (Some(clip), _) => wavelyne_app::editor::view(session.project(), clip, &ghost_of),
        (None, Some(part)) => {
            wavelyne_app::editor::part_view(session.project(), &part.source, &part.track, &ghost_of)
        }
        (None, None) => Err("neither a clip nor a part was named".to_owned()),
    })?
}

/// ⛔ **Every edit the piano roll can make.** One door, one operation.
///
/// ⚠ It answers with a `SeamState` like every other editing command, so a note
/// drawn lights Undo, marks the project unsaved and refreshes the arrangement's
/// outline in one round trip — the defect Phase Gate 4 found fourteen times.
#[tauri::command]
fn editor_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    edit: wavelyne_app::editor::EditorEdit,
) -> Result<wavelyne_app::SeamState, String> {
    commit_planned(&audio, &project, |session| {
        // ⚠ The author is the session's, so the ledger reads who wrote which
        // note after the log has been compacted — see `Note::author`.
        wavelyne_app::editor::gesture(session.project(), session.author(), &edit)
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// The Lyric Lane — TASK-118, FR-025, § F-14
//
// ⛔ **Its own view rather than a field of the arrangement's.** An
// `ArrangementView` is rebuilt on every seam answer, so a lyric sheet hanging
// off it would be serialised on every fader move. See `wavelyne_app::lyrics`.
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The words for one track**, and the punch range the prompter jumps to.
#[tauri::command]
fn lyrics_view(
    project: tauri::State<'_, Project>,
    track: String,
) -> Result<wavelyne_app::lyrics::LyricView, String> {
    with_session(&project, |session| {
        wavelyne_app::lyrics::view(session.project(), &track)
    })?
}

/// ⛔ **Everything the Pattern Rack draws** — OWNER-B3.
///
/// ⚠ `open` is the page's open pattern (TASK-387B): only its rows carry their
/// steps — see `patternrack::view`. Optional, so a caller without one gets the
/// rack without steps.
#[tauri::command]
fn pattern_rack(
    project: tauri::State<'_, Project>,
    open: Option<String>,
) -> Result<wavelyne_app::patternrack::PatternRackView, String> {
    let open = open
        .as_deref()
        .and_then(wavelyne_project::id::PatternId::parse);
    with_session(&project, |session| {
        wavelyne_app::patternrack::view(session.project(), open)
    })
}

/// ⛔ **Every edit the Pattern Rack can make.** One door, one operation.
///
/// ⛔ **Through `commit`**, for the reason `lyrics_edit` states directly below:
/// a rack that wrote the project directly would be invisible to undo, to the
/// crash journal, to Session Rewind, to the Split Sheet and to the room.
#[tauri::command]
fn pattern_rack_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    edit: wavelyne_app::patternrack::PatternRackEdit,
) -> Result<wavelyne_app::SeamState, String> {
    commit_planned(&audio, &project, |session| {
        // ⚠ The author signs the notes a step writes — `Note::author`.
        wavelyne_app::patternrack::gesture(session.project(), session.author(), &edit)
    })
}

/// ⛔⛔ **THE PATTERN RACK'S "+" KEY** — TASK-398C (owner, 2026-11-02: *a new
/// MIDI track with the instrument chosen in the browser, in the arrangement and
/// the mixer like any track, with a row in the open pattern, all as one undo
/// step*).
///
/// ⚠ The instrument is found as [`device_add_now`] finds one ([`listed_plugin`]:
/// a factory preset under its own id, a scanned plugin by its uid) and built
/// the same way, then `patternrack::new_row` makes the track, the instrument,
/// the row and its part as ONE operation. A hosted instrument is loaded before
/// the one projection, as `device_add_now` loads one. ⛔ Off the command
/// thread, for that function's measured reason. ⛔ Answers the track it made
/// (`PatternRackNewRow`), so the page selects it by name.
#[tauri::command]
async fn pattern_rack_new_row(
    app: tauri::AppHandle,
    pattern: String,
    name: String,
    uid: String,
) -> Result<wavelyne_app::patternrack::PatternRackNewRow, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let audio = app.state::<Audio>();
        let project = app.state::<Project>();
        let plugins = app.state::<Plugins>();
        let index = plugins.scan.index();
        let found = listed_plugin(&index, &uid)?;
        let device = wavelyne_app::plugins::added_device(&found.descriptor, &uid);
        let added = device.id;
        let (gesture, track) = with_session(&project, |session| {
            wavelyne_app::patternrack::new_row(session.project(), &pattern, &name, Some(device))
        })??;
        commit(&project, gesture)?;
        // ⚠ Not fatal, as in `device_add_now`: the card says why.
        let _ = load_device(&audio, &project, &plugins, track, added, None);
        Ok(wavelyne_app::patternrack::PatternRackNewRow {
            track: track.to_string(),
            seam: seam_state(&audio, &project)?,
        })
    })
    .await
    .map_err(|_| "adding the row did not finish".to_owned())?
}

/// ⛔ **Every edit the Lyric Lane can make.** One door, one operation.
///
/// ⛔ **Through `commit`, which is the whole point.** A lyric edit that wrote
/// the project directly would be invisible to undo, to the crash journal, to
/// Session Rewind, to the Split Sheet and to the room — four readings of one
/// log, broken silently, and only one of them noticed.
#[tauri::command]
fn lyrics_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    edit: wavelyne_app::lyrics::LyricEdit,
) -> Result<wavelyne_app::SeamState, String> {
    commit_planned(&audio, &project, |session| {
        wavelyne_app::lyrics::gesture(session.project(), &track, &edit)
    })
}

/// ⛔ **Takes a `.txt` or `.lrc` in, through the operating system's own picker.**
///
/// ⛔ **It takes no path, for the reason `arrangement_import` takes none.** A
/// page can hand a command any string; it cannot pick a file for somebody. ⚠
/// Cancelling is not an error — `None` says the producer changed their mind.
///
/// ⛔ **The file's CONTENT is taken in and stored in the project; nothing keeps
/// the path.** The recorded rule is *"a dropped file must be taken in, not
/// referenced"* — a lyric sheet pointing at a file in `%TEMP%` is a sheet that
/// empties itself the next time the machine tidies up.
// ⛔ `async` — IT6: it opens a native dialog, which must never be opened from the main thread.
#[tauri::command(async)]
fn lyrics_import(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    from_tick: u64,
    to_tick: u64,
) -> Result<Option<wavelyne_app::SeamState>, String> {
    // ⚠ Both extensions in one filter, because a producer with a folder of words
    // does not sort them by whether they happen to be timed.
    let Some(chosen) = pick_file(&app, "Lyrics", &["txt", "lrc"]) else {
        return Ok(None);
    };
    let bytes =
        std::fs::read(&chosen).map_err(|error| format!("that file could not be read: {error}"))?;
    let name = chosen.file_name().map_or_else(
        || "lyrics.txt".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    commit_planned(&audio, &project, |session| {
        let lines =
            wavelyne_app::lyrics::read(session.project(), &bytes, &name, from_tick, to_tick)?;
        wavelyne_app::lyrics::gesture(
            session.project(),
            &track,
            &wavelyne_app::lyrics::LyricEdit::Replace { lines },
        )
    })
    .map(Some)
}

/// ⛔⛔ **RAP IT: A TAKE TIMED AGAINST THE PLACED SYLLABLES** — TASK-395, the
/// flow grid's *Rap it* (Freally Handscore's FR-161, read in a DAW: the take is
/// one the producer recorded on the lyric sheet's track, a vocal or a flow
/// tapped on one key). ⛔ An analysis: it writes nothing.
///
/// ⚠ `async`, and the recording is read OUTSIDE the session's lock: the plan
/// is taken under it and let go of (`clip_to_midi`'s rule), so the disk read
/// blocks no other command. ⛔ The path is the project's (`clipconvert::
/// reading`, which refuses a path that is not a file on this machine), never
/// the page's.
#[tauri::command(async)]
fn lyrics_rap(
    project: tauri::State<'_, Project>,
    track: String,
    clip: String,
) -> Result<wavelyne_app::lyrics::RappedTake, String> {
    let clip_id = parse_clip(&clip)?;
    let (plan, read) = with_session(&project, |session| {
        let plan = wavelyne_app::lyrics::rap_plan(session.project(), &track, &clip)?;
        let read = if plan.notes.is_none() {
            Some(
                wavelyne_app::clipconvert::reading(session.project(), clip_id)
                    .map_err(|refusal| refusal.message().to_owned())?,
            )
        } else {
            None
        };
        Ok::<_, String>((plan, read))
    })??;
    let heard = match (&plan.notes, read) {
        (Some(notes), _) => notes.clone(),
        (None, Some(read)) => {
            let (mono, rate) = read_heard(&read, |_| {})?;
            wavelyne_app::lyrics::rap_heard(&mono, rate, &plan)
        }
        (None, None) => Vec::new(),
    };
    Ok(wavelyne_app::lyrics::rapped(&plan, &heard))
}

/// ⛔ **What one AUDIO clip looks like** — TASK-055A.
///
/// ⚠ It carries the session's rate beside the source's, so a mismatch can be
/// SAID rather than discovered by a producer wondering why their sample is
/// slow. See `AudioEditorView::source_rate`.
#[tauri::command]
fn audio_editor_view(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: String,
) -> Result<wavelyne_app::editor::AudioEditorView, String> {
    let rate = session_rate(&audio);
    with_session(&project, |session| {
        wavelyne_app::editor::audio_view(session.project(), &clip, rate)
    })?
}

/// ⛔ **Every edit the audio clip editor can make.** One door, one operation.
#[tauri::command]
fn audio_editor_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    edit: wavelyne_app::editor::AudioEditorEdit,
) -> Result<wavelyne_app::SeamState, String> {
    commit_planned(&audio, &project, |session| {
        wavelyne_app::editor::audio_gesture(session.project(), &edit)
    })
}

/// ⛔ **One window of a clip's waveform, read from the file** — TASK-055A.
///
/// ⛔ **`(async)` for the reason `arrangement_peaks` is**: this reads a file,
/// and a synchronous command runs on the thread that received the message. A
/// producer zooming into a waveform would be zooming a frozen window.
#[tauri::command(async)]
fn audio_editor_window(
    project: tauri::State<'_, Project>,
    source: String,
    from_frame: u64,
    frames: u64,
    buckets: usize,
) -> Result<wavelyne_app::editor::WaveWindow, String> {
    // ⛔ Gemini's review, B-9: the project's half under the session's lock, the file after it.
    let plan = with_session(&project, |session| {
        wavelyne_app::editor::wave_window_plan(
            session.project(),
            &source,
            from_frame,
            frames,
            buckets,
        )
    })??;
    wavelyne_app::editor::wave_window_read(&plan)
}

/// ⛔ **Where the hits are in a clip** — transient markers, carried from
/// TASK-055A.
///
/// ⛔ **`(async)` for the reason `audio_editor_window` is**: this reads a
/// file, and a synchronous command runs on the thread that received the message.
/// A producer asking for markers would be asking a frozen window.
#[tauri::command(async)]
fn audio_editor_transients(
    project: tauri::State<'_, Project>,
    clip: String,
) -> Result<Vec<u64>, String> {
    // ⛔ Gemini's review, B-9: the project's half under the session's lock, the file after it.
    let scan = with_session(&project, |session| {
        wavelyne_app::editor::transient_scan(session.project(), &clip)
    })??;
    wavelyne_app::editor::transients_in(&scan)
}

/// ⛔⛔ **WHERE A CHOP CUTS** — TASK-437S (FL Studio's *chop by transients* and *by file
/// regions*, by function): each audio clip's hits, by the audio editor's own detector, or its
/// file's cue points and regions, as ticks inside it. ⚠ The page sends them as ONE `cut`, so the
/// chop is one undo. ⚠ `(async)`: this reads files, as `audio_editor_transients` does.
///
/// ⛔ R9-1: **the files are read with the session's lock given back.** Every chosen clip's file
/// is opened and decoded for its hits (or read for its regions); under the lock, a selection of
/// long takes held every command and the playback worker for as long as that took. The project
/// is copied out under the lock, its undo log left behind, and the chop asked of the copy.
#[tauri::command(async)]
fn arrangement_chop_points(
    project: tauri::State<'_, Project>,
    clips: Vec<String>,
    by: wavelyne_app::playlist::ChopBy,
) -> Result<Vec<wavelyne_project::cut::CutAt>, String> {
    let copy = with_session(&project, |session| session.project().without_history())?;
    wavelyne_app::playlist::chop_points(&copy, &clips, by)
}

/// ⛔ **The whole song's clips, coarsely, for the zoom bar's mini preview** — TASK-437S.
#[tauri::command(async)]
fn arrangement_overview(
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::playlist::ArrangementOverview, String> {
    with_session(&project, |session| {
        wavelyne_app::playlist::overview(session.project())
    })
}

/// ⛔⛔ **A SPAN OF AN AUDIO CLIP MOVED IN PITCH, FORMANTS KEPT** — TASK-412,
/// FR-120. One undoable operation.
///
/// ⚠ **The moved audio is made BEFORE the move is committed**, outside the
/// session's lock and with the bar (`wavelyne_app::rendition`): so the move is
/// heard the moment it is in the project, and undo, save and every other
/// command go on while it is made. The gesture is planned again under the lock
/// at the commit, so an edit made to the clip while it rendered is kept; should
/// that change the rendition, the background worker makes the new one.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn audio_pitch_move(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: String,
    from_tick: u64,
    to_tick: u64,
    semitones: i32,
    cents: i32,
) -> Result<wavelyne_app::SeamState, String> {
    // ⚠ The bar is cleared on every path out, refusals included — the rule
    // `clip_to_midi` states.
    let span = (from_tick, to_tick, semitones, cents);
    let answer = audio_pitch_move_inner(&app, &audio, &project, &clip, span);
    publish_converted(&app);
    answer
}

/// [`audio_pitch_move`]'s work: plan, make the moved audio, commit.
fn audio_pitch_move_inner(
    app: &tauri::AppHandle,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    clip: &str,
    (from_tick, to_tick, semitones, cents): (u64, u64, i32, i32),
) -> Result<wavelyne_app::SeamState, String> {
    let planned = |project: &wavelyne_project::Project| {
        wavelyne_app::editor::pitch_move_gesture(
            project, clip, from_tick, to_tick, semitones, cents,
        )
    };
    let (_, plan) = with_session(project, |session| planned(session.project()))??;
    if let Some(plan) = plan {
        make_rendition(app, &plan)?;
    }
    commit_planned(audio, project, |session| {
        planned(session.project()).map(|(gesture, _)| gesture)
    })
}

/// ⛔⛔ **A CLIP'S RENDITION, MADE NOW WITH THE BAR** — TASK-413: what the audio
/// editor asks for once *Stretch* is chosen or its bars change, so the stretch
/// is heard at once rather than when the background worker reaches it.
/// Answers whether there was anything to make.
#[tauri::command(async)]
fn audio_clip_render(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
    clip: String,
) -> Result<bool, String> {
    let plan = with_session(&project, |session| {
        wavelyne_app::editor::rendition_of(session.project(), &clip)
    })??;
    let answer = plan.map_or(Ok(false), |plan| make_rendition(&app, &plan).map(|()| true));
    publish_converted(&app);
    answer
}

/// ⛔ **Makes one rendition on this thread, the bar following it** — on the
/// meter snapshot, as every conversion's does (see [`publish_converting`]).
/// ⛔ Never inside `with_session`: it reads a whole file and runs the studio's
/// offline processors over it.
fn make_rendition(
    app: &tauri::AppHandle,
    plan: &wavelyne_app::rendition::Plan,
) -> Result<(), String> {
    let mut shown: Option<(wavelyne_app::clipconvert::Step, u64)> = None;
    wavelyne_app::rendition::shared()
        .ensure(plan, &mut |step, done| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let permille = (done.clamp(0.0, 1.0) * 1_000.0).round() as u64;
            // ⚠ Only when the figure moved: the processors report often.
            if shown != Some((step, permille)) {
                shown = Some((step, permille));
                let mut progress = wavelyne_app::clipconvert::Converting::start(step, 1_000);
                progress.reached(permille);
                publish_converting(app, &progress);
            }
        })
        .map(|_| ())
}

/// What a MIDI clip draws. ⚠ One outline per pattern, however many clips share
/// it — which is what makes a pattern a pattern.
#[tauri::command]
fn arrangement_outline(
    project: tauri::State<'_, Project>,
    source: String,
) -> Result<wavelyne_app::arrangement::PatternOutline, String> {
    with_session(&project, |session| {
        wavelyne_app::arrangement::outline(session.project(), &source)
    })?
}

// ⚠ The rules about which regions may be detached, what their windows are
// called and how one is told apart from the application live in
// `wavelyne_app::window` beside every other window rule — where they can be tested
// without a running Tauri.
use wavelyne_app::window::{
    is_detachable, is_panel_window, panel_geometry_in, panel_label, panel_place, panel_window_size,
    DETACHABLE,
};

/// ⛔ **Whether a region is out in a window of its own, right now.**
///
/// ⛔ **Rust is the ONLY answer to this.** A front end that tracked it would
/// have five copies of it — one per webview — and they would come apart the
/// first time a producer pressed a detached window's own close button, which
/// the page never hears about. See `broadcast_panels`.
///
/// ⚠ A hidden window is NOT detached: the region belongs back inside the
/// application, which is what closing one means. § F-34's *"the button IS the
/// state"*, applied to a window.
fn is_detached(app: &tauri::AppHandle, region: &str) -> bool {
    app.get_webview_window(&panel_label(region))
        .and_then(|held| held.is_visible().ok())
        .unwrap_or(false)
}

/// ⛔ **Tells every window which regions are out.**
///
/// ⛔ **Called from all THREE places a panel can appear or vanish** — detach,
/// attach, and the producer pressing a detached window's own close button. The
/// third is the one a front end cannot see, and leaving it out would strand a
/// region: the main window would go on believing the panel was elsewhere and
/// would never draw it again.
fn broadcast_panels(app: &tauri::AppHandle) {
    // ⛔ **A BIT PER REGION, on the meter snapshot.** An event would need
    // `core:event:allow-listen` — this product's first capability grant — and
    // this file's own header says why there are none. See `meter::Signals`.
    //
    // ⚠ **One window lookup per region.** This asked for the whole list of
    // detached regions once per region — every window looked up again for
    // every bit, seven times over, to set the same seven bits.
    let mut mask = 0_u32;
    for (at, region) in DETACHABLE.iter().enumerate() {
        if is_detached(app, region) {
            mask |= 1 << at;
        }
    }
    with_signals(app, |signals| signals.panels = mask);
}

/// ⛔ **Tells every window where the producer is looking.**
///
/// ⚠ It bumps a counter on the meter snapshot; the windows that see it move ask
/// [`attention`] for the detail. Four bytes cross at frame rate; the detail
/// crosses once per change.
#[tauri::command]
fn set_attention(
    project: tauri::State<'_, Project>,
    selected: Option<String>,
    clip: Option<wavelyne_app::editor::OpenedClip>,
) -> Result<(), String> {
    let mut held = project
        .attention
        .lock()
        .map_err(|_| "the session is in an unknown state after an earlier failure".to_owned())?;
    // ⚠ The selection and the clip only: a lesson's lyric ask stays (F2R6).
    held.look(selected, clip);
    if let Ok(mut signals) = project.signals.lock() {
        signals.attention = signals.attention.wrapping_add(1);
    }
    Ok(())
}

/// ⛔⛔ **A LESSON'S ASK FOR THE LYRIC LANE, FOR EVERY WINDOW** — 425.2 (F2R6).
///
/// ▶ A making step asks for the lane (`src/state/lyricLane.ts`), and the ask
/// was the asking window's store alone — so with the arrangement popped out,
/// the lane never showed. ⚠ Kept beside the attention and carried on its
/// counter, as a look moved is (`wavelyne_app::editor::LyricLaneAsk`). Answers
/// the ask's number, so the asking window knows its own when it comes back.
#[tauri::command]
fn lyric_lane_ask(project: tauri::State<'_, Project>, flow: bool) -> Result<u32, String> {
    let mut held = project
        .attention
        .lock()
        .map_err(|_| "the session is in an unknown state after an earlier failure".to_owned())?;
    let asked = held.ask_lyric_lane(flow);
    if let Ok(mut signals) = project.signals.lock() {
        signals.attention = signals.attention.wrapping_add(1);
    }
    Ok(asked)
}

/// ⛔⛔ **WHAT THE ARRANGEMENT'S TOOLS PAINT, FOR EVERY WINDOW** — TASK-901 (the owner,
/// 2026-11-16: a pattern added or pressed in the pattern list can always be drawn).
///
/// ▶ The pick was the picking window's store alone (`src/state/picker.ts`), so a pattern
/// pressed in a Pattern Rack in a window of its own was never what the arrangement in the
/// main window drew. ⚠ Kept beside the attention and carried on its counter, as a lesson's
/// lyric ask is (`wavelyne_app::editor::PaintPick`). Answers the pick's number, so the
/// picking window knows its own when it comes back.
#[tauri::command]
fn paint_pick(project: tauri::State<'_, Project>, key: Option<String>) -> Result<u32, String> {
    let mut held = project
        .attention
        .lock()
        .map_err(|_| "the session is in an unknown state after an earlier failure".to_owned())?;
    let picked = held.pick_to_paint(key)?;
    if let Ok(mut signals) = project.signals.lock() {
        signals.attention = signals.attention.wrapping_add(1);
    }
    Ok(picked)
}

/// ⛔ **Where the producer is looking**, for a window that saw the counter move.
#[tauri::command]
fn attention(
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::editor::Attention, String> {
    project
        .attention
        .lock()
        .map(|held| held.clone())
        .map_err(|_| "the session is in an unknown state after an earlier failure".to_owned())
}

/// ⛔ **Which region THIS window is**, or `None` for the application's.
///
/// ⛔ **The window asks; it is not told.** Every webview runs the same bundle,
/// and what decides which one it draws is its own Tauri label — which the page
/// cannot choose. ⚠ A URL query was tried and does not survive
/// `WebviewUrl::App`; see `panel_detach`.
#[tauri::command]
fn panel_region(window: tauri::WebviewWindow) -> Option<String> {
    wavelyne_app::window::region_of_label(window.label()).map(str::to_owned)
}

/// ⛔ **Detaches one region into its own window** — TASK-063A, FR-008.
///
/// ⛔ **HIDDEN, NEVER DESTROYED.** Owner's rule, 2026-08-26. A window that is
/// created once and then shown and hidden keeps its geometry, its scroll
/// position and every store in its webview — so bringing a panel back is
/// instant and identical rather than a fresh window in a default spot.
///
/// ⛔⛔ **WHERE IT FIRST OPENS: BESIDE THE MAIN WINDOW, CASCADED; THEN WHERE IT
/// WAS LEFT** — TASK-398B (owner, 2026-11-02). Each region's window opens at its
/// own size (`window::panel_window_size`; the editor's is measured), placed by
/// `window::panel_place` from the main window's rectangle and the displays' work
/// areas — and, once moved, where it was left (`panelWindows`, saved when it
/// hides and on the way out). ⚠ **The old rule's fear is kept**: a remembered
/// place is used only while a display still holds its titlebar, so a window
/// left on an unplugged screen opens beside the main window instead of into
/// nothing — which matters more since TASK-408A, when the windows open at quit
/// come back at launch through here ([`panels_reopen`]).
/// ⛔ **`(async)`, AND IT DEADLOCKS WITHOUT IT.**
///
/// ⛔ **Building a webview window waits on the event loop; a synchronous
/// command IS the event loop.** On Windows the two wait for each other and the
/// press never returns — the window is half-created, its webview sits at
/// `about:blank`, and the whole application stops answering. ⚠ Found by
/// driving the shipped binary at Phase Gate 5. Nothing under `vite dev` or in
/// any test could see it: it is a property of the real event loop.
#[tauri::command(async)]
fn panel_detach(app: tauri::AppHandle, region: String) -> Result<(), String> {
    if !is_detachable(&region) {
        return Err("that is not a region".to_owned());
    }
    // ⛔ 425.2 (HR9): never a panel for an application on its way out.
    if !main_window_up(&app) {
        return Err(CLOSING.to_owned());
    }
    let label = panel_label(&region);

    // ⛔ **One panel window opened at a time** — TASK-430A. At launch the
    // reopening thread ([`reopen_panels`]) and a press on the page can both ask
    // for the same region; without this the second found a window still being
    // placed, showed it mid-placing, and the two raced over its size.
    let _opening = PANEL_OPENING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    // ⚠ Already made: show it where it was left, rather than building a
    // second one. This is the whole reason hiding beats destroying.
    if let Some(held) = app.get_webview_window(&label) {
        held.show().map_err(|error| error.to_string())?;
        // ⛔ TASK-679D (L6): its page, told it was hidden, is told it is seen.
        follow_sight(&app, &label);
        held.set_focus().map_err(|error| error.to_string())?;
        broadcast_panels(&app);
        return Ok(());
    }

    // ⛔ **The LABEL names the region, not the URL.** One page, one bundle, one
    // build — a second entry point would be a second place every theme, locale
    // and reduced-motion decision had to be made.
    //
    // ⛔ **A query string was tried first and does not work.** `WebviewUrl::App`
    // resolves against the bundle as a PATH, so `index.html?panel=mixer` is not
    // a file and the window loaded `about:blank` — in the BUILT application,
    // while working perfectly under `vite dev`. ⚠ Found by driving the shipped
    // binary at Phase Gate 5. See `panel_region` and `window::region_of_label`.
    let url = tauri::WebviewUrl::App("index.html".into());
    let (width, height) = panel_window_size(&region);
    // ⛔ Through `quiet_window`, like every window: WebView2's own traffic off
    // (TASK-679A), and the same arguments as the main window it shares an
    // environment with.
    let window = quiet_window::builder(&app, &label, url)
        // ⚠ Borderless, like the main window: Wavelyne draws its own titlebar and
        // a detached panel inherits the same controls and the same drag rules.
        .decorations(false)
        .title(format!("Freally Wavelyne — {region}"))
        .inner_size(f64::from(width), f64::from(height))
        // ⚠ Hidden until it is placed, so it never flashes at the system's
        // default spot first.
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;
    // ⛔ 425.2 (HR9): built while the main window's close began (a reopening at
    // launch, a detach in flight) — it goes now, or it outlives the application.
    if !main_window_up(&app) {
        let _ = window.destroy();
        return Err(CLOSING.to_owned());
    }
    let placed = place_panel_window(&app, &window, &region);
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())?;
    settle_panel_window(window, placed);
    broadcast_panels(&app);
    Ok(())
}

/// ⛔ See `panel_detach`: one panel window opened, or shown, at a time.
static PANEL_OPENING: Mutex<()> = Mutex::new(());

/// ⛔⛔ **A NEW PANEL WINDOW KEEPS THE SIZE IT WAS PLACED AT** — TASK-430A
/// (carried from M5 and M6's closeout). ▶ On the signed 0.12.0, once in two
/// probe runs, the third launch brought the Mixer back where it was left but
/// 100 px taller, and that quit stored 1650×986 physical where every other
/// run stores 1650×780: the window was sized after `place_panel_window` (a DPI
/// message's suggested rectangle, the webview's first layout). ⚠ So a moment
/// after it shows, and once more, its size is read and — if it drifted and is
/// not maximised — put back (`window::drifted`). Off the command's thread: the
/// two looks wait, and the window calls run through the event loop.
fn settle_panel_window(window: WebviewWindow, placed: WindowGeometry) {
    std::thread::spawn(move || {
        for wait in [150, 600] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            let Ok(size) = window.inner_size() else {
                return;
            };
            let maximized = window.is_maximized().unwrap_or(false);
            if let Some((width, height)) =
                wavelyne_app::window::drifted(placed, size.width, size.height, maximized)
            {
                let _ = window.set_size(PhysicalSize::new(width, height));
            }
        }
    });
}

/// Every display's WORK AREA — the screen less its taskbar — as
/// `wavelyne-app` wants them. ⚠ An error is an empty list, which
/// `window::panel_place` answers with the main window's own rectangle.
fn work_areas(window: &WebviewWindow) -> Vec<DisplayBounds> {
    displays_by(window, |monitor| {
        let area = monitor.work_area();
        bounds(area.position, area.size)
    })
}

/// ⛔ **Puts a panel's new window where `window::panel_place` says** — where it
/// was left if a display still holds it, else beside the main window, cascaded
/// (TASK-398B). ⚠ Position before size, for `restore_geometry`'s reason.
fn place_panel_window(
    app: &tauri::AppHandle,
    window: &WebviewWindow,
    region: &str,
) -> WindowGeometry {
    let main = app.get_webview_window(MAIN_WINDOW);
    let main_rect = main
        .as_ref()
        .and_then(current_geometry)
        .unwrap_or(WindowGeometry {
            x: 0,
            y: 0,
            width: wavelyne_app::window::DEFAULT_WIDTH,
            height: wavelyne_app::window::DEFAULT_HEIGHT,
            maximized: false,
        });
    let scale = main
        .as_ref()
        .and_then(|held| held.scale_factor().ok())
        .unwrap_or(1.0);
    let stored = store::read_document(store::PREFERENCES_FILE)
        .and_then(|document| panel_geometry_in(&document, region));
    let place = panel_place(region, stored, main_rect, &work_areas(window), scale);
    let _ = window.set_position(PhysicalPosition::new(place.x, place.y));
    let _ = window.set_size(PhysicalSize::new(place.width, place.height));
    if place.maximized {
        let _ = window.maximize();
    }
    place
}

/// ⛔ **Saves where a panel's window is** under `panelWindows` — when it hides,
/// and for each one showing on the way out (TASK-398B). The rules are
/// `save_geometry`'s: one read-modify-write under the document's lock, and a
/// minimised window's parking spot never stored.
fn save_panel_geometry(window: &WebviewWindow, region: &str) {
    save_geometry_with(
        window,
        |document| panel_geometry_in(document, region),
        |document, geometry| wavelyne_app::window::merge_panel_geometry(document, region, geometry),
    );
}

/// ⛔ Saves where every panel window that is showing is — on the way out, when
/// they close with the application and no hide ever ran for them.
fn save_open_panel_geometry(app: &tauri::AppHandle) {
    for region in DETACHABLE {
        if let Some(held) = app.get_webview_window(&panel_label(region)) {
            if held.is_visible().unwrap_or(false) {
                save_panel_geometry(&held, region);
            }
        }
    }
}

/// ⛔ **Hides a detached panel.** ⚠ It is never destroyed — see `panel_detach`.
/// ⚠ `(async)` like `panel_detach`, for the same reason: it touches windows,
/// and a window operation from the thread the event loop runs on is a deadlock
/// waiting for a reason.
#[tauri::command(async)]
fn panel_attach(app: tauri::AppHandle, region: String) -> Result<(), String> {
    let Some(held) = app.get_webview_window(&panel_label(&region)) else {
        return Ok(());
    };
    // ⛔ TASK-398B: where it was left, so it reopens there — next launch too.
    if is_detachable(&region) && held.is_visible().unwrap_or(false) {
        save_panel_geometry(&held, &region);
    }
    held.hide().map_err(|error| error.to_string())?;
    // ⛔ TASK-679D (L6): and its page is told it is not seen.
    follow_sight(&app, &panel_label(&region));
    broadcast_panels(&app);
    Ok(())
}

/// ⛔⛔ **THE PANEL WINDOWS ASKED TO REOPEN, HELD UNTIL THE MAIN WINDOW IS UP** —
/// TASK-408A. Filled by [`panels_reopen`], emptied by [`hand_over`]; the rule
/// itself is `wavelyne_app::window::Reopening`'s, where it is tested.
static REOPENING: std::sync::Mutex<wavelyne_app::window::Reopening> =
    std::sync::Mutex::new(wavelyne_app::window::Reopening::new());

/// ⛔⛔ **REOPENS THE PANEL WINDOWS THAT WERE OPEN WHEN WAVELYNE LAST CLOSED** —
/// TASK-408A (owner, 2026-11-04: *"reopened as left"*).
///
/// ⚠ **The page names them** (`src/state/reopen.ts`: its record, only panels
/// whose home is a window, after the agreement) **and this decides when**: at
/// once if the main window is up, else at the hand-over — never under the
/// splash, though the page asks from the hidden main window while it plays.
/// Each opens through [`panel_detach`]: where it was left, or beside the main
/// window if that place is on no screen any more. ⚠ No sound: Rust plays none,
/// and the page asks without a move.
#[tauri::command]
fn panels_reopen(app: tauri::AppHandle, regions: Vec<String>) {
    let now = REOPENING
        .lock()
        .map(|mut held| held.ask(&regions))
        .unwrap_or_default();
    reopen_panels(&app, now);
}

/// Opens each of `regions`' windows, one after another, **off this thread**:
/// building a webview window waits on the event loop, and [`hand_over`] runs
/// on it (see `panel_detach`'s `(async)`).
fn reopen_panels(app: &tauri::AppHandle, regions: Vec<&'static str>) {
    if regions.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for region in regions {
            // ⚠ One that fails is left for the next launch: its record still
            // says open, and the others still come back.
            let _ = panel_detach(app.clone(), region.to_owned());
        }
    });
}

/// ⛔⛔ **THE PANEL WINDOWS GO WITH THE APPLICATION** — TASK-408A.
///
/// ▶ A panel window is hidden, never destroyed (TASK-063A) — so it outlives the
/// main window's close unless something ends it: `tauri-runtime-wry` asks to
/// exit only when its LAST window is destroyed, and a hidden mixer is still a
/// window. A process left so would hold the single-instance lock, and the next
/// launch would only ask it to raise a main window it no longer has (found
/// reading the runtime, 2026-11-04; to be seen on the shipped binary). So the
/// main window's close takes them with it.
///
/// ⚠ **Destroyed, not closed**: a close asks `CloseRequested`, which hides a
/// panel and tells every window so — and which windows were showing at the
/// quit is what the next launch reopens (`Preferences.openWindows`). Their
/// places were saved just before ([`save_open_panel_geometry`]).
fn close_panel_windows(app: &tauri::AppHandle) {
    for (label, held) in app.webview_windows() {
        if is_panel_window(&label, MAIN_WINDOW) {
            let _ = held.destroy();
        }
    }
}

/// What a panel asked for while the application closes is told.
const CLOSING: &str = "Wavelyne is closing";

/// ⛔ **The main window's close has begun** — set by its `CloseRequested`, which
/// nothing cancels (425.2, HR9). See [`main_window_up`].
static MAIN_CLOSING: AtomicBool = AtomicBool::new(false);

/// ⛔ **Whether the main window is up and staying** — there, and its close not
/// begun (425.2, HR9).
fn main_window_up(app: &tauri::AppHandle) -> bool {
    !MAIN_CLOSING.load(Ordering::Acquire) && app.get_webview_window(MAIN_WINDOW).is_some()
}

/// ⛔ TASK-679D (L1, L6): what each window's page was last told about being
/// seen — see `webview::Sight`.
static SIGHT: std::sync::LazyLock<webview::Sight> =
    std::sync::LazyLock::new(webview::Sight::default);

/// ⛔⛔ **TELLS `label`'s PAGE WHETHER IT IS SEEN** — TASK-679D (L1, L6): the
/// window minimised, hidden (a panel's ✕) or shown, read as it stands now, and
/// a microphone or camera live keeps it seen (`webview::Sight`). ⚠ Called on
/// every window event that can change it ([`moves_sight`]), after every hide
/// and show this crate makes, and when a device is let go.
fn follow_sight(app: &tauri::AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let live = app
        .try_state::<Arc<webview::MediaConsent>>()
        .is_some_and(|consent| consent.wanted());
    let minimised = window.is_minimized().unwrap_or(false);
    let visible = window.is_visible().unwrap_or(true);
    if let Some(shown) = SIGHT.follow(label, minimised, visible, live) {
        if let Err(problem) = webview::tell_shown(&window, shown) {
            eprintln!(
                "⚠ {label}'s page could not be told it is {}: {problem}",
                if shown { "seen" } else { "hidden" }
            );
        }
    }
}

/// ⛔ TASK-679D (L1): **the window events after which a page may be seen or
/// not**: a resize (minimising and restoring are resizes on Windows: `WM_SIZE`),
/// the focus (a restore that sends no resize) and a move to another screen.
const fn moves_sight(event: &tauri::WindowEvent) -> bool {
    matches!(
        event,
        tauri::WindowEvent::Resized(_)
            | tauri::WindowEvent::Focused(_)
            | tauri::WindowEvent::ScaleFactorChanged { .. }
    )
}

/// ⛔⛔ **WHETHER A WINDOW'S CLOSE ONLY HIDES IT** — 425.2's review (HR9).
///
/// ▶ A panel window's close hides it (TASK-063A), and the main window's close
/// destroys the panels there are ([`close_panel_windows`]) — but one BUILT after
/// that close began (one reopening at launch, a detach in flight) outlived it,
/// and its ✕ only hid it: an invisible process holding the single-instance
/// lock, which every later launch only asked to raise a main window it no
/// longer had. ⛔ A panel's close hides it while the main window is up and
/// staying (`main_up`); otherwise it closes, and the application with it.
fn a_close_hides(label: &str, main_up: bool) -> bool {
    main_up && is_panel_window(label, MAIN_WINDOW)
}

/// ⛔ **The session's own timeline** — TASK-063, FR-024, § F-10.
///
/// ⚠ Asked for by the strip that draws it rather than pushed with the view:
/// most sessions never open it, and a ten-thousand-operation list on every seam
/// reply would be paid for by every producer who does not.
#[tauri::command]
fn session_moments(
    project: tauri::State<'_, Project>,
) -> Result<Vec<wavelyne_project::rewind::Moment>, String> {
    with_session(&project, |session| {
        wavelyne_project::rewind::moments(session.project().log())
    })
}

/// ⛔ **The arrangement as it stood at a moment** — TASK-063, FR-024.
///
/// ⛔ **A VIEW, never a mutation.** § F-10: *"Never mutate the log while
/// scrubbing."* The project is rebuilt into a shadow and only the shadow's
/// arrangement crosses back — the producer's own session is untouched, so a
/// scrub that fails leaves them exactly where they were.
///
/// ⛔⛔ **THE REPLAY RUNS WITH THE SESSION LOCK GIVEN BACK, OFF THE UI THREAD** —
/// CRT7, RC review of 2026-09-24. ▶ This was a synchronous command that
/// replayed up to `SNAPSHOT_EVERY` operations — and on the first frame of a
/// drag, the whole log up to the snapshot — INSIDE `with_session`, under a
/// comment saying the lock was not held across the replay. ⚠ The UI thread
/// froze for the replay and the playback worker, which takes that lock every
/// 20 ms, starved its rings. The operations it needs are copied out under the
/// lock — a copy of the log, no project — and replayed after it is given back.
#[tauri::command(async)]
fn session_rewind(
    project: tauri::State<'_, Project>,
    lamport: u64,
) -> Result<wavelyne_app::arrangement::ArrangementView, String> {
    use wavelyne_project::rewind::{replay_to, snapshot_before, snapshot_points};

    let held_snapshot = {
        // ⚠ Taken out and put back, so the session's lock is not held across
        // the replay. Only this command touches it.
        let mut slot = project.rewind_snapshot.lock().map_err(|_| {
            "the session is in an unknown state after an earlier failure".to_owned()
        })?;
        slot.take()
    };

    // ⚠ What the replay needs, copied under the lock: the header fields and
    // the operations up to the stamp. ⚠ Only up to it — a scrub never reads
    // past the handle, so the tail is not worth copying.
    let (author, name, created_at, operations) = with_session(&project, |session| {
        let held = session.project();
        (
            held.author(),
            held.name().to_owned(),
            held.created_at(),
            held.log().up_to(lamport),
        )
    })?;

    let (view, keep) = {
        let operations = operations.as_slice();

        // ⛔ **Replay from the nearest snapshot AT OR BEFORE the stamp.** One
        // after it holds operations the producer has scrubbed past, and
        // replaying forward cannot take them back — see `snapshot_before`.
        let points: Vec<(u64, usize)> = snapshot_points(operations)
            .into_iter()
            .enumerate()
            .map(|(at, stamp)| (stamp, at))
            .collect();
        let wanted = snapshot_before(&points, lamport).and_then(|at| points.get(at).map(|p| p.0));

        // ⚠ The snapshot we already hold, if it is the one this stamp wants.
        let held_snapshot = held_snapshot.filter(|(at, _)| Some(*at) == wanted);
        let snapshot = match (wanted, held_snapshot) {
            (Some(at), Some(kept)) => Some((at, kept.1)),
            // ⛔ **Built once, then kept.** The first frame of a drag pays for
            // it; every frame after replays at most `SNAPSHOT_EVERY`.
            (Some(at), None) => Some((
                at,
                replay_to(author, &name, created_at, operations, at, None),
            )),
            (None, _) => None,
        };

        let shadow = replay_to(
            author,
            &name,
            created_at,
            operations,
            lamport,
            snapshot.as_ref().map(|(at, project)| (project, *at)),
        );
        (wavelyne_app::arrangement::view(&shadow), snapshot)
    };

    if let Ok(mut slot) = project.rewind_snapshot.lock() {
        *slot = keep;
    }
    Ok(view)
}

/// ⛔ **Forks the session from a moment** — TASK-063, FR-024.
///
/// ⛔ **Nothing is discarded.** Both sides survive and the fork point is
/// recorded — see `ops::branch`.
#[tauri::command]
fn session_branch(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    name: String,
    lamport: u64,
) -> Result<wavelyne_app::SeamState, String> {
    let (_, gesture) = wavelyne_project::ops::branch(name, lamport, now_ms());
    commit_and_reproject(&audio, &project, gesture)
}

/// ⛔ **The takes nobody chose, and what they cost** — TASK-060, FR-019.
///
/// ⚠ Asked for by the panel that draws them, not pushed with the view: a
/// track can have a hundred shadows and most sessions look at none of them.
#[tauri::command]
fn arrangement_shadows(
    project: tauri::State<'_, Project>,
    track: String,
) -> Result<wavelyne_app::arrangement::ShadowTakes, String> {
    with_session(&project, |session| {
        wavelyne_app::arrangement::shadow_takes(session.project(), &track)
    })?
}

/// ⛔ **What an audio clip draws** — the peak cache, TASK-047.
///
/// ⚠ **Computed once per source and held**, because the scan reads a whole file
/// and a file read must never happen on the audio thread (Build Philosophy § 3)
/// or per frame.
///
/// ⛔ **`(async)` is load-bearing, and the comment here used to be wrong.** It
/// claimed the read happened "on a worker from Tauri's pool"; `#[tauri::command]`
/// on a synchronous function defaults to running **on the thread that received
/// the message**, so a whole-file read plus a SHA-256 over every byte blocked
/// the event loop on the first draw of every audio clip. ⚠ A producer dropping
/// a long take in saw the window stop responding for the length of the scan.
/// `(async)` moves it to the pool the comment always described.
#[tauri::command(async)]
fn arrangement_peaks(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    source: String,
) -> Result<wavelyne_explorer::peaks::Peaks, String> {
    let id = wavelyne_project::AudioSourceId::parse(&source)
        .ok_or_else(|| "that is not a source id".to_owned())?;

    // ⛔⛔ **THE PATH IS RESOLVED BEFORE THE CACHE IS ASKED, AND THAT IS THE
    // FIX — TASK-092.**
    //
    // ▶ This used to key an unbounded `BTreeMap` on the **source id**, which
    // has two defects the id cannot see past:
    //
    // 1. ⛔ **A file edited on disk kept its old waveform for the whole
    //    session.** A producer who normalises or trims a take in an editor and
    //    comes back gets the clip drawn from the audio it *used* to hold — and
    //    nothing ever invalidates it, because the id did not change.
    // 2. ⚠ **Nothing bounded it.** Every source scanned in a long session was
    //    held for the length of that session.
    //
    // `PeakCache` keys on **path + mtime + size**, so an edited file is a miss
    // and re-scans, and it evicts least-used past `MAX_CACHED`.
    let path = with_session(&project, |session| {
        session
            .project()
            .audio_source(id)
            .and_then(|source| source.path.clone())
    })?
    // ⚠ A source whose file has moved is not an error the producer caused, and
    // the project still opens — the clip draws as missing. See `AudioSource`.
    .ok_or_else(|| "that recording is not where it was".to_owned())?;

    if let Ok(mut cache) = audio.peaks.lock() {
        if let Some(held) = cache.get(&path) {
            return Ok(held.clone());
        }
    }

    let peaks = wavelyne_explorer::peaks::scan(&path).map_err(|error| error.to_string())?;
    if let Ok(mut cache) = audio.peaks.lock() {
        cache.insert(&path, peaks.clone());
    }
    Ok(peaks)
}

/// ⛔⛔ **WHETHER WAVELYNE WROTE THIS FILE, OR SOMEBODY HANDED IT TO US** —
/// TASK-106D.
///
/// ⚠ **A required parameter rather than a default**, and that is the entire
/// design. `AudioSource::recorded` decides whether a file's *bytes* may leave
/// this machine in a room, and it was set to `true` by construction inside
/// [`place_recording`] on the strength of a comment saying only the recorder
/// ever got there. ▶ [`arrangement_import`] did too, with a file out of a native
/// picker. A `bool` with a default is the shape that let that happen; an enum
/// the compiler demands at both call sites is the shape that cannot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Provenance {
    /// ⛔ Wavelyne's own recorder wrote it, into Wavelyne's own takes folder. It may
    /// travel — see `Session::takes_to_send`. ⛔⛔ R2: `pressed_on` is the track
    /// Record was pressed on, which its take lands on past a lock that came
    /// mid-take (`Session::commit_take`).
    Recorded {
        /// The track Record was pressed on — see `Audio::take_track`.
        pressed_on: Option<wavelyne_project::TrackId>,
    },
    /// ⛔ The producer chose it off their disk. ⚠ It may be a bought sample and
    /// this machine has no way to know, so its bytes never cross a room.
    Imported,
}

/// ⛔ **Puts a finished recording on a track.** The one path, and both the
/// import command and the recorder go through it.
///
/// ⛔ **The recorder did not, and that was the defect.** A take was written to
/// disk and its path was reported so the UI could name the file, and **nothing
/// ever put it on a track**: a producer pressed Record, performed, pressed Stop,
/// and the arrangement stayed empty. Owner's report, 2026-08-26. Everything this
/// needed already existed — the scan, the source, `ops::import_audio` — and no
/// code joined them up, which is HANDOFF trap 8 in its purest form.
///
/// ⚠ It runs off the audio thread and off the UI thread. `peaks::scan` reads
/// the whole file, which is also what gives the clip its waveform on the frame
/// it appears.
fn place_recording(
    audio: &Audio,
    project: &Project,
    file: &std::path::Path,
    track_id: wavelyne_project::TrackId,
    start_tick: u64,
    // ⛔⛔ **AND WHERE THE FILE CAME FROM, WHICH IS NOT OPTIONAL.** See
    // [`Provenance`] — this parameter exists because the comment below used to
    // say this function was only ever reached by a recording, and it was wrong.
    provenance: Provenance,
) -> Result<(), String> {
    let path = file.to_string_lossy().into_owned();
    let kind = with_session(project, |session| {
        session.project().track(track_id).map(|found| found.kind)
    })?
    .ok_or_else(|| "there is no such track".to_owned())?;
    if kind != wavelyne_project::TrackKind::Audio {
        return Err("a recording can only go on an audio track".to_owned());
    }
    if !file.is_file() {
        return Err("that file is not there any more".to_owned());
    }
    // ⛔ The scan is the validation: a file this build cannot read errors with a
    // sentence naming what it is, and nothing is committed.
    let peaks = wavelyne_explorer::peaks::scan(file).map_err(|error| error.to_string())?;

    // ⛔ **A file that ends early is refused rather than imported wrong.**
    //
    // ⚠ `scan` sets `truncated` when a chunk claims more bytes than the file
    // holds, and then answers with **no `sha256` at all** — hashing a fragment
    // and calling it the content of the recording would be worse. This used to
    // copy that empty slice into a `[0u8; 32]`, so every truncated import shared
    // one all-zero content address: the value a Phase 9 room uses to answer
    // *"do you already have this take?"*, and the thing that makes an embedded
    // source de-duplicable. Two different half-written files would have read as
    // the same audio.
    //
    // ⚠ And `frames` comes from the header, not from what was read, so the clip
    // would have covered bars of audio the file does not contain.
    //
    // ⛔ Found by the Phase Gate 4 code review. A take a crash cut short is
    // exactly the file this product's recovery path exists for, so the refusal
    // names what happened rather than blaming the producer.
    if peaks.truncated {
        return Err(
            "that recording ends before its own header says it should — it was probably \
             cut short by a crash. Repair it before importing, so its length and its \
             content are what Wavelyne records."
                .to_owned(),
        );
    }

    let name = file.file_stem().map_or_else(
        || "Recording".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );

    let mut sha256 = [0_u8; 32];
    for (slot, byte) in sha256.iter_mut().zip(peaks.sha256.iter()) {
        *slot = *byte;
    }

    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: name.clone(),
        path: Some(path.clone()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256,
        // ⚠ A recording has no pack to name — see `recorded` below.
        need: None,
        // ⛔⛔ **WAVELYNE JUST WROTE THIS FILE, SO WAVELYNE KNOWS IT IS OURS.** ▶ Owner,
        // 2026-09-07: recordings travel, bought samples do not. This is the one
        // place the difference can be established as a fact rather than guessed
        // from a path.
        //
        // ⛔⛔ **AND IT USED TO BE `true` UNCONDITIONALLY, WHICH WAS WRONG.**
        // ▶ Found while building TASK-106D's transfer. The comment here claimed
        // *"`place_recording` is only ever reached from the take Wavelyne itself
        // recorded into `takes_dir`"* — and `arrangement_import` has called it
        // since TASK-049 with a file the producer picked in a native dialog,
        // which is exactly a **bought sample**. So every imported `.wav` was
        // marked as this machine's own recording: it lost its `Need`, so a
        // collaborator was never told which pack to buy, and the moment a take
        // transfer existed its bytes would have crossed the room. The one rule
        // this phase is built around, broken by a default.
        recorded: matches!(provenance, Provenance::Recorded { .. }),
    };

    // ⚠ How long the file is, on the project's grid — `Project::ticks_covered`,
    // ⛔ the one sum the take's live shape stands on too (TASK-900).
    let length_ticks = with_session(project, |session| {
        session
            .project()
            .ticks_covered(start_tick, peaks.frames, peaks.sample_rate)
    })?;

    // ⛔ **A TAKE LANDS ON ITS OWN LANE, AND THE COMP CHOOSES IT** — TASK-059.
    //
    // Owner's requirement, 2026-08-27: *"when you start a new recording it should
    // overwrite the old recording"*. `import_audio` put the clip on top and both
    // played — a punch-in with the old vocal still underneath it. `record_over`
    // fixed that by trimming what the take covered.
    //
    // ⛔ **`record_take` is the same promise kept a better way.** The new take
    // is what is heard, exactly as before — but the earlier take is not trimmed
    // at all: it stays whole, on its own lane, one swipe away. A producer who
    // punches in over a good line and then wants it back gets it back without
    // having to remember how many presses of undo ago that was.
    //
    // ⚠ Nothing is destroyed either way; this destroys less.
    with_session(project, |session| {
        let (kind, mut edits) = wavelyne_project::ops::record_take(
            session.project(),
            source,
            track_id,
            start_tick,
            length_ticks,
            name,
        );

        // ⛔⛔ **THE TAKE CONSUMES THE SPAN IT WAS DRAWN INTO** — owner
        // instruction, 2026-08-29.
        //
        // ▶ A blank clip is *"somewhere a take is going to go"*, so once the
        // take is there the blank has done its job. Leaving it would put a
        // dashed empty rectangle underneath every recording, and — worse —
        // `punch_span` would still find it and punch the NEXT take into the
        // same bars.
        //
        // ⛔ **In the SAME gesture, so it is one press of undo.** Two
        // operations would mean undoing a take left an empty span behind, and
        // undoing twice removed a span the producer drew by hand.
        let consumed: Vec<wavelyne_project::ClipId> = session
            .project()
            .clips_on(track_id)
            .into_iter()
            .filter(|clip| clip.content.is_blank())
            // ⚠ Overlap, not containment: a take that stopped early still
            // fills the span it was recorded into, and one that began mid-span
            // still belongs to it.
            .filter(|clip| {
                clip.start_tick < start_tick.saturating_add(length_ticks)
                    && clip.start_tick.saturating_add(clip.length_ticks) > start_tick
            })
            .map(|clip| clip.id)
            .collect();
        // ⛔ CRPA6: `remove_clips_from`, so a pattern row playing a consumed
        // blank lets go of it in the same operation.
        edits.extend(wavelyne_project::ops::remove_clips_from(session.project(), &consumed).1);

        // ⛔⛔ R2: a recording lands past a lock that came mid-take, on the
        // track Record was pressed on; an import is asked every lock.
        let pressed_on = match provenance {
            Provenance::Recorded { pressed_on } => pressed_on,
            Provenance::Imported => None,
        };
        session
            .commit_take((kind, edits), now_ms(), track_id, pressed_on)
            .map_err(|error| error.to_string())
    })??;

    if let Ok(mut cache) = audio.peaks.lock() {
        // ⚠ Held straight away, so the clip draws its waveform on the frame it
        // appears rather than after a second read of the same file.
        //
        // ⚠ **Keyed by the FILE, not the source id** — TASK-092. The take was
        // written a moment ago, so its mtime and size are the ones the cache
        // will compare against on the next read.
        cache.insert(file, peaks);
    }
    Ok(())
}

/// ⛔⛔ **WHAT IS BEING DRAGGED OVER THE WINDOW RIGHT NOW** — TASK-049.
///
/// ⛔ **The paths live here and never cross to the page.** They come from the
/// operating system's own drop event, which is what makes them trustworthy —
/// the same argument the native picker makes, arrived at from the other
/// direction. The page is told the file *names* and what kind they are, decides
/// which track and which tick, and asks for the import by nothing but those two
/// numbers. ▶ `no_command_opens_a_path_from_the_page.rs` is the gate that
/// records why this shape and not the obvious one.
#[derive(Default)]
struct Dropping {
    inside: Mutex<PendingDrop>,
}

/// The drag in flight, if there is one.
#[derive(Default)]
struct PendingDrop {
    /// ⛔ Which window it is over — the arrangement is detachable, see
    /// [`wavelyne_app::drop::DropOffer`].
    window: String,
    /// The files themselves. ⚠ Emptied when the drag leaves or lands.
    paths: Vec<std::path::PathBuf>,
    /// ⛔ **What the last drop landed, until the page reads it** — TASK-361C.
    /// [`arrangement_drop`] answers the seam state (`commitSeam`'s one reply
    /// shape), so what a whole song made — its tracks, its sections, the parts
    /// that lost their sound — is handed over by [`drop_landed`], once.
    landed: Option<wavelyne_app::drop::DropLanded>,
}

/// ⛔ **A bound against a hostile drag, not a product rule.**
///
/// ⚠ Nothing stops somebody selecting an entire sample library and dropping it
/// on the arrangement, and each file is a full decode. The same distinction
/// `MAX_ROOTS_CARRIED` and `smf::MAX_NOTES` carry: this is untrusted input
/// arriving from outside the process.
const MAX_DROPPED_FILES: usize = 64;

/// ⛔ **Publishes the drag on the meter snapshot.**
///
/// ⚠ **On the snapshot rather than as an event, and it is not a preference.** A
/// Tauri event needs `core:event:allow-listen` — this product's first capability
/// grant — and the position has to arrive at frame rate, which `invoke` cannot
/// do: it is a queue, and under load the replies land late and in a batch. That
/// is the same argument the playhead makes. See `wavelyne_audio::meter::Signals`.
fn publish_drag(
    app: &tauri::AppHandle,
    state: u32,
    position: Option<(i32, i32)>,
    fresh_files: bool,
) {
    with_signals(app, |signals| {
        write_drag(signals, state, position, fresh_files);
    });
}

/// The drag, written onto the signals — [`publish_drag`]'s body, for a caller
/// that already holds the [`Project`].
fn write_drag(
    signals: &mut wavelyne_audio::meter::Signals,
    state: u32,
    position: Option<(i32, i32)>,
    fresh_files: bool,
) {
    signals.drop_state = state;
    if let Some((x, y)) = position {
        signals.drop_x = x;
        signals.drop_y = y;
    }
    // ⛔ **The serial moves when WHAT is dragged changes, never when it moves.**
    // A drag crossing the window is sixty position changes a second; the page
    // must not ask the seam anything about those. See `Signals::drop_serial`.
    if fresh_files {
        signals.drop_serial = signals.drop_serial.wrapping_add(1);
    }
}

/// Where the pointer is, in CSS pixels, from an event in physical ones.
///
/// ⛔ **Converted here because the window knows its scale factor and the page
/// only knows its own guess.** A drop on a 150 % display would otherwise land a
/// third of the way down the arrangement from where the producer let go — and
/// would be exactly right on a 100 % one, which is the machine it was built on.
#[allow(clippy::cast_possible_truncation)]
fn css_position(window: &tauri::Window, position: tauri::PhysicalPosition<f64>) -> (i32, i32) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    (
        (position.x / scale).round() as i32,
        (position.y / scale).round() as i32,
    )
}

/// ⛔ **Remembers what a drag is carrying, and tells every window.**
fn hold_drag(window: &tauri::Window, paths: Vec<std::path::PathBuf>, at: (i32, i32), state: u32) {
    let app = window.app_handle().clone();
    if let Some(dropping) = <tauri::AppHandle as tauri::Manager<_>>::try_state::<Dropping>(&app) {
        if let Ok(mut held) = dropping.inside.lock() {
            held.window = window.label().to_owned();
            held.paths = paths;
        }
    }
    publish_drag(&app, state, Some(at), true);
}

/// ⛔ **Takes the drag the operating system is carrying** — TASK-049.
///
/// ⚠ It answers the file NAMES and their kinds, never the paths. See
/// [`Dropping`].
#[tauri::command]
fn drop_candidates(dropping: tauri::State<'_, Dropping>) -> wavelyne_app::drop::DropOffer {
    let Ok(held) = dropping.inside.lock() else {
        return wavelyne_app::drop::DropOffer::default();
    };
    wavelyne_app::drop::DropOffer {
        window: held.window.clone(),
        files: held
            .paths
            .iter()
            .map(|path| {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                wavelyne_app::drop::DropCandidate {
                    kind: wavelyne_app::drop::kind_of(&name),
                    name,
                }
            })
            .collect(),
    }
}

/// ⛔⛔ **LANDS THE DROPPED FILES ON A TRACK, OR ON A NEW ONE** — TASK-049.
///
/// ⛔ **It takes no path**, for the reason `arrangement_import` takes none: a
/// path from the page is persisted into `AudioSource.path` and reopened on every
/// draw. What the page supplies is a track and a tick, both of which it is the
/// only thing that knows — the arrangement's scroll, zoom and row layout live in
/// the webview and Rust cannot turn a pointer position into a lane.
///
/// ⚠ **`track: None` means empty ground**, which creates a track of the file's
/// own kind named after it — the roadmap's rule, and the one place a drop may
/// add a track.
///
/// ⚠ **The paths come from a drop, which is the producer choosing a file** —
/// the same property that makes a picker's result trustworthy. They are still
/// checked: each has to be a file that exists and that this build can read,
/// and the read is what produces a source's frame count and content hash.
///
/// ⛔ **MIDI onto MIDI, audio onto audio.** A drop of the wrong kind is refused
/// with a sentence rather than silently creating a track — TASK-049's rule,
/// enforced by `wavelyne_app::drop::plan`, where the track's kind is known.
///
/// ⚠ **`async`, so the window does not freeze.** Each file is a full decode:
/// `peaks::scan` reads the whole thing, and a synchronous command runs on the UI
/// thread.
#[tauri::command(async)]
fn arrangement_drop(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    dropping: tauri::State<'_, Dropping>,
    track: Option<String>,
    start_tick: u64,
) -> Result<Option<wavelyne_app::SeamState>, String> {
    // ⛔⛔ **ONLY A RELEASE LANDS ANYTHING** — found by the security review.
    //
    // ⚠ `Dropping` is filled on `Enter` as well as on `Drop`, because the page
    // needs the file names to draw a target while the button is still down. This
    // command used to land whatever was in there, so a call made mid-hover would
    // have imported files the producer had not let go of.
    //
    // ⚠ Read off the `Project` this command already holds. It used to reach the
    // same object through `project.app` and `try_state`, and skipped this check
    // outright whenever `app` was unset — so it now always runs.
    let dropped = project.with_signals(|signals| signals.drop_state)
        == Some(wavelyne_audio::meter::drop_state::DROPPED);
    if !dropped {
        return Ok(None);
    }

    // ⛔ **The paths are TAKEN, not read.** A second press cannot land the same
    // files twice, and nothing is left in memory after the drop it belonged to.
    let paths = {
        let mut held = dropping
            .inside
            .lock()
            .map_err(|_| "the drag is in an unknown state".to_owned())?;
        held.window = String::new();
        std::mem::take(&mut held.paths)
    };
    project.with_signals(|signals| {
        write_drag(signals, wavelyne_audio::meter::drop_state::NONE, None, true);
    });

    if paths.is_empty() {
        // ⚠ Not an error: a drop the producer aborted, or one this window did
        // not own, is a change of mind rather than a failure.
        return Ok(None);
    }
    if paths.len() > MAX_DROPPED_FILES {
        return Err(format!(
            "that is {} files at once — Wavelyne imports up to {MAX_DROPPED_FILES} in one drop",
            paths.len()
        ));
    }

    let onto = match track {
        Some(id) => wavelyne_app::drop::Onto::Track(parse_track(&id)?),
        None => wavelyne_app::drop::Onto::NewTrack,
    };

    // ⛔⛔ **T6 / IA8 — A COPY THAT DOES NOT LAND IS REMOVED.**
    //
    // ▶ `landing_for` copies a `%TEMP%` drop into Imports before it reads it
    // (see `drop::must_be_copied_in`), and it did so for every file BEFORE
    // `plan` could refuse the drop — a MIDI file onto an audio track, a file
    // that failed to read halfway down the list. Every refusal left full-size
    // copies in Imports that no clip referenced and nothing would ever delete.
    // ⚠ So every way out of this command before the commit lands removes the
    // copies this drop made, and only those: a path that is the file the
    // producer dropped is theirs and is never touched.
    let mut landings = Vec::with_capacity(paths.len());
    for path in &paths {
        match landing_for(path) {
            Ok(landing) => landings.push(landing),
            Err(error) => {
                forget_copies(&paths, &landings);
                return Err(error);
            }
        }
    }

    // ⛔⛔ **PLANNED AND COMMITTED UNDER ONE LOCK** — A1-8, review of
    // 2026-10-30. ▶ It planned under the session's lock, gave it back, and
    // committed under a second (`commit`), and the plan's tempo map, metres
    // and markers are whole values worked out from the project as it was: an
    // Open or a peer's edit between the two was overwritten by them. ⚠
    // `drop::commit_in` refuses a plan the session moved under, besides.
    let landed = with_session(&project, |session| {
        let planned = wavelyne_app::drop::plan_in(session, &landings, onto, start_tick)
            .map_err(|refusal| refusal.message())?;
        wavelyne_app::drop::commit_in(session, planned, now_ms())
    });
    let landed = match landed {
        Ok(Ok(landed)) => landed,
        Ok(Err(error)) | Err(error) => {
            forget_copies(&paths, &landings);
            return Err(error);
        }
    };
    // ⚠ Only once it has COMMITTED: a refused drop landed nothing to tell of.
    if let Ok(mut held) = dropping.inside.lock() {
        held.landed = Some(landed);
    }

    // ⚠ The peaks are held straight away, so a dropped clip draws its waveform
    // on the frame it appears rather than after a second read of the same file.
    // The same thing `place_recording` does with a take.
    //
    // ⛔⛔ **KEYED BY THE PATH THE PROJECT STORED, NOT THE ONE THAT WAS
    // DROPPED.** For a `%TEMP%` drop those differ — the project holds the copy
    // in Imports — and the peaks were filed under the original: a key no clip
    // ever asked for, so the waveform read the file a third time, and the
    // original may already be gone by then.
    //
    // ⚠ **Scanned with the cache's lock given back.** A scan reads and hashes
    // the whole file, and every waveform the arrangement draws asks this cache —
    // holding it across a disk read of a dropped stem froze them all for as long
    // as the disk took.
    let missing: Vec<std::path::PathBuf> = match audio.peaks.lock() {
        Ok(mut cache) => stored_paths(&landings)
            .into_iter()
            .filter(|stored| cache.get(stored).is_none())
            .collect(),
        Err(_) => Vec::new(),
    };
    let scanned: Vec<(std::path::PathBuf, wavelyne_explorer::peaks::Peaks)> = missing
        .into_iter()
        .filter_map(|stored| {
            wavelyne_explorer::peaks::scan(&stored)
                .ok()
                .map(|peaks| (stored, peaks))
        })
        .collect();
    if let Ok(mut cache) = audio.peaks.lock() {
        for (stored, peaks) in scanned {
            cache.insert(&stored, peaks);
        }
    }

    seam_state(&audio, &project).map(Some)
}

/// ⛔ **The paths the project will hold for these landings** — a copy in
/// Imports for a file that had to be taken in, the dropped file otherwise.
fn stored_paths(landings: &[wavelyne_app::drop::Landing]) -> Vec<std::path::PathBuf> {
    landings
        .iter()
        .filter_map(|landing| match landing {
            wavelyne_app::drop::Landing::Audio { source, .. } => {
                source.path.as_ref().map(std::path::PathBuf::from)
            }
            wavelyne_app::drop::Landing::Midi { .. } => None,
        })
        .collect()
}

/// ⛔ **Which of these landings are copies THIS drop made into Imports.**
///
/// ⚠ `landings[i]` answers `dropped[i]` — `arrangement_drop` builds them in
/// order and stops at the first refusal. A landing is a copy when the project
/// would store a path that is NOT the one the producer dropped and that lies in
/// Imports: `drop::take_in_to` claims its file with `create_new`, so a copy is
/// always a file this drop created and nothing else can be using yet.
///
/// ⛔ **Never the dropped file itself.** A sample dropped from anywhere else is
/// stored at its own path, and removing that would delete the producer's file.
/// ⚠ No Imports folder means nothing was copied, and so nothing is named.
///
/// ⚠ **Only the landings that succeeded, and only audio** — review item 15,
/// 2026-09-25. A file that fails its own read removes its own copy inside
/// `drop::landing_for`, which is the only place that knows it made one, and a
/// `.mid` is never copied: its notes land in the project and no clip names it.
fn copies_made(
    dropped: &[std::path::PathBuf],
    landings: &[wavelyne_app::drop::Landing],
    imports: Option<&std::path::Path>,
) -> Vec<std::path::PathBuf> {
    let Some(imports) = imports else {
        return Vec::new();
    };
    dropped
        .iter()
        .zip(landings)
        .filter_map(|(original, landing)| match landing {
            wavelyne_app::drop::Landing::Audio { source, .. } => {
                let stored = std::path::PathBuf::from(source.path.as_ref()?);
                (stored != *original && stored.starts_with(imports)).then_some(stored)
            }
            wavelyne_app::drop::Landing::Midi { .. } => None,
        })
        .collect()
}

/// ⛔ **Removes the copies a drop made into Imports**, when the drop did not
/// land. ⚠ Best effort: a copy that cannot be removed is no worse than before.
fn forget_copies(dropped: &[std::path::PathBuf], landings: &[wavelyne_app::drop::Landing]) {
    let imports = wavelyne_app::imports_dir();
    for copy in copies_made(dropped, landings, imports.as_deref()) {
        let _ = std::fs::remove_file(copy);
    }
}

/// ⛔⛔ **AN OFFER BECOMES A ROOM CODE** — TASK-100, through the sidecar.
///
/// ▶ **`build-prompts-guide.md` § F-07:** *"One producer copies a room code into
/// Discord. Everyone else pastes it in. No account, no login, no signalling
/// server that can go down."* The code **is** the offer — there is nowhere to
/// fetch one from, which is what makes this feature free forever.
///
/// ⚠ **The page hands over a FINISHED offer.** `RTCPeerConnection` lives in the
/// webview and gathering ICE to completion takes one to three seconds; a
/// half-gathered offer makes a code that silently cannot connect. ⛔ The waiting,
/// and the *"preparing your code…"* that goes with it, belong to the panel.
///
/// ⚠ **`async`, so the window does not freeze.** Deflating a few kilobytes is
/// fast; the process start behind it is not, the first time.
#[tauri::command(async)]
fn room_code_make(room: tauri::State<'_, room::Room>, offer: String) -> Result<String, String> {
    room.ask(room::kind::MAKE_CODE, room::kind::CODE, &offer)
}

/// ⛔⛔ **A PASTED ROOM CODE BECOMES THE OFFER IT CARRIES.**
///
/// ⛔⛔ **THIS IS THE MOST UNTRUSTED INPUT IN THE PRODUCT.** It came from a
/// stranger in a Discord server and it is compressed. ▶ It is parsed in the
/// sidecar, bounded twice before the inflater runs, and a code that kills that
/// process is a reconnect rather than a lost session — see `room.rs` and
/// `wavelyne_link::code`.
#[tauri::command(async)]
fn room_code_read(room: tauri::State<'_, room::Room>, code: String) -> Result<String, String> {
    room.ask(room::kind::READ_CODE, room::kind::OFFER, &code)
}

/// ⛔⛔ **BUILD ONE RELAY ENVELOPE** — TASK-102.
///
/// ▶ **`build-prompts-guide.md` § F-07:** *"Once two peers hold a data channel,
/// that channel relays signalling for peers three and four."* This is what goes
/// on that channel.
///
/// ⚠ **The page could join these four strings itself and deliberately does
/// not.** `wavelyne_link::relay::Envelope::write` applies exactly the checks the
/// parser applies, so a message this build would refuse to read is one it
/// refuses to send — and that symmetry only holds while one function owns both
/// ends of it.
#[tauri::command(async)]
fn relay_make(
    room: tauri::State<'_, room::Room>,
    from: String,
    to: String,
    kind: String,
    body: String,
) -> Result<String, String> {
    room.ask(
        room::kind::RELAY_MAKE,
        room::kind::ENVELOPE,
        &format!("{from}\n{to}\n{kind}\n{body}"),
    )
}

/// ⛔⛔ **VALIDATE WHAT A PEER SENT** — TASK-102, and it is the most reachable
/// untrusted parser in the product.
///
/// ⛔ **A room code is one producer pasting once; this is any peer in the room,
/// at any rate they like, and a relayed envelope may have come from somebody
/// this machine never agreed to hear from at all** — the host forwards on their
/// behalf. ▶ So it is parsed in the sidecar for the reason the room code is, and
/// more so: a crash there is a reconnect, and a crash here is a lost session.
///
/// ⚠ **`me` is passed so the sidecar can refuse an envelope claiming to come
/// from the peer reading it**, which is either a loop or a peer lying.
///
/// ⛔⛔ **AND IT ANSWERS WITH THE ROUTING DECISION, NOT JUST THE ENVELOPE.**
/// `via` is who handed it over and `members` is whom this machine holds, so
/// `wavelyne_link::relay::Envelope::route` decides — once, in the place its own
/// gates watch — whether the page acts on it, passes it on, or drops it. ▶ A
/// webview that worked that out for itself would be the one-hop rule written
/// twice, and only one of the two would have `the_relay_does_not_loop` in front
/// of it.
#[tauri::command(async)]
fn relay_read(
    room: tauri::State<'_, room::Room>,
    me: String,
    via: String,
    members: Vec<String>,
    raw: String,
) -> Result<String, String> {
    room.ask(
        room::kind::RELAY_READ,
        room::kind::ENVELOPE,
        &format!("{me}\n{via}\n{}\n{raw}", members.join(",")),
    )
}

/// ⛔⛔ **WHY A CONNECTION DID NOT FORM** — TASK-104, FR-C09.
///
/// ▶ **Roadmap TASK-104:** *"⛔ No spinner-forever state. Name the actual cause
/// — symmetric NAT, a blocked port, a firewall, a carrier-grade NAT."*
///
/// ⚠ **A measurement, not a guess.** `wavelyne_link::diagnose` reads the candidate
/// lines the local description actually produced; the symmetric-NAT case is
/// detected by two STUN servers reporting two different public ports for one
/// local port, which is what makes the answer worth acting on.
#[tauri::command(async)]
fn room_diagnose(
    room: tauri::State<'_, room::Room>,
    connected: bool,
    sdp: String,
) -> Result<String, String> {
    let flag = if connected { "yes" } else { "no" };
    room.ask(
        room::kind::DIAGNOSE,
        room::kind::CAUSE,
        &format!("{flag}\n{sdp}"),
    )
}

/// ⛔⛔ **THIS PROJECT, FOR A JOINER** — TASK-106A.
///
/// ⚠ **Text, not base64.** The manifest is already UTF-8 JSON, so a snapshot
/// crosses the data channel as itself — see `Session::snapshot`.
#[tauri::command(async)]
fn room_snapshot(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<String, String> {
    // ⛔ Phase M5: a room shares the producer's project, never a lesson's.
    score::leave_lesson(&app, &audio, &project);
    let bytes = with_session(&project, |session: &mut wavelyne_app::session::Session| {
        session.snapshot()
    })?;
    String::from_utf8(bytes).map_err(|_| "the project could not be sent as text".to_owned())
}

/// ⛔⛔ **TAKE A PROJECT FROM A PEER** — TASK-106A, and the thing that makes
/// every later operation mean the same on both machines.
///
/// ⛔ **These bytes are a stranger's.** They go through `manifest::read` — the
/// same reader a `.wavelyne` from a download goes through, which refuses a newer
/// schema by name and keeps every field this build does not understand. There
/// is no second parser and there must never be one.
///
/// ⚠ **A refusal is a strike** against the peer that sent it, exactly like a
/// malformed operation — so it comes back as `refused` rather than as an error.
#[tauri::command(async)]
fn room_adopt_snapshot(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    snapshot: String,
) -> Result<wavelyne_app::Admitted, String> {
    // ⛔ Phase M5: a lesson's parked project back first — never replaced unseen.
    score::leave_lesson(&app, &audio, &project);
    // ⚠ **Told where it may look before it adopts.** The session does the search
    // itself so no caller can forget it, but the library is the application's to
    // know — including the folders Wavelyne ships, which a fresh read of the stored
    // document does not carry.
    let library = audio
        .preview_roots
        .lock()
        .map(|roots| roots.searchable())
        .unwrap_or_default();
    // ⛔⛔ **THREE STEPS, AND THE MIDDLE ONE HOLDS NO LOCK** — TASK-116A.
    //
    // ▶ `adopt_snapshot` used to walk the producer's whole library from inside
    // this closure. `with_session` holds the `Project.session` mutex, and the
    // **playback worker takes that same mutex every 20 ms** while each `PlayRing`
    // holds about 680 ms of audio — so an adopt that ran long starved every ring
    // and the audio callback rendered silence.
    //
    // ⛔ The length of that walk is a number **the sending peer chooses**: up to
    // 200,000 directory entries, and 64 whole-file SHA-256 hashes per missing
    // source, which for a project with forty of them is 2,560 whole files read
    // under the lock the audio thread needs. It was a remote denial of service on
    // the audio thread and it shipped in Phase 9.
    let outcome = with_session(&project, |session| {
        session.set_library(library);
        session.adopt_snapshot(snapshot.as_bytes())
    })?;
    match outcome {
        Ok(work) => {
            // ⛔ **The disk, with the lock given back.** Playback keeps its 20 ms
            // tick throughout, however long and however hostile the snapshot.
            finish_relink(&project, work)?;
            // ⛔ TASK-674: the room's synths' library instruments, made here before the
            // rebuild (outside every lock it holds), as an opened project's are.
            wavetable::prepare_opened(&project);
            // ⛔ CRT2 — the room's project replaces this one, plugins and all.
            sync_hosted_devices(&app, true);
            Ok(wavelyne_app::Admitted::applied(seam_state(
                &audio, &project,
            )?))
        }
        Err(error) => Ok(wavelyne_app::Admitted::refused(error.to_string())),
    }
}

/// ⛔⛔ **THE TAKES THIS MACHINE WOULD HAND A JOINER** — TASK-106D.
///
/// ▶ **Owner, 2026-09-07:** a room sends the *reference* to a sample and never
/// the sample — **except** a take this producer recorded, which is the one thing
/// they unambiguously own. ⚠ Everything that decides which those are lives in
/// [`wavelyne_app::session::Session::takes_to_send`], including the containment
/// check that makes `recorded: true` in a hand-edited project harmless.
///
/// ⚠ **Ids only, and the bytes come one at a time.** A command that answered
/// with every take's text at once would hold four times 32 MiB of base64 in one
/// IPC reply.
#[tauri::command(async)]
fn room_takes_to_send(project: tauri::State<'_, Project>) -> Result<Vec<String>, String> {
    let Some(dir) = wavelyne_app::takes_dir() else {
        // ⚠ No takes folder is not an error: a machine that has never recorded
        // anything has nothing to send, and saying so as a failure would put a
        // problem on a joiner's panel that is not one.
        return Ok(Vec::new());
    };
    // ⛔ CRT5 + SEC-F1: the project is read under the lock; the containment
    // check — a `canonicalize` per take, after `is_local_file` has refused any
    // path on another machine — runs with the lock given back.
    let recorded = with_session(&project, |session| session.recorded_takes())?;
    Ok(session::sendable_takes(&recorded, &dir)
        .into_iter()
        .map(|(id, _)| id.to_string())
        .collect())
}

/// ⛔⛔ **ONE TAKE, AS TEXT A ROOM CAN CARRY** — TASK-106D, and it is
/// [`wavelyne_app::takewire::encode`]'s production caller.
///
/// ⚠ **`async`, because it reads a file.** A synchronous command runs on the UI
/// thread and this one is up to 32 MiB off a disk — see `preview_device` for the
/// nine seconds that taught this.
#[tauri::command(async)]
fn room_take_text(project: tauri::State<'_, Project>, id: String) -> Result<String, String> {
    // ⛔ **Parsed, never trusted.** The id came back through the page; an
    // `AudioSourceId` is a UUID or it is a refusal, and the session checks again
    // that this particular one is a take this machine may send.
    let id = wavelyne_project::AudioSourceId::parse(&id).ok_or("that is not a sample id")?;
    let dir = wavelyne_app::takes_dir().ok_or("this machine has no takes folder")?;
    // ⛔⛔ **THE READ HAPPENS WITH THE LOCK GIVEN BACK** — CRT5, RC review of
    // 2026-09-24. ▶ Up to 32 MiB came off the disk inside `with_session`, and
    // the playback worker takes that lock every 20 ms with about 680 ms of audio
    // in its rings: a slow disk was a dropout. ⚠ The project is read under the
    // lock; the containment check and the read are not — and the read is of the
    // CANONICAL path the check approved (SEC-F1).
    let recorded = with_session(&project, |session| session.recorded_takes())?;
    let path = session::sendable_take(&recorded, id, &dir).map_err(|error| error.to_string())?;
    let bytes = session::read_take(&path).map_err(|error| error.to_string())?;
    Ok(wavelyne_app::takewire::encode(&bytes))
}

/// ⛔⛔ **A TAKE ARRIVED FROM A PEER** — TASK-106D, and it is
/// [`wavelyne_app::takewire::decode`]'s production caller.
///
/// ⛔⛔ **THIS IS THE ONLY COMMAND IN THE PRODUCT THAT WRITES A FILE FROM BYTES
/// A STRANGER SENT.** Everything that makes that survivable is in
/// [`wavelyne_app::session::Session::take_in`]: the id is a parsed UUID so the
/// filename cannot traverse anywhere, the source must be one this project holds
/// and is missing, the write is `create_new`, and the audio that landed is
/// hashed and must match what the project already records.
///
/// ⚠ **A refusal of the peer's bytes is a strike**, exactly like a malformed
/// operation — so it comes back as `refused` rather than as an error, and three
/// of them disconnect the peer. ⛔ This machine's own state saying no — a take
/// already here, a disk that refused — comes back `failed`, which strikes
/// nobody (CRS1).
#[tauri::command(async)]
fn room_take_in(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    id: String,
    text: String,
) -> Result<wavelyne_app::Admitted, String> {
    let Some(id) = wavelyne_project::AudioSourceId::parse(&id) else {
        return Ok(wavelyne_app::Admitted::refused(
            "that take does not name a sample".to_owned(),
        ));
    };
    let Some(bytes) = wavelyne_app::takewire::decode(&text) else {
        return Ok(wavelyne_app::Admitted::refused(
            "that take is not in the encoding a room sends takes in".to_owned(),
        ));
    };
    let Some(dir) = wavelyne_app::takes_dir() else {
        // ⚠ **Not the peer's fault**, so not their strike — see `Admitted`.
        return Ok(wavelyne_app::Admitted::failed(
            "this machine has no writable takes folder, so the take could not be kept".to_owned(),
        ));
    };
    // ⛔⛔ **THREE STEPS, AND THE MIDDLE ONE HOLDS NO LOCK** — CRT5, RC review
    // of 2026-09-24. ▶ Up to 32 MiB was written and hashed inside
    // `with_session`, which the playback worker takes every 20 ms. ⚠ Where it
    // goes is decided under the lock, the disk is done without it, and the clip
    // is pointed at the file under it again — `take_landed` re-asks, because the
    // project may have changed in between.
    let planned = with_session(&project, |session| session.take_plan(id, bytes.len(), &dir))?;
    let outcome = match planned {
        Ok(plan) => match session::write_take(&plan, &bytes, &dir) {
            Ok(landed) => with_session(&project, |session| session.take_landed(&plan, landed))?,
            Err(error) => Err(error.into()),
        },
        Err(error) => Err(error),
    };
    match outcome {
        // ⚠ The engine re-reads the project, so the clip that was silent is in
        // the plan — the same thing `place_recording` does with a local take.
        // `seam_state` is what does it: it reprojects, so a second
        // `reproject` in front of it only built the same plan twice.
        Ok(()) => Ok(wavelyne_app::Admitted::applied(seam_state(
            &audio, &project,
        )?)),
        // ⛔⛔ **ONLY THE PEER'S FAULT IS A STRIKE** — CRS1, RC review of
        // 2026-09-24. ▶ Every error used to come back *refused*: a guest who
        // rejoined already held the host's takes, each came back `AlreadyHere`,
        // and with three of them the host was struck out of their own room.
        // `is_hostile` decides — see `TakeError::is_local`.
        Err(error) if error.is_hostile() => Ok(wavelyne_app::Admitted::refused(error.to_string())),
        Err(error) => Ok(wavelyne_app::Admitted::failed(error.to_string())),
    }
}

/// ⛔⛔ **WHAT THIS PROJECT NEEDS AND HAS NOT GOT** — TASK-106B.
///
/// ▶ **Owner's rule, 2026-09-07:** a room sends the *reference* to a sample and
/// never the sample, so a collaborator who does not own the pack has clips that
/// cannot play. ⚠ **They must be told which ones and what they are** — the pack
/// and the file — so they can go and get it from the other producer over Discord
/// or buy it. A silent clip with no explanation is the only way this rule can
/// actually hurt somebody, and this command is what prevents it.
///
/// ⚠ Reads state the adopt already computed; it walks nothing.
#[tauri::command(async)]
fn room_needs(project: tauri::State<'_, Project>) -> Result<Vec<wavelyne_app::Wanted>, String> {
    with_session(&project, |session: &mut wavelyne_app::session::Session| {
        session.wanted()
    })
}

/// ⛔⛔ **THE SPLIT SHEET — WHO WROTE WHAT** — TASK-115A, the caller half.
///
/// ▶ `build-prompts-guide.md` § F-03, FR-C13. ⚠ **This returns an EMPTY sheet
/// on purpose and TASK-115 filled it in.** `crates/wavelyne-ledger` had been a
/// workspace member with no dependant since the first commit — 24 lines whose
/// only test compared a string constant against itself — and this project has
/// shipped a finished, tested mechanism with no caller often enough that the
/// order was deliberate: **the seam to the screen was proven first, red then
/// green, and the derivation landed into a path already known to work.**
///
/// # ⛔⛔ THE SHEET IS DERIVED FROM THE LOG, EVERY TIME IT IS ASKED FOR
///
/// ⚠ **Nothing is cached and nothing is stored.** § F-03: *"never re-enter
/// anything by hand into the derived columns."* ▶ A cached sheet is a second
/// record of authorship that can disagree with the log, and the log is the one
/// four other features already read.
///
/// ⛔ **An undo is a normal operation in that log**, so the derivation nets the
/// undone set out first — see `wavelyne_ledger`'s header. A count of edits would
/// credit a producer for work they took back and report it in a document people
/// sign.
///
/// ⚠ `derived: true` now, always: this ran. *"Nobody contributed"* and *"not
/// derived yet"* stay different sentences, and only `SplitSheet::empty` says the
/// second one.
/// ⛔ **`(async)`, and it matters more now than it did.** ⚠ A synchronous command
/// runs on the UI thread. ▶ This one was synchronous while it answered a
/// constant; it now walks the whole operation log under the session lock, and
/// `OperationLog` has no cap — so on an FR-013-scale project that is hundreds of
/// thousands of entries, at the moment a second peer joins.
#[tauri::command(async)]
fn split_sheet(project: tauri::State<'_, Project>) -> Result<wavelyne_ledger::SplitSheet, String> {
    with_session(&project, |session| {
        wavelyne_ledger::derive(session.project().log().operations())
    })
}

/// ⛔⛔ **WHICH CHANNEL EACH AUTHOR SPEAKS ON** — TASK-115.
///
/// ▶ **The join the Split Sheet needed and could not have.** The log is keyed
/// by `AuthorId`; the roster, the colours and the handles are keyed by `PeerId`.
/// Until TASK-112A built the binding, nothing in this product connected the two,
/// so a sheet derived from the log could only have printed raw UUIDs.
///
/// ⚠ **For a LABEL, never for a permission.** A handle is typed by the person
/// it names and nothing can verify it — there is no account and no signalling
/// server. ⛔ The roster already says so on screen and the sheet inherits that
/// caveat; every rule in this product keys on the channel directly so that no
/// decision ever passes through a name.
#[tauri::command]
fn split_sheet_channels(
    project: tauri::State<'_, Project>,
) -> Result<Vec<(String, String)>, String> {
    with_session(&project, |session| {
        session
            .channels()
            .into_iter()
            .map(|(author, peer)| (author.to_string(), peer.to_string()))
            .collect()
    })
}

/// ⛔⛔ **HAND A TRACK TO A PEER** — TASK-112, FR-C10, § F-02.
///
/// ▶ *"While held, they are the **only** writer for that scope."* ⚠ Including
/// this producer, whose own edits to that track are refused from the moment this
/// returns — see `Session::commit`.
///
/// ⛔ **A grant binds only the machine that issued it.** Peer C granting peer O's
/// track away changes nothing on O's machine; that is what stops a grant being a
/// denial of service in a room with no accounts.
#[tauri::command]
fn takeover_grant(
    project: tauri::State<'_, Project>,
    track: String,
    holder: String,
) -> Result<Vec<wavelyne_project::takeover::Grant>, String> {
    let track = parse_track(&track)?;
    // ⛔ **A peer id, because that is what the roster holds.** ⚠ Bounded rather
    // than validated into real-or-fake: the sidecar's `check_address` already
    // refuses anything that is not sixteen hex, and a second, looser opinion
    // here would be a rule that disagrees with the one that is enforced.
    let holder = wavelyne_project::peer::PeerId::new(&holder);
    with_session(&project, |session| {
        session.grant(track, holder);
        session.grants()
    })
}

/// ⛔⛔ **TAKE IT BACK** — § F-02: *"revoke is one key and instant."*
///
/// ⚠ **At the current Lamport stamp, not at an instant.** An operation the
/// holder minted before they could have known about this still lands; one minted
/// after does not. ▶ Refusing everything in flight would cost the holder a strike
/// for the speed of light, and three strikes disconnects them.
#[tauri::command]
fn takeover_revoke(
    project: tauri::State<'_, Project>,
    track: String,
) -> Result<Vec<wavelyne_project::takeover::Grant>, String> {
    let track = parse_track(&track)?;
    with_session(&project, |session| {
        session.revoke(track);
        session.grants()
    })
}

/// ⛔ **What is handed out right now**, for the panel and the track rails.
#[tauri::command]
fn takeover_grants(
    project: tauri::State<'_, Project>,
) -> Result<Vec<wavelyne_project::takeover::Grant>, String> {
    with_session(&project, |session| session.grants())
}

/// ⛔⛔ **A PEER WHO HAS GONE HOLDS NOTHING** — § F-02: *"never leave a grant live
/// after the holder disconnects."*
///
/// ▶ Called from the room's one departure hook, which is already the single
/// function reached by `bye`, by a dead channel and by three strikes. ⚠ Without
/// it, everybody leaves and this producer is locked out of their own project for
/// the rest of the session.
///
/// ⛔ **And it forgets who that channel was**, so a peer id the sidecar later
/// mints for somebody else does not inherit a stranger's grants.
///
/// ⛔⛔ **AND A REJOINED PRODUCER'S PARKED EDITS LAND HERE** — F1 (B #4). ⚠
/// Final review of F1, 2026-09-25: so what `sync_admit` does after an edit
/// lands happens here too — the relink off the lock, and the plugin host
/// reconciled, or a plugin one of those edits added was not hosted until
/// something else asked. `async` for the same reason `sync_admit` is: the
/// relink reads the disk. ⚠ The windows learn of the change by the serial,
/// as they do for every other.
#[tauri::command(async)]
fn takeover_release(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
    peer: String,
) -> Result<Vec<wavelyne_project::takeover::Grant>, String> {
    // ⛔ **THE CHANNEL, NOT AN AUTHOR.** ▶ The page has never held an
    // `AuthorId` for anybody — the roster, the cursors and the handles are all
    // keyed by `PeerId` — so this takes the id the transport knows and lets
    // `Session` resolve it through the binding it already keeps.
    let peer = wavelyne_project::peer::PeerId::new(&peer);
    let (grants, landed) = with_session(&project, |session| {
        let landed = session.release_peer(&peer);
        (session.grants(), landed)
    })?;
    if !landed.is_empty() {
        for admission in landed {
            finish_relink(&project, admission.relink)?;
        }
        sync_hosted_devices(&app, false);
    }
    Ok(grants)
}

/// ⛔⛔ **BEGIN A BATTLE — FOR THE WHOLE ROOM** — TASK-114, § F-01, rebuilt
/// for CRB5 (RC review of 2026-09-24).
///
/// ▶ This started a battle held on THIS machine only: a peer's clip in somebody
/// else's bars was refused here and landed everywhere else, so the room
/// disagreed about the arrangement for good, and every machine that built a
/// turn order built its own. ⛔ It commits an operation now
/// (`wavelyne_project::ops::open_battle`), so it reaches every machine the way
/// a fader move does, and the turn order is the one it carries.
///
/// ⚠ **`order` is a list of channels**, in turn order, and `me` is this
/// machine's own — each is resolved to the author it is bound to, which a peer
/// establishes by introducing itself (`sync_introduce`). See
/// `Session::open_battle`.
///
/// ⚠ Answers the whole seam like every other committing command: the battle
/// rides `ArrangementView::battle`, which every window already draws from.
///
/// # Errors
/// A sentence when the battle could not work — a producer who has not said who
/// they are, no rounds, too many turns — or when somebody else's is running.
#[tauri::command]
fn kumite_start(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    order: Vec<String>,
    me: String,
    origin: String,
    bars_per_turn: u32,
    rounds: u32,
) -> Result<wavelyne_app::SeamState, String> {
    // ⚠ Ticks arrive as a string: a `u64` tick can exceed what JSON's number
    // type carries exactly, and this project sends them as text everywhere else
    // for that reason.
    let origin: u64 = origin
        .parse()
        .map_err(|_| "that is not a position on the timeline".to_owned())?;
    let order: Vec<wavelyne_project::peer::PeerId> = order
        .iter()
        .map(|said| wavelyne_project::peer::PeerId::new(said))
        .collect();
    let me = wavelyne_project::peer::PeerId::new(&me);
    // ⚠ `?` twice: the outer is the lock, the inner is the battle refusing to
    // start. Two failures with two sentences, not one collapsed into the other.
    with_session(&project, |session| {
        session
            .open_battle(&order, &me, origin, bars_per_turn, rounds, now_ms())
            .map_err(|error| error.to_string())
    })??;
    seam_state(&audio, &project)
}

/// ⛔ **Over — for the whole room.** ⚠ Everything written during the battle
/// stays written — a battle is a permission, not a container. ⚠ Only its host
/// may close a running battle.
#[tauri::command]
fn kumite_stop(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    with_session(&project, |session| {
        session
            .close_battle(now_ms())
            .map_err(|error| error.to_string())
    })??;
    seam_state(&audio, &project)
}

/// ⛔⛔ **A PEER SAID WHICH AUTHOR THEY ARE** — CRB5.
///
/// ▶ Sent by every peer over every direct link, so a battle can seat somebody
/// who has not edited yet. ⚠ `from` is the channel it arrived on — the `author`
/// relay kind is non-relayable, so the sidecar has already refused one handed
/// over by anybody else — and it binds that channel exactly as a first
/// operation would (`Sync::introduce`).
///
/// ⚠ A refusal is a strike, like a malformed operation — it comes back as
/// `refused`.
#[tauri::command]
fn sync_introduce(
    project: tauri::State<'_, Project>,
    from: String,
    author: String,
) -> Result<session::Introduced, String> {
    let Some(author) = wavelyne_project::AuthorId::parse(&author) else {
        return Ok(session::Introduced::refused(
            "that introduction does not name an author".to_owned(),
        ));
    };
    let from = wavelyne_project::peer::PeerId::new(&from);
    let outcome = with_session(&project, |session| session.introduce(&from, author))?;
    Ok(match outcome {
        // ⛔ #16: the author as THIS machine spells it, which the page keys by —
        // a braced or upper-case spelling parses to the same id.
        Ok(()) => session::Introduced::taken(author),
        Err(error) if error.is_hostile() => session::Introduced::refused(error.to_string()),
        Err(error) => session::Introduced::failed(error.to_string()),
    })
}

/// ⛔⛔ **WHO THIS MACHINE IS, TO THE ROOM** — CRB5, CRB13.
///
/// ▶ The Split Sheet printed this producer's own row as a hex id — the page had
/// no way to know which author was its own — and a battle's seats need the same
/// answer. ⚠ A random id in this machine's data directory, not an account or a
/// name; it is what the log already carries on every operation made here.
#[tauri::command]
fn session_author(project: tauri::State<'_, Project>) -> Result<String, String> {
    with_session(&project, |session| session.author().to_string())
}

/// ⛔⛔ **THE PRODUCER SAYS WHETHER THE ROOM MAY USE A DEVICE** — TASK-109A.
///
/// ▶ **This is the consent, not the OS dialog.** `webview.rs`'s permission
/// handler is gated on this and never grants blanket access — so pressing the
/// microphone button in Wavelyne is what opens the door, and the platform is only
/// asked afterwards.
///
/// ⚠ Turning it off does **not** revoke a live stream. Stopping the track does,
/// and that is the page's job — saying otherwise here would be a promise this
/// function cannot keep.
#[tauri::command]
fn media_consent_set(
    app: tauri::AppHandle,
    consent: tauri::State<'_, std::sync::Arc<webview::MediaConsent>>,
    yes: bool,
) {
    consent.set_wanted(yes);
    // ⛔ TASK-679D (L1): a device let go lets a minimised or hidden window's
    // page rest now; one opened keeps every page seen (`webview::Sight`).
    for label in app.webview_windows().into_keys() {
        follow_sight(&app, &label);
    }
}

/// ⛔⛔ **WHAT THE WEBVIEW DID THE LAST TIME SOMETHING ASKED** — TASK-109A, and
/// the line that stops this being a mechanism whose failure has no symptom.
///
/// ▶ A handler that never ran and a producer who said no are **identical from
/// JavaScript**: `getUserMedia` does not answer either way. ⚠ Drawing this under
/// the microphone button is the difference between a diagnosis and a shrug —
/// `handlerNeverRan` after an attempt is a visible bug rather than a silent one.
#[tauri::command]
fn media_consent(
    consent: tauri::State<'_, std::sync::Arc<webview::MediaConsent>>,
) -> webview::Consent {
    consent.outcome()
}

/// ⛔⛔ **THIS MACHINE'S SAMPLE PACKS, AS DIGESTS TO SEND TO THE ROOM** —
/// TASK-106C.
///
/// ▶ **Owner, 2026-09-07:** *"can we check folders byte-by-byte to ensure that
/// sample packs match … put a symbol next to the sample packs that both of them
/// own that are the same?"*
///
/// ⛔⛔ **THE CHEAP PASS ONLY, WHICH IS WHY THIS IS SAFE TO CALL ON JOINING.** It
/// reads **no file contents at all** — names and sizes off the directory entries.
/// A producer's library is tens of gigabytes and the byte-for-byte pass belongs
/// in [`room_pack_verdicts`], which runs it only on the packs a peer turned out
/// to also have.
///
/// ⚠ **Digests only.** No name, no count, no path: see `pack::Print`.
#[tauri::command(async)]
fn room_pack_prints(audio: tauri::State<'_, Audio>) -> Vec<wavelyne_explorer::pack::Print> {
    mine_by_pack(&audio).into_values().collect()
}

/// ⛔⛔ **WHAT THE ROOM'S DIGESTS SAY ABOUT THIS MACHINE'S PACKS** — TASK-106C.
///
/// ⚠ **The comparison is here rather than on the page**, so there is one
/// definition of what *"the same pack"* means. A second one in TypeScript is a
/// second model that can disagree with the first.
///
/// ⛔⛔ **AND IT ANSWERS WITH THIS MACHINE'S DEEP PRINTS, WHICH IS WHAT MAKES
/// `Same` REACHABLE AT ALL.** ▶ Found by review: `room_pack_prints` sends only
/// rosters, so `against` saw `(Some(mine), None)` on every comparison and could
/// only ever answer `Probably`. The badge could never say *"also in the room"* —
/// the expensive pass ran and its result was thrown away.
///
/// ⚠ So the exchange has a second round: the deep prints in [`PackAnswer::mine`]
/// go back to the peer, who compares them against their own deep prints and
/// reaches a real verdict. It terminates because a peer only replies to prints
/// that told it something new.
#[tauri::command(async)]
fn room_pack_verdicts(
    // ⛔⛔ **`Audio`, NOT the cache itself.** `Arc<Mutex<PeakCache>>` is a FIELD of
    // `Audio` and is never `manage`d on its own, so asking Tauri for it as a
    // state resolved nothing and this command failed before doing any work — the
    // badge could never appear. ▶ Found by review; no gate could see it, because
    // a command nothing drives is a command nothing runs.
    audio: tauri::State<'_, Audio>,
    theirs: Vec<wavelyne_explorer::pack::Print>,
) -> wavelyne_app::PackAnswer {
    use wavelyne_explorer::pack::Verdict;

    let mut badges = Vec::new();
    let mut deep_prints = Vec::new();
    for (pack, mine) in mine_by_pack(&audio) {
        // ⚠ A peer's print is matched by ROSTER, not by folder name — one producer
        // keeps "Vengeance Essential House 3" and the other keeps "VEC3".
        let candidates: Vec<&wavelyne_explorer::pack::Print> = theirs
            .iter()
            .filter(|each| each.roster == mine.roster)
            .collect();
        if candidates.is_empty() {
            badges.push(badge(&pack, Verdict::Alone));
            continue;
        }

        // ⛔ Only now is anything read off the disk, and only for a pack somebody
        // else in the room turned out to hold too.
        let Some(deep) = deep_print(&pack, &audio) else {
            badges.push(badge(&pack, Verdict::Probably));
            continue;
        };
        // ⚠ `.max()` because `Verdict` is ordered worst-to-best: one peer having a
        // different release does not un-match the peer who has the same one.
        let verdict = candidates
            .iter()
            .map(|each| deep.against(each))
            .max()
            .unwrap_or(Verdict::Probably);
        badges.push(badge(&pack, verdict));
        deep_prints.push(deep);
    }
    wavelyne_app::PackAnswer {
        badges,
        mine: deep_prints,
    }
}

/// Every pack under every search root, with its cheap digest.
///
/// ⚠ **Packs, not roots.** A producer's root is normally the parent of dozens of
/// packs, and a badge on the root would need two whole libraries to be identical
/// before it ever appeared. See `pack::packs_under`.
fn mine_by_pack(
    audio: &Audio,
) -> std::collections::BTreeMap<std::path::PathBuf, wavelyne_explorer::pack::Print> {
    // ⚠ **The live library, not a fresh read of the stored document**, and
    // `searchable` rather than `all` — so Wavelyne's own shipped packs are compared
    // too. See `Roots::searchable`.
    let roots = audio
        .preview_roots
        .lock()
        .map(|roots| roots.searchable())
        .unwrap_or_default();
    // ⚠ `prints_under` walks each pack once — X5. `packs_under` then `roster`
    // walked every child folder twice: once to see it held audio, once to
    // fingerprint it.
    roots
        .iter()
        .flat_map(|root| wavelyne_explorer::pack::prints_under(root))
        .collect()
}

/// The byte-for-byte digest of one pack.
///
/// ⛔⛔ **THE CACHE LOCK IS TAKEN PER FILE, NEVER ACROSS THE PACK.** ▶ Found by
/// review: holding it around the whole hash meant minutes on a mutex the
/// browser's waveform drawing shares, so the explorer froze while a badge was
/// worked out.
///
/// ⚠ And it hashes through `peaks::data_sha256`, which reads the audio without
/// decoding it — the cache is consulted first, but a pack is far larger than the
/// cache holds, so most files are hashed rather than remembered.
fn deep_print(pack: &std::path::Path, audio: &Audio) -> Option<wavelyne_explorer::pack::Print> {
    let mut hash = |path: &std::path::Path| -> Option<[u8; 32]> {
        if let Ok(mut cache) = audio.peaks.lock() {
            if let Some(peaks) = cache.get(path) {
                if peaks.sha256.len() == 32 {
                    let mut bytes = [0_u8; 32];
                    bytes.copy_from_slice(&peaks.sha256);
                    return Some(bytes);
                }
            }
        }
        wavelyne_explorer::peaks::data_sha256(path).ok().flatten()
    };
    wavelyne_explorer::pack::contents(pack, &mut hash)
}

/// One row for the browser.
fn badge(
    pack: &std::path::Path,
    verdict: wavelyne_explorer::pack::Verdict,
) -> wavelyne_app::PackBadge {
    wavelyne_app::PackBadge {
        root: pack.to_string_lossy().into_owned(),
        verdict,
    }
}

/// ⛔ **Whether the room sidecar is up**, and starts it if it is not.
///
/// ⚠ **A ping rather than a flag.** `Room::running` answers what this process
/// last did; this answers whether the process on the other end of the pipe is
/// still there, which is the question a panel is actually asking. ▶ It is also
/// what proves the reconnect works: kill the sidecar and ask again.
///
/// ⛔⛔ **AND IT WAS REGISTERED AND CALLED BY NOTHING** until 2026-09-17, when
/// the Room panel began asking it as it opens — wiring review.
///
/// ▶ Six of the seven commands that review found were deleted; this one was
/// not, and the difference is `room::kind::PING`/`PONG`. Those two constants
/// mirror `wavelyne_link::ipc::Kind`, and the mirror is deliberately COMPLETE
/// so that *"a renumbering on either side is a red test rather than a hang"*.
/// ⚠ Deleting this would have left the only two frames nothing sends as dead
/// code inside a mirror whose whole value is being whole. What was missing was
/// a caller.
#[tauri::command(async)]
fn room_running(room: tauri::State<'_, room::Room>) -> bool {
    room.ask(room::kind::PING, room::kind::PONG, "").is_ok()
}

/// ⛔⛔ **AN AUDIO CLIP BECOMES A MIDI CLIP BESIDE IT** — TASK-099A.
///
/// ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
/// that contains an instrument within the arrangement view when the audio/midi
/// clip is right clicked."* This is the first half of that, from the menu entry
/// down to the operation.
///
/// ⛔⛔ **THE PATH COMES FROM THE PROJECT, NEVER FROM THE PAGE.** The webview
/// hands over a clip id and a track id; the file behind that clip is looked up
/// in the session. ▶ `no_command_opens_a_path_from_the_page` is the gate, and
/// this command is inside its reach — a `path: String` parameter here would be
/// the same defect `preview_browse` exists to make unrepresentable.
///
/// ⚠ **`async`, so the window does not freeze.** Reading and transcribing a
/// four-bar clip is seconds of work; a synchronous `#[tauri::command]` runs on
/// the UI thread.
///
/// ⛔ **One `Operation`, so one press of undo takes the whole conversion back.**
/// The `MidiSource` and the clip that plays it are edits in the same gesture —
/// see `wavelyne_project::convert::audio_to_midi`.
#[tauri::command(async)]
fn clip_to_midi(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: String,
    onto: Option<String>,
) -> Result<wavelyne_app::clipconvert::Converted, String> {
    // ⛔⛔ **THE BAR IS CLEARED ON EVERY PATH OUT, REFUSALS INCLUDED.** A
    // conversion that was refused half way through leaves a bar stuck at 40 %
    // for the rest of the session otherwise, and there is no second gesture that
    // would clear it.
    let answer = clip_to_midi_inner(&app, &audio, &project, &clip, onto.as_deref());
    publish_converted(&app);
    answer
}

/// ⛔⛔ **AN AUDIO CLIP AS IT IS HEARD, IN MONO** — the one read *Convert to
/// MIDI* and *Rap it* both make of a clip's file (`clipconvert::ReadPlan`,
/// taken under the session's lock and let go of), answered with the file's
/// own rate. `on_progress` is told the frames read so far.
///
/// - ⚠ **A short file is what it is.** The clip may be drawn longer than the
///   samples behind it — a producer who stretched it — and stopping is right
///   where erroring would not be.
/// - ⛔ **Reversed is a property of the PLACEMENT**, so what the producer hears
///   is what is read. ▶ `wavelyne-preview-is-a-file-read`: the file on disk is
///   never touched.
/// - ⚠ **Folded to mono chunk by chunk** (`clipconvert::fold`'s averaging), into
///   one buffer reserved once for what the file holds: the interleaved take
///   never exists whole beside its mono copy.
fn read_heard(
    plan: &wavelyne_app::clipconvert::ReadPlan,
    mut on_progress: impl FnMut(u64),
) -> Result<(Vec<f32>, u32), String> {
    let unreadable = || format!("{} could not be read", plan.name);
    let mut source =
        wavelyne_explorer::stream::Source::open(&plan.path).map_err(|_| unreadable())?;
    let channels = usize::from(source.channels().max(1));
    let mut at = plan.source_start_frame;
    let end = at.saturating_add(plan.frames);
    // ⚠ Never past the file's own end: a project is untrusted, and a clip that
    // claims more frames than its file has must not reserve them.
    let held = end.min(source.frames_out()).saturating_sub(at);
    let mut mono: Vec<f32> = Vec::with_capacity(usize::try_from(held).unwrap_or(0));
    let mut scratch = vec![0.0_f32; READ_FRAMES * channels];
    while at < end {
        #[allow(clippy::cast_possible_truncation)]
        let want = READ_FRAMES.min((end - at) as usize);
        let got = source
            .read_at(at, &mut scratch[..want * channels])
            .map_err(|_| unreadable())?;
        if got == 0 {
            break;
        }
        mono.extend(wavelyne_app::clipconvert::fold(
            &scratch[..got * channels],
            source.channels(),
        ));
        at = at.saturating_add(got as u64);
        on_progress(at.saturating_sub(plan.source_start_frame));
    }
    if plan.reversed {
        mono.reverse();
    }
    Ok((mono, source.sample_rate()))
}

fn clip_to_midi_inner(
    app: &tauri::AppHandle,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    clip: &str,
    onto: Option<&str>,
) -> Result<wavelyne_app::clipconvert::Converted, String> {
    let clip_id = parse_clip(clip)?;
    let onto = beside(onto)?;

    // ⛔ **Everything the read needs, taken under the lock and let go of.**
    // Decoding a file with the session lock held blocks every other command for
    // the length of the disk read.
    let plan = with_session(project, |session| {
        wavelyne_app::clipconvert::reading(session.project(), clip_id)
    })?
    .map_err(|refusal| refusal.message().to_owned())?;

    let mut progress = wavelyne_app::clipconvert::Converting::start(
        wavelyne_app::clipconvert::Step::Reading,
        plan.frames,
    );
    publish_converting(app, &progress);

    let (mono, rate) = read_heard(&plan, |reached| {
        progress.reached(reached);
        publish_converting(app, &progress);
    })?;
    let heard = {
        progress = wavelyne_app::clipconvert::Converting::start(
            wavelyne_app::clipconvert::Step::Hearing,
            1,
        );
        publish_converting(app, &progress);
        wavelyne_app::clipconvert::hear_mono(&mono, f64::from(rate), plan.at)
    };

    let (notes, unpitched) = heard;
    let gesture = with_session(project, |session| {
        wavelyne_project::convert::audio_to_midi(session.project(), clip_id, &notes, onto)
    })?
    .map_err(|refusal| refusal.message().to_owned())?;

    commit(project, gesture)?;
    progress.finish();
    publish_converting(app, &progress);

    Ok(wavelyne_app::clipconvert::Converted {
        name: plan.name,
        notes: u32::try_from(notes.len()).unwrap_or(u32::MAX),
        unpitched: u32::try_from(unpitched).unwrap_or(u32::MAX),
        voice: None,
        voice_is_default: false,
        effects: Vec::new(),
        seam: seam_state(audio, project)?,
    })
}

/// ⛔⛔ **A MIDI CLIP BECOMES AN AUDIO CLIP BESIDE IT** — TASK-099A.
///
/// ⚠ **Through whatever is in the track's instrument slot**, plus the audio
/// effects after it — `wavelyne_app::clipconvert::render` owns that rule and says
/// which devices it used. ⛔ The mixer strip is deliberately NOT in it; see that
/// function.
///
/// ⚠ **The file lands in Wavelyne's own `Renders` folder**, beside the takes, so a
/// producer can find it and so nothing writes into a folder the page named.
#[tauri::command(async)]
fn clip_to_audio(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: String,
    onto: Option<String>,
) -> Result<wavelyne_app::clipconvert::Converted, String> {
    // ⚠ See [`clip_to_midi`] for why the clearing is here rather than inline.
    let answer = clip_to_audio_inner(&app, &audio, &project, &clip, onto.as_deref());
    publish_converted(&app);
    answer
}

fn clip_to_audio_inner(
    app: &tauri::AppHandle,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    clip: &str,
    onto: Option<&str>,
) -> Result<wavelyne_app::clipconvert::Converted, String> {
    let clip_id = parse_clip(clip)?;
    let onto = beside(onto)?;
    let rate = session_rate(audio);

    let mut progress =
        wavelyne_app::clipconvert::Converting::start(wavelyne_app::clipconvert::Step::Rendering, 1);
    publish_converting(app, &progress);

    // ⛔⛔ **THE LOCK IS LET GO OF BEFORE THE SYNTHESIS**, the way
    // [`clip_to_midi_inner`] lets it go before the disk read.
    //
    // ▶ **Found by `/code-review`.** The first draft ran the whole offline
    // render inside `with_session` — the music plus a two-second tail, block by
    // block, through the instrument and every effect. Rendering a thirty-two-bar
    // pad is seconds, and for every one of them **undo, save, the arrangement
    // and every other command block on the same mutex**. Its own sibling
    // documents avoiding exactly that, four hundred lines away.
    //
    // ⚠ **A clone of the project is the cost of it**, and it is the right
    // trade: a `Project` is tracks, clips and note lists, copied once under the
    // lock against a render measured in seconds outside it. ⚠ It is not free —
    // on FR-013's 400 000-clip project it is a large copy, which is why
    // `stop_take` plans inside the lock instead of over one.
    let copy = with_session(project, |session| session.project().clone())?;

    // ⛔⛔ **ONE FUNCTION KNOWS HOW TO TURN A MIDI CLIP INTO A FILE.**
    //
    // ▶ `bounce_one` was written for the bulk command and this one kept its own
    // copy of the same thirty-five lines — render, write, scan, the SHA-256 copy
    // loop and an eleven-field `AudioSource` literal — which is a second place
    // to edit the day that struct gains a field. ⚠ The two COMMANDS stay
    // separate (one puts the audio beside the notes, the other replaces them);
    // only the render half is shared.
    let (made, audio_source, written, peaks) = bounce_one(&copy, clip_id, rate)?;
    drop(copy);
    let from = audio_source.name.clone();

    progress.finish();
    progress =
        wavelyne_app::clipconvert::Converting::start(wavelyne_app::clipconvert::Step::Writing, 1);
    publish_converting(app, &progress);

    // ⛔⛔ **A REFUSED GESTURE TAKES THE FILE WITH IT.**
    //
    // ▶ **Found by `/code-review`.** The render has to be written before the
    // gesture can name it — a project holding a clip whose source is not on the
    // disk is the "missing sample" state a producer cannot fix — but the plan
    // can still be refused after that (a track deleted between the render and
    // the plan) and the commit can still fail. Every one of those paths used to
    // return with the `.wav` sitting in `Renders`, referenced by nothing and
    // deleted by nothing: **one orphan per failed attempt, for the life of the
    // install.**
    let landed = with_session(project, |session| {
        wavelyne_project::convert::midi_to_audio(session.project(), clip_id, audio_source, onto)
    })?
    .map_err(|refusal| refusal.message().to_owned())
    .and_then(|gesture| commit(project, gesture));
    if let Err(why) = landed {
        // ⚠ **Best effort, and its failure is not reported.** The producer is
        // being told why the conversion did not happen; a second sentence about
        // a temporary file they never knew existed would bury the first.
        let _ = std::fs::remove_file(&written);
        return Err(why);
    }

    // ⚠ The peaks are held straight away, so the new clip draws its waveform on
    // the frame it appears — the same thing `arrangement_drop` does.
    if let Ok(mut cache) = audio.peaks.lock() {
        cache.insert(&written, peaks);
    }

    progress.finish();
    publish_converting(app, &progress);

    let voice_is_default = matches!(made.voice, wavelyne_app::clipconvert::Voice::Default(_));
    Ok(wavelyne_app::clipconvert::Converted {
        name: from,
        notes: 0,
        unpitched: 0,
        voice: Some(made.voice.type_id().to_owned()),
        voice_is_default,
        effects: made.effects,
        seam: seam_state(audio, project)?,
    })
}

/// ⛔ **How many clips one bounce may render.**
///
/// ⚠ **A bound because each one is a real offline render**, seconds of
/// synthesis through the track's instrument and every effect after it. ▶ A
/// producer who pressed Ctrl+A and then this would otherwise start a render of
/// every clip in the project with no way to stop it and no bar that could
/// meaningfully move. ⛔ The refusal says the number.
const MAX_BOUNCE_AT_ONCE: usize = 64;

/// ⛔⛔ **EVERY SELECTED MIDI CLIP BECOMES AUDIO, IN ONE PRESS AND ONE UNDO** —
/// OWNER-D3.
///
/// ▶ **Owner, 2026-09-16:** *"can i have a button or something to automatically
/// change all midi clips that are selected into audio files all at once and only
/// change them back to their original midi clips with 'Undo'"*.
///
/// # ⛔⛔ ONE OPERATION, AND THAT IS THE HARD PART
///
/// ⚠ Every clip is rendered and written to its own file first, and only then is
/// **one** gesture planned and committed. ▶ Committing per clip would make undo
/// take them back one at a time — and the intermediate states are songs that
/// never existed, half bounced. The owner's sentence *"only change them back …
/// with Undo"* is a promise about **one** press.
///
/// # ⛔⛔ A REFUSED COMMIT TAKES EVERY FILE WITH IT
///
/// ⚠ The renders have to be on the disk before the gesture can name them — a
/// project holding a clip whose source is missing is the state a producer cannot
/// fix. ▶ So if anything after that fails, every `.wav` written by this call is
/// deleted. Without it a failed bounce of sixteen clips leaves sixteen orphans
/// in `Renders`, referenced by nothing and deleted by nothing, for the life of
/// the install. ⛔ The single-clip path learned this from `/code-review`; doing
/// it for a batch is the same rule, sixteen times over.
///
/// ⚠ **Audio clips in the selection are skipped, not refused.** A producer who
/// swept a marquee over a mixed selection meant the MIDI ones; refusing the whole
/// gesture would make them undo their own selection to use the button.
#[tauri::command(async)]
fn clips_to_audio(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clips: Vec<String>,
) -> Result<wavelyne_app::clipconvert::Converted, String> {
    let answer = clips_to_audio_inner(&app, &audio, &project, &clips);
    // ⚠ See [`clip_to_midi`]: the bar is cleared on every path out, refusals
    // included, or it stays at 40 % for the rest of the session.
    publish_converted(&app);
    answer
}

fn clips_to_audio_inner(
    app: &tauri::AppHandle,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    clips: &[String],
) -> Result<wavelyne_app::clipconvert::Converted, String> {
    if clips.is_empty() {
        return Err("no clips were chosen".to_owned());
    }
    if clips.len() > MAX_BOUNCE_AT_ONCE {
        return Err(format!(
            "that is {} clips at once, and {MAX_BOUNCE_AT_ONCE} is the most",
            clips.len(),
        ));
    }
    let rate = session_rate(audio);

    // ⛔ **The MIDI ones, de-duplicated, in the order they were named.** ⚠ A
    // clip named twice would be rendered twice and removed twice — the second
    // removal naming a clip the gesture had already taken away.
    let mut wanted: Vec<wavelyne_project::ClipId> = Vec::new();
    // ⚠ `mut`, because the destination tracks are added to this snapshot as they
    // are planned — see the lane loop below.
    let mut copy = with_session(project, |session| session.project().clone())?;
    for named in clips {
        let id = parse_clip(named)?;
        let Some(found) = copy.clip(id) else {
            continue;
        };
        if !matches!(
            found.content,
            wavelyne_project::clip::ClipContent::Midi { .. }
        ) {
            continue;
        }
        if !wanted.contains(&id) {
            wanted.push(id);
        }
    }
    if wanted.is_empty() {
        return Err("none of those clips hold notes".to_owned());
    }

    let mut progress = wavelyne_app::clipconvert::Converting::start(
        wavelyne_app::clipconvert::Step::Rendering,
        u64::try_from(wanted.len()).unwrap_or(u64::MAX),
    );
    publish_converting(app, &progress);

    // ⛔ **Rendered against ONE snapshot, outside the session lock**, the way
    // `clip_to_audio_inner` does it: a render is seconds of synthesis, and
    // holding the lock would block undo, save and every other command for all of
    // them at once.
    let mut written: Vec<(std::path::PathBuf, wavelyne_explorer::peaks::Peaks)> = Vec::new();
    let mut edits: Vec<wavelyne_project::Edit> = Vec::new();

    // ⛔⛔ **ONE NEW AUDIO TRACK PER SOURCE TRACK, NOT ONE PER CLIP.**
    //
    // ▶ The first draft passed `Beside::NewTrack` for every clip, so bouncing
    // sixteen clips off three tracks produced **sixteen** new audio tracks —
    // which nobody reading *"change all midi clips that are selected into audio
    // files"* would expect, and which a producer would then spend a minute
    // merging by hand. ⚠ Ableton's *Freeze and Flatten*, which this is the
    // nearest thing to, replaces a track with a track.
    //
    // ⛔ **The track is added to the SNAPSHOT as well as to the edit list**, and
    // that is the part worth understanding: `convert::destination` refuses a
    // `Beside::Track(id)` the project does not hold, and the project will not
    // hold it until the gesture is committed. Planning edit N against a snapshot
    // that does not reflect edits 1..N-1 is a latent bug in any multi-part
    // gesture; here it is made explicit.
    let mut lanes: Vec<(wavelyne_project::TrackId, wavelyne_project::TrackId)> = Vec::new();
    for id in &wanted {
        let Some(from_track) = copy.clip(*id).map(|clip| clip.track_id) else {
            continue;
        };
        if lanes.iter().any(|(source, _)| *source == from_track) {
            continue;
        }
        // ⚠ Named after the TRACK the notes came from, which is the name a
        // producer already has for that part — ⛔ and marked with the classic
        // any clip of it bounced here is (425.2's last batch, AR12''), before
        // any clip is planned: see `convert::bounce_lane`.
        let track = wavelyne_project::convert::bounce_lane(&copy, from_track, &wanted);
        let onto = track.id;
        let gesture = wavelyne_project::ops::add_track(track);
        edits.extend(gesture.1.clone());
        // ⚠ A throwaway clone, so its own log does not matter; what matters is
        // that the next `destination` call can find the track.
        if copy.commit(gesture, 0).is_err() {
            return Err("a track for the bounce could not be made".to_owned());
        }
        lanes.push((from_track, onto));
    }
    let mut voice: Option<wavelyne_app::clipconvert::Voice> = None;
    // ⚠ **The union across every clip**, de-duplicated: the readout names which
    // effects were rendered in, and one clip's chain is not the answer for all.
    let mut effects: Vec<String> = Vec::new();

    for id in &wanted {
        // ⚠ The lane this clip's track was given above. A clip whose track has
        // gone between the two loops lands on a track of its own rather than
        // being dropped.
        let onto = copy
            .clip(*id)
            .and_then(|clip| {
                lanes
                    .iter()
                    .find(|(source, _)| *source == clip.track_id)
                    .map(|(_, onto)| *onto)
            })
            .map_or(
                wavelyne_project::convert::Beside::NewTrack,
                wavelyne_project::convert::Beside::Track,
            );
        // ⛔⛔ **THE AUDIO HALF ONLY, PER CLIP** — final review of F1,
        // 2026-09-25. ▶ This called `midi_to_audio_replacing` per clip, and each
        // call's removal was planned against the same unchanged `copy` — so a
        // pattern playing two of the selected clips was written TWICE, the
        // second write putting back the row the first had cleared, and in a
        // room the whole bounce was never sent (`Sync::publish` refuses an
        // operation that writes one place twice). ⚠ The removal is ONE edit
        // list for every clip, after the loop — see below.
        let outcome = bounce_one(&copy, *id, rate).and_then(|(made, source, path, peaks)| {
            written.push((path, peaks));
            wavelyne_project::convert::midi_to_audio(&copy, *id, source, onto)
                .map_err(|refusal| refusal.message().to_owned())
                .map(|(_, share)| (made, share))
        });
        match outcome {
            Ok((made, share)) => {
                for each in made.effects {
                    if !effects.contains(&each) {
                        effects.push(each);
                    }
                }
                if voice.is_none() {
                    voice = Some(made.voice);
                }
                edits.extend(share);
            }
            Err(why) => {
                // ⛔ **Every file this call wrote goes**, not just the last one.
                for (path, _) in &written {
                    let _ = std::fs::remove_file(path);
                }
                return Err(why);
            }
        }
        progress.finish();
        publish_converting(app, &progress);
    }

    // ⛔⛔ **AND THE MIDI GOES, ALL OF IT IN ONE REMOVAL** — LAST, because
    // `midi_to_audio` read each clip to place its audio where it was, and
    // `Project::apply` walks the edits in order. ⛔ CRPA6: and no pattern row
    // goes on playing a clip that left — one write per pattern, however many of
    // its rows named a bounced clip.
    edits.extend(wavelyne_project::ops::remove_clips_from(&copy, &wanted).1);

    // ⛔⛔ **ONE COMMIT, AND ITS FAILURE ALSO TAKES THE FILES.**
    let landed = commit(project, (wavelyne_project::OpKind::AddClip, edits));
    if let Err(why) = landed {
        for (path, _) in &written {
            let _ = std::fs::remove_file(path);
        }
        return Err(why);
    }

    // ⚠ The peaks are held straight away, so every new clip draws its waveform
    // on the frame it appears — the same thing `arrangement_drop` does.
    // ⚠ **From the peaks `bounce_one` already computed**, never a second scan.
    if let Ok(mut cache) = audio.peaks.lock() {
        for (path, peaks) in written {
            cache.insert(&path, peaks);
        }
    }

    // ⚠ `voice` is always `Some` here — `wanted` is non-empty and every
    // iteration either returns early or fills it — so there is no `None` arm to
    // write. A defensive one would also have reported a MISSING voice as *"the
    // default voice"*, which is the wrong answer.
    let voice_is_default = matches!(voice, Some(wavelyne_app::clipconvert::Voice::Default(_)));
    Ok(wavelyne_app::clipconvert::Converted {
        name: format!("{} clips", wanted.len()),
        notes: 0,
        unpitched: 0,
        voice: voice.as_ref().map(|each| each.type_id().to_owned()),
        voice_is_default,
        effects,
        seam: seam_state(audio, project)?,
    })
}

/// Renders one MIDI clip and writes it, answering what it made and where.
fn bounce_one(
    copy: &wavelyne_project::Project,
    id: wavelyne_project::ClipId,
    rate: u32,
) -> Result<
    (
        wavelyne_app::clipconvert::RenderedClip,
        wavelyne_project::AudioSource,
        std::path::PathBuf,
        // ⛔ **The peaks come back rather than being recomputed.** ▶ `peaks::scan`
        // reads the whole file and hashes it; the caller needs them for the
        // waveform cache, and re-scanning 64 bounced `.wav`s is 64 redundant
        // full-file reads and SHA-256 passes over hundreds of megabytes.
        wavelyne_explorer::peaks::Peaks,
    ),
    String,
> {
    let track_id = clip_track(copy, id).map_err(|refusal| refusal.message())?;
    let from = copy
        .clip(id)
        .map_or_else(|| "Clip".to_owned(), |clip| clip.name.clone());

    let made = wavelyne_app::clipconvert::render(copy, id, track_id, f64::from(rate))
        .map_err(|refusal| refusal.message())?;
    let path = write_render(&from, &made.samples, rate)?;
    // ⛔⛔ **A FILE THIS FUNCTION WROTE AND CANNOT DESCRIBE IS DELETED HERE.**
    //
    // ▶ The caller cleans up every path in its `written` list — but a scan that
    // fails returns before the path ever reaches that list, so the `.wav` would
    // sit in `Renders` referenced by nothing and deleted by nothing, one per
    // failed attempt, for the life of the install. ⚠ That is the exact failure
    // `/code-review` closed once at the call site; moving the write and the scan
    // into one function reopened it, because this function's error carries no
    // path.
    let peaks = match wavelyne_explorer::peaks::scan(&path) {
        Ok(peaks) => peaks,
        Err(_) => {
            let _ = std::fs::remove_file(&path);
            return Err("the rendered file could not be read back".to_owned());
        }
    };
    let mut sha256 = [0_u8; 32];
    for (slot, byte) in sha256.iter_mut().zip(peaks.sha256.iter()) {
        *slot = *byte;
    }
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: from,
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256,
        // ⚠ Derived on the way OUT by `AudioSource::shared` — TASK-106B.
        need: None,
        recorded: false,
    };
    Ok((made, source, path, peaks))
}

/// How many frames one pass of the decoder reads.
///
/// ⚠ **A quarter of a second at 48 kHz**, so the progress bar moves at a rate a
/// person reads as movement rather than as a stutter, and the scratch stays
/// small enough to be allocated once.
const READ_FRAMES: usize = 12_000;

/// Which track a clip is on. ⚠ The page says which clip; the project says where
/// it is, because a page-supplied track could name a different one.
fn clip_track(
    project: &wavelyne_project::Project,
    clip: wavelyne_project::ClipId,
) -> Result<wavelyne_project::TrackId, wavelyne_app::clipconvert::RenderRefusal> {
    project
        .clip(clip)
        .map(|clip| clip.track_id)
        .ok_or(wavelyne_app::clipconvert::RenderRefusal::NotThere)
}

/// ⛔ **Writes a rendered clip into Wavelyne's own folder**, and answers where.
///
/// ⚠ **The name is made from the clip's**, with everything a file system objects
/// to taken out — a clip called `Lead 3/4` must not become a directory.
fn write_render(name: &str, samples: &[f32], rate: u32) -> Result<std::path::PathBuf, String> {
    let dir = wavelyne_app::renders_dir().ok_or_else(|| "there is nowhere to write".to_owned())?;
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let stem = stem.trim().to_owned();
    let stem = if stem.is_empty() {
        "Clip".to_owned()
    } else {
        stem
    };
    // ⛔⛔ **A NAME AND A MILLISECOND IS NOT UNIQUE ENOUGH FOR A BATCH.**
    //
    // ▶ `clips_to_audio` renders up to 64 clips in one loop, and clips very
    // often share a name — *"Verse 1"* placed three times is one pattern with
    // three placements. ⚠ Rendering a short clip takes well under a
    // millisecond, so two of them would land on **one path**: the second
    // overwrite the first, and both `AudioSource`s would point at the same file,
    // so two clips in the producer's arrangement would play the same audio with
    // nothing to explain it.
    //
    // ⚠ The single-clip command could not hit this — it writes one file per
    // call — which is exactly why it went unnoticed until there was a batch.
    // ⚠ **Every candidate is tested before it is adopted.** ▶ A loop that
    // assigned its last candidate without checking it would hand an existing
    // path to the writer — and `TakeWriter::create` uses `create_new`, so the
    // whole batch would be refused rather than the one name skipped.
    let stamp = now_ms();
    let mut path = dir.join(format!("{stem} {stamp}.wav"));
    for next in 1..=1_000_u32 {
        if !path.exists() {
            break;
        }
        path = dir.join(format!("{stem} {stamp}-{next}.wav"));
    }

    let mut writer =
        wavelyne_audio::wav::TakeWriter::create(&path, wavelyne_app::bounce::CHANNELS, rate)
            .map_err(|error| format!("the render could not be written: {error}"))?;
    writer
        .write(samples)
        .map_err(|error| format!("the render could not be written: {error}"))?;
    let take = writer
        .finish()
        .map_err(|error| format!("the render could not be finished: {error}"))?;
    if let Some(why) = take.truncated_by {
        return Err(format!("the render was cut short: {why}"));
    }
    Ok(take.path)
}

/// ⛔⛔ **PUBLISHES A CONVERSION'S PROGRESS ON THE METER SNAPSHOT.**
///
/// ⛔⛔ **NOT AS A TAURI EVENT, AND THAT IS NOT A PREFERENCE.** `app.emit` needs
/// `core:event:allow-listen` on the webview and this product grants no
/// capabilities at all. ▶ A `listenBackend`/`emitBackend` pair lived in
/// `src/lib/backend.ts` for exactly one day: wired, unit-tested, green, and it
/// did **nothing whatsoever** in the shipped application — found only by driving
/// the built binary at Phase Gate 5. Anything this page has to be told at frame
/// rate rides the snapshot, which is a custom URI scheme and needs no
/// permission.
///
/// ⚠ **Written per step so the bar moves.** The page reads the snapshot on its
/// own frame; this is the truth, at the rate it changes.
fn publish_converting(app: &tauri::AppHandle, progress: &wavelyne_app::clipconvert::Converting) {
    with_signals(app, |signals| {
        signals.convert_state = progress.step.code();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            signals.convert_permille =
                (progress.progress().clamp(0.0, 1.0) * 1_000.0).round() as u32;
        }
    });
}

/// ⛔⛔ **HOW FAR THROUGH A COMPANION EXPORT IS** — TASK-097A.
///
/// ⚠ **It rides the meter snapshot, exactly as the conversion courier does**,
/// and for the same reason: `app.emit` needs `core:event:allow-listen` and this
/// product grants no capabilities at all. ▶ See the closing note in
/// `src/lib/backend.ts`, where a push channel was built, unit-tested green and
/// did nothing whatsoever in the shipped application.
fn publish_exporting(app: &tauri::AppHandle, progress: &wavelyne_app::exporting::Bouncing) {
    with_signals(app, |signals| {
        // ⛔ **Through `Bouncing`'s own predicate, not past it.** ▶ Found by
        // `/code-review`: this wrote the three words raw, so `Bouncing::running`
        // had no caller outside its unit tests and the courier could carry a
        // half-state — a file with no denominator — that the page would then
        // have to interpret for itself.
        if progress.running() {
            signals.export_file = progress.file;
            signals.export_files = progress.files;
            signals.export_permille = progress.permille.min(1_000);
        } else {
            signals.export_file = 0;
            signals.export_files = 0;
            signals.export_permille = 0;
        }
    });
}

/// ⛔ **An export is over** — the bar goes away rather than staying full.
///
/// ⚠ **And it must run on every path out of the command, including the
/// refusals.** An export that failed at file nine leaves a bar at 37 % for the
/// rest of the session otherwise — the rule `publish_converted` already states,
/// applied to the other long job.
fn publish_exported(app: &tauri::AppHandle) {
    // ⚠ A `Bouncing` that is not running is exactly the off state, so this is
    // `publish_exporting`'s own second branch rather than a copy of it.
    publish_exporting(app, &wavelyne_app::exporting::Bouncing::default());
}

/// ⛔ **A conversion is over** — the bar goes away rather than staying full.
///
/// ⚠ **A full bar that never leaves is a control saying *something happened
/// once***, which is the same rule `indexFolder` follows. ▶ And it must run on
/// every path out of a command, including the refusals: a conversion that failed
/// leaves a bar at 40 % for the rest of the session otherwise.
fn publish_converted(app: &tauri::AppHandle) {
    with_signals(app, |signals| {
        signals.convert_state = wavelyne_audio::meter::convert_state::NONE;
        signals.convert_permille = 0;
    });
}

// ── ⛔⛔ HANDSCORE'S INTAKE: A FILE'S PARTS, AS MIDI TRACKS — TASK-362 ──────
//
// ▶ An audio file's melody, chords and bass — or a `.mid`'s parts — brought in
// as MIDI tracks named for their role, from the playhead, as one undo step.
// `wavelyne_app::intake` carries the design; these four are its seam.

/// ⛔ **The one intake job slot** — `wavelyne_app::intake::Intake`. ⚠ A static,
/// as [`DRAGS`] is, because the job outlives every command that asks about it.
static INTAKE: std::sync::LazyLock<wavelyne_app::intake::Intake> =
    std::sync::LazyLock::new(wavelyne_app::intake::Intake::default);

/// ⛔⛔ **A FILE IN THE EXPLORER, IMPORTED AS PARTS** — TASK-362.
///
/// ⛔⛔ **THE PAGE HANDED US THIS PATH, SO IT IS NOT TRUSTED.** `SECURITY.md`:
/// a path from the interface is accepted only if Wavelyne already has a record
/// of it — here a folder the producer chose in a native dialog, the record
/// `preview_file` reads by. ⚠ `knows` canonicalises, so `..` and a symlink out
/// of the tree come back `None`; the file is then read on the intake's worker,
/// never here.
///
/// ⚠ `async`, though it only starts the job: taking the session's lock for the
/// project's tempo is never the UI thread's.
#[tauri::command(async)]
fn intake_browsed(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    path: String,
    at_tick: u64,
    names: wavelyne_app::intake::PartNames,
) -> Result<wavelyne_app::intake::Start, String> {
    let Some(known) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return Ok(wavelyne_app::intake::Start::Refused {
            refused: wavelyne_app::intake::Refused::new(
                wavelyne_app::intake::Why::Outside,
                std::path::Path::new(&path),
            ),
        });
    };
    intake_begin(&project, known, at_tick, names)
}

/// ⛔ **The job, started** — refused first when the file is a kind the intake
/// does not read, so the page says so without a bar; heard against the
/// project's tempo and metre where the parts will land.
fn intake_begin(
    project: &Project,
    path: std::path::PathBuf,
    at_tick: u64,
    names: wavelyne_app::intake::PartNames,
) -> Result<wavelyne_app::intake::Start, String> {
    if let Err(refused) = wavelyne_app::intake::kind_of(&path) {
        return Ok(wavelyne_app::intake::Start::Refused { refused });
    }
    // ⛔ And WHICH project it was asked over — the only one its parts may land
    // on (`intake::Over`).
    let (hear, over) = with_session(project, |session| {
        (
            wavelyne_app::intake::hear_at(session.project(), at_tick),
            wavelyne_app::intake::Over::of(session),
        )
    })?;
    Ok(intake_start(wavelyne_app::intake::Job {
        path,
        at_tick,
        hear,
        names,
        over,
    }))
}

/// ⛔ **A job handed to the intake's worker**, and the bar's first answer.
fn intake_start(job: wavelyne_app::intake::Job) -> wavelyne_app::intake::Start {
    let name = job
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let job = INTAKE.start(job);
    wavelyne_app::intake::Start::Running { job, name }
}

/// ⛔⛔ **IMPORT AS PARTS…, THROUGH THE OPERATING SYSTEM'S OWN PICKER** —
/// TASK-362. ⛔ It takes no path: a page cannot pick a file for somebody. The
/// picker offers exactly what the intake reads — the six audio formats and
/// `.mid` — which the explorer's folders, listing what the preview decodes, do
/// not.
///
/// ⛔ `async` — IT6: a native dialog must never be opened from the main thread.
#[tauri::command(async)]
fn intake_pick(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
    at_tick: u64,
    names: wavelyne_app::intake::PartNames,
) -> Result<wavelyne_app::intake::Start, String> {
    // ⚠ Cancelling is not an error — the producer changed their mind.
    let Some(chosen) = pick_file(&app, "Audio or MIDI", &wavelyne_app::intake::PICKED) else {
        return Ok(wavelyne_app::intake::Start::Cancelled);
    };
    intake_begin(&project, chosen, at_tick, names)
}

/// ⛔⛔ **AN AUDIO CLIP'S FILE, IMPORTED AS PARTS** — TASK-362, the clip menu's
/// door.
///
/// ⛔⛔ **THE CLIP'S ID, NEVER A PATH** — `clip_to_midi`'s rule. The file is the
/// one the project says is behind the clip (`intake::of_clip`), refused there
/// by name when there is none or it is not on this machine, and the parts land
/// from the clip's start. ⚠ So this takes no path and needs no entry in
/// `no_command_opens_a_path_from_the_page`: the read happens on the intake's
/// worker, behind `intake_start`, as the explorer's does.
///
/// ⚠ `async`: taking the session's lock is never the UI thread's.
#[tauri::command(async)]
fn intake_clip(
    project: tauri::State<'_, Project>,
    clip: String,
    names: wavelyne_app::intake::PartNames,
) -> Result<wavelyne_app::intake::Start, String> {
    let clip_id = parse_clip(&clip)?;
    // ⛔⛔ **The clip, the tempo it is heard against and the project its parts
    // may land on, read under ONE lock** — A1-9, review of 2026-10-30. ▶ The
    // clip was read under one and the project noted under a second
    // (`intake_begin`), so an Open between the two let the old clip's parts
    // land in the new project. See `intake::clip_job`.
    match with_session(&project, |session| {
        wavelyne_app::intake::clip_job(session, clip_id, names)
    })? {
        Ok(job) => Ok(intake_start(job)),
        Err(refused) => Ok(wavelyne_app::intake::Start::Refused { refused }),
    }
}

/// ⛔⛔ **WHERE THE IMPORT IS — AND, FINISHED, ITS PARTS LANDED** — TASK-362.
///
/// ⛔ **The poll that finds the job finished commits it**, once, as Handscore's
/// `import_status` staged its loop: planned against the project as it is now,
/// ONE operation, and the seam answered so one round trip lights Undo and
/// redraws. ⚠ A job let go never reaches here — the worker drops it.
#[tauri::command(async)]
fn intake_poll(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::intake::Status, String> {
    use wavelyne_app::intake::{Polled, Refused, Status, Why};
    Ok(match INTAKE.poll() {
        Polled::Idle => Status::Idle,
        Polled::Running { job, step, name } => Status::Running {
            job,
            step,
            permille: step.permille(),
            name,
        },
        Polled::Failed { job, refused } => Status::Failed { job, refused },
        Polled::Done { job, made, asked } => {
            // ⛔ **Planned and committed under ONE lock**, so the project the
            // job was asked over is the one checked AND the one changed: an
            // Open between the two cannot slip in. (`commit`'s own body, here,
            // for that reason.)
            let landed = with_session(&project, |session| {
                let planned = wavelyne_app::intake::plan_over(
                    session,
                    asked.over,
                    &made,
                    asked.at_tick,
                    &asked.names,
                )?;
                if planned.said.tracks == 0 {
                    return Err(Refused {
                        why: Why::NothingFound,
                        format: String::new(),
                        detail: String::new(),
                    });
                }
                session
                    .commit(planned.gesture, now_ms())
                    .map_err(|error| Refused::not_landed(error.to_string()))?;
                Ok(planned.said)
            })?;
            match landed {
                Ok(said) => Status::Done {
                    job,
                    said: Box::new(said),
                    seam: Box::new(seam_state(&audio, &project)?),
                },
                Err(refused) => Status::Failed { job, refused },
            }
        }
    })
}

/// ⛔ **The import let go**: the project stays as it is. ⚠ A job running stops
/// at its next step, and nothing it brings back is landed.
#[tauri::command]
fn intake_cancel() {
    INTAKE.cancel();
}

/// ⛔ **Read or write the meter snapshot's signals from anything holding the
/// app handle** — every courier above, and the window's own drag events.
///
/// ⚠ `None` when the project is not managed yet or its lock is poisoned: a
/// signal nobody can see is never an error worth raising. See
/// [`Project::with_signals`], which this reaches.
fn with_signals<R>(
    app: &tauri::AppHandle,
    body: impl FnOnce(&mut wavelyne_audio::meter::Signals) -> R,
) -> Option<R> {
    <tauri::AppHandle as tauri::Manager<_>>::try_state::<Project>(app)?.with_signals(body)
}

/// ⛔⛔ **THROWS AWAY A DROP THE PAGE WOULD NOT TAKE** — TASK-049.
///
/// ⚠ **Found by the security review.** A drop the page refuses — a `.mid` on an
/// audio lane — used to leave the operating system's paths resident in
/// `Dropping` with the state still `DROPPED`, and the page's own latch re-armed
/// on every frame. A later scroll or track change that put an *accepting* lane
/// under the same coordinates would then land those files with no new gesture.
///
/// ▶ **So a taken drop is always resolved**: [`arrangement_drop`] lands it, or
/// this discards it. The state machine has no third arm.
#[tauri::command]
fn drop_dismiss(project: tauri::State<'_, Project>, dropping: tauri::State<'_, Dropping>) {
    if let Ok(mut held) = dropping.inside.lock() {
        held.paths.clear();
        held.window = String::new();
    }
    project.with_signals(|signals| {
        write_drag(signals, wavelyne_audio::meter::drop_state::NONE, None, true);
    });
}

/// ⛔ **What the last drop landed, handed over once** — TASK-361C, TASK-361D.
///
/// ⚠ **Taken, not read.** The page asks right after `arrangement_drop` says it
/// landed; a second ask, or one after a drop that landed nothing, is `None`,
/// so an old song's tracks are never announced for a new drop.
#[tauri::command]
fn drop_landed(dropping: tauri::State<'_, Dropping>) -> Option<wavelyne_app::drop::DropLanded> {
    dropping
        .inside
        .lock()
        .ok()
        .and_then(|mut held| held.landed.take())
}

/// ⛔ **Reads one dropped file into something the planner can place.**
///
/// ⚠ **A thin forward to `wavelyne_app::drop::landing_for`, and the move was the
/// point.** This lived here — in a binary — so no integration test could call
/// it, and the only gate over the owner's *"the stems did not play"* defect had
/// to REPRODUCE it in the fixture. A fixture that reproduces the code it is
/// testing passes whatever the shipped path does.
fn landing_for(path: &std::path::Path) -> Result<wavelyne_app::drop::Landing, String> {
    wavelyne_app::drop::landing_for(path)
}

// ⛔ `async` — IT6: it opens a native dialog, which must never be opened from the main thread.
#[tauri::command(async)]
/// ⛔ **It takes no path, for the reason `project_save_as` takes none.**
///
/// It used to accept `path: Option<String>` from the webview and use it with no
/// check — no `Session::knows`, no containment, no refusal of a network path —
/// and then **persist it into the project as `AudioSource.path`**, where every
/// later draw of that clip opens it again. ⚠ Wavelyne's own front end never passed
/// one: `state/arrangement.ts` sends `path: null`, because the File Explorer
/// drag source that would supply one does not exist yet. The parameter was pure
/// attack surface, exactly as that command's note says its own was.
///
/// ⛔ **A path is trustworthy because the producer picked it in a native
/// dialog.** A page can hand a command any string; it cannot pick a file for
/// somebody. When TASK-049's drag source lands, its path comes from Tauri's
/// native drop event — not from a webview argument.
fn arrangement_import(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    start_tick: u64,
) -> Result<Option<wavelyne_app::SeamState>, String> {
    let track_id = parse_track(&track)?;
    // ⚠ Cancelling is not an error — `None` says the producer changed their mind.
    let Some(chosen) = pick_file(&app, "Audio", &["wav"]) else {
        return Ok(None);
    };
    // ⛔⛔ **IMPORTED, NOT RECORDED.** The producer picked this in a file dialog,
    // so it is as likely to be a bought sample as anything else on their disk —
    // and a room may never send one. ▶ It carried `Provenance::Recorded` by
    // omission until TASK-106D.
    place_recording(
        &audio,
        &project,
        &chosen,
        track_id,
        start_tick,
        Provenance::Imported,
    )?;
    seam_state(&audio, &project).map(Some)
}

/// Clears a latched clip indicator. ⚠ The only thing that does.
#[tauri::command]
fn meter_clear_clip(audio: tauri::State<'_, Audio>, channel: u32) {
    audio.meters.clear_clip(channel as usize);
}

/// Starts playback.
///
/// ⚠ **It answers with the engine's state and the recorder's, in one trip.**
/// Owner's requirement, 2026-08-26: the transport must feel instantaneous. It
/// used to answer with nothing, so the button waited for a separate
/// `audio_status` — and, failing that, for the next one-second poll.
///
/// ⛔ **What comes back is still what the engine has PUBLISHED**, not what was
/// asked for (Build Philosophy § 5). The button acknowledges the press itself;
/// the state it draws is the engine's, one block later.
#[tauri::command]
fn transport_play(audio: tauri::State<'_, Audio>) -> wavelyne_app::TransportState {
    // ⛔ TASK-437S: with *Record the performance* on, the launcher's take
    // begins where Play starts.
    begin_launcher_take(&audio);
    ask_transport(&audio, Controls::play);
    transport_state(&audio)
}

/// Stops the transport, leaving the playhead where it is.
///
/// ⛔ **The transport stops FIRST and then the take is closed.** Closing the
/// file while the engine is still writing into the ring means the writer is
/// chasing a producer who has not stopped producing — the take's own tail is
/// what it would lose.
#[tauri::command]
fn transport_stop(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> wavelyne_app::TransportState {
    ask_transport(&audio, Controls::stop);
    // ⚠ In the same command rather than as a second call from the front end.
    // Owner's requirement: recording stops on the press, and a round trip
    // between the two is a round trip of audio nobody asked to keep.
    let _ = stop_take(&app, &audio);
    // ⛔ TASK-437S: and the launcher's recorded performance lands.
    end_launcher_take(&audio, &project);
    transport_state(&audio)
}

/// ⛔ **Record, as a toggle** — owner's requirement, 2026-08-26.
///
/// Pressing Record while a take is being written stops it, exactly as Stop
/// does. ⚠ **One command**, so the gap between opening the file and the
/// transport rolling is a function call rather than an IPC round trip and a
/// JavaScript `await`.
///
/// ⛔ **The file is still opened BEFORE the transport moves.** An unwritable
/// folder has to be "choose another folder", never "that performance is gone" —
/// so a failure here rolls nothing and says why.
#[tauri::command]
fn transport_toggle_record(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::TransportState, String> {
    let writing = audio
        .take
        .lock()
        .map(|slot| slot.is_some())
        .unwrap_or(false);
    if writing {
        ask_transport(&audio, Controls::stop);
        stop_take(&app, &audio)?;
        // ⛔ TASK-437S: as Stop does, the launcher's take lands.
        end_launcher_take(&audio, &project);
    } else {
        // ⛔⛔ **NO TAKE IN PATTERN MODE** — TASK-387C: *"pattern mode is a way
        // of listening, not an edit"*. A take is placed on the song's timeline
        // at the playhead, and in pattern mode the playhead is inside the
        // pattern — so it would land at bar 1 of a song nobody was listening
        // to. ⚠ Refused with the way out, before any file is opened.
        let pattern_mode = audio
            .listening
            .lock()
            .is_ok_and(|listening| listening.mode() == wavelyne_app::patternplay::Mode::Pattern);
        if pattern_mode {
            return Err(
                "Pattern mode is for listening. Switch to Song to record into the arrangement."
                    .to_owned(),
            );
        }
        // ⛔⛔ TASK-393A: **nothing is recorded into a locked track** — said at
        // the press, before a file is opened, never a take refused at Stop.
        let (refusal, pressed_on) = with_session(&project, |session| {
            (
                wavelyne_app::mixer::record_refusal(session.project()),
                wavelyne_app::mixer::armed_track(session.project()),
            )
        })?;
        if let Some(refusal) = refusal {
            return Err(refusal);
        }
        // ⛔⛔ R2: and the track it was pressed on, unlocked now, is the one its
        // take lands on at Stop whoever locks it meanwhile. ⚠ Before the take
        // opens, so a Stop never finds a take without it.
        if let Ok(mut slot) = audio.take_track.lock() {
            *slot = pressed_on;
        }
        start_take(&audio)?;
        // ⛔ TASK-437S: as Play does, the launcher's take begins.
        begin_launcher_take(&audio);
        ask_transport(&audio, Controls::record);
    }
    Ok(transport_state(&audio))
}

/// ⛔ **What count-in the producer chose** — owner's requirement, TASK-045H.
///
/// `mode` is `off`, `seconds` or `bars`.
///
/// ⛔ **It hands the engine the CHOICE, and resolves nothing.** This command
/// used to turn *3 seconds* or *4 bars* into one `u64` of subticks **here**,
/// using the open project's tempo map and the playhead as they stood at the
/// moment the Settings panel was touched — and nothing re-pushed it when a
/// project was opened, because there was nothing sensible to re-push. So:
/// launch, open a 60 BPM project, choose *3 seconds*, and the distance had been
/// computed at the template's 120 BPM — the count-in was a second and a half.
/// Locate into a 7/8 section and a *1 bar* count-in was still a 4/4 bar.
///
/// ⚠ `wavelyne_audio::transport::Transport::record` resolves it, which is the
/// only moment both the tempo and the position are known. See
/// `wavelyne_audio::transport::CountIn`.
#[tauri::command]
fn transport_set_count_in(audio: tauri::State<'_, Audio>, mode: String, amount: u32) {
    use wavelyne_audio::transport::CountIn;
    let choice = match mode.as_str() {
        "seconds" => CountIn::seconds(amount),
        "bars" => CountIn::bars(amount),
        // ⛔ Anything else is off, which is the default and what the button
        // says it does.
        _ => CountIn::Off,
    };
    audio.controls.set_count_in(choice);
}

/// The transport and the recorder, together. ⚠ One read, one answer.
fn transport_state(audio: &Audio) -> wavelyne_app::TransportState {
    wavelyne_app::TransportState {
        audio: audio_status_of(audio),
        record: record_status_of(audio),
    }
}

/// Moves the playhead, in subticks.
///
/// ⛔ **In pattern mode, inside the pattern** — TASK-387C
/// (`Listening::locate`): a click on the ruler past the pattern's end, or the
/// space bar's return to where a song pass began, would otherwise put the
/// playhead past a loop the transport only wraps from inside.
#[tauri::command]
fn transport_locate(audio: tauri::State<'_, Audio>, subticks: u64) -> wavelyne_app::TransportState {
    // ⛔ R6A-3: posted while the listening lock is held, so it never falls
    // between a relocation's count and its write (`reproject_with`) — and is
    // clamped to the pattern a commit just reshaped, never the one before.
    let listening = audio.listening.lock();
    let subticks = listening
        .as_ref()
        .map_or(subticks, |listening| listening.locate(subticks));
    ask_transport(&audio, |transport| transport.locate(subticks));
    drop(listening);
    transport_state(&audio)
}

/// ⛔⛔ **THE PATTERN / SONG SWITCH** — TASK-387C, FL Studio's PAT/SONG.
///
/// `mode` is `pattern` or `song`; `pattern` is the rack's open pattern (`None`
/// keeps the one last asked for). ⚠ In pattern mode Play loops that pattern
/// through each row's own track — the copy `wavelyne_app::patternplay` builds,
/// planned by the same worker as the song — and the playhead goes to its start;
/// back on *Song* it returns where the song was. ⛔ **Nothing is committed**:
/// undo, the room and the save never see the switch.
///
/// ⚠ **Refused mid-take**: the take is being written at a place on the song,
/// and moving the playhead under it would split it across two timelines.
#[tauri::command]
fn transport_listen(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    mode: String,
    pattern: Option<String>,
) -> Result<wavelyne_app::patternplay::ListeningState, String> {
    use wavelyne_app::patternplay::Mode;
    let capturing = audio.take.lock().is_ok_and(|slot| slot.is_some())
        || matches!(
            audio.controls.state(),
            wavelyne_audio::transport::State::Recording
                | wavelyne_audio::transport::State::CountingIn
        );
    if capturing {
        return Err("Finish the take first: a take is being written into the song.".to_owned());
    }
    let pattern = match pattern {
        Some(text) => Some(
            wavelyne_project::id::PatternId::parse(&text)
                .ok_or_else(|| "that is not a pattern id".to_owned())?,
        ),
        None => None,
    };
    let playhead = audio.controls.position();
    // ⚠ The switch under the session's lock, then given back before the
    // engine re-reads the project — `reproject` takes the session again.
    let (moved, mut state) = with_session(&project, |session| match audio.listening.lock() {
        Ok(mut listening) => {
            let moved = listening.set(session.project(), Mode::from_word(&mode), pattern, playhead);
            // ⛔ R6A-3: posted while the listening lock is held — see
            // `transport_locate`.
            if let Some(subticks) = moved {
                ask_transport(&audio, |transport| transport.locate(subticks));
            }
            Ok((moved, listening.state()))
        }
        Err(_) => Err("the transport is in an unknown state after an earlier failure".to_owned()),
    })??;
    // ⚠ The page moves the space bar's return point with it.
    state.moved_to = moved;
    // ⛔⛔ R5C-2: and every OTHER window reads the switch again — a Pattern Rack
    // in a window of its own draws the playhead and loops what it opens. ⚠
    // Moved before the engine re-reads, so a re-read that fails still tells
    // them the switch moved.
    project.with_signals(|signals| signals.listen = signals.listen.wrapping_add(1));
    // ⛔ The loop, the lookahead and the plan follow the switch through the one
    // path from the model to the engine.
    reproject(&audio, &project)?;
    Ok(state)
}

/// ⛔ **Which side the switch is on** — read by every window as it opens, so a
/// reload or a detached window draws the switch where it was left
/// (*"remembered for the session"*).
#[tauri::command]
fn transport_listening(
    audio: tauri::State<'_, Audio>,
) -> wavelyne_app::patternplay::ListeningState {
    audio.listening.lock().map_or_else(
        |_| wavelyne_app::patternplay::Listening::default().state(),
        |listening| listening.state(),
    )
}

/// What the engine is actually doing.
///
/// ⛔ Everything here is what happened, not what was asked for — § 5.
#[tauri::command]
fn audio_status(audio: tauri::State<'_, Audio>) -> wavelyne_app::AudioStatus {
    audio_status_of(&audio)
}

/// The body of `audio_status`, over a plain `&Audio`.
fn audio_status_of(audio: &Audio) -> wavelyne_app::AudioStatus {
    let health = audio
        .health
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    wavelyne_app::AudioStatus {
        running: health.running,
        failure: health.failure,
        device: health.device,
        sample_rate: health.sample_rate,
        position: audio.controls.position(),
        xruns: audio.controls.xruns(),
        stopped: audio.controls.stopped(),
        input_channels: health.input_channels,
        // ⚠ Named rather than numbered. A UI switching on `2` is a UI whose
        // meaning lives in two files.
        transport: match audio.controls.state() {
            wavelyne_audio::transport::State::Stopped => "stopped",
            wavelyne_audio::transport::State::Playing => "playing",
            wavelyne_audio::transport::State::Recording => "recording",
            wavelyne_audio::transport::State::CountingIn => "countingIn",
        }
        .to_owned(),
        // ⛔⛔ G-1: the audio thread's time per block, against the block — the
        // last whole second the callback measured. ⚠ None while nothing
        // renders, so a stream that stopped does not keep showing its last
        // second as though it were now.
        load: (health.running && !audio.controls.stopped())
            .then(|| audio.controls.load())
            .flatten()
            .map(wavelyne_app::AudioLoad::from),
    }
}

/// Clears the xrun counter. ⚠ The only thing that does.
#[tauri::command]
fn audio_clear_xruns(audio: tauri::State<'_, Audio>) {
    audio.controls.clear_xruns();
}

/// ⛔ **TASK-035’s *Resume*.** Closes whatever is open and opens the default
/// device again.
///
/// ⚠ It does not report success: opening a device takes as long as the driver
/// takes, and a command that blocked on it would block the UI thread. The
/// outcome arrives through `audio_status`, which is where every other fact about
/// the engine already comes from.
#[tauri::command]
fn audio_reopen(audio: tauri::State<'_, Audio>) {
    audio
        .reopen
        .store(true, std::sync::atomic::Ordering::Release);
    // ⚠ Unparked so *Resume* is immediate rather than waiting out the poll.
    if let Ok(thread) = audio.device_thread.lock() {
        if let Some(thread) = thread.as_ref() {
            thread.unpark();
        }
    }
}

/// The label of the application's own window. ⚠ It matches `tauri.conf.json`'s
/// default. The detachable panels (FR-008) are windows of their own, labelled
/// by `wavelyne_app::window::panel_label`, and so is the splash.
const MAIN_WINDOW: &str = "main";

/// The transparent window the splash plays in.
const SPLASH_WINDOW: &str = "splash";

/// The preference the splash sets when it has played all the way through. ⛔ Once it is set
/// the intro never plays again (`wavelyne_app::prefs::splash_plays`, the owner 2026-12-04).
const SPLASH_SEEN: &str = "splashSeen";

/// The intro, plus its fade. ⛔ Must match the page's length in `src/splash/Splash.tsx`, the
/// intro kit's `SCAN_MS + LEAVE_MS`; `splash.window.test.ts` fails the build if they part.
///
/// ▶ **4000 is the kit's two sweeps of 2 s** (the owner, 2026-12-04: the website's scanner over
/// the icon, *"2 times … 2 seconds for each one, that would be 4 seconds"*). ⚠ It was
/// `3900 + 420`, two loops of the old logo GIF, then `8127 + 420`, the first beat's, then
/// `8409 + 420`, the icon held for the old intro's length.
///
/// ⚠ Not on macOS: its splash is native and hands over at its own schedule
/// (`splash_macos::PLAY_MS + LEAVE_MS`), so there this would be an unused constant.
#[cfg(not(target_os = "macos"))]
const SPLASH_MS: u64 = 4000 + 420;

/// How long past the end of the animation the watchdog waits before forcing the
/// hand-off itself.
///
/// ⛔ **The application must appear even if the splash page never runs.** The
/// main window starts hidden and only `hand_over` shows it, so a JavaScript
/// error, a missing asset or a webview that failed to create the page would
/// otherwise leave a process with no window — running, in the task list, and
/// impossible to reach.
///
/// ⛔⛔ **IT IS FOR A PAGE, AND macOS HAS NO PAGE — see [`open_splash`].** This
/// is deliberately *not* added to the macOS delay. It was, by accident, and the
/// consequence was that every single Mac launch sat on a frozen splash for 4.4
/// extra seconds: `splash_finished` is called *by the splash document*, the
/// native splash is not a document, so the watchdog stopped being a safety net
/// and silently became the normal path. A grace period on a path with nothing to
/// wait for is not caution, it is 4 seconds of nothing.
///
/// ▶ So it exists only where [`open_splash`] opens a page: on macOS it was dead
/// code, and `clippy -D warnings` on GitHub's macOS runner said so (2026-09-30).
#[cfg(not(target_os = "macos"))]
const SPLASH_GRACE_MS: u64 = 4000;
// ─────────────────────────────────────────────────────────────────────────────
// The project — TASK-041, TASK-041A, TASK-042
//
// ⛔ **Every one of these is one line of plumbing over a `Session` method**, and
// that is the point. Phase Gate 2 found three features that were fully built,
// fully unit-tested and did not work at all, because the logic that joined them
// lived in exactly this layer and nothing tested it. `wavelyne_app::session` is
// where the joining happens, with tests that run without a window.
// ─────────────────────────────────────────────────────────────────────────────

/// The open project, the undo history, the journal and the recent list.
struct Project {
    /// The open session.
    session: Mutex<Session>,
    /// ⛔ **What every window watches for a change** — TASK-063A, FR-008.
    ///
    /// ⛔ **Three counters on the meter snapshot, because an event would need a
    /// capability.** See `seam_state` and `wavelyne_audio::meter::Signals`.
    signals: Mutex<wavelyne_audio::meter::Signals>,
    /// ⛔ **Where the producer's attention is**, for a window that just saw the
    /// counter move. ⚠ Neither the selected track nor the open clip belongs in
    /// the `.wavelyne`: a selection is not a property of the song.
    attention: Mutex<wavelyne_app::editor::Attention>,
    /// ⛔ **The last scrub snapshot, and the stamp it was taken at** —
    /// TASK-063, § F-10.
    ///
    /// ⛔ **This is what makes a scrub interactive rather than merely correct.**
    /// `rewind.rs`'s headline claim is that replaying ten thousand operations
    /// from zero on every frame is unusable and a snapshot bounds it to
    /// `SNAPSHOT_EVERY` — and until the Phase Gate 5 review nothing built one:
    /// `session_rewind` passed `from: None` and replayed from the beginning on
    /// every frame of every drag.
    ///
    /// ⚠ Kept beside the session rather than inside it, because it is derived
    /// state — the architecture gate is written against exactly that on
    /// `Project` — and it is discarded whenever the log changes.
    rewind_snapshot: Mutex<Option<(u64, wavelyne_project::project::Project)>>,
}

impl Project {
    /// An empty session, before `setup` has anything to put in it.
    fn new(session: Session) -> Self {
        Self {
            session: Mutex::new(session),
            signals: Mutex::new(wavelyne_audio::meter::Signals::default()),
            attention: Mutex::new(wavelyne_app::editor::Attention::default()),
            rewind_snapshot: Mutex::new(None),
        }
    }

    /// ⛔ **Read or write the meter snapshot's signals.** ⚠ `None` for a
    /// poisoned lock, which every caller treats as a signal nobody sees.
    fn with_signals<R>(
        &self,
        body: impl FnOnce(&mut wavelyne_audio::meter::Signals) -> R,
    ) -> Option<R> {
        let mut signals = self.signals.lock().ok()?;
        Some(body(&mut signals))
    }
}

/// Milliseconds since the Unix epoch.
///
/// ⛔ **Read HERE, at the seam, and passed down.** Nothing in `wavelyne-project`
/// reads a clock: a wall clock inside a mutation makes every test that touches
/// the model non-deterministic, and at Phase Gate 2 a wall clock reached for
/// inside a write path cost a take-corruption race.
///
/// ⚠ It is metadata only. The log is ordered by Lamport stamp, never by this.
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// ⛔⛔ **RUN A RELINK SEARCH OFF THE LOCK, THEN WRITE IT BACK** — TASK-116A.
///
/// ▶ **The three-step shape, written once.** It was open-coded in
/// `room_adopt_snapshot` and again in `sync_admit`, which means the next caller
/// writes it a third time — and the whole point of `Relinkable` being
/// `#[must_use]` is that the sequence is not optional.
///
/// ⛔ **The lock is not taken at all when there is nothing to write.**
/// `sync_admit` runs for **every** operation any peer sends, and `found` is
/// empty for every one that does not carry an `AudioSource` — which is
/// essentially all of them. Acquiring the mutex the playback worker needs every
/// 20 ms, per peer edit, to call a function that early-returns, is a cost the
/// old code did not have and this one should not add.
fn finish_relink(project: &Project, work: wavelyne_app::relink::Relinkable) -> Result<(), String> {
    // ⛔ The disk, with no lock held. See `Relinkable`.
    let found = work.search();
    if found.is_empty() {
        return Ok(());
    }
    with_session(project, |session| session.apply_relink(found))
}

/// Runs something with the session, or says the session is wedged.
///
/// ⚠ A poisoned mutex means a previous command panicked while holding it. The
/// project is then of unknown consistency, so the honest answer is an error the
/// producer can see rather than a silently wrong project.
fn with_session<T>(state: &Project, body: impl FnOnce(&mut Session) -> T) -> Result<T, String> {
    // ⚠ `&Project` rather than `&State<Project>`: the thread that closes a
    // take reaches the state through an `AppHandle`, and deref coercion leaves
    // every existing call site unchanged.
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "the project is in an unknown state after an earlier failure".to_owned())?;
    let before = guard.serial();
    let answer = body(&mut guard);
    let after = guard.serial();
    drop(guard);
    // ⛔⛔ **EVERY OTHER WINDOW HEARS EVERY CHANGE, AND ONLY EVERY CHANGE** —
    // TASK-063A, rebuilt for IT1 (RC review of 2026-09-24).
    //
    // ▶ The counter every window watches on the meter snapshot was bumped by
    // `commit` alone, so an undo, a redo, an open, a save, a recovery, a peer's
    // edit, an adopted project, a take landing and a recording placed reached
    // only the window that asked. ⛔ Here, it is every door into the session:
    // whatever a body did, if the session's serial moved, the courier carries
    // the new one.
    //
    // ⛔ **Published only when it MOVED — never bumped here.** A read moves
    // nothing, so `seam_state`'s re-reads cannot feed back into the counter that
    // caused them: the three-hundred-and-fifty-round-trips-a-second loop of
    // Phase Gate 5 has nothing to run on. ⚠ And after the session lock is given
    // back, so the two locks are never held together.
    if after != before {
        state.with_signals(|signals| {
            // ⚠ The courier is four bytes; the page compares it with the serial
            // it absorbed, which is the same number while it fits — and a
            // session that made four billion changes has other problems.
            // ⛔ #12: never backwards — two bodies finishing out of order must
            // not leave the older serial on the snapshot. See `publishable`.
            signals.seam = wavelyne_app::session::publishable(signals.seam, after);
        });
    }
    Ok(answer)
}

/// What the front end draws the File menu and the title from.
#[tauri::command]
fn project_summary(project: tauri::State<'_, Project>) -> Result<ProjectSummary, String> {
    with_session(&project, |session| session.summary())
}

/// Starts a new session from the default template.
///
/// ⚠ The caller has already dealt with unsaved changes — this does not prompt,
/// because a prompt belongs where the producer can see the project it is about.
#[tauri::command]
fn project_new(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    // ⛔ Phase M5: a lesson's parked project back first — never replaced unseen.
    score::leave_lesson(&app, &audio, &project);
    let template = session::read_template();
    // ⛔ IT1: `start_over` rather than a fresh `Session` assigned over this one,
    // which put the seam's serial back to zero — below what every window had
    // taken, so every answer after a New Project was dropped as stale.
    with_session(&project, |session| session.start_over(&template, now_ms()))?;
    // ⛔ CRT2 — the last project's plugins go, the template's arrive.
    sync_hosted_devices(&app, true);
    seam_state(&audio, &project)
}

/// Opens a project, asking for a path when none is given.
///
/// ⛔ A file from a newer Wavelyne comes back as an error **naming both versions**,
/// and the front end offers read-only from there. Never a silent partial open.
///
/// ⛔ **`async` — IT6.** The picker is a native dialog, and `tauri-plugin-dialog`
/// runs one through the main thread and then blocks on a channel: from a
/// synchronous command, which Tauri runs ON the main thread, that is the main
/// thread waiting on itself — the window stops pumping on Windows, and on macOS
/// it is a deadlock.
#[tauri::command(async)]
fn project_open(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    path: Option<String>,
) -> Result<Option<wavelyne_app::SeamState>, String> {
    let chosen = match path {
        // ⛔ **A path from the webview is only accepted if Wavelyne already has a
        // record of it** — the open project, the one just chosen, or a recent
        // row. A page can pass any string; it cannot pick a file for somebody.
        // ⚠ Without this the check in `project_reveal` was circular: open any
        // path, and a successful open put it in the very list that check reads.
        Some(text) => {
            // ⛔ Phase M5: a lesson's parked project back first, so the record
            // `knows` reads — and the open that follows — is the producer's own.
            score::leave_lesson(&app, &audio, &project);
            let candidate = std::path::PathBuf::from(text);
            if !with_session(&project, |session| session.knows(&candidate))? {
                return Err(
                    "Wavelyne has no record of that project — open it from the file picker"
                        .to_owned(),
                );
            }
            candidate
        }
        // ⚠ Cancelling a dialog is not an error. `None` says "the producer
        // changed their mind", which is a different thing from a failure and
        // must not raise one.
        None => {
            let over = dialog_over(&project)?;
            let chosen = match pick_file(
                &app,
                "Wavelyne project",
                &[wavelyne_project::file::EXTENSION],
            ) {
                Some(chosen) => chosen,
                None => return Ok(None),
            };
            // ⛔ H1, review item 9: edits that arrived while the dialog was up
            // were never offered a Save — opening now would drop them unasked.
            still_over(over, dialog_over(&project)?, true)?;
            // ⛔ Phase M5: a lesson's parked project back only NOW, a file
            // chosen (425.2's review, 2026-11-04). It was left before the
            // picker, so *File ▸ Open…* cancelled in a lesson swapped the
            // producer's project back under a page still showing the lesson —
            // nothing is read back on a cancel — and Play then played the
            // producer's song under the lesson's notes. ⚠ The check above was
            // about the lesson's scratch, then: the parked project cannot change
            // while it is parked. Held by
            // `tests/a_lesson_is_left_only_for_what_replaces_it.rs`.
            score::leave_lesson(&app, &audio, &project);
            chosen
        }
    };

    let opened = with_session(&project, |session| session.open(&chosen, now_ms()))?;
    match opened {
        Ok(()) => {
            // ⛔ TASK-674: its synths' library instruments made here, on this worker, before
            // the plan the open causes is built (outside every lock that build holds).
            wavetable::prepare_opened(&project);
            persist_recent(&project);
            // ⛔ CRT2 — the reopened project's plugins load from ITS state, and
            // the previous project's processes and windows go.
            sync_hosted_devices(&app, true);
            seam_state(&audio, &project).map(Some)
        }
        Err(error) => Err(error.to_string()),
    }
}

/// Opens a project a newer Wavelyne wrote, read-only.
///
/// ⚠ Only after `project_open` has refused it and the producer has been told
/// why — which is why this is a separate command rather than a flag.
///
/// ⚠ `async` (TASK-674): it renders the project's library instruments first
/// (`wavetable::prepare_opened`), which must not hold the window's thread.
#[tauri::command(async)]
fn project_open_read_only(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    path: String,
) -> Result<wavelyne_app::SeamState, String> {
    // ⛔ Phase M5: as `project_open`.
    score::leave_lesson(&app, &audio, &project);
    let chosen = std::path::PathBuf::from(path);
    // ⛔ Same rule as `project_open`. ⚠ `Session::open` records the path
    // **before** it reads, so a file refused for being from a newer Wavelyne is
    // still known here — which is exactly the follow-up this command is for.
    if !with_session(&project, |session| session.knows(&chosen))? {
        return Err("Wavelyne has no record of that project".to_owned());
    }
    with_session(&project, |session| {
        session.open_read_only(&chosen, now_ms())
    })?
    .map_err(|error| error.to_string())?;
    // ⛔ TASK-674: as `project_open`.
    wavetable::prepare_opened(&project);
    persist_recent(&project);
    // ⛔ CRT2 — a read-only project still plays, with its own plugins.
    sync_hosted_devices(&app, true);
    seam_state(&audio, &project)
}

/// Writes the project back where it came from, asking for a path if it has none.
///
/// ⛔ **`async`**, for two reasons that arrived together: it may open the *Save
/// As* dialog (IT6 — never from the main thread), and it now asks every loaded
/// plugin for its state first (IT3 — a round trip per plugin).
#[tauri::command(async)]
fn project_save(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
) -> Result<Option<wavelyne_app::SeamState>, String> {
    // ⛔⛔ **IT3 — THE PLUGINS' STATE GOES IN BEFORE THE SAVE RECORDS ITS
    // BASELINE.** Only when there is a file to write it to: *Save As* captures
    // for itself once the producer has chosen one, so a cancelled dialog leaves
    // the project exactly as it was.
    if with_session(&project, |session| session.path().is_some())? {
        capture_plugin_states(&project, &plugins);
    }
    let saved = with_session(&project, |session| session.save(now_ms()))?
        .map_err(|error| error.to_string())?;
    if saved {
        persist_recent(&project);
        return seam_state(&audio, &project).map(Some);
    }
    project_save_as(app, audio, project, plugins)
}

/// Writes the project somewhere the producer chooses.
///
/// ⛔ **It takes no path, and that is the whole security property.** It used to
/// accept one from the front end, write it with no check, and — worse — record
/// it as "offered", which is what `Session::knows` consults. So one call with
/// any string both clobbered that file (`io::save` creates missing parents and
/// renames over the target) **and unlocked `project_open`, `project_reveal` and
/// `project_open_read_only` for the same path.** The gate was enforced on three
/// commands of four and defeated by the fourth.
///
/// ⚠ Wavelyne's own front end never passed one: `src/state/project.ts` calls this
/// with `{}`. The parameter was pure attack surface.
///
/// ⛔ **A path is trustworthy because the producer picked it in a native
/// dialog.** A page can hand a command any string; it cannot pick a file for
/// somebody. That is the only thing `remember_offer` may ever be called on.
///
/// ⛔ **`async` — IT6 and IT3**, as `project_save`.
#[tauri::command(async)]
fn project_save_as(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
) -> Result<Option<wavelyne_app::SeamState>, String> {
    let suggested = with_session(&project, |session| session.project().name().to_owned())?;
    let over = dialog_over(&project)?;
    let Some(chosen) = pick_save_as(
        &app,
        "Wavelyne project",
        &[wavelyne_project::file::EXTENSION],
        &format!("{suggested}.{}", wavelyne_project::file::EXTENSION),
    ) else {
        // ⚠ Cancelling a dialog is not an error.
        return Ok(None);
    };
    // ⛔ H1, review item 9: the project the producer chose a place FOR — a
    // replaced one is never written under the name picked for the other.
    still_over(over, dialog_over(&project)?, false)?;

    // ⛔⛔ **IT3 — every loaded plugin's state, BEFORE the save records its
    // baseline.** See `capture_plugin_states`.
    capture_plugin_states(&project, &plugins);
    with_session(&project, |session| {
        // ⚠ Only ever a picker result — see the note above.
        session.remember_offer(&chosen);
        session.save_as(&chosen, now_ms())
    })?
    .map_err(|error| error.to_string())?;
    persist_recent(&project);
    seam_state(&audio, &project).map(Some)
}

/// ⛔ **Whether a room is open** — TASK-106. See `Session::outbox`.
///
/// ⚠ **The page tells the session, rather than the session finding out.** The
/// room lives in the webview; nothing in Rust can see whether a data channel is
/// up, and a session that queued every operation on the chance somebody might
/// join would be a slow leak for every producer working alone.
#[tauri::command]
fn sync_sharing(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    sharing: bool,
) -> Result<(), String> {
    // ⛔ Phase M5: a lesson waits while a room is shared.
    if sharing {
        score::leave_lesson(&app, &audio, &project);
    }
    with_session(&project, |session| {
        session.set_sharing(sharing);
    })
}

/// ⛔ **Everything waiting to go out to the room** — TASK-106. ⚠ Drained.
#[tauri::command]
fn sync_outbox(project: tauri::State<'_, Project>) -> Result<Vec<String>, String> {
    with_session(&project, wavelyne_app::session::Session::drain_outbox)
}

/// ⛔⛔ **A PEER'S OPERATION** — TASK-106, the most untrusted input that ever
/// reaches the project model.
///
/// ▶ Bounded and parsed by `wavelyne_project::sync`, ordered by Lamport with the
/// author id as the tie-break, and applied only if nothing newer has written to
/// any of its targets. ⚠ **The peer's own author id is kept**, which is what
/// leaves it on *their* undo stack and out of this producer's `Ctrl+Z`.
///
/// Returns the new seam state when it was applied, and `None` when it was
/// superseded — which is ordinary traffic, not a failure.
#[tauri::command(async)]
fn sync_admit(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    raw: String,
    from: String,
) -> Result<wavelyne_app::Admitted, String> {
    // ⚠ **The library, so a sample a peer drags in mid-session is looked for the
    // moment it lands.** ⛔ `Session::admit` no longer does the search itself —
    // it hands back a `Relinkable` that is walked below with the lock given back.
    // See `Session::relinkable`.
    let library = audio
        .preview_roots
        .lock()
        .map(|roots| roots.searchable())
        .unwrap_or_default();
    let outcome = with_session(&project, |session| {
        session.set_library(library);
        // ⛔⛔ **THE CHANNEL IT ARRIVED ON** — TASK-112A. ▶ `operation.author` is
        // a field the sender chose; this is not. Every permission the validator
        // checks is keyed on the binding between the two.
        session.admit(&wavelyne_project::peer::PeerId::new(&from), &raw)
    })?;
    // ⛔⛔ **THE SEARCH HAPPENS HERE, OUTSIDE THE LOCK** — TASK-116A, and for the
    // same reason as `room_adopt_snapshot` above. ⚠ This path is the worse of the
    // two: a peer can send operations carrying an `AudioSource` as fast as the
    // channel allows, so the walk was not merely long but **repeatable on
    // demand**, under the mutex the audio thread takes every 20 ms.
    let outcome = match outcome {
        Ok(admission) => {
            finish_relink(&project, admission.relink)?;
            Ok(admission.operation)
        }
        Err(error) => Err(error),
    };
    match outcome {
        Ok(None) => Ok(wavelyne_app::Admitted::superseded()),
        Ok(Some(_)) => {
            // ⛔ CRT2 — a peer's edit can add, remove or bring back a plugin.
            sync_hosted_devices(&app, false);
            Ok(wavelyne_app::Admitted::applied(seam_state(
                &audio, &project,
            )?))
        }
        // ⛔⛔ **ONLY A `Sync` FAILURE IS THE PEER'S FAULT.**
        //
        // ⚠ **This used to stringify every error and hand it back as a strike**,
        // and three strikes disconnects. ▶ `ApplyError` is *this machine's own
        // model saying no* — and until TASK-106A a joiner holds a different
        // project, so **every** operation from them fails `NoSuchTarget` and the
        // peer was dropped on their third edit, silently, with the roster simply
        // losing a member. `SessionError`'s own doc drew the distinction and the
        // seam threw it away.
        // ⛔⛔ **AND THE STRIKE IS DERIVED FROM THE TYPE, NOT FROM THE VARIANT
        // NAMED HERE** — TASK-112/114's cleanup pass.
        //
        // ⚠ **This used to be `matches!(SessionError::Sync(_))`**, which was right
        // when every `SyncError` meant *malformed or forged*. ▶ TASK-112 and
        // TASK-114 then added five **permission** outcomes to that same enum —
        // and a peer whose countdown says the buzzer has not gone yet, or whose
        // grant was revoked a moment ago, started collecting strikes for
        // behaving exactly as designed. Three of them disconnects.
        //
        // ⛔ `is_hostile` is an exhaustive match with no `_` arm, so a sixth
        // refusal cannot land on the strike counter by default.
        Err(error) if error.is_hostile() => Ok(wavelyne_app::Admitted::refused(error.to_string())),
        Err(error) => Ok(wavelyne_app::Admitted::failed(error.to_string())),
    }
}

/// Undoes this author's last operation. ⛔ Never anybody else's.
#[tauri::command]
fn project_undo(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    // ⛔ **The refusal is reported, not swallowed.** `let _ =` handed back an
    // unchanged summary, so a producer pressing Undo on a project a newer Wavelyne
    // wrote got silence — the one failure mode the front end's error path exists
    // to prevent.
    with_session(&project, |session| {
        session.undo(now_ms()).map_err(|error| error.to_string())
    })??;
    // ⛔ CRT2 — an undone removal brings a plugin back; it has to sound.
    sync_hosted_devices(&app, false);
    seam_state(&audio, &project)
}

/// ⛔⛔ **UNDO TO HERE** — CRB10, § F-10's *"a normal undo, redoable"*.
///
/// ▶ Session Rewind's *Undo to here* ran ONE undo whichever moment the handle
/// was on. ⚠ This undoes this producer's operations newer than `lamport`, each
/// an ordinary undo on the redo stack; a peer's work in between stays — see
/// `Session::undo_to`.
#[tauri::command]
fn project_undo_to(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    lamport: u64,
) -> Result<wavelyne_app::SeamState, String> {
    with_session(&project, |session| {
        session
            .undo_to(lamport, now_ms())
            .map_err(|error| error.to_string())
    })??;
    // ⛔ CRT2 — as undo: an undone removal brings a plugin back.
    sync_hosted_devices(&app, false);
    seam_state(&audio, &project)
}

/// Redoes this author's last undo.
#[tauri::command]
fn project_redo(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    with_session(&project, |session| {
        session.redo(now_ms()).map_err(|error| error.to_string())
    })??;
    // ⛔ CRT2 — as undo: a redone add loads, a redone removal releases.
    sync_hosted_devices(&app, false);
    seam_state(&audio, &project)
}

/// Changes the recent list and writes it back.
///
/// ⛔ **One body, three commands.** They were three copies of the same five
/// lines differing only in which method was called — and each did the
/// `clone` / mutate / `set_recent(clone)` dance twice.
fn edit_recent(
    project: &tauri::State<'_, Project>,
    body: impl FnOnce(&mut wavelyne_project::io::RecentProjects),
    persist: bool,
) -> Result<wavelyne_project::io::RecentProjects, String> {
    let recent = with_session(project, |session| {
        let mut recent = session.recent().clone();
        body(&mut recent);
        session.set_recent(recent.clone());
        recent
    })?;
    if persist {
        session::write_recent(&recent);
    }
    Ok(recent)
}

/// The recent-projects list, with each row re-checked against the disk.
///
/// ⛔ **Re-checked on every read**, because a drive is unplugged between one
/// look at the menu and the next. A missing file greys out and keeps its row so
/// plugging the drive back in restores it.
///
/// ⚠ Not persisted: presence is a fact about the disk right now, not something
/// worth writing down.
#[tauri::command]
fn project_recent(
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_project::io::RecentProjects, String> {
    edit_recent(
        &project,
        wavelyne_project::io::RecentProjects::refresh_presence,
        false,
    )
}

/// Takes one row out of the recent list. ⚠ The list is the user's to edit.
#[tauri::command]
fn project_recent_remove(
    project: tauri::State<'_, Project>,
    path: String,
) -> Result<wavelyne_project::io::RecentProjects, String> {
    edit_recent(&project, |recent| recent.remove(&path), true)
}

/// Empties the recent list.
///
/// ⚠ **A record of what somebody has been working on, so it is theirs to
/// clear** — TASK-041A.
#[tauri::command]
fn project_recent_clear(
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_project::io::RecentProjects, String> {
    edit_recent(&project, wavelyne_project::io::RecentProjects::clear, true)
}

/// ⛔ **Shows a project in the operating system's file manager.**
///
/// TASK-041A: *"the action people reach for most after open"*, and it was not
/// specified anywhere until that task.
///
/// ⛔ **The path is checked against the recent list before it reaches the
/// platform**, so an arbitrary string from the front end cannot become an
/// argument to Explorer, Finder or `xdg-open`. The same shape as
/// `crash_open_folder` and `takes_open_folder`, which build their paths here
/// rather than accepting them.
#[tauri::command]
fn project_reveal(project: tauri::State<'_, Project>, path: String) -> Result<(), String> {
    let target = std::path::PathBuf::from(&path);
    if !with_session(&project, |session| session.knows(&target))? {
        return Err("that project is not one Wavelyne has open or has a record of".to_owned());
    }
    reveal_path(&target)
}

/// The recovery offer, if a previous session did not close cleanly.
///
/// ⛔ **Offered, never applied.** See `wavelyne_project::journal`.
#[tauri::command]
fn project_recovery_offer(
    project: tauri::State<'_, Project>,
) -> Result<Option<RecoveryOffer>, String> {
    with_session(&project, |session| session.recovery_offer())
}

/// Takes the recovery. ⚠ The `.wavelyne` on disk is untouched until a save.
///
/// ⛔ 425.2 (AR11): **the producer's project back from a lesson first.** The
/// recovery is the parked session's — its journal offered it — and the
/// lesson's scratch in the window has none: *Accept* did nothing, and said so
/// nowhere.
///
/// ⚠ `async` (TASK-674): as `project_open_read_only`.
#[tauri::command(async)]
fn project_recovery_accept(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    score::leave_lesson(&app, &audio, &project);
    with_session(&project, |session| {
        session.accept_recovery();
    })?;
    // ⛔ TASK-674: the recovered synths' library instruments, made before the rebuild.
    wavetable::prepare_opened(&project);
    // ⛔ CRT2 — the recovered session's plugins, from ITS state.
    sync_hosted_devices(&app, true);
    // ⛔ A recovery replays a whole session's operations, so the rack and the
    // arrangement both have to be rebuilt from what came back.
    seam_state(&audio, &project)
}

/// Throws the recovery away. ⛔ Discard means discard — ⛔ the producer's
/// project back from a lesson first, whose recovery it is (425.2, AR11).
#[tauri::command]
fn project_recovery_discard(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::SeamState, String> {
    score::leave_lesson(&app, &audio, &project);
    with_session(&project, |session| {
        session.discard_recovery();
    })?;
    seam_state(&audio, &project)
}

/// Saves the current arrangement as what `New Project` opens.
///
/// ⛔ Never clips and never audio — a template that carried somebody's vocal
/// take would put it in every new session.
#[tauri::command]
fn project_save_default(project: tauri::State<'_, Project>) -> Result<bool, String> {
    let template = with_session(&project, |session| session.as_default_template())?;
    Ok(session::write_template(&template))
}

/// ⛔ *Reset to the factory default* — forgets the producer's own.
#[tauri::command]
fn project_reset_default() -> bool {
    session::reset_template()
}

/// Flushes the journal because something finished.
///
/// ⚠ The front end names the boundary; the interval is Rust's business. See
/// `wavelyne_project::journal::FlushReason` for why only some of them sync.
#[tauri::command]
fn project_flush(
    project: tauri::State<'_, Project>,
    reason: wavelyne_project::journal::FlushReason,
) -> Result<(), String> {
    with_session(&project, |session| session.flush(reason))
}

/// Writes the recent list to disk after it has changed.
fn persist_recent(project: &tauri::State<'_, Project>) {
    if let Ok(recent) = with_session(project, |session| session.recent().clone()) {
        session::write_recent(&recent);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Plugins — TASK-070, TASK-070A, TASK-071, TASK-071A, TASK-073
// ─────────────────────────────────────────────────────────────────────────────

/// Everything the plugins panel draws.
#[tauri::command]
fn plugins_state(plugins: tauri::State<'_, Plugins>) -> wavelyne_app::plugins::PluginsState {
    plugins.scan.state()
}

/// ⛔ **Start a scan and answer at once** — FR-041, the UI never blocks.
///
/// ⚠ Answers the state as it is *now*, with `scanning` already set if the walk
/// started. The panel polls `plugins_state` from there.
#[tauri::command]
fn plugins_rescan(plugins: tauri::State<'_, Plugins>) -> wavelyne_app::plugins::PluginsState {
    // ⛔ **The cache is written when the walk ENDS, on the walk's own thread.**
    // Nothing wrote it before, so a producer who scanned four hundred plugins
    // and quit waited for all of it again next launch — with the cache key and
    // the restore path both in place and correct.
    //
    // ⚠ The paths are written here too and they cost nothing: they are a few
    // lines of JSON, `store::write_document` is atomic, and keeping the pair
    // together means there is one place that knows what "persist" means.
    //
    // ⛔⛔ **CRT6 — THE FOLDERS AS THEY ARE WHEN THE WALK ENDS.** They were
    // read here, when it STARTED, and written back at the end — so a folder
    // added, removed or switched off while a scan ran was quietly put back.
    // ⚠ And the index handed in is the SETTLED one (see `PluginScan::start`):
    // an unblock or a *Locate…* made during the walk survives it.
    let scan = Arc::clone(&plugins.scan);
    plugins
        .scan
        .start(wavelyne_host::scan::DEFAULT_SCAN_TIMEOUT, move |index| {
            if let Ok(text) = serde_json::to_string(&scan.paths()) {
                let _ =
                    wavelyne_app::store::write_document(wavelyne_app::plugins::PATHS_FILE, &text);
            }
            if let Ok(text) = serde_json::to_string(index) {
                let _ =
                    wavelyne_app::store::write_document(wavelyne_app::plugins::INDEX_FILE, &text);
            }
        });
    plugins.scan.state()
}

/// ⛔⛔ **GROUP THESE DEVICES TOGETHER** — TASK-102.
///
/// ▶ **Owner, 2026-09-04:** *"you need to be able to group them together, save
/// the groups, delete them, add an effect to a group, etc., collapse them by
/// their groups, etc., just like Ableton."*
///
/// ⚠ **The members end up contiguous**, moved in the same operation, because a
/// group scattered through a chain would switch off two devices with something
/// else between them that is still on. See `wavelyne_project::groups`.
#[tauri::command]
fn device_group(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    devices: Vec<String>,
    name: String,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let ids = devices
        .iter()
        .map(|text| parse_device(text))
        .collect::<Result<Vec<_>, _>>()?;
    commit_planned(&audio, &project, |session| {
        wavelyne_project::groups::group_devices(session.project(), track_id, &ids, &name)
            .map_err(|refusal| refusal.message().to_owned())
    })
}

/// ⛔ **Take a group apart**, leaving its devices where they are.
#[tauri::command]
fn device_ungroup(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    group: u32,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_project::groups::ungroup(session.project(), track_id, group)
            .map_err(|refusal| refusal.message().to_owned())
    })
}

/// ⛔⛔ **THE GROUP'S ONE DOT** — owner, 2026-09-04: *"when you group the
/// effects/plugins together that it's just one dot that fills and is hollow when
/// it is on and off for the entire group."*
///
/// ⚠ **It writes the GROUP's switch and never the members'**, so a producer who
/// switches a group off and on again gets back the one device inside it they had
/// bypassed on purpose.
#[tauri::command]
fn device_group_enabled(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    group: u32,
    enabled: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_project::groups::set_group_enabled(session.project(), track_id, group, enabled)
            .map_err(|refusal| refusal.message().to_owned())
    })
}

/// Fold a group, or unfold it — *"collapse them by their groups"*.
#[tauri::command]
fn device_group_collapsed(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    group: u32,
    collapsed: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_project::groups::set_group_collapsed(session.project(), track_id, group, collapsed)
            .map_err(|refusal| refusal.message().to_owned())
    })
}

/// Rename a group.
#[tauri::command]
fn device_group_rename(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    group: u32,
    name: String,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_project::groups::rename_group(session.project(), track_id, group, &name)
            .map_err(|refusal| refusal.message().to_owned())
    })
}

/// ⛔ **Put a device already on the track into a group** — *"add an effect to a
/// group"*. ⚠ It moves to the end of the group's run, because a group is
/// contiguous.
#[tauri::command]
fn device_group_add(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    group: u32,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_project::groups::add_to_group(session.project(), track_id, device_id, group)
            .map_err(|refusal| refusal.message().to_owned())
    })
}

/// ⛔ **Add one of the user's own folders, through the OPERATING SYSTEM's own
/// picker.**
///
/// ⚠ **And it costs no capability.** The roadmap expected this to be *"the
/// first permission this application grants"* — Tauri's `dialog` plugin has a
/// JavaScript bridge that needs `dialog:allow-open`. ⛔ Wavelyne does not use that
/// bridge: `DialogExt` **from inside a command** is the same native picker with
/// nothing new exposed to the webview, which is the shape TASK-041 already
/// settled for Open and Save As. The permission surface stays at nothing.
///
/// ⚠ Rooted at the machine's file system rather than at the application's
/// directory, which is what the plugin's own default does.
///
/// ⛔⛔ **PICKED NOW, ADDED BY SETTINGS' APPLY** (the owner, 2026-11-17: *"so it doesn't apply any
/// settings unless you actually mean to change them"*). The picker chooses a folder and this keeps
/// it, answering a token and the path to show; Settings stages the add and Apply hands the token to
/// [`plugins_add_picked`]; Cancel hands nothing, and the folder is never added. ⚠ A token, never a
/// path back from the page: only the operating system's picker can choose a folder to scan, as it
/// always could — a page that sent a path of its own could have any folder's plugins loaded.
// ⛔ `async` — IT6: it opens a native dialog, which must never be opened from the main thread.
#[tauri::command(async)]
fn plugins_pick_folder(app: tauri::AppHandle) -> Option<(usize, String)> {
    // ⚠ Cancelling is not a failure: nothing is chosen, and nothing is kept.
    let chosen = pick_folder(&app)?;
    let shown = chosen.display().to_string();
    Some((remember_pick(chosen), shown))
}

/// ⛔ The folder the picker chose under `token` (`plugins_pick_folder`), added: Settings' Apply.
#[tauri::command]
fn plugins_add_picked(
    plugins: tauri::State<'_, Plugins>,
    token: usize,
) -> Result<wavelyne_app::plugins::PluginsState, String> {
    let chosen =
        picked(token).ok_or_else(|| "that folder was not chosen in the picker".to_owned())?;
    plugins
        .scan
        .add_folder(&chosen)
        .map_err(|error| error.to_string())?;
    plugins.persist();
    Ok(plugins.scan.state())
}

/// The folders the picker chose this session, by token (their place). ⚠ Kept, never removed: a
/// token stays the folder it named, and a session picks a handful at most.
static PICKED_FOLDERS: std::sync::Mutex<Vec<std::path::PathBuf>> =
    std::sync::Mutex::new(Vec::new());

/// Keeps `chosen` and answers its token.
fn remember_pick(chosen: std::path::PathBuf) -> usize {
    let mut kept = PICKED_FOLDERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.push(chosen);
    kept.len() - 1
}

/// The folder kept under `token`, if the picker chose one under it.
fn picked(token: usize) -> Option<std::path::PathBuf> {
    PICKED_FOLDERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(token)
        .cloned()
}

/// Remove one of the user's own folders.
#[tauri::command]
fn plugins_remove_folder(
    plugins: tauri::State<'_, Plugins>,
    path: String,
) -> wavelyne_app::plugins::PluginsState {
    if plugins.scan.remove_folder(&path) {
        plugins.persist();
    }
    plugins.scan.state()
}

/// ⛔ Switch a **standard** folder on or off. It is never removed.
#[tauri::command]
fn plugins_set_folder_enabled(
    plugins: tauri::State<'_, Plugins>,
    path: String,
    enabled: bool,
) -> wavelyne_app::plugins::PluginsState {
    if plugins.scan.set_folder_enabled(&path, enabled) {
        plugins.persist();
    }
    plugins.scan.state()
}

/// ⛔ Let a blocked plugin be tried again — the *Try again* beside a blocked row.
#[tauri::command]
fn plugins_unblock(
    plugins: tauri::State<'_, Plugins>,
    path: String,
) -> wavelyne_app::plugins::PluginsState {
    if plugins.scan.unblock(&path) {
        plugins.persist();
    }
    plugins.scan.state()
}

/// The device rack for one track.
#[tauri::command]
fn device_rack(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
) -> Result<wavelyne_app::plugins::RackView, String> {
    let track = parse_track(&track)?;
    let rate = session_rate(&audio);
    // ⛔ **P5 — the SCAN, not `index()`.** `index()` prepends Wavelyne's own
    // roster, about seventeen hundred entries, to a clone of the scan on every
    // rack read — and the rack consults it only through `identity::resolve`,
    // which compares formats and never matches a `Stock` entry. Identical
    // answers, a fraction of the copy. ⚠ `resolvable()` is the scan plus the
    // three plugins Wavelyne's installer put down (TASK-361A, TASK-368B), so
    // one added from the browser on a fresh profile is never *Missing*.
    let index = plugins.scan.resolvable();
    let mut rack = with_session(&project, |session| {
        wavelyne_app::plugins::rack(session.project(), track, &index, rate)
    })?;
    // ⛔ TASK-361H: whether each RUNNING plugin has a side-chain input, which
    // only the plugin itself knows — its layout, as it loaded. ⚠ The map's
    // lock once for the whole rack; a card not running here stays `None`. ⛔
    // TASK-416: a stock device's answer (`Wavelyne Ducker`'s `Some(true)`) is
    // the roster's, already on its card — kept, never overwritten with `None`.
    if let Ok(voices) = audio.voices.lock() {
        for card in &mut rack.cards {
            if let Some(hosted) = voices.get(&card.id) {
                card.sidechain = Some(hosted.takes_key());
            }
        }
    }
    Ok(rack)
}

/// ⛔ **Put a scanned plugin into a track's chain.**
///
/// ⚠ The refusal is the *sentence* § 2.4a's rule produces, so the drop target
/// can say "an arpeggiator has to come before the instrument" rather than
/// shrugging (§ F-34).
#[tauri::command]
async fn device_add(
    app: tauri::AppHandle,
    track: String,
    uid: String,
    at: u32,
) -> Result<wavelyne_app::SeamState, String> {
    // ⛔⛔ **`async` WAS NOT ENOUGH, AND THE MEASUREMENT SAYS SO.**
    //
    // ▶ **Owner, 2026-09-10:** *"the rack appears to freeze the app while it's
    // loading the instrument onto the clip as the ui card — that's what's
    // freezing."*
    //
    // ⛔ **Measured against the shipped binary, `scripts/probe-freeze.mjs`:**
    // adding `factory.closedhat606` took **11,165 ms**, and while it ran EVERY
    // other command stalled with it —
    //
    // | `audio_status` | 3 ms idle | **9,457 ms** during the add |
    // | `rack_view`    | 3 ms idle | **9,459 ms** |
    // | `browser_home` | 5 ms idle | **9,502 ms** |
    //
    // ⚠ **The webview never stopped painting** — 2,669 frames, worst gap 12 ms,
    // not one frame over 100 ms. That is precisely why this reads as a freeze
    // rather than a crash: the window redraws, and nothing it asks for comes
    // back for nine seconds.
    //
    // ⛔ **`async fn` moves a command off the UI thread; it does not make
    // blocking work yield.** The body below is ten seconds of straight-line CPU
    // — `SynthEngine::prime` building all 32 voices — with no `.await` in it, so
    // it occupies the runtime that serves every other command until it is done.
    // An `async` function that never awaits is a synchronous function wearing a
    // hat.
    //
    // ⚠ **`spawn_blocking` is the whole fix**, and it is why the parameters
    // changed: `State<'_, T>` borrows from the invocation and cannot cross into
    // a `'static` closure, while an `AppHandle` is `Send + 'static` and hands
    // back the same state inside it.
    //
    // ⛔ **The in-flight guard in `state/plugins.ts` still matters.** This stops
    // one add from freezing the window; it does not make an add free, and
    // fifteen fast clicks are still fifteen process spawns.
    tauri::async_runtime::spawn_blocking(move || device_add_now(&app, &track, &uid, at, Vec::new()))
        .await
        .map_err(|_| "adding the device did not finish".to_owned())?
}

/// ⛔ **The scanned plugin a device of `uid` is built from** — the one lookup
/// every command that adds an instrument asks ([`device_add_now`], the Pattern
/// Rack's + key).
///
/// ⛔ **A factory PRESET is its instrument's device under its own id**
/// (TASK-361I) — and a saved sound can be one (TASK-382). The index lists the
/// 1,648 instruments, not every preset of them, so a preset is found by its
/// instrument and keeps its own id (`plugins::added_device`), which is what
/// plays its patch.
fn listed_plugin<'i>(
    index: &'i wavelyne_host::scan::PluginIndex,
    uid: &str,
) -> Result<&'i wavelyne_host::scan::ScannedPlugin, String> {
    let preset_of = wavelyne_dsp::secretarium::find(uid)
        .filter(|row| !row.is_signature())
        .and_then(|row| row.signature())
        .map(|row| row.id.clone());
    let listed = preset_of.as_deref().unwrap_or(uid);
    index
        .plugins
        .iter()
        .find(|plugin| plugin.descriptor.identity.uid == listed)
        .ok_or_else(|| format!("no scanned plugin has the id {uid}"))
}

/// The body of [`device_add`], run on a blocking thread rather than on the one
/// that answers commands. See that function for the measurement.
///
/// ⛔ `settings` are a stock device's controls to start from — empty for its
/// defaults, a saved sound's for `sound_add` (TASK-382) — set on the device
/// before the one commit, so a sound arrives as one undo step.
fn device_add_now(
    app: &tauri::AppHandle,
    track: &str,
    uid: &str,
    at: u32,
    settings: Vec<f64>,
) -> Result<wavelyne_app::SeamState, String> {
    use tauri::Manager;
    let audio = app.state::<Audio>();
    let project = app.state::<Project>();
    let plugins = app.state::<Plugins>();
    // ⛔⛔ **`async`, SO THE WINDOW DOES NOT FREEZE WHILE THIS RUNS.**
    //
    // ▶ Owner: *"when you add the instrument to the generator or drag it over,
    // it should not take forever for it to load either or crash the app"*.
    //
    // ⛔ **Measured, in release**: constructing one Secretarium instrument costs
    // a **mean of 1,390 ms**, worst 3,785 ms (`Toy Piano`). A synchronous
    // `#[tauri::command]` runs on the **UI thread**, so every add froze the
    // whole application for over a second — and a producer who clicked twice
    // got two of them back to back. The same shape that made ▶ freeze it for
    // nine seconds.
    //
    // ⚠ **The cost itself is `SynthEngine::prime`**, which builds all 32 voices
    // of the pool so the audio thread never allocates. That is the right
    // trade — but `note_on` can only ever claim `patch.voices`, which defaults
    // to **16**, so half of it is unreachable work. Halving it means changing
    // MIDI Master's shared `synth` (pinned at `shared-v25`) upstream, never a
    // copy here, so it is recorded rather than done here.
    //
    // ⚠ Paired with the in-flight guard in `state/plugins.ts`, which drops the
    // extra clicks rather than queueing a minute of them.
    // ⛔⛔ **EVERY STAGE OF THE ADD IS TIMED, AND THE TIMING SHIPS.**
    //
    // ▶ **Owner, 2026-09-10:** *"put debugging in the 'Add' Instrument to see
    // what's holding and stalling the app and where it is stalling at exactly."*
    //
    // ⛔ **Because reasoning about this was wrong twice.** The comment above
    // says the cost is `SynthEngine::prime` and that `async` keeps it off the UI
    // thread; measurement said the add takes **11,165 ms** and that every other
    // command stalls with it, and moving the body to `spawn_blocking` changed
    // **nothing**. A stage that is merely believed to be the slow one is how an
    // afternoon goes into the wrong function.
    //
    // ⚠ **`eprintln!`, not a `log` crate.** These lines have to survive into a
    // *release bundle* a producer is running, with no subscriber configured and
    // no feature flag to remember — `scripts/probe-add.mjs` reads them straight
    // off the process's stderr. ⛔ One line per stage, prefixed, so the probe can
    // find them without parsing anything else the process prints.
    let began = std::time::Instant::now();
    let mut mark = began;
    let mut stage = |name: &str| {
        let now = std::time::Instant::now();
        eprintln!(
            "[add] {name} {} ms (total {} ms)",
            now.duration_since(mark).as_millis(),
            now.duration_since(began).as_millis()
        );
        mark = now;
    };

    let track_id = parse_track(track)?;
    stage("parse_track");

    let index = plugins.scan.index();
    stage("scan.index");

    let found = listed_plugin(&index, uid)?;
    // ⚠ Split from the line below, because "device_from" measured at 1,549 ms
    // and the two halves do very different things — a linear search over an
    // index, and building one descriptor. Attributing that to the wrong half is
    // how the last two hypotheses went wrong.
    stage("find in index");
    let mut device = wavelyne_app::plugins::added_device(&found.descriptor, uid);
    if !settings.is_empty() {
        device.params = settings;
    }
    let added = device.id;
    stage("device_from");

    let gesture = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_project::chain::add_device(found, device, at as usize)
            .map_err(|refusal| refusal.to_string())
    })??;
    stage("with_session/add_device");

    // ⛔⛔ **COMMIT ONLY — THE REPROJECTION HAPPENS ONCE, AT THE END.**
    //
    // ⛔ **This function used to reproject twice**, and the measurement is what
    // found it: `commit_and_reproject` took **3,441 ms** and the `seam_state`
    // after it took **4,753 ms** — 8.2 of the add's 9.7 seconds, building the
    // same render plan two times over.
    //
    // ⛔ **`commit` exists for exactly this: a caller with work to do between
    // the commit and the projection.** ⚠ The hazard was known, written down,
    // and given a purpose-built function; this call site simply did not use
    // it. `load_device` below commits without reprojecting too, for the same
    // reason — the one projection is `seam_state`, at the end.
    //
    // ⚠ **And the order is better, not merely cheaper.** `load_device` runs
    // between the commit and the projection now, so the device's latency is in
    // the plan the audio thread is handed rather than arriving in a second plan
    // a moment later. ⛔ `load_device` reads the *project*, which `commit` has
    // already updated, so it does not need a projection to have happened first.
    commit(&project, gesture)?;
    stage("commit");

    // ⛔ **Loaded before the projection, so its latency is compensated from the
    // first block it is in the graph for.** ⚠ A failure is not fatal here: the
    // device is already in the project and its card will show why it would not
    // load. Refusing the *add* because the plugin would not start would lose the
    // producer's gesture over something the card is designed to explain.
    let _ = load_device(&audio, &project, &plugins, track_id, added, None);
    stage("load_device");

    let answer = seam_state(&audio, &project);
    stage("seam_state");
    answer
}

/// ⛔ **Take a device out — one undo step, and it comes back with its state.**
///
/// ⛔ **`async` — IT3**: "its state" is the one the plugin holds NOW, pulled
/// from it before it goes — a round trip, which never happens on the main
/// thread. The state the removal recorded used to be whatever the last save
/// had written, so Undo brought back an older sound.
#[tauri::command(async)]
fn device_remove(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    device: String,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    capture_states_of(&project, &plugins, vec![(track_id, device_id)]);
    let state = commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_project::chain::remove_device(found, device_id)
            .ok_or_else(|| "that device is not on this track".to_owned())
    })?;
    // ⛔ **The sandbox goes AFTER the removal is committed.** A removed device
    // whose process kept running is a plugin window still on the screen and a
    // core still busy — but killing it *first* meant a removal the project
    // refused (a stale `DeviceId` from a rack that had not caught up) still
    // took the plugin down, and the producer's next note went through nothing.
    release_sandbox(&plugins, device_id);
    Ok(state)
}

/// Move a device to another place in the chain.
#[tauri::command]
fn device_move(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    to: u32,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_project::chain::move_device(found, device_id, to as usize)
            .map_err(|refusal| refusal.to_string())
    })
}

/// ⛔ Bypass a device. It stays loaded and its delay stays compensated.
#[tauri::command]
fn device_set_enabled(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    enabled: bool,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_project::chain::set_enabled(found, device_id, enabled)
            .ok_or_else(|| "that device is not on this track".to_owned())
    })
}

/// ⛔ **One of Wavelyne's own devices, as its panel needs it** — Phase 7.
///
/// ⚠ `None` for a hosted plugin, which opens its own window through
/// `device_open_editor`, and for a stock device this build does not have — the
/// rack already draws that as a named placeholder, which says more than an
/// empty panel would.
#[tauri::command]
fn device_panel(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::panel::DevicePanelView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let rate = session_rate(&audio);
    // ⛔ SP4 — **the device is cloned out and the panel built OUTSIDE the
    // session lock.** Drawing a panel can build a device; holding the lock
    // across that starves the playback worker and every other command.
    let held = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        Ok::<_, String>(
            found
                .chain
                .devices
                .iter()
                .find(|device| device.id == device_id)
                .cloned(),
        )
    })??;
    Ok(held.and_then(|found| wavelyne_app::panel::device_panel(&found, rate)))
}

/// ⛔⛔ **THE ARMED TRACK'S INSTRUMENT, FOR THE MACRO ROW** — owner
/// instruction, 2026-08-29.
///
/// ▶ **A command of its own rather than store gymnastics.** The row above the
/// virtual keyboard is about **the instrument a producer is playing**, and the
/// rack shows one open panel for whichever device was clicked. Deriving "the
/// armed instrument" from the rack would mean the row went blank whenever
/// somebody opened a different device's panel, which is not what the row is
/// about.
///
/// ⚠ **It answers the whole panel, not four controls.** `MacroRow` picks the
/// macros out by id, so "which of these is a macro" is decided in one place —
/// and this command stays useful if the row ever grows.
///
/// ⚠ `None` when nothing is armed, when the armed track has no instrument, or
/// when the instrument is a hosted plugin (which has no panel of ours). All
/// three are ordinary states and the row simply draws nothing.
#[tauri::command]
fn armed_instrument_panel(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    // ⛔⛔ **WHICH TRACK IS SELECTED, OR NOTHING** — fix #17, owner report
    // 2026-09-06: *"neither do the pitch modulation keys when i load one."*
    //
    // ⛔ **They were right, and "armed" was the wrong question.** This answered
    // `None` unless a track was **record-armed**, so a producer who had just put
    // an instrument on a track and wanted to play it saw no knobs — arming is
    // *"record onto this"*, and they were not recording. The row is about **the
    // instrument a producer is playing**, and the honest answer to that is the
    // armed track if there is one and the selected track otherwise.
    //
    // ⚠ **A parameter rather than something the backend looks up**, exactly as
    // `browser_place`'s `lane` is: a selection is not a property of the project
    // — `state/across.ts` says so and the `.wavelyne` file does not carry one — so
    // the page owns it and the page sends it.
    selected: Option<String>,
) -> Result<Option<wavelyne_app::panel::ArmedPanel>, String> {
    let rate = session_rate(&audio);
    // ⚠ Parsed before the session lock, and a malformed id is simply "nothing
    // selected" rather than an error: the page sends whatever it has, and a
    // stale id is an ordinary state while a track is being removed.
    let chosen = selected.as_deref().and_then(|id| parse_track(id).ok());
    // ⛔ SP4 — what the row needs is read under the lock; the panel is built
    // outside it, because building one can build a device.
    let held = with_session(&project, |session| {
        // ⛔ **Armed first, selected second.** A producer who has armed a track
        // is committed to it; one who has merely selected another is browsing.
        let track_id = wavelyne_app::mixer::armed_track(session.project()).or(chosen)?;
        let found = session.project().track(track_id)?;
        // ⛔ **The INSTRUMENT of the chain**, which § 2.4a guarantees is at most
        // one: a chain reads `Note* Instrument? Audio*`.
        let device = found
            .chain
            .devices
            .iter()
            .find(|device| device.domain == wavelyne_project::track::Domain::Instrument)?;
        Some((found.id, found.gain_db, found.pan, device.clone()))
    })?;
    // ⚠ **Assembled by `wavelyne-app`, not here.** Whether an instrument can be
    // pitch-modulated is a question for the roster, and this binary does not
    // depend on `wavelyne-dsp` — see `ArmedPanel::of`.
    Ok(held.and_then(|(track, gain_db, pan, device)| {
        wavelyne_app::panel::ArmedPanel::of(track, gain_db, pan, &device, rate)
    }))
}

/// ⛔ **Move one of a stock device's controls** — Phase 7.
///
/// ⛔ **One operation, so one undo step**, like every other gesture in the
/// rack. ⚠ The value is NOT clamped here: `ParamSpec::clamp` does it once, at
/// the edge, inside the device — and `panel::device_panel` clamps what it draws
/// from the same function, so the readout reflects the clamp rather than
/// disagreeing with it.
/// ⚠ **`async`, so a knob drag does not run on the UI thread.** ▶ Owner report,
/// 2026-09-06: *"playing with the knobs for an instrument did nothing and it
/// froze my app."* The operation it writes got small and coalescing at the same
/// time — see `Target::DeviceParam` — but a synchronous command still blocks the
/// window for the length of a reproject, once per pointermove.
#[tauri::command(async)]
fn device_set_param(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    index: usize,
    value: f64,
) -> Result<wavelyne_app::ParamChanged, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    // ⛔⛔ **THE PANEL COMES BACK WITH IT, SO A KNOB IS ONE ROUND TRIP.**
    //
    // ▶ Owner report, 2026-09-06: the knobs *"did nothing and it froze my
    // app."* The page used to call this and then `device_panel` — **two
    // commands per pointermove**, the second of which rebuilds every control of
    // the panel from the model.
    //
    // ⚠ **The panel is still Rust's answer, not the page's guess**, which is the
    // property the second call existed for: the value is clamped by `ParamSpec`
    // and the readout formatted by it, so a page that patched its own state
    // locally would be the second answer gate 8 exists to prevent. Returning it
    // from here keeps one authority and halves the traffic.
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        // ⛔ CRAPP5 — through `panel::set_param`, which completes a device whose
        // params were never written instead of padding them with zeros (a
        // factory instrument's Engine 0 is Wavetable). ⚠ The low-end pair's
        // shared crossover is carried to the linked device by `commit`
        // (`pair::follow`), as every gesture's is.
        wavelyne_app::panel::set_param(found, device_id, index, value)
            .ok_or_else(|| "that device does not have that control".to_owned())
    })
}

/// ⛔ **One device on a track, as the project holds it now** — `None` when
/// the track or the device has gone.
///
/// ⛔ SP4 — **cloned out, so whatever is made of it is made outside the
/// lock.** A panel built from it builds a device, and that once ran per
/// pointermove with the session lock held.
fn device_now(
    project: &Project,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Result<Option<wavelyne_project::track::Device>, String> {
    with_session(project, |session| {
        session
            .project()
            .track(track)
            .and_then(|found| found.chain.devices.iter().find(|each| each.id == device))
            .cloned()
    })
}

/// ⛔ **A device's panel as an edit left it** — what `device_set_param`,
/// `device_draw_envelope` and `drum_pads_set` answer with, so a gesture is one
/// round trip and the panel is still Rust's answer (see `device_set_param`).
fn panel_now(
    audio: &Audio,
    project: &Project,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Result<Option<wavelyne_app::panel::DevicePanelView>, String> {
    let rate = session_rate(audio);
    Ok(device_now(project, track, device)?
        .and_then(|found| wavelyne_app::panel::device_panel(&found, rate)))
}

/// ⛔ **A device's edit, planned and committed ([`commit_planned`]), and its
/// panel back with it** — one round trip, as a knob's (see `device_set_param`).
fn commit_with_panel<E>(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
    plan: impl FnOnce(
        &mut Session,
    ) -> Result<(wavelyne_project::OpKind, Vec<wavelyne_project::Edit>), E>,
) -> Result<wavelyne_app::ParamChanged, String>
where
    String: From<E>,
{
    let seam = commit_planned(audio, project, plan)?;
    let panel = panel_now(audio, project, track, device)?;
    Ok(wavelyne_app::ParamChanged { seam, panel })
}

/// ⛔⛔ **A WRITE BUILT ON A DEVICE'S BLOCK, ASKED AND COMMITTED UNDER ONE HOLD
/// OF THE SESSION** — F4-1's compare-and-set. `plan` answers `None` when the
/// device holds another block than the one the write was built on (the quiet
/// *moved*: nothing written, never a banner), else the one undo step. ⚠ Not
/// `commit_planned`'s two holds: an undo landing between the check and the
/// commit would be the very write the check refuses. Answers the panel as the
/// write left it, or `None` for *moved*.
fn commit_over(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
    plan: impl FnOnce(
        &wavelyne_project::track::Track,
    )
        -> Result<Option<(wavelyne_project::OpKind, Vec<wavelyne_project::Edit>)>, String>,
) -> Result<Option<wavelyne_app::ParamChanged>, String> {
    let landed = with_session(project, |session| -> Result<bool, String> {
        let found = track_in(session.project(), track)?;
        let Some(gesture) = plan(found)? else {
            return Ok(false);
        };
        session
            .commit(gesture, now_ms())
            .map_err(|error| error.to_string())?;
        Ok(true)
    })??;
    if !landed {
        return Ok(None);
    }
    let seam = seam_state(audio, project)?;
    let panel = panel_now(audio, project, track, device)?;
    Ok(Some(wavelyne_app::ParamChanged { seam, panel }))
}

/// ⛔⛔ **Draw one of an instrument's envelope shapes by hand** — TASK-378.
///
/// ⛔ **One gesture, so one undo step**: the device's drawn block and the
/// side's `Shape` control turned to *Drawn*, together
/// (`panel::draw_envelope`), synced in a room like any other edit. The editor
/// sends this at the END of a gesture, never per pointermove. `shape: null`
/// takes the drawing away. ⚠ The panel comes back with it, as a knob's does.
#[tauri::command(async)]
fn device_draw_envelope(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    envelope: usize,
    side: usize,
    shape: Option<wavelyne_app::panel::ShapeView>,
) -> Result<wavelyne_app::ParamChanged, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::panel::draw_envelope(found, device_id, envelope, side, shape.as_ref())
    })
}

/// ⛔ **The drum machine's pads, as it plays them** — TASK-380. `None` for a
/// device that is not a drum machine.
#[tauri::command(async)]
fn drum_pads_get(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_dsp::devices::drums::PadsJson>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::drumpads::pads_of))
}

/// ⛔⛔ **The drum machine's pads, replaced whole — one undo step** (TASK-380,
/// through TASK-378's `Target::DeviceState`), synced in a room like any other
/// edit. ⚠ Refused in words when the machine could not play them.
///
/// ⛔⛔ **ONLY OVER THE BLOCK IT WAS BUILT ON** — F4-1, the M3 review's fourth
/// round (2026-10-31). ▶ A knob coming to rest between an undo and the face's
/// read of it wrote its change on the block from before the undo, and the
/// undone edit came straight back (a peer's edit was written over the same
/// way). ⚠ `based_on` is the block the face put its change on; when the machine
/// holds another the answer is `PadsMoved` — quiet, never a banner — and the
/// face reads the block again and puts its change on that one
/// (`drumpads::set_pads_over`).
///
/// ⛔ **Asked and committed under ONE hold of the session** ([`commit_over`]),
/// not `commit_planned`'s two: an undo landing between the check and the commit
/// would be the very write the check refuses.
#[tauri::command(async)]
fn drum_pads_set(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    based_on: wavelyne_dsp::devices::drums::PadsJson,
    pads: wavelyne_dsp::devices::drums::PadsJson,
) -> Result<wavelyne_app::drumpads::PadsAnswer, String> {
    use wavelyne_app::drumpads::{PadsAnswer, PadsMoved, PadsPlan};
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let written = commit_over(&audio, &project, track_id, device_id, |found| {
        Ok(
            match wavelyne_app::drumpads::set_pads_over(found, device_id, &based_on, &pads)? {
                PadsPlan::Edit(gesture) => Some(gesture),
                PadsPlan::Moved => None,
            },
        )
    })?;
    Ok(match written {
        Some(changed) => PadsAnswer::Written(Box::new(changed)),
        None => PadsAnswer::Moved(PadsMoved::NOW),
    })
}

/// ⛔ **What one of the drum machine's kits has** — the one-shots panel's kit
/// side (TASK-380). Read from the recipes; nothing is rendered.
#[tauri::command]
fn drum_kit_sounds(kit: String) -> Vec<wavelyne_app::drumpads::KitSound> {
    wavelyne_app::drumpads::kit_sounds(&kit)
}

/// ⛔ **A sampler's slots as the project holds them now** — what every
/// TASK-380D command answers with, so the face redraws from Rust's answer.
fn slots_now(
    project: &Project,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Result<Vec<wavelyne_app::samples::DeviceSampleSlot>, String> {
    with_session(project, |session| {
        wavelyne_app::samples::slots_view(session.project(), track, device)
    })?
}

/// ⛔⛔ **A SAMPLER'S SLOTS AND THE FILES ON THEM** — TASK-380D, what Wavelyne Sampler's,
/// Wavelyne Multisampler's, Wavelyne Drum Sampler's and Wavelyne Granular Player's faces and the drum machine's pads show.
#[tauri::command(async)]
fn device_samples(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Vec<wavelyne_app::samples::DeviceSampleSlot>, String> {
    slots_now(&project, parse_track(&track)?, parse_device(&device)?)
}

/// ⛔⛔ **ADD SAMPLES… — FILES ONTO A SAMPLER, FROM THE SYSTEM'S OWN DIALOG**
/// (TASK-380D). ⛔ **It takes no path**: the producer picks the files in a
/// native dialog, which a page can neither open nor choose for somebody. They
/// go on the slots in order from `slot`, scanned and decoded here, off the
/// session lock and the audio thread, and land as one undo step. ⚠ Cancelling
/// answers the slots as they were.
///
/// ⛔ **The device and the slot are asked about BEFORE the dialog, and only
/// the files that fit are read** (R4-5, M3's closeout). ▶ Every picked file
/// was scanned and decoded — two minutes of audio each — before the ones past
/// the device's last slot were dropped without a word, and a device or slot
/// that was not there was found only after the producer had picked. The ones
/// left off are said, in the answer's `note`.
#[tauri::command(async)]
fn device_samples_pick(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
) -> Result<wavelyne_app::samples::SamplesAdded, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let room = with_session(&project, |session| {
        wavelyne_app::samples::room(session.project(), track_id, device_id, slot as usize)
    })??;
    let chosen = pick_files(&app, "Audio", &["wav", "wave"]);
    let left_off = chosen.len().saturating_sub(room);
    if !chosen.is_empty() {
        let files = chosen
            .iter()
            .take(room)
            .map(|file| wavelyne_app::samples::prepare(file))
            .collect::<Result<Vec<_>, _>>()?;
        assign_files(&audio, &project, track_id, device_id, slot as usize, files)?;
    }
    Ok(wavelyne_app::samples::SamplesAdded {
        slots: slots_now(&project, track_id, device_id)?,
        note: wavelyne_app::samples::left_off(left_off),
    })
}

/// ⛔⛔ **FILES ONTO A SAMPLER'S SLOTS, ONE UNDO STEP — AND THEIR AUDIO KEPT
/// ONLY ONCE IT HAS LANDED** (S4-3, M3's closeout). ▶ The plan put each file in
/// the app's cache before the commit, so a refused commit left it there with
/// nothing naming it. ⚠ Kept under the same lock as the commit, so no plan made
/// between the two finds the slot cold and decodes the file a second time.
fn assign_files(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
    slot: usize,
    files: Vec<wavelyne_app::samples::Prepared>,
) -> Result<(), String> {
    let kept: Vec<_> = files
        .iter()
        .map(wavelyne_app::samples::Prepared::kept)
        .collect();
    with_session(project, |session| {
        let gesture =
            wavelyne_app::samples::assign_gesture(session.project(), track, device, slot, files)?;
        session
            .commit(gesture, now_ms())
            .map_err(|error| error.to_string())?;
        for (id, sample) in kept {
            wavelyne_app::samples::remember(id, sample);
        }
        Ok::<(), String>(())
    })??;
    seam_state(audio, project)?;
    Ok(())
}

/// ⛔⛔ **A DRUM PACK'S ONE-SHOT ONTO A PAD** — TASK-380D, the one-shots
/// panel's ⤓ on a pack's file.
///
/// ⛔⛔ **THE PAGE HANDED US THIS PATH, SO IT IS NOT TRUSTED** — `SECURITY.md`:
/// it is read only if it lies in a folder the producer chose in a native
/// dialog, or the packs the browser lists (`preview::Roots::knows`, which
/// canonicalises first — `..` and a symlink out of the tree are refused), the
/// same record `preview_file` keeps. Listed in
/// `tests/no_command_opens_a_path_from_the_page.rs`.
#[tauri::command(async)]
fn device_sample_load(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
    path: String,
) -> Result<Vec<wavelyne_app::samples::DeviceSampleSlot>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let Some(known) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return Err("that file is not in a folder Wavelyne was given".to_owned());
    };
    let file = wavelyne_app::samples::prepare(&known)?;
    assign_files(
        &audio,
        &project,
        track_id,
        device_id,
        slot as usize,
        vec![file],
    )?;
    slots_now(&project, track_id, device_id)
}

/// ⛔ **A sampler's slot emptied** — TASK-380D, one undo step.
#[tauri::command(async)]
fn device_sample_clear(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
) -> Result<Vec<wavelyne_app::samples::DeviceSampleSlot>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_app::samples::clear_gesture(session.project(), track_id, device_id, slot as usize)
    })?;
    slots_now(&project, track_id, device_id)
}

/// ⛔ **One kit sound, heard alone** through the browser's preview voice
/// (TASK-380). ⚠ `async`: the first sound of a kit renders the kit — on a
/// blocking worker, never a runtime thread.
///
/// ⛔⛔ **A KIT ALREADY RENDERED WAITS FOR NOTHING** (F2-3, M3's closeout
/// round two). ▶ Every kit sound took the auditions' renderer turn, cached
/// kit or not, so a click waited behind whatever held it — a stale hover's
/// `Wavelyne Modelled Synth` build, ~1.6 s — and tied up a runtime thread while it did. ⚠ The
/// turn is for rendering a kit; a kit an audition has seen is a copy
/// (`Auditions::ready`), still checked against a newer audition first.
#[tauri::command]
async fn drum_sound_audition(
    app: tauri::AppHandle,
    kit: String,
    sound: String,
) -> Result<Sounded, ()> {
    // ⛔ See `AUDITIONS`: a sound pressed after a row's render wins over it —
    // and the kit's render, in its turn, is skipped once something newer is
    // asked for (R4-3).
    let ticket = AUDITIONS.claim();
    let made = if wavelyne_app::drumpads::kit_ready(&kit) {
        AUDITIONS.ready(ticket, || wavelyne_app::drumpads::audition(&kit, &sound))
    } else {
        tauri::async_runtime::spawn_blocking(move || {
            AUDITIONS.render(ticket, || wavelyne_app::drumpads::audition(&kit, &sound))
        })
        .await
        .map_err(|_| ())?
    };
    let audio = app.state::<Audio>();
    Ok(Sounded::of(made, |(samples, rate)| {
        land_preview(&audio, ticket, samples, f64::from(rate))
    }))
}

/// ⛔ **Save a whole rack as a chain preset** — TASK-084A.
///
/// ⛔ **It takes no path**, for exactly the reason `project_save_as` does not:
/// a page can hand a command any string, and `io::save` creates missing parents
/// and renames over the target. A path is trustworthy because the producer
/// picked it in a native dialog and for no other reason.
///
/// ⚠ Cancelling the dialog answers `false` rather than an error. A producer who
/// changed their mind has not made a mistake.
///
/// ⛔ **`async` — IT6**: a native dialog is never opened from the main thread.
#[tauri::command(async)]
fn chain_preset_save(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    name: String,
) -> Result<bool, String> {
    let track_id = parse_track(&track)?;
    // ⛔ H1, review item 9: the dialog first, and the project checked after it.
    let over = dialog_over(&project)?;
    let Some(chosen) = pick_save_as(
        &app,
        "Wavelyne chain preset",
        &[wavelyne_project::chain_preset::EXTENSION],
        &format!("{name}.{}", wavelyne_project::chain_preset::EXTENSION),
    ) else {
        return Ok(false);
    };
    still_over(over, dialog_over(&project)?, false)?;
    // ⛔⛔ **IT3 — A PRESET CARRIES WHAT THE PLUGINS HOLD NOW**, not what they
    // held at the last save: a preset is a recall of a sound, and the sound is
    // what the producer has been tweaking in the plugins' own windows.
    //
    // ⛔⛔ H1, review item 8: **THIS TRACK'S plugins, into THE PRESET's copy of
    // the chain, and nowhere else.** It asked EVERY plugin in the project and
    // committed the answers — before the dialog, so a cancelled Save Preset
    // still dirtied the project and cost a round trip per plugin on every track.
    let captured: Vec<(wavelyne_project::id::DeviceId, hosting::Captured)> =
        pull_states_of(&plugins, hosted_on(&project, track_id))
            .into_iter()
            .map(|(_, device, kind, state)| (device, (kind, state)))
            .collect();
    let bytes = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        let chain = hosting::chain_with_states(&found.chain, &captured);
        // ⛔ **A sample slot travels as a PATH.** An `AudioSourceId` names a
        // source inside THIS project and would name nothing on the machine
        // that opened the preset, so a drum rack would have arrived with
        // sixteen empty pads and no explanation. ⚠ An embedded source has no
        // path and writes an empty slot, which is honest: a preset cannot
        // carry audio that lives inside a project file nobody else has.
        let resolve = |id: wavelyne_project::id::AudioSourceId| -> Option<String> {
            session.project().audio_source(id)?.path.clone()
        };
        Ok::<Vec<u8>, String>(wavelyne_project::chain_preset::save(
            &name, &chain, &resolve,
        ))
    })??;
    // ⛔ **Not `fs::write`.** `io::write_atomic` is the same beside-the-target,
    // `O_EXCL`, `sync_all`, rename a project save uses — so a symbolic link
    // planted where the preset would go is refused rather than written through,
    // and a preset half-written by a power cut is not left at the path looking
    // like one that worked. ⚠ `SECURITY.md` states that property of Wavelyne'''s
    // writes; a second writer without it would make the statement false.
    wavelyne_project::io::write_atomic(&bytes, &chosen).map_err(|error| error.to_string())?;
    Ok(true)
}

/// ⛔ **Recall a chain preset onto a track** — TASK-084A.
///
/// ▶ **One gesture, so one undo step**, and the preset's own warnings come back
/// with it: a plugin at a different version than the preset was saved against
/// has its state restored and **says so**, because a vendor is free to change
/// what a state means between releases.
///
/// ⚠ A preset naming a plugin this machine does not have still loads — the rack
/// draws it as the missing-device placeholder and offers *Locate…*, which is
/// what makes a shared preset worth sharing.
///
/// ⛔ **`async` — IT6**: a native dialog is never opened from the main thread.
#[tauri::command(async)]
fn chain_preset_load(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
) -> Result<Option<wavelyne_app::plugins::PresetRecall>, String> {
    let track_id = parse_track(&track)?;
    let over = dialog_over(&project)?;
    // ⚠ Its own extension, so a producer's file manager can tell a rack from a
    // project and so the picker does not offer them a `.wavelyne` to load as a
    // chain.
    // ⚠ The old `.oscillaterack` too: a rack saved before 2026-12-05 still opens.
    let Some(chosen) = pick_file(
        &app,
        "Wavelyne chain preset",
        &wavelyne_project::chain_preset::OPENS,
    ) else {
        // ⚠ Cancelling a dialog is not an error.
        return Ok(None);
    };
    // ⛔ H1, review item 9: a track of the project it was chosen FOR.
    still_over(over, dialog_over(&project)?, false)?;
    // ⛔⛔ **BOUNDED BY THE FILE'S METADATA, BEFORE THE READ.** ▶ Found by the
    // TASK-141 parser audit. This was a bare `fs::read`, so a four-gigabyte
    // `.wavelynerack` was entirely resident before `Directory::parse` consulted
    // `MAX_FILE_BYTES` — which is, word for word, the defect `io::read_bounded`'s
    // own header records having fixed for projects. ⚠ A chain preset is a file
    // somebody else wrote; `chain_preset.rs` says so in its first paragraph.
    let bytes = wavelyne_project::io::read_bounded(&chosen)
        .map_err(|error| format!("that preset could not be read: {error}"))?;

    // ⛔ **What this machine actually has**, by uid — so a version difference can
    // be reported rather than guessed at.
    let index = plugins.scan.index();
    let installed = |uid: &str| -> Option<String> {
        index
            .plugins
            .iter()
            .find(|plugin| plugin.descriptor.identity.uid == uid)
            .map(|plugin| plugin.descriptor.identity.version.clone())
    };
    let loaded = wavelyne_project::chain_preset::load(&bytes, &installed)
        .map_err(|error| error.to_string())?;
    let warnings = loaded.warnings.clone();
    let name = loaded.name.clone();

    // ⛔ IT3 — the chain being replaced keeps the sound its plugins have NOW,
    // so the Undo that brings it back brings that back too.
    capture_states_of(&project, &plugins, hosted_on(&project, track_id));
    let state = commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_project::chain::replace_chain(found, loaded.chain)
            .map_err(|refusal| refusal.to_string())
    })?;
    // ⛔ CRT2 — the chain it replaced lets its plugins go, and the preset's
    // load with the states the preset carries.
    sync_hosted_devices(&app, false);
    Ok(Some(wavelyne_app::plugins::PresetRecall {
        name,
        warnings,
        state,
    }))
}

/// ⛔ **The factory chains the browser's *Chains* place lists** — TASK-374A.
#[tauri::command]
fn browser_chains() -> Vec<wavelyne_app::chains::ChainRow> {
    wavelyne_app::chains::rows()
}

/// ⛔⛔ **LOAD A FACTORY CHAIN ONTO A TRACK** — TASK-374A: the rock guitars as
/// a ready chain, through the door a recalled preset takes
/// (`chain::replace_chain`), so it is one undo step and the rack it replaces
/// keeps its plugins' sound for that undo.
///
/// ⚠ **It takes an id, never a chain**: what loads is built here from the
/// registry this binary compiled in (`wavelyne_app::chains`), so a page cannot
/// hand it devices of its own.
///
/// ⛔ **`async`**: making the chain's instrument asks its latency, which builds
/// an `Wavelyne Modelled Synth` the first time (see `device_add_now`).
#[tauri::command(async)]
fn chain_factory_load(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    chain: String,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let loaded = wavelyne_app::chains::chain(&chain)
        .ok_or_else(|| "that chain is not one Wavelyne ships".to_owned())?;
    capture_states_of(&project, &plugins, hosted_on(&project, track_id));
    let state = commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_project::chain::replace_chain(found, loaded).map_err(|refusal| refusal.to_string())
    })?;
    // ⛔ CRT2 — the chain it replaced lets its plugins go.
    sync_hosted_devices(&app, false);
    Ok(state)
}

/// ⛔ **A stock device's settings as a pasteable line** — TASK-084, § F-18.
///
/// ⚠ `None` for a hosted plugin: its state is an opaque vendor blob, routinely
/// megabytes, and a line nobody can send is worse than no button.
#[tauri::command]
fn device_recipe(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<String>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    // ⛔ SP4 / CRAPP15 — **cloned out, and the line made outside the lock.** A
    // recipe of a stock effect builds one to read it back; that is work the
    // session lock has no reason to be held across.
    let held = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        device_on(found, device_id).cloned()
    })??;
    Ok(wavelyne_app::recipe::of(&held))
}

/// ⛔ **What a pasted line would change, before it changes it** — § F-18.
///
/// ⚠ **This touches nothing.** A recipe that fails validation produces a
/// sentence the panel can show and no gesture at all; `device_apply_recipe` is
/// the only thing here that writes.
#[tauri::command]
fn device_recipe_preview(
    project: tauri::State<'_, Project>,
    track: String,
    device: Option<String>,
    recipe: String,
) -> Result<wavelyne_app::recipe::RecipePreview, String> {
    let track_id = parse_track(&track)?;
    let device_id = device.as_deref().map(parse_device).transpose()?;
    with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        let target = device_id.and_then(|id| found.chain.devices.iter().find(|d| d.id == id));
        wavelyne_app::recipe::preview(&recipe, target).map_err(|error| error.to_string())
    })?
}

/// ⛔ **Put a pasted recipe into a device** — TASK-084.
///
/// ⛔ **One gesture, so one undo step.** Twelve `device_set_param` calls would
/// take twelve presses of `Ctrl+Z` to get out of, and a producer who pasted the
/// wrong line would have to count them.
///
/// ⚠ The recipe is validated by `wavelyne_dsp::preset` before anything is written —
/// an unknown device, a value outside its range or a version from a newer Wavelyne
/// all come back as a sentence and leave the project alone.
#[tauri::command]
fn device_apply_recipe(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    recipe: String,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        let target = device_on(found, device_id)?;
        // ⛔ **Validated in full before a single control moves** — the format,
        // the version, the device's name, the count, every value's own range,
        // and that it is a recipe for THIS device.
        let values = wavelyne_app::recipe::values_for(&recipe, target)?;
        wavelyne_project::chain::set_params(found, device_id, values)
            .ok_or_else(|| "that device is not on this track".to_owned())
    })
}

/// ⛔ **Open a hosted plugin's own window** — TASK-071.
///
/// ⚠ Loads the sandbox if it is not loaded. A producer who presses *Open* on a
/// device that has never sounded expects a window, not a message about the
/// engine's internal state.
#[tauri::command(async)]
fn device_open_editor(
    window: WebviewWindow,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    device: String,
) -> Result<(), String> {
    // ⛔⛔ **REFUSED BEFORE IT CAN FREEZE THE APPLICATION.**
    //
    // ▶ See `Embedding::can_show_editors`: the view attaches perfectly and then
    // nothing pumps it, and because the parent HWND belongs to this process
    // while the view belongs to the sandbox, Windows attaches the two input
    // queues and the DAW hangs. ⚠ A producer who clicked `Open` had to kill
    // Wavelyne. Saying so is strictly better until TASK-100 lands.
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    open_editor_on(&window, &audio, &project, &plugins, track_id, device_id)
}

/// ⛔ **[`device_open_editor`]'s whole work, for a device already named** — also
/// what the phone's *Generate* opens MIDI Master's window with (TASK-617,
/// `phone::press`): the door's first rung needs its page.
fn open_editor_on(
    window: &WebviewWindow,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    plugins: &tauri::State<'_, Plugins>,
    track_id: wavelyne_project::id::TrackId,
    device_id: wavelyne_project::id::DeviceId,
) -> Result<(), String> {
    // ⛔ Through the one door, so opening an editor is also what tells the
    // compensation graph how late this device is — and the one reprojection
    // that carries it there, when the number moved.
    if load_device(audio, project, plugins, track_id, device_id, None)? {
        reproject(audio, project)?;
    }

    // ⛔ **The parent is the window the gesture came from**, so a plugin opened
    // from a detached editor is parented to *that* window rather than to the
    // main one — which is the whole of FR-008's promise for a hosted device.
    let parent = native_handle(window)?;

    // ⛔⛔ **CRT1 — THIS DEVICE'S OWN LOCK, NOT THE MAP'S.** The editor round
    // trip is up to the 10 s watchdog, and it used to run with every other
    // sandbox locked behind it — so a `device_remove` on the main thread froze
    // the application for as long as a plugin took to draw.
    let entry = hosted_existing(plugins, device_id)
        .ok_or_else(|| "that plugin is not loaded".to_owned())?;
    let reported = {
        let mut slot = entry.lock();
        let sandbox = slot
            .as_mut()
            .ok_or_else(|| "that plugin is not loaded".to_owned())?;
        sandbox
            .open_editor(parent)
            .map_err(|error| error.to_string())?
    };
    // ⛔ H1, review item 4: the producer is working with this plugin now, so
    // what it holds from here on is theirs — captured again, even if it came up
    // at defaults because it refused the saved state.
    entry.edited();
    // ⛔ **The size the plugin asked to be, turned into a placement that is
    // actually on a display.** `Live-To-Do.md`'s multi-window matrix has the
    // row: a window restored onto a monitor that has been unplugged is
    // unreachable, and restarting is the fix a producer reaches for.
    if let Ok(mut layout) = plugins.editors.lock() {
        let monitors = editor_monitors(window);
        let placement = layout.opening_at(device_id, reported, &monitors);
        layout.remember(device_id, placement);
    }
    Ok(())
}

/// Every display, as `wavelyne_host::editor` describes them.
///
/// ⚠ **Separate from `displays`, and it has to be**: `DisplayBounds` carries a
/// rectangle and `editor::Monitor` carries the scale factor as well, because a
/// plugin editor's size is in physical pixels on one platform and logical
/// points on another. A laptop at 200 % beside an external at 100 % is the
/// ordinary case, and the window geometry does not need to know.
///
/// ⚠ An empty list is a real answer — a headless machine, or a display asleep
/// mid-query — and `Placement::clamped_to` handles it rather than assuming a
/// 1080p primary that may not exist.
fn editor_monitors(window: &WebviewWindow) -> Vec<wavelyne_host::editor::Monitor> {
    let primary = window
        .primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| monitor.position().x);
    window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| {
            let position = monitor.position();
            let size = monitor.size();
            wavelyne_host::editor::Monitor {
                x: position.x,
                y: position.y,
                width: i32::try_from(size.width).unwrap_or(0),
                height: i32::try_from(size.height).unwrap_or(0),
                scale: monitor.scale_factor(),
                // ⚠ Compared by position rather than by name: two displays of
                // the same model report the same name, and only one of them is
                // the primary.
                primary: primary == Some(position.x),
            }
        })
        .collect()
}

/// Hide a hosted plugin's own window.
#[tauri::command(async)]
fn device_close_editor(plugins: tauri::State<'_, Plugins>, device: String) -> Result<(), String> {
    let device_id = parse_device(&device)?;
    // ⛔ **CRT1 — this device's own lock across the round trip, never the
    // map's.** See `device_open_editor`.
    if let Some(entry) = hosted_existing(&plugins, device_id) {
        if let Some(sandbox) = entry.lock().as_mut() {
            sandbox.close_editor().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// ⛔ **FR-042's *Reload*: throw a crashed plugin away and load it again.**
#[tauri::command(async)]
fn device_reload(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    device: String,
) -> Result<(), String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    // ⛔ R5B-5: the plugin it is now, read with its state.
    let found = with_session(&project, |session| {
        session
            .project()
            .track(track_id)
            .and_then(|track| {
                track
                    .chain
                    .devices
                    .iter()
                    .find(|candidate| candidate.id == device_id)
            })
            .map(|found| (found.state.clone(), found.kind.clone()))
    })?;
    // ⚠ Nothing loaded is not an error: *Reload* on a device that never
    // loaded is the same request, and `load_device` below is what it means.
    // ⚠ Nor is a device no longer in the project restarted: `load_device`
    // says so.
    //
    // ⛔⛔ **CRT1 — ON THIS DEVICE'S OWN LOCK.** A reload spawns a new process,
    // which is exactly the wait the map of every sandbox must never be held
    // across: `device_remove` runs on the main thread and needs that map.
    if let (Some(entry), Some((state, kind))) = (hosted_existing(&plugins, device_id), found) {
        match hosting::reload_of(entry.loaded_as().as_ref(), &kind) {
            hosting::Reload::InPlace => {
                let mut slot = entry.lock();
                if let Some(sandbox) = slot.as_mut() {
                    if let Err(error) = sandbox.reload(Some(state.as_slice())) {
                        // ⚠ A reload that failed has already shut the old child
                        // down. Left in the slot it would look alive to the
                        // next *Open*; emptied, the next *Open* starts it afresh.
                        *slot = None;
                        return Err(error.to_string());
                    }
                }
            }
            // ⛔⛔ R5B-5: **ANOTHER PLUGIN NOW** — a peer changed the device
            // before the reconcile caught up. Restarted in place, the old
            // plugin's binary was handed the new plugin's state. ⚠ What the
            // old one holds is parked under it first (R5B-3), then it goes,
            // and `load_device` spawns the plugin the device is.
            hosting::Reload::Replace => {
                if let Some(captured) = hosting::capture_one(&entry) {
                    plugins.parked.park(device_id, captured);
                }
                drop(entry.lock().take());
            }
        }
    }
    // ⛔ **And re-read the latency.** A plugin that came back in a different
    // mode reports a different delay, and a host that kept the old number
    // compensates for a delay that is no longer there.
    if load_device(&audio, &project, &plugins, track_id, device_id, None)? {
        reproject(&audio, &project)?;
    }
    Ok(())
}

/// ⛔ ***Locate…*** — point at the file and have it verified before it binds.
///
/// ⚠ **It verifies rather than trusts.** Pointing at the wrong file would
/// otherwise rebind a device to a different plugin while keeping the old
/// plugin's state, which loads as garbage or crashes.
///
/// ⛔ **`async` — IT6, and the describe is the second reason.** The picker is a
/// native dialog, which must not be opened from the main thread; and
/// `describe_one` waits up to fifteen seconds on a process of its own.
#[tauri::command(async)]
fn device_locate(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    device: String,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let over = dialog_over(&project)?;
    let Some(chosen) = pick_file(&app, "Plugin", &["clap", "vst3"]) else {
        return seam_state(&audio, &project);
    };
    // ⛔ H1, review item 9: a device of the project it was chosen FOR.
    still_over(over, dialog_over(&project)?, false)?;
    let Some(format) = wavelyne_host::scan::format_of(&chosen) else {
        return Err("that file is not a .clap or a .vst3".to_owned());
    };
    let candidate = wavelyne_host::scan::Candidate {
        path: chosen.clone(),
        format,
    };
    let found =
        wavelyne_host::scan::describe_one(&candidate, wavelyne_host::scan::DEFAULT_SCAN_TIMEOUT)
            .map_err(|error| error.to_string())?;

    let state = commit_planned(&audio, &project, |session| -> Result<_, String> {
        let track = track_in(session.project(), track_id)?;
        let device = device_on(track, device_id)?;
        let kind = wavelyne_host::identity::locate(&device.kind, &found)
            .map_err(|error| error.to_string())?;
        let mut next = track.clone();
        if let Some(slot) = next
            .chain
            .devices
            .iter_mut()
            .find(|candidate| candidate.id == device_id)
        {
            slot.kind = kind;
        }
        Ok(wavelyne_project::ops::replace_track(next))
    })?;

    // ⛔⛔ **CRT4 — AND THE SCAN LEARNS WHERE THE FILE IS.** The rebound kind
    // was committed and nothing told the index, so `identity::resolve` still
    // found nothing: the card stayed *Missing* and *Open* still refused, over a
    // file the producer had just pointed at and Wavelyne had just verified.
    // ⚠ Persisted, so it survives a restart — and its folder is walked from
    // now on, so it survives a rescan too. See `PluginScan::insert_located`.
    plugins.scan.insert_located(&chosen, &found);
    plugins.persist();
    // ⛔ **CRT2 — and loaded**, off this thread, so the plugin sounds without
    // the producer having to press *Open* to wake it. ⚠ Whatever entry the
    // device had goes first: an *Open* that failed before the file was found
    // leaves an empty one behind, and the reconcile counts any entry as
    // loaded — so the rebound device would have stayed silent until *Open*.
    release_sandbox(&plugins, device_id);
    sync_hosted_devices(&app, false);
    Ok(state)
}

/// ⛔ **Load a device into a sandbox, and write back what it reports.**
///
/// ⛔ **THE ONE DOOR a hosted plugin is loaded through**, and the reason it is
/// one function rather than three call sites is TASK-072. A plugin reports its
/// latency only once it is *loaded*; `device_from` therefore writes zero into
/// the project, and until something writes the real figure back,
/// `Channel::device_latency` is zero, `Mixer::to_graph` emits no `Delay` node,
/// and **plugin-delay compensation does not happen at all** — with `pdc.rs`,
/// the `Delay` node and the null test all green.
///
/// ⚠ That is the exact shape Phase Gate 5 found four times: a mechanism that is
/// right, and nothing assembling the real thing that calls it.
///
/// ⚠ **It commits a changed latency and does NOT reproject**: it answers `true`
/// when the plan has to be rebuilt — a latency that moved, or a voice the plan
/// has never seen — and the caller reprojects, once. It used to reproject here
/// and build a whole `SeamState` only to drop it, after which `device_add_now`
/// reprojected again.
///
/// ⛔ **Never called on the main thread.** It can spawn a process and wait on a
/// plugin; every caller is `async`, a blocking task, or `sync_hosted_devices`'
/// own thread.
///
/// ⛔ **`parked`** is the live state an edit took away from this device (H1,
/// review item 12 — see `hosting::Parked`). A fresh sandbox is handed it rather
/// than the project's; a caller with none passes `None`, and anything parked
/// for the device is still taken.
///
/// # Errors
/// Whatever the plugin, the scan or the sandbox reports.
fn load_device(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    plugins: &tauri::State<'_, Plugins>,
    track: wavelyne_project::id::TrackId,
    device: wavelyne_project::id::DeviceId,
    parked: Option<hosting::Captured>,
) -> Result<bool, String> {
    let loadable = locate_for_load(project, plugins, track, device)?;

    // ⛔⛔ **CRT1 — THE MAP IS HELD FOR A MOMENT; THE SPAWN HOLDS ONLY THIS
    // DEVICE.** `hosted_entry` finds or makes this device's entry and lets the
    // map go. The spawn below — up to the 10 s watchdog — locks that one entry,
    // so a second loader of the SAME device waits here instead of starting a
    // second process, and `device_remove` on the main thread waits for nothing.
    let entry = hosted_entry(plugins, device)?;
    let mut slot = entry.lock();
    // ⚠ Released while this waited for the entry — removed, or its project
    // replaced. Spawning into it would start a process nobody can reach.
    if entry.is_retired() {
        return Err("that device was released while it loaded".to_owned());
    }
    // ⚠ A state an edit took away and the fresh plugin accepted, written into
    // the project once this device's lock is let go — see below.
    let mut accepted: Option<Vec<u8>> = None;

    // ⛔⛔ **A DEAD SANDBOX IS REPLACED, NOT REUSED FOR EVER.**
    //
    // ▶ **`entry` handed back whatever was there, alive or not.** Once a
    // plugin's sandbox went down — a crash, or closing its window back when
    // that destroyed the view — the corpse stayed in the map and every later
    // `Open` reused it, so the device refused to open again until the card
    // was deleted.
    //
    // ⚠ Owner, 2026-09-04: *"it should reopen when i go to reopen it within
    // the UI card, not just say it cannot open it again … it should always
    // reopen"*. ⛔ The plugin's saved state is untouched — it is reloaded from
    // the project like any other reopen.
    //
    // ⛔ **IT2 — "dead" is either half now.** A control call that hit the
    // watchdog used to leave `is_faulted` false, so a plugin that HUNG was
    // reused for ever while one that crashed was replaced.
    //
    // ⛔⛔ H1, review item 7: **but a plugin that was only SLOW is asked again
    // first** (`Sandbox::recover`). Every timeout used to be a death sentence:
    // this killed a plugin whose voice was still sounding and reloaded it with
    // older state. ⚠ Only one that does not answer the second time is replaced.
    if slot
        .as_mut()
        .is_some_and(|old| old.state().is_faulted() && !old.recover())
    {
        // ⚠ Dropped here, off the main thread: a faulted sandbox is killed
        // outright rather than given the shutdown grace (CRT1).
        drop(slot.take());
    }
    // ⛔⛔ F3-3: **AND ONE RUNNING ANOTHER PLUGIN IS REPLACED, NOT REUSED.** The
    // entry is the device id's, and a peer can bring that id back as another
    // plugin: until the reconcile caught up, *Open* reused the old plugin's
    // sandbox for the new card. ⚠ One that cannot say what it runs goes too.
    //
    // ⛔⛔ R6A-4, M3's closeout round six: **and what it holds is parked under
    // the plugin it is first.** ▶ *Open* pressed before the reconcile reached
    // a device a peer swapped dropped the old plugin unasked, and its unsaved
    // tweaks were gone when the swap was undone. ⚠ As *Reload* (R5B-5) and
    // the reconcile (R5B-3) do — through the capture that skips a plugin at
    // defaults it never chose, on the slot this already holds; a round trip
    // the watchdog bounds, and never on the main thread (see above).
    if slot.is_some()
        && entry
            .loaded_as()
            .is_none_or(|was| !loadable.kind.reads_the_state_of(&was))
    {
        if let Some(captured) = hosting::capture_held(&entry, &mut slot) {
            plugins.parked.park(device, captured);
        }
        drop(slot.take());
    }
    if slot.is_none() {
        let mut fresh = wavelyne_host::sandbox::Sandbox::spawn(
            loadable.format,
            std::path::Path::new(&loadable.path),
            &loadable.uid,
            wavelyne_host::sandbox::DEFAULT_WATCHDOG,
        )
        .map_err(|error| error.to_string())?;
        // ⛔⛔ **IT3 — THE STATE THE PROJECT SAVED, HANDED BACK.** Nothing did
        // this except *Reload*: every hosted plugin in a reopened project came
        // up at its defaults, whatever the producer had dialled in. ⚠ Before
        // activation, which both formats allow and some plugins need; and a
        // refusal is reported rather than fatal — a plugin at its defaults is
        // still a plugin, and the card is where the producer finds out.
        //
        // ⛔ H1, review item 12: the state an EDIT took away wins over the
        // project's — the project's is from before the producer's last tweaks.
        // ⛔ F3-3: if it was taken from THIS plugin (`hosting::state_for`) — a
        // peer may have made the device another one since it was parked.
        let from_edit = parked
            .or_else(|| plugins.parked.take(device, &loadable.kind))
            .and_then(|captured| hosting::state_for(&loadable.kind, captured));
        let handed = from_edit.clone().unwrap_or(loadable.state);
        // ⚠ A fresh sandbox holds whatever it was handed; an unrestored mark
        // from an earlier one does not carry over.
        entry.edited();
        if !handed.is_empty() {
            match fresh.load_state(&handed) {
                // ⚠ The project follows what the plugin now holds, so a Save, a
                // Reload or the next Undo agree with the sound.
                Ok(()) => accepted = from_edit,
                Err(error) => {
                    // ⛔⛔ H1, review item 4: **it runs at its DEFAULTS now, and
                    // the next Save must not capture those over the producer's
                    // settings.** Marked, so every capture skips it until the
                    // producer works with the plugin (`HostedSandbox::edited`).
                    entry.mark_unrestored();
                    eprintln!(
                        "[host] {}: the saved state was refused, so it is kept and not \
                         captured until the plugin is edited: {error}",
                        loadable.path
                    );
                }
            }
        }
        // ⛔ **Activated before it is asked anything.** A plugin's
        // latency can differ between inactive and active — a
        // linear-phase mode is the ordinary case — and the number that
        // matters is the one it reports while it is running.
        let rate = f64::from(session_rate(audio));
        let _ = fresh.activate(wavelyne_host::device::Activation {
            sample_rate: rate,
            max_block_frames: wavelyne_audio::graph::MAX_BLOCK_FRAMES as u32,
        });
        // ⛔ F3-3: what it runs, in the same hold that puts it in — so every
        // capture of it says which plugin's state it is (`hosting::capture_one`).
        entry.load_as(loadable.kind.clone());
        // ⛔ TASK-638: and the process it runs in, by the plugin's own name —
        // the performance meter's processes, read without this lock.
        entry.runs_in(fresh.pid(), fresh.descriptor().identity.name.clone());
        *slot = Some(fresh);
    }
    let Some(sandbox) = slot.as_mut() else {
        return Err("the plugin did not start".to_owned());
    };
    // ⛔ TASK-638: what the producer calls it — the rack's name for it, and so
    // the performance meter's heaviest devices'. ⚠ Never the device's id: the
    // rack's own rule (`ForeignDevice::name`).
    let plugin_name = sandbox.descriptor().identity.name.clone();

    // ⛔⛔ **AND ITS AUDIO HALF GOES WHERE THE GRAPH CAN FIND IT.**
    //
    // ▶ **These four lines are what make a hosted plugin audible.**
    // Everything above them — spawn, activate, ask the latency, write it
    // back — was already here and already green, and the plugin still never
    // processed a block, because nothing ever handed its voice to the
    // engine. ⚠ `take_voice` answers `None` the second time, which is
    // correct: a plugin already published keeps the cell it has, and
    // replacing it would cut the sound to reconnect the same pipe.
    //
    // ⛔ **Not for a device that was released while it loaded** — removed, or
    // its project replaced. `release_sandbox` marks the entry retired BEFORE it
    // takes the voices lock, and this checks the mark UNDER that lock, so a
    // voice is never left in the map for a device that is gone.
    let mut installed = false;
    if let Some(voice) = sandbox.take_voice() {
        if let Ok(mut voices) = plugins.voices.lock() {
            if !entry.is_retired() {
                // ⚠ **The scratch is allocated HERE, once per plugin**, not per
                // plan — see `hosting::Hosted`.
                // ⚠ Through `Hosted::install`, which also watches the voice's
                // latency from here on (IT4). The voice it replaces, if any, is
                // dropped here — off the audio thread.
                drop(
                    voices
                        .entry(device)
                        .or_insert_with(|| Arc::new(hosting::Hosted::new(plugin_name)))
                        .install(voice),
                );
                installed = true;
            }
        }
    }
    let reported = sandbox.latency_samples();
    drop(slot);
    // ⚠ After the device's own lock, never under it — the session lock is
    // never taken while an entry is held.
    if let Some(state) = accepted {
        let _ = with_session(project, |session| {
            session.keep_plugin_states(vec![(track, device, loadable.kind, state)])
        });
    }

    // ⛔ **Written back into the PROJECT**, not kept beside it. The file has to
    // carry it so a machine without the plugin still compensates for the delay
    // it had — which is what keeps a missing-plugin placeholder's mix aligned.
    //
    // ⛔⛔ H1, review item 5: **kept, not committed.** It was a producer-owned,
    // BROADCAST, whole-track commit on every reconcile: dirty the moment a
    // project opened, an undo step nobody made, and in a room a whole-track op
    // that wiped every peer's stored states on this track. ⚠ And its `?` ran
    // AFTER the voice was installed: a read-only project or a handed-over track
    // refused the commit, `installed` was lost, and the plugin never reached the
    // plan — silent, with `device_open_editor` failing on the same error.
    let changed = reported != loadable.known
        && with_session(project, |session| {
            session.keep_device_latency(track, device, reported)
        })
        .unwrap_or(false);

    // ⛔⛔ H1, review item 13: **still in the project?** Between
    // `locate_for_load` and `hosted_entry` the device can be removed and its
    // release run — finding no entry to release — and this then loaded a
    // plugin nobody could reach: a process and a window for a device that is
    // gone. ⚠ Asked after the load, with no lock of the host's held.
    let present = with_session(project, |session| {
        session
            .project()
            .track(track)
            .is_some_and(|found| device_on(found, device).is_ok())
    })
    .unwrap_or(false);
    if !present {
        release_sandbox(plugins, device);
        return Err("that device was removed while it loaded".to_owned());
    }
    // ⛔⛔ **CRT2 — A VOICE THE PLAN HAS NEVER SEEN NEEDS A NEW PLAN TOO.** This
    // answered `changed` alone, so a plugin loaded into a project that already
    // knew its latency — every reopened project — stayed a placeholder in the
    // plan until something else rebuilt it, which a stopped transport never
    // does.
    Ok(changed || installed)
}

/// ⛔ **This device's entry in the map, made if there is none** — and the map
/// is let go before the caller locks it. See [`load_device`] and CRT1.
///
/// # Errors
/// A poisoned map, which only a panic mid-edit leaves.
fn hosted_entry(
    plugins: &tauri::State<'_, Plugins>,
    device: wavelyne_project::id::DeviceId,
) -> Result<Arc<hosting::HostedSandbox>, String> {
    hosting::entry_of(&plugins.hosted, device)
        .ok_or_else(|| "the plugin host is in an unknown state".to_owned())
}

/// ⛔ **This device's entry, if it has one** — the map is let go before the
/// caller locks it. See CRT1.
fn hosted_existing(
    plugins: &tauri::State<'_, Plugins>,
    device: wavelyne_project::id::DeviceId,
) -> Option<Arc<hosting::HostedSandbox>> {
    plugins
        .hosted
        .lock()
        .ok()
        .and_then(|hosted| hosted.get(&device).map(Arc::clone))
}

/// Every device that has an entry — running, loading, or failed to start — and
/// the plugin it was loaded as (F3-3, `hosting::loaded_kinds`).
fn hosted_ids(
    plugins: &tauri::State<'_, Plugins>,
) -> std::collections::HashMap<
    wavelyne_project::id::DeviceId,
    Option<wavelyne_project::track::DeviceKind>,
> {
    hosting::loaded_kinds(&plugins.hosted)
}

/// Take a sandbox down, if there is one.
///
/// ⛔⛔ **CRT1 — WITHOUT WAITING FOR IT.** This runs on the main thread
/// (`device_remove` is synchronous) and a shutdown waits up to half a second on
/// the plugin and then on its threads — for ever, before CRT1, on one that had
/// hung. ⚠ The entry leaves the map and the voice leaves the graph HERE, at
/// once; the process is shut down by `hosting::retire`, on a thread of its own.
fn release_sandbox(plugins: &tauri::State<'_, Plugins>, device: wavelyne_project::id::DeviceId) {
    // ⛔ Out of the map first, and marked retired BEFORE the voices lock is
    // taken — `load_device` checks the mark under that lock, so a load that
    // was still running cannot put this device's voice back afterwards.
    let entry = hosting::take_entry(&plugins.hosted, device);
    // ⛔ **The voice goes FIRST**, and the order matters. `shutdown` closes the
    // pipe; a voice still in the map after that is one the next plan would
    // happily put in the graph, where it would render silence for ever and
    // report no fault. ⚠ Dropping it here also ends the child process's audio
    // side, which is what lets `shutdown` join its threads.
    if let Ok(mut voices) = plugins.voices.lock() {
        if let Some(shared) = voices.remove(&device) {
            drop(shared.cell.remove());
        }
    }
    if let Some(entry) = entry {
        hosting::retire(vec![entry]);
    }
    // ⚠ And where its window was. A placement kept for a device that is gone is
    // a map that grows for the life of the session.
    if let Ok(mut layout) = plugins.editors.lock() {
        layout.forget(device);
    }
}

/// ⛔⛔ **CRT2 — MAKE THE LOADED PLUGINS WHAT THE PROJECT SAYS THEY ARE.**
///
/// ▶ **Only `device_add`, *Open* and *Reload* ever loaded a hosted plugin.** A
/// project REOPENED from disk therefore played with every VST 3 and CLAP silent
/// — and so did one brought back by Undo, a chain preset, *Locate…* or a
/// peer's edit — while `project_new` and `project_open` never let go of the
/// previous project's processes, or of their windows.
///
/// ⚠ **`replaced`** is a project that came from somewhere else — New, Open, a
/// recovery, a room's snapshot. Every sandbox goes and every plugin is loaded
/// from THAT project's state, even one whose id happens to match. Anything else
/// is an edit, and a plugin still in the project keeps running with its live
/// state.
///
/// ⛔⛔ **ALL OF IT ON A THREAD OF ITS OWN, ONE RECONCILE AT A TIME, AGAINST
/// THE PROJECT AS IT IS WHEN IT RUNS** — H1, review items 12 and 13.
///
/// ▶ The plan used to be worked out HERE, on the caller's thread, and the
/// loading done later on another: a peer's edit racing an Undo released a
/// device the other reconcile had just loaded, from a picture of the project
/// that was already out of date. ⛔ `hosting::reconcile_serially` takes one turn
/// at a time and reads the project inside it. ⚠ And a release made by an edit
/// now asks the plugin for its state first (a round trip), which is one more
/// reason none of it may run on the main thread that Undo and Open are called
/// from.
fn sync_hosted_devices(app: &tauri::AppHandle, replaced: bool) {
    // ⛔ H1, review item 16: the first reconcile starts the rate watch.
    watch_the_rate(app);
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("wavelyne-plugin-load".to_owned())
        .spawn(move || {
            let plugins = app.state::<Plugins>();
            hosting::reconcile_serially(
                &plugins.reconciling,
                &plugins.parked,
                &plugins.remembered,
                &AppHost { app: &app },
                replaced,
            );
        });
    // ⚠ A thread that would not start leaves the plugins unloaded until *Open*,
    // which is what happened before this existed — degraded, not broken.
    drop(spawned);
}

/// ⛔ **What a reconcile reaches the application through** — see
/// `hosting::Host`, which is the seam its gates drive.
struct AppHost<'a> {
    app: &'a tauri::AppHandle,
}

impl hosting::Host for AppHost<'_> {
    fn wanted(&self) -> Option<Vec<hosting::Wanted>> {
        let project = self.app.state::<Project>();
        with_session(&project, |session| {
            hosting::wanted_devices(session.project())
        })
        .ok()
    }

    fn loaded(
        &self,
    ) -> std::collections::HashMap<
        wavelyne_project::id::DeviceId,
        Option<wavelyne_project::track::DeviceKind>,
    > {
        hosted_ids(&self.app.state::<Plugins>())
    }

    fn remember(&self, remembered: &hosting::Remembered) {
        let project = self.app.state::<Project>();
        // ⛔ Final review B, item 7: one hold of the session for the look and
        // the write, and the write KEPT — never an operation, never broadcast.
        let _ = with_session(&project, |session| {
            let back = remembered.observe(
                session.generation(),
                hosting::hosted_states(session.project()),
            );
            if !back.is_empty() {
                let _ = session.keep_plugin_states(back);
            }
        });
    }

    fn capture(&self, device: wavelyne_project::id::DeviceId) -> Option<hosting::Captured> {
        let entry = hosted_existing(&self.app.state::<Plugins>(), device)?;
        hosting::capture_one(&entry)
    }

    fn release(&self, device: wavelyne_project::id::DeviceId) {
        release_sandbox(&self.app.state::<Plugins>(), device);
    }

    fn load(
        &self,
        track: wavelyne_project::TrackId,
        device: wavelyne_project::id::DeviceId,
        parked: Option<hosting::Captured>,
    ) -> Result<bool, String> {
        load_device(
            &self.app.state::<Audio>(),
            &self.app.state::<Project>(),
            &self.app.state::<Plugins>(),
            track,
            device,
            parked,
        )
    }

    fn reproject(&self) {
        let _ = reproject(&self.app.state::<Audio>(), &self.app.state::<Project>());
    }
}

/// ⛔⛔ **ACTIVATE THE PLUGINS AGAIN WHEN THE ENGINE'S RATE MOVES** — H1,
/// review item 16.
///
/// ▶ A hosted plugin was activated once, at whatever `session_rate` said when
/// it loaded — the 48 kHz FALLBACK if the interface had not opened yet — and
/// never again: a session on a 44.1 kHz interface ran every plugin nine per
/// cent fast. ⚠ A watch of its own rather than a line in the device thread:
/// that thread cannot reach the control halves, and a plugin's activation is a
/// round trip that must never happen on it. A quarter-second poll of one number
/// costs nothing, and `hosting::retune` touches only plugins that are wrong.
fn watch_the_rate(app: &tauri::AppHandle) {
    let plugins = app.state::<Plugins>();
    let app = app.clone();
    plugins.rate_watch.call_once(move || {
        let spawned = std::thread::Builder::new()
            .name("wavelyne-plugin-rate".to_owned())
            .spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                // ⚠ The rate the device is REALLY running at — never
                // `session_rate`'s 48 kHz fallback, which is what a closed or
                // reopening device reads as, and which would restart every
                // plugin twice across one device change.
                let running = app
                    .state::<Audio>()
                    .health
                    .lock()
                    .ok()
                    .map(|health| health.sample_rate)
                    .filter(|rate| *rate > 0);
                let Some(rate) = running.map(f64::from) else {
                    continue;
                };
                let plugins = app.state::<Plugins>();
                let entries: Vec<Arc<hosting::HostedSandbox>> = plugins
                    .hosted
                    .lock()
                    .map(|hosted| hosted.values().map(Arc::clone).collect())
                    .unwrap_or_default();
                if hosting::retune(&entries, rate) > 0 {
                    let _ = reproject(&app.state::<Audio>(), &app.state::<Project>());
                }
            });
        drop(spawned);
    });
}

/// ⛔⛔ **IT3 — EVERY LIVE PLUGIN'S STATE, INTO THE PROJECT, BEFORE A SAVE.**
///
/// ▶ **Nothing ever called `Sandbox::save_state`**, and `chain::set_state` had
/// no caller: a producer dialled a sound into a plugin, saved, reopened — and
/// got the plugin's defaults, with every file they had ever saved missing every
/// plugin setting in it.
///
/// ⚠ **Pulled at save time, not on every knob turn.** A plugin's state is an
/// opaque blob and can be megabytes; the moment it has to be right is the
/// moment the file is written. Each pull is one control round trip, bounded by
/// the sandbox's watchdog, with no session lock and no map lock held across it.
///
/// ⛔ **Kept in the snapshot, never committed** (`Session::keep_plugin_states`,
/// H1 review item 3): not in the log, not on anybody's undo stack, not sent to
/// a room, not journalled — one save costs one copy of each state. And ⛔
/// **BEFORE the save writes the file**, or the file would miss it.
///
/// ⚠ A faulted plugin keeps the state the project already holds — the last one
/// that was known good — and so does one that refused its saved state and runs
/// at defaults (item 4); an unchanged one writes nothing.
fn capture_plugin_states(project: &tauri::State<'_, Project>, plugins: &tauri::State<'_, Plugins>) {
    let Ok(held) = with_session(project, |session| {
        hosting::hosted_devices(session.project())
    }) else {
        return;
    };
    capture_states_of(project, plugins, held);
}

/// Every hosted plugin on one track — what a command about to take that
/// track's chain away hands to [`capture_states_of`].
fn hosted_on(
    project: &tauri::State<'_, Project>,
    track: wavelyne_project::id::TrackId,
) -> Vec<hosting::HostedDevice> {
    with_session(project, |session| {
        hosting::hosted_devices(session.project())
    })
    .unwrap_or_default()
    .into_iter()
    .filter(|(on, _)| *on == track)
    .collect()
}

/// ⛔ **[`capture_plugin_states`] for the devices named, and no others** — what a
/// command that is about to take plugins away pulls first, so that the undo
/// which brings them back brings back the sound they had (IT3).
///
/// ⚠ Never on the main thread: every pull is a round trip to a plugin.
fn capture_states_of(
    project: &tauri::State<'_, Project>,
    plugins: &tauri::State<'_, Plugins>,
    held: Vec<hosting::HostedDevice>,
) {
    // ⛔ H1, review item 5: **and the delay each one reports HERE**, kept beside
    // its state — a peer's whole-track write carries the figure THEIR copy of
    // the plugin reports, and a file must carry this machine's. ⚠ Atomics, no
    // round trip.
    let latencies: Vec<_> = held
        .iter()
        .filter_map(|(track, device)| {
            let entry = hosted_existing(plugins, *device)?;
            hosting::reported_latency(&entry).map(|samples| (*track, *device, samples))
        })
        .collect();
    if !latencies.is_empty() {
        let _ = with_session(project, |session| {
            for (track, device, samples) in latencies {
                session.keep_device_latency(track, device, samples);
            }
        });
    }
    let captured = pull_states_of(plugins, held);
    if captured.is_empty() {
        return;
    }
    // ⛔⛔ H1, review item 3: **KEPT IN THE SNAPSHOT, NOT COMMITTED.** Each
    // capture used to be a whole-track operation — the track before and after,
    // every device's state in both — in the log for good, in RAM twice and in
    // the journal under this lock: three 5 MB plugins cost ~320 MB per save,
    // until the file could not be opened. See `Session::keep_plugin_states`.
    let _ = with_session(project, |session| session.keep_plugin_states(captured));
}

/// ⛔ **What the named plugins hold now**, asked one at a time on each one's
/// own lock — and NOT written anywhere. ⚠ A plugin that runs at defaults it
/// never chose, or cannot answer, is left out (`hosting::capture_one`).
///
/// ⛔ F3-3: each with the plugin it was captured from, so it lands only on a
/// device that is still that plugin (`Project::keep_device_state`).
fn pull_states_of(
    plugins: &tauri::State<'_, Plugins>,
    held: Vec<hosting::HostedDevice>,
) -> Vec<hosting::Restored> {
    held.into_iter()
        .filter_map(|(track, device)| {
            let entry = hosted_existing(plugins, device)?;
            hosting::capture_one(&entry).map(|(kind, bytes)| (track, device, kind, bytes))
        })
        .collect()
}

/// ⛔ **The mixer and its projection, copied** — what an export and an audio
/// drag render from (CRAPP3: never the live ones). ⚠ The mixer's lock, then the
/// projection's, each let go at once.
fn mixer_snapshot(
    audio: &tauri::State<'_, Audio>,
) -> Result<(Mixer, wavelyne_app::mixer::Projection), String> {
    let mixer = audio
        .mixer
        .lock()
        .map(|mixer| mixer.clone())
        .map_err(|_| "the mixer is wedged".to_owned())?;
    let projection = audio
        .projection
        .lock()
        .map(|projection| projection.clone())
        .map_err(|_| "the projection is wedged".to_owned())?;
    Ok((mixer, projection))
}

/// ⛔⛔ **WHICH PLUGINS AN EXPORT OR AN AUDIO DRAG STARTS, HOLDING WHAT THE
/// SESSION'S OWN INSTANCES HOLD NOW** — TASK-368. ⚠ Each live state is asked
/// of its plugin on that plugin's own lock (`hosting::capture_one`), and only
/// for a device that will start — see `hosting::offline_plan`. ⚠ The scan
/// plus the bundled plugins (`resolvable`): a fresh profile has not scanned
/// them, and they must still start.
fn offline_plan_now(
    plugins: &tauri::State<'_, Plugins>,
    copy: &wavelyne_project::Project,
) -> hosting::OfflinePlan {
    hosting::offline_plan(copy, &plugins.scan.resolvable(), |device| {
        hosted_existing(plugins, device).and_then(|entry| hosting::capture_one(&entry))
    })
}

/// ⛔⛔ **A RENDER'S OWN PLUGINS, STARTED — AND THE PAGE SAYS SO WHILE THEY
/// START** — TASK-368, TASK-368B: a sandbox per plugin, started from what the
/// session's instances hold now ([`offline_plan_now`]) at `rate`, and closed
/// when the answer drops. ⚠ Asking each live plugin for its state and starting
/// a sandbox per plugin can take seconds before the first file, so the export
/// bar says so meanwhile: set only when there is a plugin to start, and cleared
/// the moment they have started — before the first file's progress takes over.
fn start_offline_voices(
    app: &tauri::AppHandle,
    plugins: &tauri::State<'_, Plugins>,
    copy: &wavelyne_project::Project,
    rate: u32,
) -> hosting::OfflineVoices {
    let starting = !hosting::hosted_devices(copy).is_empty();
    if starting {
        with_signals(app, |signals| {
            signals.export_state = wavelyne_audio::meter::export_state::STARTING_PLUGINS;
        });
    }
    let plan = offline_plan_now(plugins, copy);
    let voices = hosting::OfflineVoices::start(plan, rate, hosting::spawn_offline);
    if starting {
        with_signals(app, |signals| {
            signals.export_state = wavelyne_audio::meter::export_state::NONE;
        });
    }
    voices
}

/// What [`load_device`] needs to know about a device before it can load it.
struct Loadable {
    /// Which format the file on **this** machine is.
    format: wavelyne_host::device::PluginFormat,
    /// That file.
    path: String,
    /// The plugin's id inside it.
    uid: String,
    /// The delay the project currently remembers — compared against what the
    /// plugin really reports.
    known: u32,
    /// ⛔ **The state the project saved** — IT3, handed to a fresh sandbox.
    state: Vec<u8>,
    /// ⛔ **The plugin the device is** — F3-3: what the sandbox is loaded as,
    /// and the only plugin a parked state may be handed to.
    kind: wavelyne_project::track::DeviceKind,
}

/// What a device needs to be loaded: its format, its file on **this** machine,
/// its id inside that file, the delay the project currently remembers — which
/// [`load_device`] compares against what the plugin really reports — and the
/// state the project saved for it.
fn locate_for_load(
    project: &tauri::State<'_, Project>,
    plugins: &tauri::State<'_, Plugins>,
    track: wavelyne_project::id::TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Result<Loadable, String> {
    // ⛔ **P5 — the scan, not `index()`.** `resolve` compares formats and never
    // matches one of the ~1,700 stock entries `index()` would clone in first.
    // ⚠ The scan plus the bundled plugins (`resolvable`): a fresh profile has
    // not scanned them, and they must still load.
    let index = plugins.scan.resolvable();
    with_session(project, |session| {
        let track = track_in(session.project(), track)?;
        let found = device_on(track, device)?;
        match wavelyne_host::identity::resolve(&found.kind, &index) {
            Some(wavelyne_host::identity::Resolution::Found { descriptor, .. }) => Ok(Loadable {
                format: descriptor.format,
                path: descriptor.path.clone(),
                uid: descriptor.identity.uid.clone(),
                known: found.latency_samples,
                state: found.state.clone(),
                kind: found.kind.clone(),
            }),
            // ⛔ A missing plugin is not an error to swallow — it is the card's
            // own state, and the message is what the producer reads.
            Some(wavelyne_host::identity::Resolution::Missing { identity, .. }) => Err(format!(
                "{} is not on this machine — use Locate… to find it",
                identity.name
            )),
            None => Err("a stock device does not run in a sandbox".to_owned()),
        }
    })?
}

/// ⛔ **A track of this project, or the sentence that says it is not.**
///
/// ⚠ One sentence for every command handed a track id: a page can hold one
/// across an undo, a peer's edit or a second window, and every one of those is
/// the same refusal. It was spelled out fourteen times.
fn track_in(
    project: &wavelyne_project::Project,
    track: wavelyne_project::TrackId,
) -> Result<&wavelyne_project::Track, String> {
    project
        .track(track)
        .ok_or_else(|| "that track is not in this project".to_owned())
}

/// ⛔ **A device on this track, or the sentence that says it is not.**
fn device_on(
    track: &wavelyne_project::Track,
    device: wavelyne_project::id::DeviceId,
) -> Result<&wavelyne_project::track::Device, String> {
    track
        .chain
        .devices
        .iter()
        .find(|candidate| candidate.id == device)
        .ok_or_else(|| "that device is not on this track".to_owned())
}

/// A device id from the webview. ⛔ Garbage is an error, never a nil id.
///
/// ⚠ The same shape as `parse_track`, and separate for the same reason the ids
/// are separate types: a `DeviceId` where a `TrackId` belongs is a bug the
/// compiler catches, and one parser for both would give that back.
fn parse_device(text: &str) -> Result<wavelyne_project::id::DeviceId, String> {
    wavelyne_project::id::DeviceId::parse(text).ok_or_else(|| "that is not a device id".to_owned())
}

/// ⛔ **The native window handle a plugin's editor is parented to.**
///
/// ⚠ Only where the platform allows it — see `wavelyne_host::editor::Embedding`.
/// On macOS and Wayland a plugin gets a window of its own and this is never
/// asked for.
fn native_handle(window: &WebviewWindow) -> Result<u64, String> {
    // ⛔⛔ **THE HOST NO LONGER CHOOSES WHERE A PLUGIN DRAWS** — TASK-100.
    //
    // ▶ **Handing over this window's handle is what froze the DAW.** The view
    // attached to it across a process boundary, Windows attached the two input
    // queues, and Wavelyne's UI thread waited on a queue the sandbox never
    // serviced. ⚠ The sandbox owns its window now; zero says so.
    if cfg!(windows) || !wavelyne_host::editor::Embedding::native().is_child_of_host() {
        // ⚠ Zero means "no parent", which is what a floating editor wants.
        return Ok(0);
    }
    #[cfg(windows)]
    {
        window
            .hwnd()
            .map(|handle| handle.0 as usize as u64)
            .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        // ⚠ X11 embedding needs the window's X id, which `tao` exposes through
        // `gtk_window`. Until that is threaded through, a Linux editor is
        // floating — which is what Wayland gets anyway, and it is a window a
        // producer can still use.
        Ok(0)
    }
}

/// ⛔⛔ **THE COMPANION EXPORT** — TASK-125, FR-065, § F-29.
///
/// ▶ *"A collaborator without Wavelyne must never be stuck."* Renders the session
/// into a folder of ordinary files — stems, MIDI, a tempo map and a README that
/// says what is in it and what is not.
///
/// ⚠ **`async`, because it renders.** A synchronous `#[tauri::command]` runs on
/// the UI thread and this is N full offline passes; the recorded defect is
/// `preview_device`, where nine seconds of render froze the whole window.
///
/// ⚠ Cancelling the picker is not a failure — it answers `None`, and the menu
/// item simply does nothing, which is what a producer who pressed Escape meant.
#[tauri::command(async)]
fn export_companion(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
) -> Result<Option<wavelyne_app::companion::CompanionReport>, String> {
    // ⛔⛔ **WHAT SETTINGS ▸ EXPORT SAYS, WHICH NOTHING USED TO ASK.**
    //
    // ▶ Ten controls wrote into `preferences.json` and were read by nothing:
    // this command took no settings, so a producer who chose FLAC / 96 kHz /
    // 32-bit / master-only got 24-bit WAV stems and MIDI, every time, with
    // nothing saying so. See `prefs::export_settings_in`.
    let settings = wavelyne_app::prefs::export_settings_in(
        store::read_document(store::PREFERENCES_FILE).as_deref(),
    );

    // ⛔⛔ **AND THE FOLDER THEY CHOSE, IF THEY CHOSE ONE.**
    //
    // ⚠ `ExportSettings::folder` is documented *"empty means ask each time"*,
    // and it was ask-every-time regardless — a producer who set a destination
    // was still handed a picker on every export, which reads as the setting not
    // working. ⛔ **The picker is still the answer for an empty setting**, and
    // for a folder that has gone away: a stored path can point at a drive that
    // is not mounted, and silently writing somewhere else would be worse than
    // asking.
    let chosen = if let Some(stored) = settings.stored_folder() {
        stored
    } else {
        let Some(picked) = pick_folder(&app) else {
            return Ok(None);
        };
        picked
    };

    // ⛔⛔ **NO BANKS OF THE SESSION'S, AND NO WORKER OF ITS OWN BUILT HERE** —
    // CRAPP3, CRAPP4 / CRT3.
    //
    // ▶ This handed the render the LIVE `PlayerBank` and `NoteBank` —
    // single-producer, single-consumer rings the playback worker pushes into
    // fifty times a second. The export spliced live audio into its stems,
    // advanced the live streams (Play then started from the wrong place) and
    // left its notes queued to burst out on the next Play. It also built a
    // fresh worker whose slots matched nothing in the mixer it cloned. ⚠
    // `bounce::render` now builds its own worker and its own banks, wired to its
    // own copy of the mixer — a caller cannot hand it the live ones.
    let (mixer, projection) = mixer_snapshot(&audio)?;

    // ⛔ **A COPY of the project, and the lock is given back before rendering.**
    // Every command a producer presses goes through `with_session`; holding it
    // across N offline passes would freeze the window for the whole export, and
    // Wavelyne draws its own titlebar — there is no OS chrome to fall back on.
    let copy = with_session(&project, |session| session.project().clone())?;
    // ⛔⛔ **NOT `chosen.join(copy.name())`** — that is what this line was, and the
    // project name is attacker text that reaches it raw through an adopted
    // snapshot. See `companion::folder_in`, which owns the rule.
    let folder = wavelyne_app::companion::folder_in(&chosen, &copy);

    // ⛔⛔ **TASK-368 — THE EXPORT'S OWN PLUGINS, NEVER THE SESSION'S.** Every
    // export was rendered with `NoVoices`, so every VST 3 and CLAP on the
    // session was missing from every file. ⚠ A sandbox of its own per plugin,
    // started from what the session's instance holds NOW (`offline_plan_now` —
    // asked, not written anywhere), at the export's rate, and closed when
    // `plugins_for_export` drops at the end of this command, whatever happened.
    // An export that writes no audio starts none. ⚠ TASK-368B: the export bar
    // says so while they start (`start_offline_voices`).
    let mut plugins_for_export = if settings.writes.master || settings.writes.stems {
        start_offline_voices(&app, &plugins, &copy, settings.render_rate())
    } else {
        hosting::OfflineVoices::default()
    };

    // ⛔ **The bar a long export needs** — TASK-097A. ⚠ Cleared on EVERY path
    // out, refusals included: an export that failed at file nine would otherwise
    // leave a bar at 37 % for the rest of the session.
    //
    // ⛔ **IA6 — at the rate Settings ▸ Export chose**, which `export_hosted`
    // reads from `settings`; the session's own rate is not the export's.
    let done = wavelyne_app::companion::export_hosted(
        &copy,
        &mixer,
        &projection,
        &folder,
        &settings,
        &mut plugins_for_export,
        &|progress| publish_exporting(&app, &progress),
    );
    publish_exported(&app);
    done.map(Some).map_err(|error| error.to_string())
}

// ── ⛔⛔ DRAGS OUT OF THE DAW — TASK-367 ─────────────────────────────────────
//
// ▶ A track, several tracks or the whole arrangement, dragged to the desktop or
// into another program, as MIDI or as audio with the mix kept. What is dragged
// is `wavelyne_app::dragout`'s; how it leaves the window is Freally MIDI
// Master's `freally-drag`: the native drag source on each platform, the
// prepare/status/start/cancel slot, the spool and the never-delete-audio rule.
//
// ⛔ **Two calls, and the split is the design.** `drag_prepare` renders on a
// thread of `freally-drag`'s and returns at once; the page polls
// `drag_status`; `drag_start` enters the OS drag loop once the files exist.
// ⚠ `drag_start` is the one SYNCHRONOUS command here on purpose: a
// synchronous command runs on the main thread, which is the thread the drag
// has to start on — `DoDragDrop`'s modal loop on Windows, AppKit's main thread
// on macOS, GTK's on Linux. Its loop pumps the window's messages while it
// runs, so the window keeps drawing; the page's `invoke` simply stays
// outstanding until the drop lands.

/// ⛔ **Whose temp folder a drag spools into**: `<temp>/Freally Wavelyne/drag`.
const DRAG_PRODUCT: &str = "Freally Wavelyne";

/// ⛔ **The one drag slot.** `freally-drag` holds a slot per plugin *instance*
/// because a DAW loads a plugin twenty times in one process; Wavelyne is one
/// application per process (`tauri-plugin-single-instance`), and one pointer
/// can only be dragging one thing.
static DRAGS: std::sync::LazyLock<freally_drag::Drags> =
    std::sync::LazyLock::new(|| freally_drag::Drags::new(DRAG_PRODUCT));

/// ⚠ **Not a plugin's standalone.** `freally-drag` refuses a "standalone" on a
/// platform where the process pumps its own queue from inside somebody's
/// window procedure (MIDI Master's baseview standalone did). Wavelyne's queue
/// is tao's event loop, which takes a message dispatched back into it while a
/// command runs.
const DRAG_FROM_A_STANDALONE: bool = false;

/// ⛔ **Whether this build can start an OS file drag at all** — asked by the
/// page before it draws a single handle. A handle that looks draggable and
/// drops nothing is worse than no handle.
///
/// ✅ **Linux too, from `shared-v27`** (TASK-400B, 2026-11-04). A1-10 (review of
/// 2026-10-30) refused a drag out on Linux while `freally-drag` spooled into the
/// shared `/tmp`, where every user on the machine could read a producer's stems
/// and plant a folder where the spool would look. MIDI Master's answer to
/// Wavelyne's ask 12 spools under `$XDG_CACHE_HOME` (else `~/.cache`), each
/// level `0700` and refused unless this user owns it, so the refusal went.
/// `a_drag_out_spools_where_only_this_user_can_read` holds the reason.
#[tauri::command]
fn drag_supported() -> bool {
    freally_drag::supported_in(DRAG_FROM_A_STANDALONE)
}

/// ⛔⛔ **Render what is being picked up, into the spool, on a thread of its
/// own** — and answer at once. `tracks` empty with `whole` is the arrangement.
///
/// ⚠ `async`, because the copy of the project, the mixer and the plugins'
/// states is taken here — off the main thread, which is the one the producer
/// is holding the mouse button down on.
///
/// ⛔⛔ **An audio drag renders with the producer's plugins** (TASK-368): an
/// instance of each of its own, started on the drag's thread from the state
/// the session's instance holds now, exactly as the companion export starts
/// them — never the session's, which belong to the live audio thread.
#[tauri::command(async)]
fn drag_prepare(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    tracks: Vec<String>,
    whole: bool,
    format: String,
) -> Result<(), String> {
    use wavelyne_app::dragout::{self, Subject};

    let subject = if whole {
        Subject::Arrangement
    } else {
        Subject::Tracks(
            tracks
                .iter()
                .map(|track| parse_track(track))
                .collect::<Result<_, _>>()?,
        )
    };
    let copy = with_session(&project, |session| session.project().clone())?;
    match format.as_str() {
        "midi" => DRAGS.prepare(DRAG_FROM_A_STANDALONE, move |_| {
            dragout::midi(&copy, &subject)
                .map(spooled)
                .map_err(|error| error.to_string())
        }),
        "audio" => {
            let settings = wavelyne_app::prefs::export_settings_in(
                store::read_document(store::PREFERENCES_FILE).as_deref(),
            );
            // ⚠ What the companion export renders from, taken the same way.
            let (mixer, projection) = mixer_snapshot(&audio)?;
            // ⛔ B-4: only the plugins the drag's renders read — see
            // `drag_plan`. ⚠ A subject `dragout::audio` will refuse starts
            // none, and the render says why.
            let reading = dragout::tracks_to_start(
                dragout::Session {
                    project: &copy,
                    mixer: &mixer,
                    projection: &projection,
                },
                &subject,
            )
            .unwrap_or_default();
            let plan = drag_plan(&copy, &plugins.scan.resolvable(), &reading, |device| {
                hosted_existing(&plugins, device).and_then(|entry| hosting::capture_one(&entry))
            });
            let drag = AudioDrag {
                project: copy,
                mixer,
                projection,
                subject,
                settings,
                plan,
            };
            DRAGS.prepare(DRAG_FROM_A_STANDALONE, move |progress| {
                drag_audio(drag, hosting::spawn_offline, progress)
            })
        }
        _ => Err("a drag is MIDI or audio".to_owned()),
    }
}

/// ⛔ **What an audio drag renders from** — the copies `drag_prepare` took.
struct AudioDrag {
    project: wavelyne_project::Project,
    mixer: wavelyne_audio::mixer::Mixer,
    projection: wavelyne_app::mixer::Projection,
    subject: wavelyne_app::dragout::Subject,
    settings: wavelyne_app::exporting::ExportSettings,
    plan: hosting::OfflinePlan,
}

/// ⛔⛔ **THE PLUGINS AN AUDIO DRAG STARTS: THE ONES ITS RENDERS READ, AND NO
/// OTHERS** — B-4, review of 2026-10-30.
///
/// ▶ It was the companion export's plan, every switched-on plugin in the
/// project: a round trip to each live instance for its state, then a sandbox
/// of each, for a drag of one track — devices in a switched-off group too.
/// ⛔ `reading` is `dragout::tracks_to_start`, the read set the drag's renders
/// play from; a device on any other track is neither asked for its state nor
/// started, and renders as what it is in those renders — not heard.
fn drag_plan(
    project: &wavelyne_project::Project,
    index: &wavelyne_host::scan::PluginIndex,
    reading: &std::collections::BTreeSet<wavelyne_project::TrackId>,
    live: impl Fn(wavelyne_project::id::DeviceId) -> Option<hosting::Captured> + Sync,
) -> hosting::OfflinePlan {
    let wanted: std::collections::HashSet<wavelyne_project::id::DeviceId> = project
        .tracks()
        .into_iter()
        .filter(|track| reading.contains(&track.id))
        .flat_map(|track| track.chain.devices.iter().map(|device| device.id))
        .collect();
    let mut plan = hosting::offline_plan(project, index, |device| {
        wanted.contains(&device).then(|| live(device)).flatten()
    });
    plan.start.retain(|plugin| wanted.contains(&plugin.device));
    plan.absent.retain(|(device, _)| wanted.contains(device));
    plan
}

/// ⛔⛔ **AN AUDIO DRAG'S RENDERS, ON `freally-drag`'s THREAD** — its plugins
/// started through `spawn` (`hosting::spawn_offline` in the product; a
/// stand-in in the gates).
///
/// ⛔ **Asked whether the drag is still wanted BEFORE a single plugin starts**
/// — B-4. ▶ Each start is a sandbox process and a plugin loaded into it, and
/// they were all started before the first question: a press let go of before
/// the render began still paid for every one.
fn drag_audio(
    drag: AudioDrag,
    spawn: impl Fn(
            &hosting::OfflinePlugin,
        ) -> Result<wavelyne_host::sandbox::Sandbox, wavelyne_host::device::DeviceError>
        + Sync,
    progress: &freally_drag::Progress,
) -> Result<freally_drag::Rendered, String> {
    use wavelyne_app::dragout;
    if !progress.wanted() {
        return Err(dragout::DragError::Cancelled.to_string());
    }
    let rate = dragout::Delivery::of(&drag.settings).sample_rate;
    let mut voices = hosting::OfflineVoices::start(drag.plan, rate, spawn);
    // ⚠ Each file is encoded in memory (`dragout::Delivery`), so the spool is
    // the only place a drag writes.
    dragout::audio(
        dragout::Session {
            project: &drag.project,
            mixer: &drag.mixer,
            projection: &drag.projection,
        },
        &drag.subject,
        &drag.settings,
        &mut voices,
        &|done, total| progress.step(done, total),
    )
    .map(spooled)
    .map_err(|error| error.to_string())
}

/// How the drag is going — `freally_drag::Status`, which the page polls.
#[tauri::command]
fn drag_status() -> freally_drag::Status {
    DRAGS.status()
}

/// The picture under the cursor, as the page drew it.
#[derive(serde::Deserialize)]
struct DragPreview {
    width: u32,
    height: u32,
    /// Straight RGBA, top row first, base64.
    rgba: String,
}

/// ⛔⛔ **Hand the spooled files to the operating system and block until the
/// producer lets go.** Synchronous — see the section's note: the drag starts on
/// the main thread or not at all.
///
/// ⚠ **A picture that will not decode loses the picture, never the drag**: a
/// producer would rather move a file under a plain cursor than not at all.
#[tauri::command]
fn drag_start(
    preview: Option<DragPreview>,
    told: Option<freally_drag::Told>,
) -> Result<freally_drag::Dropped, String> {
    let preview = preview.and_then(|drawn| {
        match freally_drag::from_base64(&drawn.rgba)
            .and_then(|rgba| freally_drag::Preview::new(drawn.width, drawn.height, rgba))
        {
            Ok(picture) => Some(picture),
            Err(error) => {
                eprintln!("[drag] no drag image: {error}");
                None
            }
        }
    });
    DRAGS.start(preview, told)
}

/// ⚠ The press never became a drag: forget what it prepared, and its spool.
#[tauri::command]
fn drag_cancel() {
    DRAGS.cancel();
}

/// ⚠ What `wavelyne_app::dragout` rendered, as `freally-drag` spools it: the
/// plain set, and the Ctrl set beside it.
fn spooled(files: wavelyne_app::dragout::Files) -> freally_drag::Rendered {
    freally_drag::Rendered {
        files: files.files,
        alternative: files.alternative,
    }
}

#[cfg(test)]
mod drag_spool {
    //! ⛔⛔ **THE DRAG'S SPOOL, END TO END** — TASK-367.
    //!
    //! ▶ What `drag_prepare` hands `freally-drag` — `dragout`'s files through
    //! [`super::spooled`] — rendered on `freally-drag`'s own thread and written
    //! into its own spool folder, then read back off the disk from the paths
    //! `drag_start` would hand the operating system. ⚠ A slot of its own under
    //! its own product name, so nothing here touches the application's spool.
    //! ⛔ The physical drop into Explorer or another program is not this — it
    //! is a `Live-To-Do.md` row.

    use std::time::{Duration, Instant};

    use wavelyne_app::dragout::{self, Subject};
    use wavelyne_project::source::{MidiSource, Note};
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AuthorId, NoteId};

    /// A project of one MIDI part: four quarter notes at C3 in bar 1.
    fn one_part() -> (wavelyne_project::Project, wavelyne_project::TrackId) {
        let mut project = wavelyne_project::Project::new(AuthorId::nil(), "Spooled", 0);
        let ppq = u64::from(project.ppq());
        let track = Track::new(TrackKind::Midi, "Bass");
        let id = track.id;
        let mut source = MidiSource::empty("Bass", ppq * 4);
        for beat in 0..4 {
            let note = Note {
                id: NoteId::new(),
                start_tick: beat * ppq,
                length_ticks: ppq / 2,
                pitch: 48,
                velocity: 100,
                release_velocity: 64,
                chance: 100,
                velocity_deviation: 0,
                pan: 0,
                fine: 0,
                channel: 0,
                expression: Default::default(),
                group: 0,
                author: AuthorId::nil(),
            };
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        for (at, gesture) in [
            ops::add_track(track),
            ops::add_midi_source(source),
            ops::place_pattern(id, source_id, 0, ppq * 4, "Verse"),
        ]
        .into_iter()
        .enumerate()
        {
            match project.commit(gesture, i64::try_from(at).unwrap_or(0)) {
                Ok(Some(_)) => {}
                other => panic!("the project refused a fixture gesture: {other:?}"),
            }
        }
        (project, id)
    }

    /// Poll the slot as the page does, until the render has landed.
    fn ready(drags: &freally_drag::Drags) -> freally_drag::Prepared {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            match drags.status() {
                freally_drag::Status::Ready => break,
                freally_drag::Status::Failed { reason } => panic!("the drag refused: {reason}"),
                _ if Instant::now() > until => panic!("the drag never became ready"),
                _ => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        match drags.prepared() {
            Some(prepared) => prepared,
            None => panic!("ready, and nothing prepared"),
        }
    }

    #[test]
    fn a_midi_drag_lands_in_the_spool_as_a_file_wavelyne_reads_back() {
        let (project, id) = one_part();
        let drags = freally_drag::Drags::new("Freally Wavelyne Spool Test");
        let subject = Subject::Tracks(vec![id]);
        let started = drags.prepare(super::DRAG_FROM_A_STANDALONE, move |_| {
            dragout::midi(&project, &subject)
                .map(super::spooled)
                .map_err(|error| error.to_string())
        });
        assert_eq!(started, Ok(()), "a drag source is there to prepare for");

        let prepared = ready(&drags);
        assert_eq!(prepared.paths.len(), 1, "one part, one file");
        assert!(prepared.alternative.is_empty(), "one part has no Ctrl set");
        let path = &prepared.paths[0];
        assert!(
            path.is_absolute(),
            "a drop target is handed an absolute path"
        );
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("Bass.mid")
        );
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => panic!("the spooled file is not on the disk: {error}"),
        };
        let read = match wavelyne_explorer::smf::read(&bytes) {
            Ok(read) => read,
            Err(error) => panic!("the spooled file is not MIDI Wavelyne reads: {error:?}"),
        };
        assert_eq!(read.notes.len(), 4, "every note of the part");
        assert!(read.notes.iter().all(|note| note.key == 48));

        // ⚠ A press that never became a drag takes its spool folder back.
        drags.cancel();
        let Some(dir) = prepared.dir else {
            panic!("a rendered drag is spooled into a folder of its own");
        };
        assert!(!dir.exists(), "the abandoned drag's folder is gone");
    }

    #[test]
    fn an_audio_drag_lands_in_the_spool_as_a_wav() {
        let (project, id) = one_part();
        let mut mixer = wavelyne_audio::mixer::Mixer::new();
        let mut projection = wavelyne_app::mixer::Projection::new();
        projection.apply(&project, &mut mixer);
        let drags = freally_drag::Drags::new("Freally Wavelyne Spool Test Audio");
        let started = drags.prepare(super::DRAG_FROM_A_STANDALONE, move |progress| {
            dragout::audio(
                dragout::Session {
                    project: &project,
                    mixer: &mixer,
                    projection: &projection,
                },
                &Subject::Tracks(vec![id]),
                &wavelyne_app::exporting::ExportSettings::default(),
                &mut wavelyne_audio::mixer::NoVoices,
                &|done, total| progress.step(done, total),
            )
            .map(super::spooled)
            .map_err(|error| error.to_string())
        });
        assert_eq!(started, Ok(()));

        let prepared = ready(&drags);
        assert_eq!(prepared.paths.len(), 1);
        let path = &prepared.paths[0];
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("Bass.wav")
        );
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => panic!("the spooled file is not on the disk: {error}"),
        };
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        drags.cancel();
    }

    // ── Closeout 369.2 ────────────────────────────────────────────────────

    /// ⛔⛔ **A1-10 — A DRAG OUT SPOOLS WHERE ONLY THIS USER CAN READ.** Until
    /// `shared-v27` the drag spooled into the shared `/tmp` on Linux, and
    /// Wavelyne refused a drag out there; the refusal is gone because the
    /// spool moved, so this holds the spool itself (TASK-400B).
    #[test]
    fn a_drag_out_spools_where_only_this_user_can_read() {
        let root = freally_drag::spool_root(super::DRAG_PRODUCT).expect("a plain product name");
        assert!(root.ends_with(std::path::Path::new(super::DRAG_PRODUCT).join("drag")));
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let shared = std::path::Path::new("/tmp");
            assert!(
                !root.starts_with(shared) && !root.starts_with(std::env::temp_dir()),
                "⛔ a drag out spools into {root:?}, which every user on the machine can read"
            );
            let user_cache = std::env::var_os("XDG_CACHE_HOME")
                .map(std::path::PathBuf::from)
                .filter(|path| path.is_absolute())
                .or_else(|| {
                    std::env::var_os("HOME")
                        .map(|home| std::path::PathBuf::from(home).join(".cache"))
                })
                .expect("a home folder");
            assert!(
                root.starts_with(&user_cache),
                "⛔ a drag out spools into {root:?}, not under the user's own cache {user_cache:?}"
            );
        }
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        assert!(
            root.starts_with(std::env::temp_dir()),
            "Windows' %TEMP% and macOS' $TMPDIR are the user's own"
        );
    }

    /// The mixer and projection a session would hold for `project`.
    fn rack(
        project: &wavelyne_project::Project,
    ) -> (
        wavelyne_audio::mixer::Mixer,
        wavelyne_app::mixer::Projection,
    ) {
        let mut mixer = wavelyne_audio::mixer::Mixer::new();
        let mut projection = wavelyne_app::mixer::Projection::new();
        projection.apply(project, &mut mixer);
        (mixer, projection)
    }

    /// One of an export's plugins, as a plan names it.
    fn nova(device: wavelyne_project::id::DeviceId) -> super::hosting::OfflinePlugin {
        super::hosting::OfflinePlugin {
            device,
            name: "Nova".to_owned(),
            format: wavelyne_host::device::PluginFormat::Vst3,
            path: "C:/Plugins/Nova.vst3".to_owned(),
            uid: "com.example.nova".to_owned(),
            state: Vec::new(),
        }
    }

    /// A spawner that counts what it was asked to start, and starts nothing.
    fn counting(
        started: &std::sync::Mutex<Vec<wavelyne_project::id::DeviceId>>,
    ) -> impl Fn(
        &super::hosting::OfflinePlugin,
    ) -> Result<wavelyne_host::sandbox::Sandbox, wavelyne_host::device::DeviceError>
           + Sync
           + '_ {
        move |plugin| {
            if let Ok(mut started) = started.lock() {
                started.push(plugin.device);
            }
            Err(wavelyne_host::device::DeviceError::NotFound(
                plugin.name.clone(),
            ))
        }
    }

    /// ⛔⛔ **B-4 — A DRAG LET GO OF BEFORE IT RENDERS STARTS NO PLUGIN.** It
    /// started every plugin of the plan before asking whether the drag was
    /// still wanted.
    #[test]
    fn a_drag_let_go_of_before_it_renders_starts_no_plugin() {
        let (project, id) = one_part();
        let (mixer, projection) = rack(&project);
        let drag = super::AudioDrag {
            project,
            mixer,
            projection,
            subject: Subject::Tracks(vec![id]),
            settings: wavelyne_app::exporting::ExportSettings::default(),
            plan: super::hosting::OfflinePlan {
                start: vec![nova(wavelyne_project::id::DeviceId::new())],
                absent: Vec::new(),
            },
        };
        let started = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let drags = freally_drag::Drags::new("Freally Wavelyne Spool Test Let Go");
        let (go, gate) = std::sync::mpsc::channel::<()>();
        let (finished, done) = std::sync::mpsc::channel::<()>();
        let counted = std::sync::Arc::clone(&started);
        let prepared = drags.prepare(super::DRAG_FROM_A_STANDALONE, move |progress| {
            // ⚠ Held until the press has been let go of.
            let _ = gate.recv();
            let rendered = super::drag_audio(drag, counting(&counted), progress);
            let _ = finished.send(());
            rendered
        });
        assert_eq!(prepared, Ok(()));
        drags.cancel();
        let _ = go.send(());
        assert!(
            done.recv_timeout(Duration::from_secs(20)).is_ok(),
            "the let-go render never ended"
        );
        let started = started
            .lock()
            .map(|started| started.len())
            .unwrap_or(usize::MAX);
        assert_eq!(started, 0, "⛔ a drag let go of started {started} plugins");
    }

    /// ⛔⛔ **B-4 — A ONE-TRACK DRAG STARTS ONLY THE PLUGINS ON ITS OWN PATH.**
    /// It started every switched-on plugin in the project.
    #[test]
    fn a_one_track_drag_starts_only_the_plugins_on_its_own_path() {
        use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity};
        let identity = PluginIdentity {
            uid: "com.example.nova".to_owned(),
            name: "Nova".to_owned(),
            vendor: "Example".to_owned(),
            version: "1".to_owned(),
        };
        let mut project = wavelyne_project::Project::new(AuthorId::nil(), "Two", 0);
        let ppq = u64::from(project.ppq());
        let mut parts = Vec::new();
        for (at, name) in ["Bass", "Keys"].into_iter().enumerate() {
            let device = Device {
                id: wavelyne_project::id::DeviceId::new(),
                kind: DeviceKind::Vst3 {
                    identity: identity.clone(),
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
            let mut track = Track::new(TrackKind::Midi, name);
            let (id, device_id) = (track.id, device.id);
            track.chain.devices.push(device);
            let mut source = MidiSource::empty(name, ppq * 4);
            let note = Note {
                id: NoteId::new(),
                start_tick: 0,
                length_ticks: ppq,
                pitch: 48,
                velocity: 100,
                release_velocity: 64,
                chance: 100,
                velocity_deviation: 0,
                pan: 0,
                fine: 0,
                channel: 0,
                expression: Default::default(),
                group: 0,
                author: AuthorId::nil(),
            };
            source.notes.insert(note.id, note);
            let source_id = source.id;
            for gesture in [
                ops::add_track(track),
                ops::add_midi_source(source),
                ops::place_pattern(id, source_id, 0, ppq * 4, name),
            ] {
                match project.commit(gesture, i64::try_from(at).unwrap_or(0)) {
                    Ok(Some(_)) => {}
                    other => panic!("the project refused a fixture gesture: {other:?}"),
                }
            }
            parts.push((id, device_id));
        }
        let index = wavelyne_host::scan::PluginIndex {
            plugins: vec![wavelyne_host::scan::ScannedPlugin {
                descriptor: wavelyne_host::device::DeviceDescriptor {
                    identity,
                    format: wavelyne_host::device::PluginFormat::Vst3,
                    path: "C:/Plugins/Nova.vst3".to_owned(),
                    domain: Domain::Instrument,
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
        let (mixer, projection) = rack(&project);
        let subject = Subject::Tracks(vec![parts[0].0]);
        let reading = match dragout::tracks_to_start(
            dragout::Session {
                project: &project,
                mixer: &mixer,
                projection: &projection,
            },
            &subject,
        ) {
            Ok(reading) => reading,
            Err(error) => panic!("the drag refused: {error}"),
        };
        let plan = super::drag_plan(&project, &index, &reading, |_| None);
        let drag = super::AudioDrag {
            project,
            mixer,
            projection,
            subject,
            settings: wavelyne_app::exporting::ExportSettings::default(),
            plan,
        };
        let started = std::sync::Mutex::new(Vec::new());
        let _ = super::drag_audio(
            drag,
            counting(&started),
            &freally_drag::Progress::detached(),
        );
        let started = started.into_inner().unwrap_or_default();
        assert_eq!(
            started,
            vec![parts[0].1],
            "⛔ a drag of the Bass started the plugins of {} tracks",
            started.len()
        );
    }
}

/// ⛔ **Asks for a FOLDER, through the operating system's own picker.**
///
/// ⚠ Blocking, on the calling command's own thread — see [`pick_file`].
fn pick_folder(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    one_dialog(|| {
        file_dialog(app)
            .blocking_pick_folder()
            .and_then(|chosen| chosen.into_path().ok())
    })
}

/// ⛔⛔ **A FILE DIALOG THAT BELONGS TO THE MAIN WINDOW** — H1, review item 9.
///
/// ▶ Every picker opened with no parent: it could fall behind the window, the
/// window stayed live underneath it, and a producer could start a second
/// dialog — or a New, or an Open — while the first was still up. ⚠ Parented,
/// the operating system makes it modal to the window it belongs to.
fn file_dialog(app: &tauri::AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    use tauri_plugin_dialog::DialogExt;
    let builder = app.dialog().file();
    match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => builder.set_parent(&window),
        None => builder,
    }
}

/// ⛔ **Whether a file dialog is up right now** — see [`one_dialog`].
static DIALOG_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// ⛔⛔ **ONE FILE DIALOG AT A TIME** — H1, review item 9.
///
/// ▶ Two could be open at once — a second window, a shortcut — and each wrote
/// its answer over whatever the other had done. ⚠ A second one while the first
/// is up answers `None`, exactly as a cancel does, and the first stays in front
/// of the producer. The flag is released by a guard, so a panic inside the
/// dialog cannot leave every later dialog refused.
fn one_dialog<T>(open: impl FnOnce() -> Option<T>) -> Option<T> {
    struct Up;
    impl Drop for Up {
        fn drop(&mut self) {
            DIALOG_UP.store(false, Ordering::SeqCst);
        }
    }
    if DIALOG_UP.swap(true, Ordering::SeqCst) {
        eprintln!("[dialog] one is already open; this one was not");
        return None;
    }
    let _up = Up;
    open()
}

/// ⛔⛔ **WHAT A DIALOG WAS OPENED OVER** — H1, review item 9.
///
/// ▶ A dialog is seconds or minutes of the producer choosing, and the project
/// can change under it: a peer's edit, a recovery accepted in another window, a
/// room's snapshot adopted. ⚠ Save As then wrote whichever project existed when
/// the dialog CLOSED, and Open discarded edits made while it was up without a
/// word. See [`still_over`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DialogOver {
    /// Which project.
    project: wavelyne_project::id::ProjectId,
    /// ⛔ **Which REPLACEMENT of it** — final review B, item 13
    /// (`Session::generation`). ▶ The id alone missed a room's snapshot of the
    /// same song adopted, or a recovery of it accepted, while Save As was up:
    /// both keep the id. ⚠ Every replacement moves this, and no edit does.
    generation: u64,
    /// ⛔ **The last edit THIS producer made** — its id and its stamp, which a
    /// merged drag moves too. ⚠ A peer's edit does not move it (final review
    /// B, item 13): it used to be where the whole log stood, and in a busy
    /// room that moves every second, so File ▸ Open was refused every time.
    own: Option<(wavelyne_project::id::OpId, u64)>,
    /// Whether it held unsaved work.
    dirty: bool,
}

/// The project a dialog is about to be opened over.
fn dialog_over(project: &tauri::State<'_, Project>) -> Result<DialogOver, String> {
    with_session(project, |session| session_over(session))
}

/// ⛔ **What [`dialog_over`] notes, read from the session itself** — the half
/// its gate drives with real sessions.
fn session_over(session: &Session) -> DialogOver {
    let me = session.author();
    DialogOver {
        project: session.project().id(),
        generation: session.generation(),
        own: session
            .project()
            .log()
            .operations()
            .iter()
            .rev()
            .find(|operation| operation.author == me)
            .map(|operation| (operation.id, operation.lamport)),
        dirty: session.dirty(),
    }
}

/// ⛔⛔ **WHETHER WHAT A DIALOG WAS FOR STILL APPLIES** — H1, review item 9.
///
/// ⛔ Refused, with the sentence the producer reads, when the project was
/// REPLACED while the dialog was up — a different project, or the same one
/// replaced (final review B, item 13) — because whatever it was for belonged
/// to the one that is gone. ⚠ `keeps_edits` is for a dialog whose answer
/// replaces the project (Open): there, unsaved work THIS producer made while it
/// was up would be lost without the question the page asked before it opened.
/// ⛔ A peer's edit does not refuse it: that edit lives on in the room, and
/// refusing for it meant Open never worked in a busy one.
fn still_over(before: DialogOver, now: DialogOver, keeps_edits: bool) -> Result<(), String> {
    if now.project != before.project || now.generation != before.generation {
        return Err(
            "The project was replaced while the dialog was open, so nothing was done — try again."
                .to_owned(),
        );
    }
    if keeps_edits && now.own != before.own && now.dirty {
        return Err(
            "The project changed while the dialog was open — save or discard those changes, \
             then open again."
                .to_owned(),
        );
    }
    Ok(())
}

/// ⛔ **Asks for one file, through the operating system's own picker**,
/// offering only `extensions` under the filter name `filter`.
///
/// ⚠ **Blocking, on whatever thread the calling command runs on**, and these
/// helpers change neither: a synchronous `#[tauri::command]` runs on the thread
/// that received the message, which is the UI thread (see `preview_device` and
/// `arrangement_peaks`), and an `(async)` one on the runtime's pool. This used
/// to say a sync command "already runs off the main thread", which it does
/// not. `None` is a producer who cancelled, never an error.
///
/// ⛔⛔ **SO EVERY CALLER IS `(async)` — IT6.** `tauri-plugin-dialog` 2.7's
/// `blocking_*` hands the dialog to `run_on_main_thread` and then waits on a
/// channel. Called ON the main thread, that is the main thread waiting on
/// itself: on Windows the window stops pumping for as long as the dialog is
/// up, and on macOS — where the panel is driven by the main run loop — it is a
/// deadlock. `tests/the_app_hosts_its_plugins.rs` refuses a synchronous caller.
fn pick_file(
    app: &tauri::AppHandle,
    filter: &str,
    extensions: &[&str],
) -> Option<std::path::PathBuf> {
    one_dialog(|| {
        file_dialog(app)
            .add_filter(filter, extensions)
            .blocking_pick_file()
            .and_then(|chosen| chosen.into_path().ok())
    })
}

/// ⛔ **Several files at once** — [`pick_file`]'s rules, for *Add samples…*
/// (TASK-380D). ⚠ Empty is a producer who cancelled, never an error.
fn pick_files(
    app: &tauri::AppHandle,
    filter: &str,
    extensions: &[&str],
) -> Vec<std::path::PathBuf> {
    one_dialog(|| {
        file_dialog(app)
            .add_filter(filter, extensions)
            .blocking_pick_files()
            .map(|chosen| {
                chosen
                    .into_iter()
                    .filter_map(|each| each.into_path().ok())
                    .collect::<Vec<_>>()
            })
    })
    .unwrap_or_default()
}

/// ⛔ **Asks where to write one file**, suggesting `name` — see [`pick_file`]
/// for the thread it blocks.
fn pick_save_as(
    app: &tauri::AppHandle,
    filter: &str,
    extensions: &[&str],
    name: &str,
) -> Option<std::path::PathBuf> {
    one_dialog(|| {
        file_dialog(app)
            .add_filter(filter, extensions)
            .set_file_name(name)
            .blocking_save_file()
            .and_then(|chosen| chosen.into_path().ok())
    })
}

/// ⛔ **The facts the session card is allowed to know** — TASK-121, § F-31.
///
/// ⚠ See `wavelyne_app::sessioncard`: the answer type has **no `String` field at
/// all**, so a path, a sample name or a track name cannot travel on it. That is
/// the defence, and it is a type rather than a check.
#[tauri::command]
fn session_card_facts(
    project: tauri::State<'_, Project>,
) -> Result<wavelyne_app::sessioncard::SessionCardFacts, String> {
    with_session(&project, |session| {
        wavelyne_app::sessioncard::facts(session.project())
    })
}

/// ⛔⛔ **What the timelapse dialog shows before anything is written** —
/// TASK-120, FR-060, § F-25.
///
/// ⚠ **Read-only, and it costs one replay.** `derive_chapters` applies every
/// operation to a shadow project; a session with a hundred thousand operations
/// pays for that here rather than at the moment the producer presses Export.
/// ⛔ The producer's own project is never touched — see `timelapse.rs`.
#[tauri::command(async)]
fn timelapse_plan(
    project: tauri::State<'_, Project>,
    options: wavelyne_app::timelapse::TimelapseOptions,
) -> Result<wavelyne_app::timelapse::TimelapsePlan, String> {
    // ⛔ **A COPY, and the lock is given back before the replay.** Wavelyne
    // draws its own titlebar, so a command that holds the session lock across a
    // long walk freezes a window with no OS chrome to fall back on — the same
    // rule `export_companion` states.
    let copy = with_session(&project, |session| session.project().clone())?;
    Ok(wavelyne_app::timelapse::plan(&copy, options))
}

/// ⛔⛔ **Writes the timelapse, derived from the operation log** — TASK-120.
///
/// ⛔ **There is no capture loop and there must never be one.** Every frame is
/// rebuilt from the log at this moment; nothing was recorded while the producer
/// worked, which is why this works for a session nobody thought to record.
///
/// ⚠ `labels` arrives already translated, indexed by the chapter's position in
/// the plan the page was shown. Rust has no locale and the eighteen catalogues
/// live on the page's side of the seam.
#[tauri::command(async)]
fn timelapse_export(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
    options: wavelyne_app::timelapse::TimelapseOptions,
    labels: Vec<String>,
) -> Result<Option<wavelyne_app::timelapse::TimelapseReport>, String> {
    let copy = with_session(&project, |session| session.project().clone())?;
    // ⛔ The product's one scrub — see `takewire::safe_stem`. The project name
    // is attacker text: it reaches here raw through an adopted snapshot.
    let stem = wavelyne_app::takewire::safe_stem(
        copy.name(),
        wavelyne_app::takewire::MAX_TAKE_NAME_CHARS,
        "timelapse",
    );
    let Some(chosen) = pick_save_as(
        &app,
        "Animated PNG",
        &["png"],
        &format!("{stem}-timelapse.png"),
    ) else {
        // ⚠ Cancelling is not a failure.
        return Ok(None);
    };
    wavelyne_app::timelapse::write(&copy, options, &labels, &chosen)
        .map(Some)
        .map_err(|error| error.to_string())
}

/// ⛔ **Writes the rendered card where the producer chooses.**
///
/// ⚠ **`suggested` is reduced to a bare file stem HERE, in Rust**, before it
/// reaches the picker. The page cannot express a directory: every separator and
/// every dot is stripped, so a card cannot be talked into writing outside the
/// folder the producer picked. ⛔ § F-31 also forbids uploading anything, and
/// nothing in this path can — it writes a local file and returns.
#[tauri::command(async)]
fn session_card_save(
    app: tauri::AppHandle,
    png: Vec<u8>,
    suggested: String,
) -> Result<Option<String>, String> {
    // ⛔⛔ **`takewire::safe_stem`, not a fourth spelling of it.** That function's
    // own header says it consolidated this call site — and it did not: the copy
    // that stayed here used `is_ascii_alphanumeric`, so **every non-Latin project
    // name scrubbed to nothing** and a Japanese producer's card was always called
    // `session-card`, in a product that ships eighteen locales. ⚠ A doc comment
    // claiming a consolidation is not a consolidation; the call is.
    let stem = wavelyne_app::takewire::safe_stem(
        &suggested,
        wavelyne_app::takewire::MAX_TAKE_NAME_CHARS,
        "session-card",
    );
    let Some(chosen) = pick_save_as(&app, "PNG image", &["png"], &format!("{stem}.png")) else {
        // ⚠ Cancelling is not a failure.
        return Ok(None);
    };
    std::fs::write(&chosen, &png).map_err(|error| error.to_string())?;
    Ok(Some(chosen.display().to_string()))
}

/// ⛔⛔ **THE SHEETS' PDF, SAVED WHERE THE PRODUCER CHOOSES** — Phase M4, TASK-396.
///
/// The page makes the PDF (`src/pdf/`) and sends its bytes as the request's **raw body** —
/// ⛔ **and nothing else**: no path, no name, no argument a path could ride in. A request that
/// carries arguments is refused, and so is a body that is not a PDF made whole, empty, or past
/// the bound (`wavelyne_app::sheetpdf`). The file is named from the project's own name,
/// scrubbed; where it goes is the producer's answer to the operating system's own dialog.
///
/// ⛔ **`(async)`**: a dialog never opens on the main thread (see [`pick_file`]). ⚠ Cancelling
/// is not a failure: `None`, and the page says nothing.
///
/// ⛔ **Written through the product's one hardened writer** (`wavelyne_project::io::
/// write_atomic`: an unguessable `O_EXCL` sibling, `sync_all`, then the rename), so a disk that
/// fills halfway leaves the producer's old file rather than half a PDF, and nothing already
/// beside it — a planted link — is written through. ⚠ `SECURITY.md` states that rule for every
/// path somebody chose; a second writer would make that statement false.
#[tauri::command(async)]
fn sheets_pdf_save(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    use wavelyne_app::sheetpdf::{self, Body};
    let body = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => Body::Bytes(bytes),
        tauri::ipc::InvokeBody::Json(_) => Body::Arguments,
    };
    let bytes = sheetpdf::accept(body).map_err(|refusal| refusal.to_string())?;
    let name = with_session(&project, |session| {
        sheetpdf::file_name(session.project().name())
    })?;
    let Some(chosen) = pick_save_as(&app, "PDF", &["pdf"], &name) else {
        return Ok(None);
    };
    wavelyne_project::io::write_atomic(bytes, &chosen).map_err(|error| error.to_string())?;
    Ok(Some(chosen.display().to_string()))
}

/// ⛔ **THE SHEETS PRINTED, THROUGH THE WEBVIEW'S OWN PRINT** — Phase M4, TASK-396.
///
/// The page lays its print-only pages out first (`src/pdf/print.ts`); this asks the window that
/// called to print: WebView2's and WebKitGTK's own print dialog, and on macOS the WKWebView's
/// print operation, which a page's `window.print()` alone never reaches. ⚠ It only posts the
/// request to the window's event loop and returns; the dialog is the webview's.
#[tauri::command]
fn sheets_print(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|error| error.to_string())
}

/// Opens the file manager with a file **selected**, not merely its folder.
///
/// ⚠ Three different incantations, and none of them is `open_path`: selecting a
/// file is a different verb from opening a folder, and the folder-only fallback
/// at the end is what a desktop with neither Explorer nor Finder gets.
fn reveal_path(path: &std::path::Path) -> Result<(), String> {
    // ⚠ `spawn`, not `output`: the file manager keeps running after Wavelyne stops
    // caring, and waiting on it would block this command for as long as the
    // window is open.
    #[cfg(windows)]
    {
        // ⚠ `/select,` takes the path as one argument with no space after the
        // comma. Explorer is the one caller here that does not want quoting.
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        // ⚠ There is no portable "select this file" on Linux, so the folder is
        // opened instead. A folder that opens beats a button that does nothing.
        let folder = path.parent().unwrap_or(path);
        open_path(&folder.to_string_lossy())
    }
}

/// Returns what build the front end is running inside.
#[tauri::command]
fn build_info() -> BuildInfo {
    BuildInfo::current()
}

// ── ⛔⛔ THE AUTO-UPDATER — TASK-128, § F-32 ─────────────────────────────────
//
// ▶ **The one outbound connection this binary makes**, and the single exception
// to charter rule 3. The policy — *may a request happen at all* — is
// `wavelyne_app::update` and is tested without a socket; what is here is the
// plumbing that carries it out and the state that holds one checked update
// between the check and the install.
//
// ⛔ **There is no `updater` capability and the page cannot reach the plugin.**
// The plugin's own JavaScript bridge would need a permission grant; Wavelyne
// grants none, exactly as `tauri-plugin-dialog` is used from Rust only. So the
// only ways to open this socket are the two commands below, and both go through
// `may_check`.

/// The update this session has been offered, between the check and the install.
///
/// ⛔ **Held rather than re-fetched.** Re-running the check inside *Install*
/// would be a second request the producer never asked for, and — worse — it
/// could install a *different* build from the one whose version, notes and size
/// they were shown and agreed to.
#[derive(Default)]
struct OfferedUpdate(Mutex<Option<tauri_plugin_updater::Update>>);

/// Where the manifest is fetched from, for the disclosure in Settings.
///
/// ⛔ **Read from Rust rather than written in the page.** § F-32 requires the
/// endpoint to be disclosed; a second copy of the URL in TypeScript is a second
/// thing that can be stale, and the stale one would be the one on screen.
#[tauri::command]
fn update_endpoint() -> &'static str {
    wavelyne_app::update::MANIFEST_ENDPOINT
}

/// ⛔⛔ **Asks whether there is a newer build — or refuses to ask.**
///
/// ⚠ **The refusal is checked here, against the stored document**, not in the
/// page and not from an argument. See `wavelyne_app::update::may_check`: a
/// `launch` reason with the toggle off returns `Refused` **before** an updater
/// is built, so no socket is opened, no DNS lookup happens and nothing is sent.
///
/// ⚠ `Refused` is a returned state rather than an `Err`, because "you have the
/// toggle off" and "the request failed" are different things to be told.
#[tauri::command]
async fn update_check(
    app: tauri::AppHandle,
    reason: wavelyne_app::update::CheckReason,
    offered: tauri::State<'_, OfferedUpdate>,
) -> Result<wavelyne_app::update::UpdateCheck, String> {
    use wavelyne_app::update::{UpdateCheck, UpdateOffer};

    // ⛔ FIRST, and before anything that could touch the network.
    let document = store::read_document(store::PREFERENCES_FILE);
    if !wavelyne_app::update::may_check(reason, document.as_deref()) {
        return Ok(UpdateCheck::Refused);
    }

    let updater =
        tauri_plugin_updater::UpdaterExt::updater(&app).map_err(|error| error.to_string())?;
    let found = updater.check().await.map_err(|error| error.to_string())?;

    let Some(update) = found else {
        // ⚠ Clear the previous offer: an *Install* pressed after a check that
        // came back clean must not install a build the last check found.
        if let Ok(mut slot) = offered.0.lock() {
            *slot = None;
        }
        return Ok(UpdateCheck::UpToDate);
    };

    // ⚠ **One document, read twice, never re-serialised.** `raw_json` is the
    // manifest the plugin fetched and is already a `serde_json::Value`; both
    // the date and the size come out of that one value rather than out of two
    // sources that could disagree about which release this is.
    let offer = UpdateOffer {
        version: update.version.clone(),
        date: wavelyne_app::update::declared_date(&update.raw_json),
        notes: update.body.clone().unwrap_or_default(),
        declared_bytes: wavelyne_app::update::declared_size(&update.raw_json, &update.target),
    };

    if let Ok(mut slot) = offered.0.lock() {
        *slot = Some(update);
    }
    Ok(UpdateCheck::Found(offer))
}

/// ⛔⛔ **Downloads, verifies and installs the update the producer agreed to.**
///
/// ⚠ **It can only install something a check already offered.** With nothing in
/// the slot this is an error naming that, rather than a check the producer did
/// not ask for — which is the difference between "install what I was shown" and
/// "go and find something".
///
/// ⛔ The MiniSign verification is the plugin's, against the public key in
/// `tauri.conf.json`. A signature that does not verify is an `Err` the producer
/// sees; there is no path here that skips it, and `updater_signature.rs` drives
/// the same verifier against the same shipped key.
#[tauri::command]
async fn update_install(
    app: tauri::AppHandle,
    offered: tauri::State<'_, OfferedUpdate>,
) -> Result<(), String> {
    // ⚠ Taken out of the slot rather than borrowed across the await: the lock
    // is a `std::sync::Mutex` and must not be held over one.
    let update = {
        let mut slot = offered
            .0
            .lock()
            .map_err(|_| "the update slot was poisoned".to_owned())?;
        slot.take()
    };
    let Some(update) = update else {
        return Err("no update has been offered — check for one first".to_owned());
    };

    // ⛔⛔ **PUT IT BACK IF THE DOWNLOAD FAILS.** The offer was taken out of the
    // slot above so the lock is not held across the await — and on any failure
    // (a dropped connection, a full disk, a signature that did not verify) the
    // `?` used to carry it away with the error. The page went to `failed`, the
    // *Install* button is inside the `found` block, and the offer the producer
    // had just reviewed was gone from both sides: retrying meant pressing
    // *Check for updates* again, which is a second request and a second
    // manifest fetch — the exact thing this slot exists to avoid.
    if let Err(error) = update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
    {
        if let Ok(mut slot) = offered.0.lock() {
            *slot = Some(update);
        }
        return Err(error.to_string());
    }

    // ⚠ Windows never reaches this line — the NSIS/MSI installer exits the
    // application itself. macOS and Linux do, and an update that has been
    // written but not run is an update the producer will believe did not
    // happen.
    app.restart();
}

/// Minimises the window.
#[tauri::command]
fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|error| error.to_string())
}

/// Maximises the window, or restores it if it is already maximised.
///
/// ⚠ One command rather than two. The button is a toggle and the glyph it draws
/// (□ or ❐) follows the same state, so splitting this in two would give the
/// front end two ways to disagree with itself about which one to show.
#[tauri::command]
fn window_toggle_maximize(window: WebviewWindow) -> Result<bool, String> {
    let maximized = window.is_maximized().map_err(|error| error.to_string())?;
    if maximized {
        window.unmaximize().map_err(|error| error.to_string())?;
    } else {
        window.maximize().map_err(|error| error.to_string())?;
    }
    // ⛔ **Asked again, not assumed.** `WindowControls` relies on this being
    // the state the window *reached*: a tiling window manager or a fixed-size
    // window can refuse, and answering `!maximized` leaves the glyph and the
    // label showing the opposite of what is on screen until something else
    // happens to poll.
    window.is_maximized().map_err(|error| error.to_string())
}

/// Is the window maximised right now?
#[tauri::command]
fn window_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    window.is_maximized().map_err(|error| error.to_string())
}

/// Closes the window, which ends the application.
#[tauri::command]
fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|error| error.to_string())
}

/// Hands the window to the operating system's own move loop.
///
/// ⛔ This is what makes **aero-snap and macOS full-screen keep working** on a
/// borderless window. Moving the window ourselves from `mousemove` deltas is
/// the obvious implementation and it silently deletes snapping, the half-screen
/// drag, and the shake-to-minimise gesture — none of which are ours to
/// reimplement.
#[tauri::command]
fn window_start_drag(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|error| error.to_string())
}

/// Reads this machine's stored front-end preferences, or `None` on a first run.
///
/// ⚠ The *shape* of the document is the front end's, not this crate's. Wavelyne
/// stores it and guarantees the write is atomic; `src/state/preferences.ts`
/// owns what is in it and validates every field on the way back in, because a
/// file on disk that a user can edit is untrusted input like any other.
#[tauri::command]
fn preferences_read() -> Option<String> {
    store::read_document(store::PREFERENCES_FILE)
}

/// Writes this machine's front-end preferences.
///
/// ⛔⛔ **A PATCH, MERGED ONE KEY AT A TIME, UNDER ONE LOCK** — CRS4/CRB3, RC
/// review of 2026-09-24. ▶ This replaced the file with what the page sent, and
/// every window is its own webview with its own copy — so a detached panel's
/// write put back the theme it had read at launch over the one just chosen in
/// the main window. ⚠ The page now sends only the keys it changed;
/// `prefs::merge_patch` sets those and leaves every other key as it is on disk
/// — Rust's own `window` and `splashSeen` included — and
/// `store::update_document` makes the read and the write one step against the
/// other writers of this file.
///
/// ⛔ **And every other window is told** — the `prefs` counter on the meter
/// snapshot, the way the seam's is, so a window re-reads the document when it
/// changes rather than only when it is focused.
///
/// ⛔ **And the engine takes the interface sounds' switch from what was
/// written** — `interfaceSounds`, read out of the merged document itself
/// (`wavelyne_app::uisfx::on_in`), so Settings' On/Off reaches the engine on
/// the write that stores it, from whichever window wrote it.
#[tauri::command]
fn preferences_write(
    project: tauri::State<'_, Project>,
    audio: tauri::State<'_, Audio>,
    document: String,
) -> Result<(), String> {
    let mut refused = false;
    let mut sounds_on = None;
    store::update_document(store::PREFERENCES_FILE, |on_disk| {
        let merged = wavelyne_app::prefs::merge_patch(&document, on_disk);
        refused = merged.is_none();
        sounds_on = merged
            .as_deref()
            .map(|text| wavelyne_app::uisfx::on_in(Some(text)));
        merged
    })
    .map_err(|error| error.to_string())?;
    if refused {
        return Err("the preferences document was not a JSON object".to_owned());
    }
    if let Some(on) = sounds_on {
        audio.controls.ui_sounds.set_on(on);
    }
    project.with_signals(|signals| signals.prefs = signals.prefs.wrapping_add(1));
    Ok(())
}

/// ⛔⛔ **SETTINGS ▸ EXPORT'S FOLDER, CHOSEN IN THE OPERATING SYSTEM'S OWN PICKER**
/// (Gemini's review, S-8).
///
/// ▶ The folder was a text field any page could write, so a script could send
/// every export somewhere nobody chose, or to a network share whose asking
/// hands over the producer's NetNTLMv2 hash. `preferences_write` now keeps a
/// page's folder out (`window::merge_preferences`, which lets it only clear the
/// folder to *ask each time*); this is the one writer, and it writes only a
/// folder the producer picked, on this machine (`ExportSettings::stored_folder`'s
/// rule). It acts at once, as Settings' other actions do. `None` is the picker
/// cancelled; nothing is written then.
#[tauri::command(async)]
fn export_folder_choose(
    app: tauri::AppHandle,
    project: tauri::State<'_, Project>,
) -> Result<Option<String>, String> {
    let Some(picked) = pick_folder(&app) else {
        return Ok(None);
    };
    let folder = picked.to_string_lossy().into_owned();
    let settings = wavelyne_app::exporting::ExportSettings {
        folder: folder.clone(),
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    if settings.stored_folder().is_none() {
        // ⚠ A keyed refusal, said in the producer's language (`src/lib/refusal.ts`).
        return Err(r#"{"key":"export.folderNotLocal","args":{}}"#.to_owned());
    }
    store::update_document(store::PREFERENCES_FILE, |on_disk| {
        wavelyne_app::prefs::set_export_folder(on_disk, &folder)
    })
    .map_err(|error| error.to_string())?;
    project.with_signals(|signals| signals.prefs = signals.prefs.wrapping_add(1));
    Ok(Some(folder))
}

/// Every crash report on this machine, newest first.
#[tauri::command]
fn crash_list() -> Vec<CrashReport> {
    crash::list()
}

/// Writes a report for a React render throw, and hands back **the report**.
///
/// ⚠ The application is still running when this is called. The audio thread
/// runs none of the code that failed, so playback keeps going and the project
/// keeps its state — the user experiences this as "the panel went blank".
///
/// ⛔ **It returns the composed, redacted text rather than the file name, and
/// that is a privacy fix rather than a convenience.** The front end has the raw
/// error; redaction lives here. When the dialog built its own copy from the raw
/// props, the version on disk was redacted and the version the user copied,
/// downloaded and pasted into a public GitHub issue was not — under a banner
/// promising it contained no file paths. One report, composed once, is the only
/// arrangement in which that promise is checkable.
#[tauri::command]
fn crash_write_page(message: String, detail: String) -> Result<String, String> {
    crash::write(CrashKind::Page, &message, &detail).map_err(|error| error.to_string())?;
    Ok(crash::compose(CrashKind::Page, &message, &detail))
}

/// The splash has finished: record it, close that window, show the application.
///
/// ⛔ **This is the only way the main window becomes visible on a run that
/// plays the splash**, which is why `main.rs` also arms a watchdog — see
/// `hand_over`. A page that threw before reaching this call would otherwise
/// leave a running application with no window at all.
#[tauri::command]
fn splash_finished(app: tauri::AppHandle) {
    hand_over(&app);
}

/// Closes the splash window if it is still open and shows the application.
///
/// ⚠ Idempotent on purpose: the page calls it when the animation ends and a
/// timer calls it if the page never does. Whichever arrives first wins and the
/// second is a no-op.
fn hand_over(app: &tauri::AppHandle) {
    if let Some(splash) = app.get_webview_window(SPLASH_WINDOW) {
        let _ = splash.close();
    }

    // ⛔⛔ **AND THE NATIVE ONE ON macOS — TASK-134A.** ⚠ `take()` rather than a
    // borrow: `Splash::close` consumes itself precisely so that the page's
    // hand-off and the watchdog cannot both close the same `NSWindow`, and
    // whichever arrives second finds an empty slot.
    #[cfg(target_os = "macos")]
    NATIVE_SPLASH.with(|slot| {
        if let Some(splash) = slot.borrow_mut().take() {
            splash.close();
        }
    });

    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    // ⚠ Already visible means this has run: do not re-show, re-focus or write
    // the flag twice.
    if window.is_visible().unwrap_or(false) {
        return;
    }

    // ⛔ Recorded here rather than in the splash page. The splash is a second
    // document in a second window; letting it write `preferences.json` would
    // make it a third writer of a file two processes already share, and it would
    // carry none of the front end's keys — so its write would drop them.
    //
    // ⛔ CRS4: through `update_document`, so this read-modify-write cannot
    // interleave with the page's own write of the same file.
    let _ = store::update_document(store::PREFERENCES_FILE, |existing| {
        wavelyne_app::prefs::merge_flag(existing, SPLASH_SEEN, true)
    });

    let _ = window.show();
    let _ = window.set_focus();

    // ⛔⛔ TASK-408A: and the panel windows that were open when Wavelyne last
    // closed, now that the main window is up — never under the splash. See
    // [`panels_reopen`].
    let now = REOPENING
        .lock()
        .map(|mut held| held.hand_over())
        .unwrap_or_default();
    reopen_panels(app, now);
}

/// Brings the running Wavelyne to the front, because a second one just tried to start.
///
/// ⛔ **A second launch must never die silently.** A double-click that appears
/// to do nothing is a bug report, and the user's very next move is to
/// double-click again — so the one process that already exists has to *visibly*
/// answer for the one that did not.
///
/// ⛔ **It never calls `show()` on the main window, and that is the whole
/// subtlety here.** `main` starts hidden and stays hidden until `hand_over`
/// runs (see `tauri.conf.json` § `visible: false`); showing it from here would
/// put a half-drawn application on screen underneath the splash and race the
/// hand-over for the window that ends up focused. So this focuses whichever
/// window is *already* visible: the splash while it is playing, `main` after.
///
/// ⚠ The order of `unminimize` and `set_focus` matters; the reason is at the
/// call site.
fn focus_existing(app: &tauri::AppHandle) {
    // ⚠ The rule itself is in `wavelyne_app::window`, where it is pure and can be
    // tested without a window — the two cases that matter ("the splash is up
    // and `main` is hidden" and "neither exists yet") cannot be produced on a
    // CI runner. This half supplies the real visibility and maps the answer
    // back to a label.
    let visible = |label: &str| {
        app.get_webview_window(label)
            .and_then(|window| window.is_visible().ok())
            .unwrap_or(false)
    };

    let label =
        match wavelyne_app::window::focus_target(visible(SPLASH_WINDOW), visible(MAIN_WINDOW)) {
            FocusTarget::Splash => SPLASH_WINDOW,
            FocusTarget::Main => MAIN_WINDOW,
            // ⛔ Raise nothing. See `FocusTarget::Neither`.
            FocusTarget::Neither => return,
        };

    let Some(window) = app.get_webview_window(label) else {
        return;
    };

    // ⚠ `unminimize` before `set_focus`, in that order. A minimised window that
    // is only focused stays minimised on Windows — the taskbar button
    // highlights and nothing appears, which looks exactly like the silent death
    // this exists to prevent.
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// ⛔ **A picture of Wavelyne's own window on the clipboard, for a report** (the
/// owner, 2026-12-03: *"as long as the subject line, app name, image, etc. is
/// the same on both"*). Taken when the person opens a GitHub issue or a Gmail
/// draft from the report dialog, with the dialog stepped aside; `true` when it
/// is there. Never the screen, never another program's window, nothing sent.
/// Windows only: elsewhere `false`, and the clipboard is untouched.
#[tauri::command]
fn report_picture(window: tauri::WebviewWindow) -> bool {
    #[cfg(windows)]
    {
        window
            .hwnd()
            .is_ok_and(|hwnd| freally_window_picture::copy_window(hwnd.0 as isize))
    }
    // ⚠ Called here too (it is `false` off Windows), so the crate is used on
    // every platform `unused_crate_dependencies` is checked on.
    #[cfg(not(windows))]
    {
        let _ = window;
        freally_window_picture::copy_window(0)
    }
}

/// Opens the crash folder in the platform's file manager.
///
/// ⛔ **Wavelyne makes no network request here and never does.** This spawns the
/// operating system's own file manager, which is the same mechanism every
/// application uses and is what keeps the "nothing phones home" claim true.
#[tauri::command]
fn crash_open_folder() -> Result<(), String> {
    let dir = store::crash_dir().ok_or("this machine has no data directory")?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    open_path(&dir.to_string_lossy())
}

/// Opens the folder takes are written into.
///
/// ⛔ **Because "where did my recording go" is what makes Phase 2 untestable.**
/// There is no arrangement view to draw a clip in yet — that is TASK-045 to
/// TASK-047 — so a take IS a file on disk, and a file a producer cannot find is
/// indistinguishable from a recording that never happened.
///
/// ⚠ Same shape as `crash_open_folder`: the path is built HERE from the app's
/// own data directory and never accepted from the front end, so there is no
/// caller-supplied string reaching the platform opener.
#[tauri::command]
fn takes_open_folder() -> Result<(), String> {
    let dir = wavelyne_app::takes_dir().ok_or("this machine has no writable takes folder")?;
    open_path(&dir.to_string_lossy())
}

/// Hands a URL to the user's browser or mail program.
///
/// ⛔ **Wavelyne never makes the request.** F-28's pre-filled report e-mail
/// (once a GitHub issue, to a repository that never existed) hands the text to
/// the mail program through a `mailto:` URL, and an `https:` link goes to the
/// browser; they are what talk to anyone. That is exactly what keeps the
/// no-HTTP-client-outside-`wavelyne-link` gate honest and the charter's third rule
/// true.
#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    // ⛔ Only `https:`, and the crash reporter's one `mailto:`. A `file:` or a
    // shell-interpretable string reaching the platform opener is arbitrary
    // local execution, and the URL comes from the front end — the rule and its
    // tests are `wavelyne_app::external::may_open`.
    if !wavelyne_app::external::may_open(&url) {
        return Err("only https URLs and the report e-mail may be opened".to_owned());
    }
    open_path(&url)
}

/// Spawns the platform's opener. ⚠ No shell: the argument is passed as an
/// argument, never concatenated into a command line.
fn open_path(target: &str) -> Result<(), String> {
    // ⚠ `explorer` returns a non-zero exit code even on success, which is why
    // the status is never checked — only that the spawn itself worked.
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Every display's usable rectangle, as `wavelyne-app` wants them.
///
/// ⚠ An error from the windowing system comes back as an empty list, and
/// `WindowGeometry::is_usable_on` treats that as "do not restore". Opening
/// centred because we could not ask is the safe failure; opening onto a
/// remembered coordinate we could not check is the unsafe one.
fn displays(window: &WebviewWindow) -> Vec<DisplayBounds> {
    displays_by(window, |monitor| {
        bounds(*monitor.position(), *monitor.size())
    })
}

/// ⚠ Every display, each read by `rect_of` — its whole screen ([`displays`])
/// or its work area ([`work_areas`]). An error is an empty list.
fn displays_by(
    window: &WebviewWindow,
    rect_of: impl Fn(&tauri::Monitor) -> DisplayBounds,
) -> Vec<DisplayBounds> {
    window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(rect_of)
        .collect()
}

/// A rectangle the windowing system gave, as `wavelyne-app` wants it.
const fn bounds(position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> DisplayBounds {
    DisplayBounds {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    }
}

/// What the window is doing right now, ready to be stored.
///
/// ⛔⛔ **THE SIZE IS THE INNER SIZE — THE ONE `set_size` PUTS BACK** (the
/// closeout's release-window probe, 425.5b). ▶ It was `outer_size()`: the
/// frame Windows keeps around even a borderless window (its resize border)
/// came with it, and [`restore_geometry`] and `place_panel_window` restore
/// through `set_size`, which sets the INNER size — so every window reopened at
/// launch grew by its frame, every launch (the Mixer 1100×521 → 1115×529 →
/// 1130×538). ⚠ The position stays the outer one: `set_position` places the
/// outer corner, and positions came back exact.
/// `tests/a_window_comes_back_its_own_size.rs` holds the pair.
fn current_geometry(window: &WebviewWindow) -> Option<WindowGeometry> {
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(WindowGeometry {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        maximized: window.is_maximized().unwrap_or(false),
    })
}

/// Puts the window back where it was, if where it was still exists.
///
/// ⛔ The check is the point — see `wavelyne_app::window`. A geometry saved on a
/// monitor that has since been unplugged restores the application into nothing:
/// running, responding, and with no titlebar on screen to drag it back by,
/// because Wavelyne draws its own.
fn restore_geometry(window: &WebviewWindow, stored: Option<WindowGeometry>) {
    let displays = displays(window);
    let geometry = WindowGeometry::restore_or_default(stored, &displays);

    // ⚠ Position before size. Setting the size first on a multi-DPI desktop
    // resizes against the *old* monitor's scale factor and then moves, which
    // lands a 1440-wide window at 1080 or 1920 wide depending on which way it
    // travelled.
    let _ = window.set_position(PhysicalPosition::new(geometry.x, geometry.y));
    let _ = window.set_size(PhysicalSize::new(geometry.width, geometry.height));
    if geometry.maximized {
        let _ = window.maximize();
    }
}

/// The stored geometry from this machine's preferences, if there is one.
///
/// ⚠ Reaches into the preferences document rather than owning a file of its
/// own: the window's position is a per-machine preference like the theme and
/// the layout, and a second file is a second thing to keep in step.
fn stored_geometry() -> Option<WindowGeometry> {
    wavelyne_app::window::geometry_in(&store::read_document(store::PREFERENCES_FILE)?)
}

/// Saves the window's geometry into the preferences document.
///
/// ⚠ The merge rule itself lives in `wavelyne_app::window`, where it has tests.
/// It is the invariant of a file two processes share — not of this seam — and
/// here it could not be unit-tested without a window.
fn save_geometry(window: &WebviewWindow) {
    save_geometry_with(
        window,
        wavelyne_app::window::geometry_in,
        wavelyne_app::window::merge_geometry,
    );
}

/// ⛔ **Saves where `window` is into the preferences document** — the main
/// window's place ([`save_geometry`]) or a detached panel's
/// ([`save_panel_geometry`]): `stored_in` reads the place the document holds
/// for it, `merge` writes the new one in, every other key left alone.
fn save_geometry_with(
    window: &WebviewWindow,
    stored_in: impl FnOnce(&str) -> Option<WindowGeometry>,
    merge: impl FnOnce(Option<&str>, WindowGeometry) -> Option<String>,
) {
    let Some(geometry) = current_geometry(window) else {
        return;
    };
    // ⛔ CRAPP18 — a minimised window's parking spot is never stored. ⚠ Asked
    // of the window BEFORE the document's lock is taken: a window call inside
    // the lock would hold every other writer of the file behind the event loop.
    let minimized = window.is_minimized().unwrap_or(false);
    // ⛔ CRS4: one read-modify-write under `update_document`'s lock, so the
    // page's own write of this file cannot land between the read and the write
    // and be lost — or lose the geometry.
    //
    // ⚠ A failed write is not worth taking the application down for on the way
    // out — the cost is a window that opens in the wrong place next time. It is
    // deliberately not silent in the other direction: the front end's own writes
    // go through `preferences_write`, which reports.
    let _ = store::update_document(store::PREFERENCES_FILE, |existing| {
        // ⚠ What to store is `window`'s rule, not this seam's — quitting
        // maximised must not throw away the rectangle to un-maximise into.
        let stored = existing.and_then(stored_in);
        let geometry = wavelyne_app::window::geometry_to_save(geometry, stored, minimized)?;
        merge(existing, geometry)
    });
}

/// Should the splash play on this launch? ⛔ **The first run only, never again** (the owner,
/// 2026-12-04): see `wavelyne_app::prefs::splash_plays`. No file at all is a first run.
fn should_play_splash() -> bool {
    wavelyne_app::prefs::splash_plays(store::read_document(store::PREFERENCES_FILE).as_deref())
}

/// ⛔⛔ **macOS OPENS A NATIVE WINDOW INSTEAD — TASK-134A.**
///
/// ▶ There is no `WKWebView` in the macOS splash any more, which is the only
/// thing that could remove `_setDrawsBackground` — see `splash_macos.rs` for
/// what was actually private and why this had to land before the beta.
///
/// ⚠ **The logo is baked into the binary on macOS only.** A `bundle.resources`
/// entry would be a file to find at run time on the one screen that has to
/// appear before anything else has happened, and the whole asset is under a
/// megabyte of a release binary that is measured in tens.
///
/// ⛔⛔ **AND IT IS THE GIF — THE SAME FILE THE PAGE LOADS.**
///
/// ▶ Owner, 2026-09-17: *"just play this gif here for like 3.5-4 seconds"*.
/// ⛔ It was `splash-2x.png`, a still frame of the old hand-authored leap that
/// `make-splash-assets.mjs` stopped emitting the moment the artwork changed.
/// `include_bytes!` on a missing path is a **compile error**, so every macOS
/// build was broken — and nothing on this machine could see it, because the
/// only `#[cfg(target_os = "macos")]` code in the product is not compiled at
/// all by a Windows `cargo build`. ⚠ `splash_assets.test.mjs` is the gate that
/// notices next time.
///
/// ⚠ `NSImageView::setAnimates` plays it from its own frame delays, so the
/// bytes the native window shows and the bytes the webview shows are one file
/// that cannot drift apart.
#[cfg(target_os = "macos")]
fn open_splash(_app: &tauri::AppHandle) -> Option<u64> {
    const FIGURE: &[u8] = include_bytes!("../../src/assets/splash/splash.gif");

    let splash = splash_macos::show(FIGURE)?;
    NATIVE_SPLASH.with(|slot| {
        *slot.borrow_mut() = Some(splash);
    });

    // ⛔⛔ **THE ANIMATION'S OWN LENGTH, AND NO GRACE PERIOD.** Nothing here will
    // call `splash_finished` — there is no document to call it — so this timer
    // is not a watchdog behind a page, it *is* the hand-off. See
    // `SPLASH_GRACE_MS` for what adding it here cost.
    //
    // ⛔ **The native splash's own length, not `SPLASH_MS`**: it plays `splash.gif`, the
    // scanner's one 2 s sweep, twice (TASK-1342), and is the only clock on a Mac. (From
    // 2026-11-17 the two differed, and handing over at `SPLASH_MS` left seconds of nothing.)
    Some(splash_macos::PLAY_MS + splash_macos::LEAVE_MS)
}

// ⚠ **Held on the main thread, because AppKit lives there.**
//
// ⛔ A `Retained<NSWindow>` is not `Send`, so it cannot go in Tauri's managed
// state — and it should not: both the things that touch it (`setup`, and
// `hand_over` through `run_on_main_thread` or a synchronous command) already
// run on the main thread, which is exactly what a thread-local says out loud.
//
// ⚠ **A plain comment, not a doc comment.** `thread_local!` is a macro
// invocation and `///` on one is `unused_doc_comments` — which is `-D warnings`,
// so it failed the macOS build rather than merely warning.
#[cfg(target_os = "macos")]
thread_local! {
    static NATIVE_SPLASH: std::cell::RefCell<Option<splash_macos::Splash>> =
        const { std::cell::RefCell::new(None) };
}

/// Creates the transparent splash window, sized from the monitor it opens on.
///
/// ⛔ **Sized in Rust, not in the config.** `tauri.conf.json` speaks in logical
/// pixels and knows nothing about the display; the whole complaint that produced
/// this window was that the figure was too small, and on a 2560×1600 screen at
/// 150 % scaling the application's own 1440×900 window is 960×600 logical — so
/// an overlay inside it could never be big. This takes most of the monitor's
/// height instead.
///
/// ⛔ **It covers the whole monitor**, and that is not laziness. The window is
/// transparent and frameless, so its edge is invisible — but only while the
/// window is the size of the screen. Sized to the artwork instead, the
/// compositor draws its own rounded corners and drop shadow around the logo,
/// which is precisely the *"no form, no exit button, nothing"* the owner asked
/// against. A monitor-sized window has no corner anywhere near the mark.
#[cfg(not(target_os = "macos"))]
fn open_splash(app: &tauri::AppHandle) -> Option<u64> {
    // ⛔ Through `quiet_window`, like every window (TASK-679A).
    let Ok(window) = quiet_window::builder(
        app,
        SPLASH_WINDOW,
        tauri::WebviewUrl::App("splash.html".into()),
    )
    // ⛔ The three that make it a title card rather than a window: no frame,
    // no background, and no entry in the task bar.
    .decorations(false)
    .transparent(true)
    .skip_taskbar(true)
    .always_on_top(true)
    .resizable(false)
    .shadow(false)
    // ⚠ Not focused: it takes no input and there is nothing in it to reach.
    // Stealing focus would also take it away from whatever the user was doing.
    .focused(false)
    .visible(true)
    .build() else {
        return None;
    };

    // ⛔⛔ **IT TAKES NO MOUSE** — TASK-679P, the owner, 2026-11-22: *"ensure that
    // the mouse cursor doesn't change to the circle with the dot during the intro
    // and that I can still click on other apps while the intro is going"*. The
    // window covers the monitor and sits on top, so it took every click on the
    // screen for the whole intro. Now every click and move goes through it to
    // the window beneath, whose own pointer shows. ⚠ Here, before `setup`
    // returns: the event loop handles no mouse message before then, so none
    // reaches the window first. A Mac's native splash does the same
    // (`setIgnoresMouseEvents`). `splash.cursor.test.ts` holds it.
    let _ = window.set_ignore_cursor_events(true);

    // ⚠ Physical pixels, like every other size in this file. `centered_on`'s
    // display bounds are physical, and mixing the two is what made the
    // application's own window open screen-sized at 150 % scaling.
    if let Some(monitor) = window.primary_monitor().ok().flatten() {
        let size = monitor.size();
        let position = monitor.position();
        let _ = window.set_size(PhysicalSize::new(size.width, size.height));
        let _ = window.set_position(PhysicalPosition::new(position.x, position.y));
    }

    // ⚠ **The watchdog's delay, not the animation's.** The page calls
    // `splash_finished` when the jump ends; this is only the fallback for a page
    // that never got that far. See `SPLASH_GRACE_MS`.
    Some(SPLASH_MS + SPLASH_GRACE_MS)
}

/// ⛔ **The origin the installed application's page is served from.**
///
/// ⚠ Not the same string on every platform: `http://tauri.localhost` on
/// Windows, `tauri://localhost` elsewhere. **One constant for two readers** —
/// `allowed_origin` echoes it to the meter snapshot's reader, and
/// `webview::install` keys a saved WebView2 permission on it. They are one fact
/// and were two literals.
#[cfg(windows)]
const APP_ORIGIN: &str = "http://tauri.localhost";
#[cfg(not(windows))]
const APP_ORIGIN: &str = "tauri://localhost";

/// Which origin may read the meter snapshot.
///
/// ⛔ **An allowlist, echoed back — not `*`.** `Access-Control-Allow-Origin`
/// carries exactly one origin, and the app's is not the same string on every
/// platform: `http://tauri.localhost` on Windows, `tauri://localhost`
/// elsewhere. So the request's own `Origin` is matched against the list and
/// echoed back when it belongs.
///
/// ⚠ **The dev server is on the list in debug builds only.** `tauri dev` serves
/// the page from `http://127.0.0.1:1420`, so a release-only origin would leave
/// every meter dead in development — the exact bug this header was added to
/// fix, moved rather than removed. `debug_assertions` keeps it out of a shipped
/// binary.
///
/// ⚠ An unrecognised or absent `Origin` is given the production origin, which
/// the browser then refuses to match. That is the safe direction to fail.
fn allowed_origin(headers: &tauri::http::HeaderMap) -> &'static str {
    const APP: &str = APP_ORIGIN;

    const ALLOWED: &[&str] = &[
        APP,
        #[cfg(debug_assertions)]
        "http://127.0.0.1:1420",
        #[cfg(debug_assertions)]
        "http://localhost:1420",
    ];

    headers
        .get("Origin")
        .and_then(|value| value.to_str().ok())
        .and_then(|origin| ALLOWED.iter().find(|allowed| **allowed == origin).copied())
        .unwrap_or(APP)
}

/// How often the faces' desk is swept for windows that stopped asking.
const FACES_SWEEP: std::time::Duration = std::time::Duration::from_secs(1);

/// ⛔ The sweep's own label on the faces' desk: a space, which no webview's
/// label may hold — so it is never a window's, and it asks for nothing.
const FACES_SWEEPER: &str = "faces sweep";

/// ⛔⛔ **A WINDOW THAT STOPPED ASKING LETS ITS FACES GO, WITH NOBODY ELSE
/// ASKING** — 425.2's review (F1R6).
///
/// ▶ The desk lets a window's faces go once it has not polled for
/// `faceview::WINDOW_PATIENCE` — but it only looks when a window polls. A
/// window that closed or crashed while the only one drawing faces left up to
/// sixteen shown, and the audio thread copying into every one of them, for as
/// long as no other window drew one. ⛔ Swept every [`FACES_SWEEP`] by a poll of
/// its own that asks for nothing.
fn sweep_faces(desk: &wavelyne_audio::faceview::FaceDesk<'_>, now: std::time::Instant) {
    let _ = desk.serve(FACES_SWEEPER, "", now);
}

/// ⛔ **One answer for the `meter:` scheme's bytes** — the meter snapshot's and,
/// since TASK-414, a window's live device faces': the same three headers, so a
/// path added to the scheme cannot forget one.
fn meter_response(
    headers: &tauri::http::HeaderMap,
    body: Vec<u8>,
) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        // ⛔ **`Access-Control-Allow-Origin`, or the meters never
        // arrive.** The snapshot is served from a *different origin*
        // than the page — `meter://localhost` against `tauri://localhost`,
        // and `http://meter.localhost` against `http://tauri.localhost`
        // on Windows. Tauri does not add CORS headers to a
        // user-registered scheme; its own built-in `asset:` and `tauri:`
        // protocols set this by hand for exactly this reason.
        //
        // ⚠ **The app's own origin, not `*`.** The wildcard worked and
        // was not exploitable — the scheme is a webview interception,
        // not a socket, so there is nothing off-machine to reach it —
        // but a header copied to a future protocol that *does* serve
        // something worth reading would be. See `allowed_origin`.
        //
        // ⚠ The CSP already allows the scheme — **CSP is not CORS.**
        // Without this the browser issues the GET (so the bank is still
        // drained sixty times a second), then discards the response,
        // `fetch` rejects, and every meter in the mixer sits at −∞ for
        // the whole session. Found at Phase Gate 2; no test could see it,
        // because the layout gate decodes a literal buffer and Playwright
        // short-circuits on `hasBackend()`.
        .header("Access-Control-Allow-Origin", allowed_origin(headers))
        .header("Content-Type", "application/octet-stream")
        // ⚠ A meter must never be cached. A cached meter is a meter
        // showing the past, which is the failure this path exists to
        // avoid.
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

fn main() {
    install_panic_hook();

    // ⚠ `expect` rather than a graceful path: if the webview cannot be created
    // there is no window to show an error in, and a process with no UI and no
    // exit is worse than a crash somebody can report.
    let audio = start_audio();
    // ⛔ **One map, two owners.** See `Plugins::voices`.
    let voices_for_plugins = Arc::clone(&audio.voices);
    let meters_for_protocol = Arc::clone(&audio.meters);
    // ⛔⛔ Step 4: the note streams, read for the notes of the song the engine is playing.
    let notes_for_protocol = Arc::clone(&audio.notes);
    // ⛔ **One fanout for the process**, beside the handler rather than inside
    // `Meters`: the bank the audio thread writes stays lock-free by construction
    // (Build Philosophy §3), and the accumulation a second window needs lives
    // where the second window is served. See `Fanout`.
    let fanout_for_protocol = Arc::new(wavelyne_audio::meter::Fanout::new());
    // ⚠ Cloned for the protocol handler, which is a `move` closure that outlives
    // this scope. The audio thread writes into these atomics; nothing here does.
    let controls_for_protocol = Arc::clone(&audio.controls);
    // ⛔⛔ TASK-414: **the live device faces, served on the meter's own path**
    // (`meter://localhost/faces?d=…`, `wavelyne_audio::faceview`). The request
    // is the watch: a window lists the faces it draws and the desk shows their
    // union, letting a face go when no window asks. ⚠ Beside the fanout for the
    // same reason: its lock is the poll's, never the audio thread's.
    let faces_for_protocol = Arc::new(wavelyne_audio::faceview::FaceDesk::new(
        wavelyne_audio::faces::FaceBank::global(),
    ));
    // ⛔ 425.2 (F1R6): and swept, so a window that stopped asking lets its faces
    // go with nobody else asking — see `sweep_faces`. ⚠ A thread that would not
    // start leaves the faces to the next poll, as before.
    let faces_for_sweep = Arc::clone(&faces_for_protocol);
    drop(
        std::thread::Builder::new()
            .name("wavelyne-faces-sweep".to_owned())
            .spawn(move || loop {
                std::thread::sleep(FACES_SWEEP);
                sweep_faces(&faces_for_sweep, std::time::Instant::now());
            }),
    );

    // ⛔ **The session is built before the window**, so the recovery offer is
    // ready the moment the front end asks for it. A producer whose machine died
    // mid-take should not have to wait for a second round trip to find out
    // their work is still there.
    let mut session = Session::new(
        // ⛔⛔ **STABLE ACROSS LAUNCHES.** It was `AuthorId::new()` here, and that
        // made `Ctrl+Z` do nothing after opening a saved project — see
        // `session::AUTHOR_FILE` for the three things a fresh id every launch
        // quietly broke.
        session::read_author(),
        &session::read_template(),
        now_ms(),
        session::journal_dir(),
    );
    session.set_recent(session::read_recent());
    let project = Project::new(session);

    // ⚠ The `#[allow]` belongs to the builder chain below, whose final
    // `.expect()` is deliberate — see the comment above it. Anything inserted
    // between an attribute and its statement silently moves the exemption onto
    // the wrong thing, which is exactly what happened here once.
    #[allow(clippy::expect_used)]
    tauri::Builder::default()
        // ⛔ **One instance of Wavelyne, not several** — TASK-036A, and it is
        // registered before anything else so it runs before a window, a device
        // or a preferences write can happen in a process that is about to go.
        //
        // ⛔ **The four things a second instance breaks, in the order they hurt:**
        // 1. **The audio device.** WASAPI exclusive mode (TASK-097B) is
        //    *exclusive* — the second process cannot open the interface, and
        //    what the producer sees is a banner naming their hardware, which
        //    reads as "my interface is broken".
        // 2. **`preferences.json`.** Two processes writing it clobber each
        //    other and the loser's geometry, theme and language quietly revert.
        // 3. **The takes folder.** ⚠ The per-session take counter is **per
        //    process**, so it does not separate two of them. What actually
        //    saves the take is `create_new` in `wav.rs`, which turns a
        //    collision into a retry instead of a truncation — that guard stays
        //    load-bearing whatever happens to this task.
        // 4. Two engines, two device threads and two meter banks polled at
        //    frame rate, competing for the cores the audio thread needs.
        //
        // ⚠ **Orthogonal to detachable panels (TASK-063A).** Those are more
        // windows of *this* process; this is a second process. Nobody should
        // fix one by breaking the other.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // ⛔ **The second instance hands its `.wavelyne` to this one, and this
            // one opens it** — TASK-045B.
            //
            // ⚠ **Promised in TASK-036A's Done block and dropped at TASK-041.**
            // Double-clicking a project while Wavelyne was running focused the
            // window and did nothing else, which reads as the file being
            // broken. A promise made in one task's record and not kept in the
            // next is exactly what HANDOFF trap 10 is about.
            focus_existing(app);
            open_from_argv(app, &argv);
        }))
        .plugin(tauri_plugin_dialog::init())
        // ⛔⛔ **THE AUTO-UPDATER — TASK-128, § F-32, AND THE ONE EXCEPTION TO
        // CHARTER RULE 3.**
        //
        // ⚠ **Registering the plugin does NOT make a request.** It reads the
        // endpoint and the public key out of `tauri.conf.json` and builds
        // nothing else; the socket opens only inside `update_check`, and only
        // after `wavelyne_app::update::may_check` has agreed. ⛔ The plugin's
        // JavaScript bridge needs a capability grant that this application does
        // not issue, so the page cannot reach around those two commands.
        .plugin(tauri_plugin_updater::Builder::new().build())
        // ⛔ One checked update, held between the check and the install — see
        // `OfferedUpdate`. ⚠ Installing must never re-check: the producer agreed
        // to a specific version, with its notes and its size in front of them.
        .manage(OfferedUpdate::default())
        .manage(audio)
        // ⛔ TASK-638: the performance meter's reading and whether its detail is
        // open — see `perf.rs`.
        .manage(perf::Perf::default())
        // ⛔ The drag in flight — TASK-049. See `Dropping`.
        .manage(Dropping::default())
        // ⛔ The PACK rack — TASK-382. See `Browsing`.
        .manage(Browsing::default())
        // ⛔ **Nothing is spawned here.** The room sidecar starts on the first
        // request and not before — a DAW that spawns a network process at
        // launch trips a firewall prompt on a machine where nobody has ever
        // opened a room. See `room.rs`.
        .manage(room::Room::default())
        // ⛔ **Nor here** — MixSir's sidecar starts on *Send to my phone* and
        // nothing else, for the same firewall reason. See `phone.rs`.
        .manage(phone::Phone::default())
        // ⛔⛔ **THE CAMERA AND MICROPHONE CONSENT** — TASK-109A. ⚠ An `Arc`
        // rather than a plain value: the permission handler installed on the
        // webview outlives this call and has to read the same one the commands
        // write, or the producer's answer and the webview's answer are two
        // different facts that agree by luck.
        .manage(std::sync::Arc::new(webview::MediaConsent::default()))
        .manage(project)
        // ⛔ **The plugin scan, restored from disk.** A producer who scanned
        // four hundred plugins last week must not wait for it again on launch —
        // that is what the path + mtime + size cache is for.
        .manage(Plugins::restored(Arc::clone(&voices_for_plugins)))
        // ⛔⛔ **NO `.setup(..)` HERE.** There is exactly ONE, further down, and it
        // starts the playback worker, the radar and the loudness thread first.
        // ▶ Tauri's `Builder::setup` does `self.setup = Box::new(setup)`: a second
        // call REPLACES the first. From 2026-08-27 until the RC review of
        // 2026-09-25 this chain called it twice, so the closure that started
        // `start_playback`, `start_masking` and `start_loudness` was silently
        // discarded — no arrangement audio, no MIDI clips, no automation, no
        // radar and no loudness in the shipped app, while every unit test (which
        // calls those functions directly) passed. Gated by
        // `tests/the_builder_has_one_setup.rs`.
        // ⛔ **The meters do NOT go through `invoke`.** The roadmap is explicit
        // — *"a meter through a JSON channel is a meter that lies under load"* —
        // because `invoke` is a queue: under load the replies arrive late and in
        // a batch, so the meter draws the past while claiming to draw now. This
        // hands back the raw bytes of the atomics the audio thread wrote, with
        // no serialiser anywhere in the path.
        //
        // ⚠ The layout is mirrored by hand in `src/lib/meterBridge.ts`, and both
        // sides assert the same literal buffer. See `meter.rs`.
        .register_uri_scheme_protocol("meter", move |context, request| {
            // ⛔⛔ TASK-414: **a window's live device faces** — bytes, as the
            // meters are, never through `invoke`. ⚠ It drains nothing the meters
            // read, so it is served apart and returns before them.
            // ⛔⛔ Step 4 (the owner's "Follow the played notes", 2026-12-06; Avid US
            // 7,790,975 B2): **the notes of the song the engine is playing**, by tag, and each
            // track's last started — what the Sheets reader underlines and turns its page on,
            // never a tick. Bytes, never `invoke`; it drains nothing, so it is served apart.
            if request.uri().path() == "/notes" {
                let bank = notes_for_protocol.lock().map(|bank| Arc::clone(&bank));
                let body = bank.map_or_else(|_| Vec::new(), |bank| bank.heard());
                return meter_response(request.headers(), body);
            }
            if request.uri().path() == "/faces" {
                let body = faces_for_protocol.serve(
                    context.webview_label(),
                    request.uri().query().unwrap_or(""),
                    std::time::Instant::now(),
                );
                return meter_response(request.headers(), body);
            }
            let mut body = vec![0_u8; meters_for_protocol.snapshot_len()];
            // ⛔ **The playhead rides with the meters** — TASK-045A. It is the
            // only path in the product that reads the engine sixty times a
            // second without going through `invoke`, and the playhead has the
            // same requirement the meters do: drawn from the position the audio
            // thread actually reached, never interpolated ahead of it.
            let transport = wavelyne_audio::meter::Playhead {
                position: controls_for_protocol.position(),
                state: controls_for_protocol.state().code(),
                xruns: controls_for_protocol.xruns(),
                // ⚠ **Read, not computed.** Both of these are worked out on the
                // audio thread over the transport's own tempo map — this handler
                // used to walk a `Mutex`-guarded copy of that map and publish
                // 0.0 whenever the `try_lock` lost, which made the readout jump
                // to the start of the session for a frame.
                seconds: controls_for_protocol.seconds(),
                // ⚠ Published by the callback, over the transport's own maps.
                count_in: controls_for_protocol.count_in_left(),
            };
            // ⛔ **ONE DRAIN, FANNED OUT TO EVERY WINDOW** — TASK-063A,
            // FR-008. Reading the bank RESETS it, so the main window's playhead
            // and a detached mixer both polling this scheme would each see half
            // the peaks — in both windows, intermittently, with nothing on
            // screen to say so. `Fanout` drains once and credits every window
            // that is asking. See `meter.rs`.
            //
            // ⚠ The webview's label is the key, and it is Tauri's own — the
            // page cannot choose it, so a window cannot claim another's share.
            // ⛔ **The cross-window counters ride here** — see `meter::Signals`.
            // `try_state` rather than a captured handle, because the protocol is
            // registered before the state is managed.
            let signals = with_signals(context.app_handle(), |held| *held).unwrap_or_default();
            let written = fanout_for_protocol
                .snapshot_into(
                    &meters_for_protocol,
                    context.webview_label(),
                    &mut body,
                    transport,
                    signals,
                )
                .unwrap_or(0);
            body.truncate(written);
            meter_response(request.headers(), body)
        })
        .invoke_handler(tauri::generate_handler![
            plugins_state,
            plugins_rescan,
            plugins_pick_folder,
            plugins_add_picked,
            plugins_remove_folder,
            plugins_set_folder_enabled,
            plugins_unblock,
            device_rack,
            device_add,
            device_panel,
            armed_instrument_panel,
            device_set_param,
            device_draw_envelope,
            drum_pads_get,
            drum_pads_set,
            drum_kit_sounds,
            // ⛔ TASK-380D: the samplers' files.
            device_samples,
            device_samples_pick,
            device_sample_load,
            device_sample_clear,
            drum_sound_audition,
            clip_to_midi,
            clip_to_audio,
            clips_to_audio,
            // ⛔ Handscore's intake: a file's parts as MIDI tracks — TASK-362.
            intake_browsed,
            intake_pick,
            // ⛔ …and the file behind an audio clip, from the clip's menu.
            intake_clip,
            intake_poll,
            intake_cancel,
            room_code_make,
            room_code_read,
            relay_make,
            relay_read,
            room_running,
            room_diagnose,
            // ⛔⛔ MixSir paired — TASK-437.
            phone::phone_pair,
            phone::phone_stop,
            phone::phone_state,
            // ⛔⛔ Wavelyne Retro Record — TASK-481–483.
            retro::retro_status,
            retro::retro_set,
            retro::retro_capture,
            retro::retro_wipe,
            retro::retro_calibrate,
            retro::retro_learn,
            retro::retro_wave,
            retro::retro_save,
            retro::retro_triggers,
            sync_sharing,
            sync_outbox,
            sync_admit,
            room_snapshot,
            room_adopt_snapshot,
            room_needs,
            split_sheet,
            takeover_grant,
            takeover_revoke,
            takeover_grants,
            takeover_release,
            split_sheet_channels,
            kumite_start,
            kumite_stop,
            sync_introduce,
            session_author,
            media_consent_set,
            media_consent,
            room_takes_to_send,
            room_take_text,
            room_take_in,
            room_pack_prints,
            room_pack_verdicts,
            note_play,
            note_release,
            note_all_off,
            // ⛔ The hardware MIDI input — TASK-034. A command missing here is
            // invisible to the page with no error anywhere.
            midi_inputs,
            midi_input_select,
            midi_input_status,
            // ⛔ TASK-381: how the keyboard plays.
            midi_input_play_as,
            // ⛔ TASK-380C: the pad controller, and Learn's counter.
            midi_input_pads,
            midi_last_struck,
            // ⛔ TASK-381's stage half: what every keyboard holds, and the wheels
            // (TASK-679D: one answer).
            live_keys,
            preview_device,
            preview_file,
            preview_midi,
            preview_play,
            preview_stop,
            preview_set_looping,
            preview_set_reverse,
            preview_state,
            preview_shape,
            preview_pick_root,
            preview_browse,
            preview_index,
            preview_indexing,
            preview_pause,
            preview_seek,
            preview_scrub,
            // ⛔ The interface sounds — a dialog, a panel, a pop-out.
            ui_sound_play,
            browser_home,
            browser_axes,
            export_options,
            browser_place,
            browser_forget,
            // ⛔ The instrument browser — TASK-382: stars, saved sounds, the
            // track's own MIDI through a row, and PACK.
            browser_library,
            browser_star,
            sound_save,
            sound_remove,
            sound_add,
            preview_on_track,
            preview_clip,
            preview_palette,
            preview_sound,
            pack_view,
            pack_add,
            pack_swap,
            pack_remove,
            pack_play,
            pack_export,
            device_recipe,
            device_recipe_preview,
            device_apply_recipe,
            chain_preset_save,
            chain_preset_load,
            browser_chains,
            chain_factory_load,
            device_remove,
            device_move,
            device_set_enabled,
            device_open_editor,
            device_close_editor,
            device_reload,
            device_locate,
            build_info,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            window_start_drag,
            preferences_read,
            preferences_write,
            export_folder_choose,
            crash_list,
            crash_write_page,
            crash_open_folder,
            report_picture,
            splash_finished,
            open_external,
            transport_play,
            transport_stop,
            transport_toggle_record,
            transport_set_count_in,
            transport_locate,
            transport_listen,
            transport_listening,
            audio_status,
            audio_clear_xruns,
            audio_reopen,
            perf::perf_reading,
            perf::perf_detail,
            headphones::headphones_state,
            headphones::headphones_set_on,
            headphones::headphones_set_phase,
            headphones::headphones_load,
            mixer_state,
            mixer_add_track,
            mixer_remove_track,
            mixer_reorder_tracks,
            mixer_rename_track,
            mixer_next_selection,
            mixer_set_gain,
            mixer_set_pan,
            mixer_set_fx,
            mixer_set_mute,
            mixer_press_solo,
            mixer_solo_alone,
            mixer_set_monitor,
            audio_devices,
            audio_set_device,
            mixer_set_input,
            mixer_set_notes_from,
            mixer_set_key_from,
            arrangement_state,
            arrangement_clips,
            arrangement_edit,
            arrangement_palette,
            arrangement_chop_points,
            arrangement_overview,
            arrangements_edit,
            scenes_edit,
            launch_view,
            launch_clip,
            launch_scene,
            launch_stop,
            launch_back,
            launch_quantize,
            launch_record,
            arrangement_outline,
            editor_view,
            editor_note_on,
            editor_note_off,
            editor_edit,
            audio_editor_view,
            audio_editor_edit,
            audio_editor_window,
            audio_editor_transients,
            audio_pitch_move,
            audio_clip_render,
            arrangement_peaks,
            arrangement_shadows,
            panel_detach,
            panel_attach,
            // ⛔ TASK-408A: the windows open at quit, reopened at launch.
            panels_reopen,
            panel_region,
            set_attention,
            attention,
            // ⛔ A lesson's ask for the Lyric Lane, for every window (425.2, F2R6).
            lyric_lane_ask,
            // ⛔ What the arrangement's tools paint, for every window (TASK-901).
            paint_pick,
            session_moments,
            session_rewind,
            session_branch,
            arrangement_import,
            drop_candidates,
            drop_dismiss,
            drop_landed,
            device_group,
            device_ungroup,
            device_group_enabled,
            device_group_collapsed,
            device_group_rename,
            device_group_add,
            arrangement_drop,
            record_arm,
            record_status,
            record_shape,
            takes_open_folder,
            meter_clear_clip,
            project_summary,
            project_new,
            project_open,
            project_open_read_only,
            project_save,
            project_save_as,
            project_undo,
            project_undo_to,
            project_redo,
            project_recent,
            project_recent_remove,
            project_recent_clear,
            project_reveal,
            project_recovery_offer,
            project_recovery_accept,
            project_recovery_discard,
            project_save_default,
            project_reset_default,
            project_flush,
            // ⛔ The Lyric Lane — TASK-118. A `#[tauri::command]` missing from
            // this list is invisible to the page with no error anywhere.
            pattern_rack,
            pattern_rack_edit,
            pattern_rack_new_row,
            lyrics_view,
            lyrics_edit,
            lyrics_import,
            // ⛔ The flow grid's Rap it — TASK-395.
            lyrics_rap,
            // ⛔ The Masking Radar — TASK-123. § F-16's arithmetic, reachable.
            masking_enable,
            masking_state,
            // ⛔ Honest master metering and the platform table — TASK-124.
            loudness_enable,
            loudness_state,
            // ⛔ The companion export — stems and MIDI any DAW opens, TASK-125.
            export_companion,
            // ⛔ The Final check window — a master for each destination, the
            // speakers and *hear it as*, the Loudness Staircase and the Spec
            // Gate (Phase M6, TASK-417–419).
            finalcheck::finalcheck_open,
            finalcheck::finalcheck_targets,
            finalcheck::finalcheck_land_master,
            finalcheck::finalcheck_masters,
            finalcheck::finalcheck_hear_as,
            finalcheck::finalcheck_staircase,
            finalcheck::finalcheck_spec_targets_save,
            finalcheck::finalcheck_spec_targets_reset,
            finalcheck::finalcheck_spec_check,
            finalcheck::finalcheck_report_save,
            // ⛔ A suggestion on every card and the strip, and *Mix it for me*
            // (Phase M6, TASK-420).
            finalcheck::finalcheck_mix_it,
            // ⛔ The explorer's Find Similar (Phase M10): the scan, its bar, its cancel,
            // the search and the A/B audition (TASK-484, TASK-485).
            similar::find_similar_scan,
            similar::find_similar_state,
            similar::find_similar_cancel,
            similar::find_similar_search,
            similar::find_similar_audition,
            suggest::device_suggest,
            suggest::device_apply_suggestion,
            suggest::strip_suggest,
            suggest::strip_apply_suggestion,
            // ⛔ Device wave 1 (Phase M8): the explorer's Kick and Bass Match, and
            // Wavelyne Groove's library, its own feel and its print (TASK-444, TASK-447).
            wave1::kick_bass_match,
            wave1::kick_bass_audition,
            wave1::groove_library,
            wave1::groove_feel,
            wave1::groove_set_custom,
            wave1::groove_save_current,
            wave1::groove_print,
            // ⛔ Wavelyne Chord Trigger's pads and library, Wavelyne Glide's lane, and the
            // scan's MIDI switches (TASK-448, TASK-449).
            wave1_notes::chord_trigger_view,
            wave1_notes::chord_trigger_library_set,
            wave1_notes::glide_lane_get,
            wave1_notes::glide_lane_set,
            wave1_notes::scan_switches,
            // ⛔ Phase M11 (TASK-607, TASK-610–612): the low-end pair.
            lowend_pair::pair_view,
            lowend_pair::pair_link,
            lowend_pair::pair_unlink,
            lowend_pair::pair_insert,
            lowend_pair::factory_presets,
            lowend_pair::factory_apply,
            lowend_pair::pair_apply_preset,
            lowend_pair::sub_view,
            lowend_pair::tune_view,
            // ⛔ A shown device's own readings, for its face (TASK-635).
            face_readings::device_readings,
            face_readings::device_hold,
            // ⛔ TASK-635: the flagship faces (Wavelyne EQ, Resonance, Compressor, Bus
            // Compressor, Limiter).
            flagship::eq_view,
            flagship::eq_instances,
            flagship::eq_add_band,
            flagship::eq_sketch,
            flagship::eq_match,
            flagship::eq_grab,
            flagship::eq_resonances,
            flagship::compressor_view,
            flagship::bus_compressor_view,
            flagship::limiter_view,
            flagship::resonance_view,
            flagship::resonance_curve,
            flagship::resonance_preview,
            flagship::resonance_set_curve,
            // ⛔ Phase M13's faces: the Phaser's and the Filter's modulation block (TASK-654);
            // their readings come through `face_readings::device_readings` above.
            device_faces::motion_block_get,
            device_faces::motion_block_set,
            // ⛔ TASK-654: Wavelyne Echo Reverb's network, and Hold to freeze (never recorded).
            echo_reverb_face::echo_reverb_view,
            // ⛔ Wavelyne Storm's map, presets and three layers (TASK-467–469).
            storm::storm_view,
            storm::storm_set_map,
            storm::storm_presets,
            storm::storm_apply_preset,
            storm::storm_render_layers,
            // ⛔ Wavelyne Siren's block and presets, and Wavelyne Dispersion Delay's curve
            // (TASK-461–463).
            wave2_siren::siren_state_get,
            wave2_siren::siren_state_set,
            wave2_siren::siren_presets,
            wave2_siren::siren_preset_apply,
            wave2_siren::dispersion_curve,
            // ⛔ TASK-654: the faces of Wavelyne Reverb, Plate, Room and Voice Changer.
            m13b_faces::reverb_view,
            m13b_faces::plate_view,
            m13b_faces::room_view,
            m13b_faces::voice_changer_scale,
            m13b_faces::reverb_match_impulse,
            // ⛔ Wavelyne Stutter's bank and the editor's moves (TASK-654).
            m13c_faces::stutter_grid,
            m13c_faces::stutter_edit,
            m13c_faces::lo_fi_modules,
            m13c_faces::lo_fi_edit,
            m13c_faces::pitch_delay_morph,
            m13c_faces::pitch_delay_edit,
            // ⛔ TASK-679C: the look samples' pictures (Wavelyne Reverb's, Wavelyne Delay's).
            look_faces::time_view,
            look_faces::note_view,
            look_faces::phrase_view,
            look_faces::shape_view,
            // ⛔ Wavelyne Grain Layers' layers (TASK-466).
            grain_layers::grain_layers_view,
            grain_layers::grain_layers_pick,
            grain_layers::grain_layers_take,
            grain_layers::grain_layers_embed,
            grain_layers::grain_layers_preset,
            grain_layers::grain_layers_find,
            // ⛔ Wavelyne Wavetable's face and its wavetable editor (TASK-674, TASK-663).
            wavetable::wavetable_live,
            wavetable::wavetable_table,
            wavetable::wavetable_curves,
            wavetable::wavetable_patch,
            wavetable::wavetable_catalogue,
            wavetable::wavetable_edit,
            wavetable::wavetable_tuning_pick,
            wavetable::wavetable_image_pick,
            wavetable::wavetable_editor_open,
            wavetable::wavetable_editor_apply,
            wavetable::wavetable_editor_show,
            wavetable::wavetable_editor_audio,
            wavetable::wavetable_editor_image,
            wavetable::wavetable_editor_save,
            wavetable::wavetable_editor_close,
            wavetable::wavetable_sample,
            wavetable::wavetable_detect_slices,
            wavetable::wavetable_spectrum,
            // ⛔ Wavelyne Shaper's face: its block, its curves traced and edited, a curve read off
            // a recording or written as automation (TASK-654).
            shaper_face::shaper_state_get,
            shaper_face::shaper_state_set,
            shaper_face::shaper_curve_trace,
            shaper_face::shaper_curve_edit,
            shaper_face::shaper_curve_from_audio,
            shaper_face::shaper_curve_automation,
            // ⛔ Drags out of the DAW — a track, several or the arrangement, as
            // MIDI or audio, through `freally-drag` (TASK-367).
            drag_supported,
            drag_prepare,
            drag_status,
            drag_start,
            drag_cancel,
            // ⛔ The Discord session card — TASK-121.
            session_card_facts,
            timelapse_plan,
            timelapse_export,
            session_card_save,
            // ⛔ The sheets' PDF and their print — TASK-396.
            sheets_pdf_save,
            sheets_print,
            // ⛔⛔ The auto-updater — TASK-128. ⚠ These three are the ONLY way
            // the page can reach the network through the application shell; the
            // plugin's own bridge is ungranted.
            update_endpoint,
            update_check,
            update_install,
            // ⛔ Freally Handscore's bridge: every one of its commands, forwarded — TASK-351.
            score::score,
        ])
        .setup(|app| {
            // ⛔⛔ **THE ONE SETUP.** See the note above `.manage(Plugins::..)`:
            // a second `.setup` replaces this one, so everything that must start
            // with the app starts here. After every `manage`, because the
            // workers reach their state through the handle; the playback worker
            // needs the *project*, which is managed by now.
            start_playback(app.handle().clone());
            // ⛔ TASK-483: what a trigger from outside the page saves — the
            // foot-switch, and the global hotkey and the tray once opted in.
            retro::install(app.handle());
            // ⛔⛔ **The rendition worker asks whether a clip still needs one
            // before it starts it** (425.2, ER10b), and skips one edited past —
            // a move dragged again, undone, a room peer's stream of moves,
            // another project opened. The answer is what Play plays — pattern
            // mode's copy and the song — under the session's lock and then
            // `listening`, the playback planner's order; it is asked on the
            // worker's thread with no rendition lock held. ⚠ A session that
            // cannot answer keeps the job.
            let asking = app.handle().clone();
            wavelyne_app::rendition::shared().needed_by(move |key| {
                let audio = asking.state::<Audio>();
                let project = asking.state::<Project>();
                with_session(&project, |session| {
                    let listening = audio.listening.lock();
                    let heard = match &listening {
                        Ok(listening) => listening.heard(session.project()),
                        Err(_) => session.project(),
                    };
                    wavelyne_app::rendition::needs(heard, key)
                        || wavelyne_app::rendition::needs(session.project(), key)
                })
                .unwrap_or(true)
            });
            // ⛔ A sampler's files, decoded off every lock (R4-1).
            start_sample_worker(app.handle().clone());
            // ⛔ The radar's analysis thread. It idles until the panel is opened.
            start_masking(app.handle().clone());
            start_loudness(app.handle().clone());
            // ⛔ TASK-638: the performance meter's worker. It reads nothing until
            // the titlebar asks, and nothing while the window is minimised.
            perf::start(app.handle().clone());
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                // ⛔⛔ **THE PERMISSION HANDLER, AND IT MUST BE HERE** —
                // TASK-109A. ▶ An embedded webview denies `getUserMedia` in
                // silence: measured against the shipped binary on 2026-09-10, the
                // call never resolved, never rejected and showed no dialog. ⚠ It
                // goes on before anything can ask, which is why it is in `setup`
                // and not in a command.
                if let Some(consent) = <tauri::AppHandle as tauri::Manager<_>>::try_state::<
                    std::sync::Arc<webview::MediaConsent>,
                >(app.handle())
                {
                    if let Err(problem) = webview::install(&window, std::sync::Arc::clone(&consent))
                    {
                        // ⚠ Not fatal, and not silent either: the readout under
                        // the microphone button is what a producer sees, and
                        // `RuntimeTooOld` is a state it can say.
                        eprintln!("⛔ the media permission handler did not install: {problem}");
                        consent.record(webview::Consent::RuntimeTooOld);
                    }
                }
                // ⛔ The minimum is set here rather than in `tauri.conf.json`
                // so it comes from `wavelyne_app::window`, which is also what the
                // restore guard measures against. Two copies of 1280 × 720 is
                // two numbers that can disagree about what the layout supports.
                // ⛔ **Physical, like every other use of these constants.**
                // `WindowGeometry`, `DisplayBounds`, `centered_on` and
                // `is_usable_on` all treat them as physical pixels; declaring
                // the minimum as *logical* made it 1920×1080 physical at 150 %
                // scaling, so the first window opened screen-sized and hanging
                // off the edge instead of centred at 1440×900 — and the collapse
                // breakpoints below 1280 could never fire.
                let _ = window.set_min_size(Some(PhysicalSize::new(
                    wavelyne_app::window::MIN_WIDTH,
                    wavelyne_app::window::MIN_HEIGHT,
                )));
                restore_geometry(&window, stored_geometry());

                // ⛔⛔ **THE FIRST INSTRUMENT IS BUILT NOW, NOT WHEN IT IS ASKED
                // FOR.**
                //
                // ▶ Owner, 2026-09-10: *"i would like the additions of
                // instruments to be as close to instantaneous as possible."*
                // ⚠ Constructing one `Wavelyne Modelled Synth` costs about 1.6 s, and every
                // add needed its latency. On its own thread, so this is paid
                // while the producer is still looking at the splash — see
                // `wavelyne_app::plugins::warm_stock_latency`.
                wavelyne_app::plugins::warm_stock_latency();
            }

            // ⛔ **The same argument on the FIRST launch**, not only on the
            // second. Double-clicking a `.wavelyne` when Wavelyne is not running is
            // the commoner half of the gesture, and it arrives as this
            // process's own command line rather than through the plugin.
            // ⛔ CRT2 — and when it did not, the TEMPLATE's plugins load: a
            // default template can carry a chain, and a project nothing had
            // loaded played every VST 3 and CLAP in it silent.
            if !open_from_argv(
                &app.handle().clone(),
                &std::env::args().collect::<Vec<String>>(),
            ) {
                sync_hosted_devices(app.handle(), false);
            }

            // ⛔ **The main window starts hidden** (`visible: false` in
            // `tauri.conf.json`) and is shown by `hand_over`. Everything below
            // decides who calls it.
            let handle = app.handle().clone();
            // ⛔ **The splash names its own deadline.** On Windows and Linux that
            // is the watchdog's, behind a page that normally calls
            // `splash_finished` first; on macOS there is no page and it is the
            // hand-off itself. ⚠ `and_then` keeps the short circuit: a splash
            // that is switched off is never opened.
            let deadline = should_play_splash().then(|| open_splash(&handle)).flatten();
            if let Some(after) = deadline {
                let watchdog = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(after));
                    // ⚠ A second handle for the closure: `run_on_main_thread`
                    // borrows the one it is called on, so the closure cannot own
                    // that same value.
                    let inner = watchdog.clone();
                    let _ = watchdog.run_on_main_thread(move || hand_over(&inner));
                });
            } else {
                // ⚠ No splash, or it could not be created. Either way the
                // application must appear, immediately.
                hand_over(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // ⛔⛔ TASK-679D (L1): **a minimised window's page is told it is not
            // seen, and a restored one's that it is** — wry never tells
            // WebView2 (see `webview::Sight`).
            if moves_sight(event) {
                follow_sight(window.app_handle(), window.label());
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                SIGHT.forget(window.label());
            }
            // ⛔⛔ **A DRAG OF FILES IS THE ONLY WAY THE PAGE CAN LEARN
            // ABOUT ONE** — TASK-049. Tauri owns the drop (`dragDropEnabled`
            // defaults on) and the webview never sees it, which is why the
            // version of this feature that shipped in Phase 4 could not fire.
            //
            // ⚠ **`Over` moves the position and NOTHING ELSE.** It arrives at
            // pointer rate; bumping the serial here would make the page ask the
            // seam what is being dragged sixty times a second for an answer that
            // cannot have changed.
            if let tauri::WindowEvent::DragDrop(drag) = event {
                match drag {
                    tauri::DragDropEvent::Enter { paths, position } => {
                        let at = css_position(window, *position);
                        hold_drag(
                            window,
                            paths.clone(),
                            at,
                            wavelyne_audio::meter::drop_state::OVER,
                        );
                    }
                    tauri::DragDropEvent::Over { position } => {
                        let at = css_position(window, *position);
                        publish_drag(
                            &window.app_handle().clone(),
                            wavelyne_audio::meter::drop_state::OVER,
                            Some(at),
                            false,
                        );
                    }
                    tauri::DragDropEvent::Drop { paths, position } => {
                        // ⛔ **The paths arrive AGAIN on the drop**, and these are
                        // the ones that count: a drag can gain or lose files
                        // between entering the window and being released.
                        let at = css_position(window, *position);
                        hold_drag(
                            window,
                            paths.clone(),
                            at,
                            wavelyne_audio::meter::drop_state::DROPPED,
                        );
                    }
                    // ⚠ `Leave` fires when the drag goes out of the window AND
                    // just before a `Drop` on some platforms — so it must not
                    // clear what a drop has just stored. It clears only while
                    // nothing has been released.
                    _ => {
                        let app = window.app_handle().clone();
                        let dropped = with_signals(&app, |held| held.drop_state)
                            == Some(wavelyne_audio::meter::drop_state::DROPPED);
                        if !dropped {
                            if let Some(dropping) =
                                <tauri::AppHandle as tauri::Manager<_>>::try_state::<Dropping>(&app)
                            {
                                if let Ok(mut held) = dropping.inside.lock() {
                                    held.paths.clear();
                                    held.window = String::new();
                                }
                            }
                            publish_drag(&app, wavelyne_audio::meter::drop_state::NONE, None, true);
                        }
                    }
                }
            }
            // ⛔ Saved on the way out, not on every move. A DAW window is
            // dragged continuously during a resize and writing the file on each
            // frame is hundreds of writes a second on the same four numbers.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if let Some(webview) = window.get_webview_window(MAIN_WINDOW) {
                    save_geometry(&webview);
                }
                // ⛔ TASK-398B: on the way out, where each panel window that is
                // showing was left — the application closing them is no hide.
                if window.label() == MAIN_WINDOW {
                    // ⛔ 425.2 (HR9): from here a panel's close is a close.
                    MAIN_CLOSING.store(true, Ordering::Release);
                    save_open_panel_geometry(&window.app_handle().clone());
                    // ⛔ TASK-408A: and they go with it, so the application
                    // ends — see `close_panel_windows`.
                    close_panel_windows(&window.app_handle().clone());
                    // ⛔⛔ TASK-437: and the phone stops being served the moment
                    // the window goes — not when the process gets round to
                    // exiting. ⚠ A phone pulling the song off a laptop whose
                    // DAW the producer closed is the defect `phone.rs` exists
                    // to make impossible.
                    if let Some(paired) = window.app_handle().try_state::<phone::Phone>() {
                        paired.stop();
                    }
                }

                // ⛔ **CLOSING A DETACHED PANEL HIDES IT** — TASK-063A, owner's
                // rule, 2026-08-26. Geometry, scroll and every store in that
                // webview survive, so the panel button brings it back exactly
                // where it was rather than as a fresh window in a default spot.
                //
                // ⚠ **The MAIN window still closes.** A `prevent_close` that
                // could not tell "the producer closed a panel" from "the
                // application is exiting" would be an application that cannot
                // be quit.
                // ⛔ 425.2 (HR9): only while the main window is up and staying
                // — see `a_close_hides`.
                if a_close_hides(window.label(), main_window_up(window.app_handle())) {
                    api.prevent_close();
                    // ⛔ TASK-398B: where it was left, so its toggle reopens it
                    // there — this launch and the next.
                    if let (Some(webview), Some(region)) = (
                        window.get_webview_window(window.label()),
                        wavelyne_app::window::region_of_label(window.label()),
                    ) {
                        save_panel_geometry(&webview, region);
                    }
                    let _ = window.hide();
                    // ⛔ TASK-679D (L6): and its page is told it is not seen.
                    follow_sight(window.app_handle(), window.label());
                    // ⛔ **And the application is told.** This is the one way a
                    // panel can vanish that no page asked for, so without this
                    // the main window would go on believing the region was
                    // elsewhere and would never draw it again — a region a
                    // producer could not get back without restarting.
                    broadcast_panels(&window.app_handle().clone());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Freally Wavelyne could not start its window")
        .run(|app, event| {
            // ⛔⛔ **THE ROOM SIDECAR GOES WHEN THE APPLICATION DOES.**
            //
            // ⚠ Closing the pipe is already its exit signal, and on a clean exit
            // the operating system does that for us. ▶ This is for the exit that
            // is not clean: a `Child` that is never waited on is a zombie on
            // Unix, and a sidecar that outlived its parent is exactly what
            // `wavelyne-mixsir`'s header promises cannot happen.
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                if let Some(room) =
                    <tauri::AppHandle as tauri::Manager<_>>::try_state::<room::Room>(app)
                {
                    room.stop();
                }
                // ⛔ And MixSir's, for the same reason (TASK-437).
                if let Some(paired) =
                    <tauri::AppHandle as tauri::Manager<_>>::try_state::<phone::Phone>(app)
                {
                    paired.stop();
                }
            }
            // ⛔⛔ **AND THE JOURNAL REACHES THE PLATTER ON THE WAY OUT** — RC
            // review of 2026-09-24. ▶ Nothing on the exit path flushed it: the
            // last seconds of a session reached the disk only if the interval
            // happened to fire first, and a quit is exactly when a producer
            // believes their work is safe. ⚠ `Closing` syncs — see
            // `FlushReason::is_immediate`. On `Exit` only: `ExitRequested` can
            // still be cancelled, and the page's own `pagehide` flush covers a
            // window going away.
            if matches!(event, tauri::RunEvent::Exit) {
                if let Some(project) =
                    <tauri::AppHandle as tauri::Manager<_>>::try_state::<Project>(app)
                {
                    let _ = with_session(&project, |session| {
                        // ⛔ Phase M5: the producer's project back from a
                        // lesson first — its journal is the one flushed, and
                        // what the next launch offers back.
                        score::BRIDGE.leave_lesson(session);
                        session.flush(wavelyne_project::journal::FlushReason::Closing);
                    });
                }
                // ⛔ 425.2 (AR10): Read Aloud's voice ends with the application
                // — espeak-ng speaks until it is done, minutes of a lesson's
                // text, and nothing on the way out stopped it. ⛔ AFTER the
                // flush (the last batch, AR10''): stopping it can take a second
                // on Linux, and a quit the system cuts short in that second
                // lost the session's last seconds.
                wavelyne_app::score::stop_speaking();
            }
        });
}

/// ⛔ **The `.wavelyne` in a command line, if there is one.**
///
/// ⚠ **The first argument that is an existing `.wavelyne` file**, not
/// `argv.get(1)`. A shortcut, a shell and an installer all pass different
/// leading arguments, and on macOS a document open can arrive with `-psn_…`
/// flags in front of it. Anything that is not a real file with the right
/// extension is not a project, and is ignored rather than guessed at.
fn wavelyne_path_in(argv: &[String]) -> Option<std::path::PathBuf> {
    argv.iter()
        .skip(1)
        .map(std::path::PathBuf::from)
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(wavelyne_project::file::EXTENSION))
                && path.is_file()
        })
}

/// Opens the project a command line names, if it names one.
///
/// ⛔ **`remember_offer` first, and it is the same property a picker has.** A
/// page can hand a command any string; it cannot make the operating system
/// launch Wavelyne with a path. A double-click IS the producer choosing a file, so
/// the path becomes one Wavelyne has a record of — which is what `Session::knows`
/// consults for every later command.
///
/// ⚠ **A failure is not fatal and is not silent.** A project from a newer Wavelyne
/// refuses to open, and the refusal is left in the session's own state for the
/// front end to show on its next read — the same door every other open error
/// comes through. There is no dialog here: this runs before the window is
/// necessarily ready to show one.
///
/// ⚠ Answers whether a project was opened, so the first launch knows whether
/// the template's plugins still need loading — see `setup`.
fn open_from_argv(app: &tauri::AppHandle, argv: &[String]) -> bool {
    let Some(path) = wavelyne_path_in(argv) else {
        return false;
    };
    let audio = app.state::<Audio>();
    let project = app.state::<Project>();
    let opened = with_session(&project, |session| {
        session.remember_offer(&path);
        session.open(&path, now_ms())
    });
    if !matches!(opened, Ok(Ok(()))) {
        return false;
    }
    // ⛔ TASK-674: its synths' library instruments, made before the engine re-reads.
    wavetable::prepare_opened(&project);
    persist_recent(&project);
    // ⛔ CRT2 — the double-clicked project's plugins, from ITS state, and the
    // previous project's processes and windows go.
    sync_hosted_devices(app, true);
    // ⛔ And the engine re-reads, or the rack still holds the strips of the
    // session that was open a moment ago.
    let _ = reproject(&audio, &project);
    true
}

/// Writes a report **before** the process goes.
///
/// ⛔ In a DAW a Rust panic closes the application, so the report has to be
/// on disk before the unwind finishes — there is no "next launch" in which to
/// write it. F-28 is explicit about this and it is the whole reason the hook
/// exists rather than a catch somewhere.
///
/// ⚠ The previous hook is kept and called afterwards, so the panic still
/// prints to stderr in a dev build. Replacing it silently would make a panic
/// during development invisible.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        // ⛔ Ignored on purpose. There is nowhere left to report a failure to
        // report, and doing anything louder here risks panicking inside the
        // panic handler — which loses the report entirely.
        let _ = crash::write(
            CrashKind::Panic,
            &message,
            &std::backtrace::Backtrace::force_capture().to_string(),
        );
        previous(info);
    }));
}

// ⛔⛔ **NOTHING `#[cfg(test)]` MAY APPEAR ABOVE THIS LINE.**
//
// ▶ Three gates — `the_app_hosts_its_plugins`, `one_door_to_the_audio_thread`
// and `the_conversion_reaches_the_page` — read this file and take the text
// *before the first* `#[cfg(test)]` as the production half. A test-only item
// higher up truncates that slice to nothing, and every rule they enforce goes
// green over an empty string.
//
// ⚠ **That is not hypothetical.** TASK-128 put a one-line
// `#[cfg(test)] use minisign_verify as _;` beside the imports at the top of
// this file, and three gates failed at once: *"the audio-device thread has no
// handle on the loaded plugins"*, *"the capture is attached in 0 places"*. The
// handle and the capture were both exactly where they had always been.
#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), S-7: `preview_device` built
    /// `assets/oneshots/{type_id}.wav` from whatever the page sent, so `..` walked out of
    /// the folder and an absolute path replaced it: any `.wav` on the machine was read
    /// whole and kept. Only a stock id is a preview.
    #[test]
    fn a_preview_is_only_ever_a_stock_ids() {
        for good in [
            "factory.accordion",
            "factory.acoustickick",
            "piano",
            "pad-2",
        ] {
            assert!(is_stock_id(good), "{good}");
        }
        let long = "a".repeat(65);
        for bad in [
            "../../../Users/someone/secret",
            r"C:\Users\someone\secret",
            "/etc/passwd",
            "pad/../../x",
            "factory..accordion",
            ".factory",
            "factory.",
            "..",
            "",
            "Piano",
            long.as_str(),
        ] {
            assert!(!is_stock_id(bad), "{bad}");
        }
    }

    // ⚠ A dev-dependency used only by `tests/updater_signature.rs`, which is its
    // own crate — `unused_crate_dependencies` cannot see across targets, so the
    // bin's *test* build reports it unused. ⛔ It is acknowledged in here rather
    // than at the top of the file: see the note on this module.
    use minisign_verify as _;
    use semver as _;

    /// ⛔ TASK-679D (L1): **minimising and restoring reach the page** — both are
    /// a `Resized` on Windows, a restore with no resize is a `Focused`, and a
    /// move between screens is a scale change; a plain move is none of them.
    #[test]
    fn minimising_and_restoring_are_followed() {
        assert!(moves_sight(&tauri::WindowEvent::Resized(
            PhysicalSize::new(0, 0)
        )));
        assert!(moves_sight(&tauri::WindowEvent::Resized(
            PhysicalSize::new(1280, 800)
        )));
        assert!(moves_sight(&tauri::WindowEvent::Focused(true)));
        assert!(moves_sight(&tauri::WindowEvent::Focused(false)));
        assert!(!moves_sight(&tauri::WindowEvent::Moved(
            PhysicalPosition::new(10, 10)
        )));
        assert!(!moves_sight(&tauri::WindowEvent::ThemeChanged(
            tauri::Theme::Dark
        )));
    }

    /// ⛔⛔ **R5-2 — A STOP OUTRANKS AN AUDITION STILL RENDERING** (M3's
    /// closeout, 2026-10-31).
    ///
    /// ▶ `preview_stop` claimed nothing, so a render through a track that was
    /// still going when the pointer left its row passed `still_wanted` and
    /// loaded into the voice after the stop: the row the producer had left
    /// played anyway.
    #[test]
    fn a_stop_makes_the_audition_still_rendering_stale() {
        let rendering = AUDITIONS.claim();
        stop_preview(&wavelyne_audio::preview::Preview::new());
        assert!(
            !AUDITIONS.still_wanted(rendering),
            "⛔ a render started before the stop would still load into the voice after it"
        );
    }

    /// ⛔⛔ **VB-5 (488.2): THE EXPLORER'S `.mid` PREVIEW NEVER READS A FILE PAST THE BOUND.**
    /// ▶ R7-4's sibling: a press on a `.mid` row read the file whole (`std::fs::read`), so a
    /// gigabyte named `.mid` in a folder the producer picked was a gigabyte in memory.
    #[test]
    fn a_midi_preview_never_reads_a_file_past_the_bound() {
        use wavelyne_explorer::smf;
        let dir = std::env::temp_dir()
            .join("wavelyne-preview-midi-bound")
            .join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let song = smf::write(&smf::OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![(0, 4, 4)],
            tracks: vec![smf::OutTrack {
                name: "loop".to_owned(),
                notes: vec![smf::OutNote {
                    start_tick: 0,
                    length_ticks: 480,
                    pitch: 60,
                    velocity: 100,
                }],
            }],
        });
        let small = dir.join("small.mid");
        std::fs::write(&small, &song).expect("written");
        let heard = midi_preview_of(&small, 48_000.0).is_some();
        // ⚠ The same song and a chunk no reader knows — skipped by the specification — past
        // the bound.
        let mut big = song;
        let pad = wavelyne_explorer::similar::midi::MAX_MIDI_BYTES + 1;
        big.extend_from_slice(b"XFIL");
        big.extend_from_slice(&u32::try_from(pad).expect("fits").to_be_bytes());
        big.resize(big.len() + pad, 0);
        let huge = dir.join("huge.mid");
        std::fs::write(&huge, &big).expect("written");
        let refused = midi_preview_of(&huge, 48_000.0).is_none();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(heard, "a small .mid did not sound");
        assert!(
            refused,
            "⛔ a .mid past the bound was read whole and played"
        );
    }

    /// A dropped audio file as `landing_for` answers it, stored at `stored`.
    fn landed(stored: &str) -> wavelyne_app::drop::Landing {
        wavelyne_app::drop::Landing::Audio {
            source: Box::new(wavelyne_project::AudioSource {
                id: wavelyne_project::AudioSourceId::new(),
                name: "kick".to_owned(),
                path: Some(stored.to_owned()),
                embedded: false,
                channels: 1,
                sample_rate: 48_000,
                frames: 48_000,
                peaks_chunk: None,
                sha256: [0; 32],
                need: None,
                recorded: false,
            }),
            seconds: 1.0,
        }
    }

    /// ⛔⛔ **T6 / IA8 — A REFUSED DROP LEAVES NO COPY BEHIND, AND NEVER
    /// DELETES THE PRODUCER'S OWN FILE.**
    ///
    /// ▶ A `%TEMP%` drop is copied into Imports before `plan` can refuse it, so
    /// every refused drop left full-size orphans. ⚠ The other half is the one
    /// that matters more: a file dropped from anywhere else is stored at its own
    /// path, and removing THAT would delete the producer's sample.
    #[test]
    fn a_refused_drop_forgets_its_copies_and_only_its_copies() {
        let dropped = vec![
            std::path::PathBuf::from("C:/Users/p/AppData/Local/Temp/stem.wav"),
            std::path::PathBuf::from("D:/Samples/kick.wav"),
        ];
        let landings = vec![
            landed("C:/Users/p/AppData/Roaming/Wavelyne/Imports/stem.wav"),
            landed("D:/Samples/kick.wav"),
        ];
        let imports = std::path::Path::new("C:/Users/p/AppData/Roaming/Wavelyne/Imports");
        assert_eq!(
            copies_made(&dropped, &landings, Some(imports)),
            vec![std::path::PathBuf::from(
                "C:/Users/p/AppData/Roaming/Wavelyne/Imports/stem.wav"
            )],
            "⛔ a refused drop kept its copy, or would delete the producer's own file"
        );
        assert_eq!(
            stored_paths(&landings),
            vec![
                std::path::PathBuf::from("C:/Users/p/AppData/Roaming/Wavelyne/Imports/stem.wav"),
                std::path::PathBuf::from("D:/Samples/kick.wav"),
            ],
            "the peaks are keyed by a path the project does not hold"
        );
    }

    #[test]
    fn the_command_returns_this_build() {
        // The wrapper is a wrapper. If it ever starts computing something, this
        // is where that should become visible.
        assert_eq!(build_info(), BuildInfo::current());
    }

    #[test]
    fn the_window_label_matches_the_configuration() {
        // ⛔ `get_webview_window` returns `None` for a label that does not
        // exist, and every one of setup's effects — the minimum size, the
        // geometry restore — is inside that `if let`. A renamed window in
        // `tauri.conf.json` would silently skip all of it, and the app would
        // still open.
        let config = include_str!("../tauri.conf.json");
        let value: serde_json::Value = serde_json::from_str(config).expect("tauri.conf.json");
        let windows = value["app"]["windows"]
            .as_array()
            .expect("tauri.conf.json declares no windows");
        let labels: Vec<&str> = windows
            .iter()
            .map(|window| window["label"].as_str().unwrap_or(MAIN_WINDOW))
            .collect();
        assert!(
            labels.contains(&MAIN_WINDOW),
            "no window is labelled {MAIN_WINDOW}: {labels:?}"
        );
    }

    #[test]
    fn the_window_is_borderless() {
        // ⛔ TASK-016's whole premise. If `decorations` comes back, the app
        // draws two titlebars — its own and the operating system's — and the
        // drag region sits under a real one.
        let config = include_str!("../tauri.conf.json");
        let value: serde_json::Value = serde_json::from_str(config).expect("tauri.conf.json");
        assert_eq!(value["app"]["windows"][0]["decorations"], false);
        // ⚠ And not transparent: `product-vision.md` § 5 is a near-black studio,
        // not a floating panel, and a transparent window on Windows loses the
        // drop shadow and the snap preview.
        assert_eq!(value["app"]["windows"][0]["transparent"], false);
    }

    #[test]
    fn the_meter_origin_is_never_a_wildcard() {
        // ⛔ It was `*`. That was not exploitable — the scheme is a webview
        // interception rather than a socket, so nothing off-machine can reach it
        // — but a header copied to a future protocol serving something worth
        // reading would be. This asserts the shape, so the wildcard cannot come
        // back by being pasted somewhere new.
        let empty = tauri::http::HeaderMap::new();
        let fallback = allowed_origin(&empty);
        assert_ne!(fallback, "*", "the meter scheme is answering every origin");
        assert!(
            fallback.contains("localhost"),
            "an absent Origin should fall back to the app's own: {fallback}"
        );
    }

    #[test]
    fn an_unknown_origin_is_not_echoed_back() {
        // ⚠ The failure to avoid is echoing whatever asked, which is a wildcard
        // wearing a disguise.
        let mut headers = tauri::http::HeaderMap::new();
        headers.insert(
            "Origin",
            tauri::http::HeaderValue::from_static("https://example.invalid"),
        );
        let answer = allowed_origin(&headers);
        assert_ne!(answer, "https://example.invalid", "it echoed a stranger");
    }

    #[test]
    fn the_apps_own_origin_is_allowed() {
        // ⚠ The other half: an allowlist that allows nothing would make every
        // meter dead, which is the bug the header was added to fix.
        let origin = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let mut headers = tauri::http::HeaderMap::new();
        let value = match tauri::http::HeaderValue::from_str(origin) {
            Ok(value) => value,
            Err(error) => panic!("the app origin is not a header value: {error}"),
        };
        headers.insert("Origin", value);
        assert_eq!(allowed_origin(&headers), origin);
    }

    /// ⛔⛔ **H1, REVIEW ITEM 9 — WHAT A DIALOG WAS FOR NO LONGER APPLIES TO A
    /// PROJECT THAT CHANGED UNDER IT.**
    ///
    /// ▶ Save As wrote whichever project existed when the dialog CLOSED — one a
    /// recovery or a room's snapshot had replaced meanwhile went under the name
    /// chosen for the other — and Open threw away edits made while it was up.
    ///
    /// ⚠ Changed by final review B, item 13, and said so: the edit here is this
    /// producer's OWN, made in another window, which is what an Open must not
    /// lose. A peer's edit no longer refuses an Open — see
    /// `a_peers_edit_while_open_is_up_does_not_refuse_it`.
    #[test]
    fn a_dialog_answer_is_refused_for_a_project_that_changed_under_it() {
        let mut session = a_session();
        let before = session_over(&session);
        assert!(!before.dirty, "the fixture starts with nothing unsaved");
        assert_eq!(still_over(before, before, true), Ok(()));
        // This producer's own edit arrived: a Save As still saves the project
        // it was for.
        let landed = session.commit(
            wavelyne_project::ops::add_track(wavelyne_project::Track::new(
                wavelyne_project::TrackKind::Audio,
                "Vocal",
            )),
            1,
        );
        assert!(matches!(landed, Ok(Some(_))), "{landed:?}");
        let edited = session_over(&session);
        assert!(edited.dirty);
        assert_eq!(still_over(before, edited, false), Ok(()));
        // …and an Open would lose it without being asked.
        assert!(
            still_over(before, edited, true).is_err(),
            "Open discarded edits made while its dialog was up"
        );
        // A different project altogether: nothing the dialog was for applies.
        let replaced = DialogOver {
            project: wavelyne_project::id::ProjectId::new(),
            ..before
        };
        let refused = still_over(before, replaced, false);
        assert!(
            refused
                .as_ref()
                .is_err_and(|sentence| sentence.contains("replaced")),
            "Save As would write a project other than the one it was chosen for: {refused:?}"
        );
    }

    /// A session of its own — no journal, a producer of its own.
    fn a_session() -> Session {
        Session::new(
            wavelyne_project::id::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        )
    }

    /// ⛔⛔ **FINAL REVIEW B, ITEM 13 — THE SAME SONG ADOPTED AGAIN WHILE SAVE AS
    /// IS UP IS STILL A REPLACED PROJECT.**
    ///
    /// ▶ `still_over` compared the project's id alone. A room's snapshot of the
    /// same song — or a recovery of it — keeps the id, so the file the producer
    /// chose for one project was written with another.
    #[test]
    fn a_same_id_project_adopted_during_save_as_is_caught() {
        let host = a_session();
        let mut guest = a_session();
        if let Err(error) = guest.adopt_snapshot(&host.snapshot()) {
            panic!("the host's song was not adopted: {error}");
        }
        let before = session_over(&guest);
        let log = guest.project().log().mark();
        // The room sends the snapshot again while Save As is up.
        if let Err(error) = guest.adopt_snapshot(&host.snapshot()) {
            panic!("the same song was not adopted again: {error}");
        }
        let now = session_over(&guest);
        // ⚠ The id and the log's mark were ALL the check used to compare, and
        // neither moves — which is the defect.
        assert_eq!(
            now.project, before.project,
            "the fixture must replace the project with one of the SAME id"
        );
        assert_eq!(guest.project().log().mark(), log);
        let refused = still_over(before, now, false);
        assert!(
            refused
                .as_ref()
                .is_err_and(|sentence| sentence.contains("replaced")),
            "a same-id project adopted while Save As was up was not noticed — the file chosen for \
             one project is written with another: {refused:?}"
        );
    }

    /// ⛔⛔ **FINAL REVIEW B, ITEM 13 — A PEER'S EDIT WHILE OPEN IS UP DOES NOT
    /// REFUSE IT.**
    ///
    /// ▶ Open was refused whenever the log moved while its dialog was up and
    /// the project was dirty — and in a room the log moves with every peer's
    /// edit, so Open never worked. ⚠ A peer's edit lives on in the room; only
    /// this producer's own unsaved work may stop an Open.
    #[test]
    fn a_peers_edit_while_open_is_up_does_not_refuse_it() {
        let mut host = a_session();
        let track = wavelyne_project::Track::new(wavelyne_project::TrackKind::Audio, "Vocal");
        let track_id = track.id;
        let added = host.commit(wavelyne_project::ops::add_track(track), 1);
        assert!(matches!(added, Ok(Some(_))), "{added:?}");
        host.set_sharing(true);
        let mut guest = a_session();
        if let Err(error) = guest.adopt_snapshot(&host.snapshot()) {
            panic!("the host's song was not adopted: {error}");
        }
        guest.set_sharing(true);

        // File ▸ Open goes up; the page has already asked about the unsaved track.
        let before = session_over(&host);
        let log = host.project().log().mark();
        assert!(before.dirty, "the fixture holds unsaved work");
        // A peer renames the track while it is up.
        let renamed = guest.commit(wavelyne_project::ops::rename_track(track_id, "Lead"), 2);
        assert!(matches!(renamed, Ok(Some(_))), "{renamed:?}");
        let outgoing = guest.drain_outbox();
        let Some(raw) = outgoing.first() else {
            panic!("the guest's edit never went out");
        };
        let admitted = host.admit(
            &wavelyne_project::peer::PeerId::new("00000000000000a1"),
            raw,
        );
        assert!(
            admitted
                .as_ref()
                .is_ok_and(|admission| admission.operation.is_some()),
            "the fixture's peer edit did not land"
        );

        let now = session_over(&host);
        assert!(now.dirty);
        // ⚠ The log DID move, dirty — which is all the old check needed to refuse.
        assert_ne!(host.project().log().mark(), log);
        assert_eq!(
            still_over(before, now, true),
            Ok(()),
            "a peer's edit refused File ▸ Open — in a busy room Open never works"
        );
    }

    /// ⛔ **ONE FILE DIALOG AT A TIME** — H1, review item 9: a second answers
    /// as a cancel, and the flag is released even by a dialog that panicked.
    #[test]
    fn a_second_dialog_while_one_is_up_is_not_opened() {
        let outer = one_dialog(|| {
            let inner = one_dialog(|| Some("second"));
            assert_eq!(inner, None, "two file dialogs were up at once");
            Some("first")
        });
        assert_eq!(outer, Some("first"));
        let panicked = std::panic::catch_unwind(|| one_dialog::<()>(|| panic!("a dialog failed")));
        assert!(panicked.is_err());
        assert_eq!(
            one_dialog(|| Some(3)),
            Some(3),
            "a dialog that panicked left every later dialog refused"
        );
    }

    /// ⛔⛔ **A PANEL'S CLOSE HIDES IT ONLY WHILE THE MAIN WINDOW STAYS** —
    /// 425.2's review (HR9): a panel built after the main window's close began
    /// outlived it, and its ✕ only hid it — a process with no window holding
    /// the single-instance lock.
    #[test]
    fn a_panel_outliving_the_main_window_really_closes() {
        let panel = wavelyne_app::window::panel_label("mixer");
        assert!(
            a_close_hides(&panel, true),
            "a panel's close hides it (TASK-063A)"
        );
        assert!(
            !a_close_hides(&panel, false),
            "⛔ with the main window gone or going, a panel's ✕ only hid it"
        );
        assert!(!a_close_hides(MAIN_WINDOW, true), "the main window closes");
        assert!(!a_close_hides(MAIN_WINDOW, false), "the main window closes");
    }

    /// ⛔⛔ **A WINDOW THAT STOPS POLLING LETS ITS FACES GO WITH NO OTHER POLL**
    /// — 425.2's review (F1R6): the desk looked only when a window polled, so
    /// the last window drawing faces, closed, left them shown for good.
    #[test]
    fn a_window_that_stops_polling_lets_its_faces_go_unasked() {
        use wavelyne_audio::faceview::{FaceDesk, WINDOW_PATIENCE};
        let bank = wavelyne_audio::faces::FaceBank::new();
        let desk = FaceDesk::new(&bank);
        let start = std::time::Instant::now();
        let _ = desk.serve(
            "panel-mixer",
            "d=00112233-4455-6677-8899-aabbccddeeff",
            start,
        );
        assert_eq!(bank.shown(), 1);
        sweep_faces(&desk, start + std::time::Duration::from_millis(500));
        assert_eq!(
            bank.shown(),
            1,
            "a window inside its patience keeps its faces"
        );
        sweep_faces(
            &desk,
            start + WINDOW_PATIENCE + std::time::Duration::from_millis(1),
        );
        assert_eq!(
            bank.shown(),
            0,
            "⛔ a window that stopped polling kept its faces shown, the audio thread copying into them"
        );
    }

    /// ⛔ A folder is added only as the operating system's picker chose it (2026-11-17: Settings
    /// stages the add, Apply hands back a token): a token answers its folder, and one the picker
    /// never gave answers nothing.
    #[test]
    fn a_folder_is_added_only_as_the_picker_chose_it() {
        let chosen = std::path::PathBuf::from("C:/Plugins/Picked");
        let token = remember_pick(chosen.clone());
        assert_eq!(picked(token), Some(chosen));
        assert_eq!(picked(token + 1_000), None);
    }
}
