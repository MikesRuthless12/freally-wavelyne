//! ⛔⛔ **WAVELYNE RETRO RECORD — THE APPLICATION'S HALF** — TASK-481–483 (PRD
//! FR-144–146; the plan in `Freally Backroll/product-roadmap.md`).
//!
//! `wavelyne_audio::retro` is the audio thread's tap and the store it is
//! drained into. This is everything around them: the worker that drains the
//! tap every ten milliseconds, the settings (`retro.json`), what the panel is
//! told, a save — all of it, the last N seconds or a selection — **as a clip
//! on a track** or as a broadcast-wave file, the MIDI turned into a clip, and
//! the foot-switch.
//!
//! # ⛔ The trust rules (TASK-482)
//!
//! - **Nothing listens until the producer says so.** Capture starts on the
//!   press, after the consent is given once ([`RetroSettings::consented`]), and
//!   never by itself at launch.
//! - **What is held is in memory, and nowhere else.** No file is written until
//!   a save; [`RetroRecord::wipe`] zeroes it and gives the memory back; nothing
//!   here or behind it opens a socket.
//! - **The memory it holds is said** ([`RetroStatus::ram_bytes`]), and the
//!   panel says how much a length costs before it is applied.
//! - ⚠ The indicator that cannot be hidden is the page's
//!   (`components/retro/RetroIndicator.tsx`), drawn from [`RetroStatus::state`].
//!
//! # ⛔ Its own thread, never the UI's or the audio's
//!
//! The worker drains; a save copies out of the store a second at a time with
//! its lock given back between (`retro::copy_out`), so a save while capturing
//! loses no sample. A trigger from outside the page (the foot-switch, the
//! global hotkey, the tray) is a counter the worker reads, and the save it asks
//! for runs on a thread of its own: a long file written never stalls the drain.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_audio::engine::Controls;
use wavelyne_audio::retro::{
    self, copy_out_holding, Format, HeldMidi, Mode, Store, StoreError, DEFAULT_FLOOR_DB,
    GATE_ABOVE_FLOOR_DB, MAX_SECONDS, MIN_SECONDS,
};

use crate::store;

/// ⛔ The settings document, beside `midi.json` and `listen.json`.
pub const SETTINGS_FILE: &str = "retro.json";
/// ⛔ The folder a broadcast-wave save goes into, beside Takes and Renders.
/// ⚠ Nothing a command writes to may be a folder the page chose.
pub const FOLDER: &str = "Retro Record";
/// ⛔ **What every saved file and clip is called**, before its time.
pub const NAME: &str = "Wavelyne Retro Record";
/// The calibration's length (s): FR-016's *"3 s of room noise"*.
pub const CALIBRATION_SECONDS: u32 = 3;
/// A foot-switch press within this of the last is the same press (ms):
/// FR-012's debounce.
pub const DEBOUNCE_MS: u64 = 30;
/// ⛔ **Two triggers within this are one save** (ms): a global hotkey and the
/// window's own key both hearing one press, or a pedal bouncing.
pub const TRIGGER_GAP_MS: u64 = 300;
/// The widest waveform the page may ask for.
pub const MAX_COLUMNS: u32 = 4_096;
/// The worker's pass while capture is on (ms).
const PASS_MS: u64 = 10;
/// ⛔ TASK-679D: **passes the worker still runs at [`PASS_MS`] once capture
/// stops**, so a block the engine was writing as the tap closed is drained
/// into what is held before the worker sleeps.
const GRACE_PASSES: u32 = 5;
/// The sustain pedal.
const SUSTAIN: u8 = 64;

// ─────────────────────────────────────────────────────────────────────────────
// The settings
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **When the input is captured** — the panel's choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum RetroMode {
    /// Always.
    #[default]
    Always,
    /// While the transport plays.
    Playing,
    /// While a track is armed.
    Armed,
}

impl RetroMode {
    /// The engine's word for it.
    #[must_use]
    pub const fn engine(self) -> Mode {
        match self {
            Self::Always => Mode::Always,
            Self::Playing => Mode::Playing,
            Self::Armed => Mode::Armed,
        }
    }
}

/// ⛔ **How a sample is kept in memory** — the panel's choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum RetroFormat {
    /// 32-bit float.
    F32,
    /// 24-bit — the plan's proposed default (its open decision 7).
    #[default]
    I24,
    /// 16-bit.
    I16,
}

impl RetroFormat {
    /// The engine's word for it.
    #[must_use]
    pub const fn engine(self) -> Format {
        match self {
            Self::F32 => Format::F32,
            Self::I24 => Format::I24,
            Self::I16 => Format::I16,
        }
    }
}

/// ⛔ **Where a save goes.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum RetroDestination {
    /// ⛔ A clip on a track — the armed one when it can hold it, a new one
    /// otherwise — at the tick it was played on.
    #[default]
    Clip,
    /// A broadcast-wave file (and a `.mid` beside it for the MIDI) in the
    /// Retro Record folder.
    Wav,
}

/// ⛔⛔ **RETRO RECORD'S SETTINGS**, per machine, in `retro.json`. ⚠ Read field
/// by field: one wrong-typed field falls back alone (TASK-430A's lesson).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroSettings {
    /// ⛔ **The producer said yes, once**, to the input being kept in memory.
    /// Nothing is captured before it.
    pub consented: bool,
    /// The buffer's length (s), 30 to 3,600.
    pub seconds: u32,
    /// How a sample is kept.
    pub format: RetroFormat,
    /// When capture happens.
    pub mode: RetroMode,
    /// The first input lane captured (0-based).
    pub first_lane: u16,
    /// A stereo pair from it, or that lane alone.
    pub stereo: bool,
    /// ⛔ Silence skipped on a save (FR-014).
    pub skip_silence: bool,
    /// The longest quiet kept on a save (s), 0.25 to 10.
    pub max_gap: f32,
    /// ⛔ **What one press saves**: the last this many seconds, or `0` for
    /// all that is held.
    pub key_saves: u32,
    /// Where a save goes.
    pub destination: RetroDestination,
    /// ⛔ **The foot-switch's controller**, or none: FR-012. The sustain pedal
    /// (64) is one choice; any learned one is another.
    pub footswitch: Option<u8>,
    /// ⛔ **The gate's threshold by hand** (dBFS), or `None` for the measured
    /// floor + 9 dB.
    pub threshold_db: Option<f32>,
    /// ⛔ **The global hotkey — opt-in, off by default** (owner, 2026-11-04).
    pub global_hotkey: bool,
    /// ⛔ **The tray icon — opt-in, off by default** (owner, 2026-11-04).
    pub tray: bool,
}

impl Default for RetroSettings {
    fn default() -> Self {
        Self {
            consented: false,
            seconds: 300,
            format: RetroFormat::I24,
            mode: RetroMode::Always,
            first_lane: 0,
            stereo: true,
            skip_silence: false,
            max_gap: 1.5,
            key_saves: 0,
            destination: RetroDestination::Clip,
            footswitch: None,
            threshold_db: None,
            global_hotkey: false,
            tray: false,
        }
    }
}

impl RetroSettings {
    /// ⛔ Every field kept in range.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.seconds = self.seconds.clamp(MIN_SECONDS, MAX_SECONDS);
        self.first_lane = self.first_lane.min(63);
        self.max_gap = if self.max_gap.is_finite() {
            self.max_gap.clamp(0.25, 10.0)
        } else {
            1.5
        };
        self.key_saves = self.key_saves.min(MAX_SECONDS);
        self.footswitch = self.footswitch.filter(|cc| *cc < 120);
        self.threshold_db = self
            .threshold_db
            .filter(|db| db.is_finite())
            .map(|db| db.clamp(-96.0, 0.0));
        self
    }

    /// ⛔ **Read field by field**: anything missing, mistyped or out of range
    /// takes its default and leaves the rest as written — `midi.json`'s own
    /// reader (`store::lenient`), so no field can be left off a hand-kept list.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        serde_json::from_str::<serde_json::Value>(text)
            .map_or_else(|_| Self::default(), |given| crate::store::lenient(&given))
            .sanitised()
    }

    /// The lanes a buffer of these settings keeps: a stereo pair, or one.
    #[must_use]
    pub const fn lanes(&self) -> u16 {
        if self.stereo {
            2
        } else {
            1
        }
    }
}

/// ⛔ **The gate's threshold in force**: by hand, or `floor` (the measured
/// floor, else [`DEFAULT_FLOOR_DB`]) + [`GATE_ABOVE_FLOOR_DB`].
fn threshold_of(settings: &RetroSettings, floor: Option<f32>) -> f32 {
    settings
        .threshold_db
        .unwrap_or_else(|| floor.unwrap_or(DEFAULT_FLOOR_DB) + GATE_ABOVE_FLOOR_DB)
}

/// The foot-switch's controller as the MIDI door's word: + 1, or 0 for none.
fn footswitch_word(controller: Option<u8>) -> u32 {
    controller.map_or(0, |cc| u32::from(cc) + 1)
}

// ─────────────────────────────────────────────────────────────────────────────
// What the page is told
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **Where Retro Record is** — the indicator's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum RetroState {
    /// Off, and nothing held.
    #[default]
    Off,
    /// ⛔ **Capturing** — the input is being kept, now.
    Capturing,
    /// On, but its mode holds it (the transport stopped, nothing armed).
    Waiting,
    /// Off, still holding what it heard.
    Holding,
}

/// ⛔ **One save, as the page is told it.**
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroSaved {
    /// What it is called.
    pub name: String,
    /// How long the audio is (s).
    pub seconds: f64,
    /// How many notes the MIDI clip has.
    pub notes: u32,
    /// Where it went.
    pub destination: RetroDestination,
    /// The file's name (never its folder: the page names no path).
    pub file: Option<String>,
    /// The tick it landed on, as a clip.
    #[ts(type = "number | null")]
    pub at_tick: Option<u64>,
    /// What pressed it: `key`, `footswitch`, `hotkey`, `tray` or `panel`.
    pub by: String,
    /// ⛔ A refusal, said — never a save that silently did nothing.
    pub problem: Option<String>,
}

/// ⛔⛔ **WHAT THE PANEL AND THE INDICATOR ARE TOLD**, five times a second.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroStatus {
    /// ⛔ The indicator's state.
    pub state: RetroState,
    /// The settings in force.
    pub settings: RetroSettings,
    /// The seconds held now.
    pub held_seconds: f64,
    /// The buffer's length (s) as allocated.
    pub capacity_seconds: f64,
    /// ⛔ **The memory held, in bytes** — FR-145: *"the RAM it holds shown"*.
    pub ram_bytes: f64,
    /// ⛔ What the chosen length costs, in bytes, before it is applied.
    pub ram_for_settings: f64,
    /// The oldest and the newest frame held (the store's numbers).
    pub oldest: f64,
    /// See [`Self::oldest`].
    pub newest: f64,
    /// The rate held at (Hz).
    pub rate: u32,
    /// The lanes held (0: MIDI alone).
    pub channels: u16,
    /// The input's level over the last 100 ms (dBFS); `null` for silence.
    pub level_db: Option<f32>,
    /// The noise floor measured (dBFS).
    pub floor_db: Option<f32>,
    /// ⛔ The gate's threshold in force: by hand, or the floor + 9 dB.
    pub threshold_db: f32,
    /// Whether the level is over the gate.
    pub gate_open: bool,
    /// A calibration is listening to the room.
    pub calibrating: bool,
    /// Frames and messages the capture lost, since it started.
    pub dropped: f64,
    /// The MIDI messages held.
    pub midi_held: u32,
    /// ⛔ How long the input has been exact zeros (ms) — a permission the
    /// system did not give, or a muted interface.
    pub silent_ms: f64,
    /// ⛔ There is no input to capture (no device, or no channels).
    pub no_input: bool,
    /// The input device's name.
    pub device: Option<String>,
    /// How many inputs it has — the lanes the panel may offer.
    pub input_channels: u16,
    /// The foot-switch is learning: the next controller pressed is it.
    pub learning: bool,
    /// How many saves, ever, this session.
    pub saves: u32,
    /// ⛔ How many saves were asked this session, refused ones too — R6-6 (488.2): the
    /// indicator says each, and a refusal like the last counts no save and names nothing.
    pub attempts: u32,
    /// The last save.
    pub last_saved: Option<RetroSaved>,
    /// ⛔ The global hotkey is registered with the system.
    pub hotkey_registered: bool,
    /// Why the global hotkey or the tray could not be set up.
    pub trigger_problem: Option<String>,
    /// A refusal the last command met.
    pub problem: Option<String>,
}

/// ⛔ **The waveform the panel draws**: each column's low and high, over the
/// frames `from..to`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroWave {
    /// The first frame drawn.
    pub from: f64,
    /// One past the last.
    pub to: f64,
    /// The rate (Hz), to say how long ago a column is.
    pub rate: u32,
    /// `[low, high]` per column.
    pub peaks: Vec<[f32; 2]>,
}

/// ⛔ **What a save asks for.**
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroSaveAsk {
    /// `all`, `last` (with [`Self::seconds`]) or `selection` (with
    /// [`Self::from`] and [`Self::to`]); anything else is what one press saves.
    pub range: String,
    /// The last how many seconds.
    pub seconds: Option<f64>,
    /// A selection's first frame.
    pub from: Option<f64>,
    /// One past its last.
    pub to: Option<f64>,
    /// Where it goes; `None` for the setting.
    pub destination: Option<RetroDestination>,
    /// What pressed it.
    pub by: Option<String>,
}

/// ⛔ **What a save answers**: what was saved, and the seam when it landed as
/// clips (the page absorbs it).
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroSaveAnswer {
    /// The save.
    pub saved: RetroSaved,
    /// The seam after it landed, when it did.
    pub seam: Option<crate::SeamState>,
}

/// ⛔ **The tray's words**, in the producer's language — the page's catalogue.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RetroTrayLabels {
    /// The icon's tooltip.
    pub tooltip: String,
    /// The item that saves.
    pub save: String,
    /// The item that brings the window back.
    pub show: String,
}

/// ⛔ **Retro Record, attached once at startup** (`main.rs`), for the seam's
/// commands and the hotkey's handler to reach.
static ATTACHED: OnceLock<Arc<RetroRecord>> = OnceLock::new();

/// Attaches the application's Retro Record; `false` when one already was.
pub fn attach(retro: Arc<RetroRecord>) -> bool {
    ATTACHED.set(retro).is_ok()
}

/// The Retro Record attached, if any.
#[must_use]
pub fn attached() -> Option<&'static Arc<RetroRecord>> {
    ATTACHED.get()
}

/// ⛔ **A trigger from outside the page.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// The MIDI foot-switch.
    FootSwitch,
    /// The global hotkey.
    Hotkey,
    /// The tray's menu.
    Tray,
}

impl Trigger {
    /// The word a save says it was pressed by.
    #[must_use]
    pub const fn by(self) -> &'static str {
        match self {
            Self::FootSwitch => "footswitch",
            Self::Hotkey => "hotkey",
            Self::Tray => "tray",
        }
    }

    const fn bit(self) -> u32 {
        match self {
            Self::FootSwitch => 1,
            Self::Hotkey => 2,
            Self::Tray => 4,
        }
    }
}

/// What the input is, as the engine has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputHost {
    /// The input device's name, while it runs.
    pub device: Option<String>,
    /// Its channels (0: none).
    pub channels: u16,
    /// The engine's rate (Hz).
    pub rate: u32,
}

impl InputHost {
    /// The rate a buffer is made at: the engine's, or 48 kHz before it runs.
    #[must_use]
    pub const fn rate_or_default(&self) -> u32 {
        if self.rate == 0 {
            48_000
        } else {
            self.rate
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// A take: what a save copied out
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **WHAT A SAVE TOOK OUT OF THE BUFFER**, before it is written anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct RetroTake {
    /// What it is called: `Wavelyne Retro Record YYYY-MM-DD HH-MM-SS`.
    pub name: String,
    /// The audio, interleaved (empty for MIDI alone).
    pub audio: Vec<f32>,
    /// Its lanes.
    pub channels: u16,
    /// Its rate (Hz).
    pub rate: u32,
    /// ⛔ The song's tick at its first frame, when the song was playing then;
    /// `None` for a take played with the transport stopped (it lands at the
    /// playhead).
    pub start_tick: Option<f64>,
    /// The MIDI, as notes in seconds from its start.
    pub notes: Vec<wavelyne_explorer::smf::Note>,
    /// How long the window is (s) — the audio's, before silence was skipped.
    pub seconds: f64,
    /// The wall clock at its first frame (ms since 1970, UTC).
    pub unix_ms: u64,
    /// The local time's offset from UTC (minutes) when it was taken.
    pub offset_minutes: i32,
}

impl RetroTake {
    /// How long the audio is (s), silence skipped or not.
    #[must_use]
    pub fn audio_seconds(&self) -> f64 {
        if self.channels == 0 || self.rate == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let frames = (self.audio.len() / usize::from(self.channels)) as f64;
        frames / f64::from(self.rate)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Retro Record
// ─────────────────────────────────────────────────────────────────────────────

/// What is held while capture is on, or after it.
type Held = Arc<Mutex<Store>>;

/// The save a trigger from outside the page runs (installed by the seam).
type Saver = Box<dyn Fn(Trigger) + Send + Sync>;

/// The mutable rest, behind one lock (never the store's).
#[derive(Debug, Default)]
struct Inner {
    /// A calibration's window, in the store's frames.
    calibration: Option<(u64, u64)>,
    /// The floor a calibration measured (dBFS).
    measured: Option<f32>,
    /// The last save.
    last_saved: Option<RetroSaved>,
    /// Saves this session.
    saves: u32,
    /// Saves asked this session, refused ones too.
    attempts: u32,
    /// A refusal the last command met.
    problem: Option<String>,
    /// The global hotkey's registration, as the seam reports it.
    hotkey_registered: bool,
    /// Why a trigger could not be set up.
    trigger_problem: Option<String>,
    /// When the last trigger ran a save (the tap's clock, ns).
    last_trigger: u64,
}

/// ⛔⛔ **WAVELYNE RETRO RECORD** — one per application, on the engine's tap.
pub struct RetroRecord {
    controls: Arc<Controls>,
    host: Box<dyn Fn() -> InputHost + Send + Sync>,
    armed: Box<dyn Fn() -> bool + Send + Sync>,
    data: Option<PathBuf>,
    settings: Mutex<RetroSettings>,
    held: Mutex<Option<Held>>,
    inner: Mutex<Inner>,
    // ── The MIDI door's words (atomics: the port's thread never waits) ────
    /// The foot-switch's controller + 1, or 0 for none.
    footswitch: AtomicU32,
    /// Learning: the next controller pressed becomes the foot-switch.
    learning: AtomicBool,
    /// A controller learned, + 1, for the worker to keep (0: none).
    learned: AtomicU32,
    /// Whether the pedal was down (its rising edge is the press).
    pedal_down: AtomicBool,
    /// The last press (the tap's clock, ns), for the debounce.
    pressed_at: AtomicU64,
    /// ⛔ Triggers waiting for the worker, a bit each.
    waiting: AtomicU32,
    /// The local time's offset from UTC (minutes), as the page last said.
    offset: AtomicI32,
    saver: OnceLock<Saver>,
    running: AtomicBool,
    /// ⛔ **The tap's one reader.** Its rings are single-consumer: the worker's
    /// drain, a new open's clear and a wipe's all take this, so two of them
    /// never read the same ring at once.
    reader: Mutex<()>,
    /// ⛔ R6-10 (488.2): **a wipe happened**, so the worker zeroes its own scratch on its next
    /// pass — the last block it drained is not left in it.
    scrub: AtomicBool,
    /// ⛔ TASK-679D: **how many passes the worker has run**, for its idle test and the release
    /// baseline: none while nothing is captured.
    passes: AtomicU64,
    /// ⛔ TASK-679D: **the worker's bell.** It woke twenty times a second for the life of the
    /// application with nothing held, and a hundred while minutes were held with capture off; it
    /// now sleeps until a trigger, a pedal learned, capture or a wipe rings it. ⚠ Its own `Arc`,
    /// so the worker, which holds Retro Record only weakly, can sleep by it.
    waker: Arc<crate::pacing::Waker>,
}

impl Drop for RetroRecord {
    /// ⚠ The worker, asleep, wakes to find Retro Record gone, and ends.
    fn drop(&mut self) {
        self.waker.wake();
    }
}

impl std::fmt::Debug for RetroRecord {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("RetroRecord").finish_non_exhaustive()
    }
}

/// A lock, whatever a panicking holder left behind.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl RetroRecord {
    /// ⛔ **Retro Record on `controls`' tap**, the input as `host` says, a track
    /// armed as `armed` says, its settings in `data` (`None`: kept in memory
    /// only — a test's). Capture is OFF: nothing listens until
    /// [`Self::capture`] is pressed.
    #[must_use]
    pub fn new(
        controls: Arc<Controls>,
        host: impl Fn() -> InputHost + Send + Sync + 'static,
        armed: impl Fn() -> bool + Send + Sync + 'static,
        data: Option<PathBuf>,
    ) -> Arc<Self> {
        let settings = data
            .as_deref()
            .and_then(|dir| std::fs::read_to_string(dir.join(SETTINGS_FILE)).ok())
            .map(|text| RetroSettings::parse(&text))
            .unwrap_or_default();
        let footswitch = footswitch_word(settings.footswitch);
        Arc::new(Self {
            controls,
            host: Box::new(host),
            armed: Box::new(armed),
            data,
            settings: Mutex::new(settings),
            held: Mutex::new(None),
            inner: Mutex::new(Inner::default()),
            footswitch: AtomicU32::new(footswitch),
            learning: AtomicBool::new(false),
            learned: AtomicU32::new(0),
            pedal_down: AtomicBool::new(false),
            pressed_at: AtomicU64::new(0),
            waiting: AtomicU32::new(0),
            offset: AtomicI32::new(0),
            saver: OnceLock::new(),
            running: AtomicBool::new(false),
            reader: Mutex::new(()),
            scrub: AtomicBool::new(false),
            passes: AtomicU64::new(0),
            waker: Arc::new(crate::pacing::Waker::new()),
        })
    }

    /// ⛔ TASK-679D: how many passes the worker has run.
    #[must_use]
    pub fn worker_passes(&self) -> u64 {
        self.passes.load(Ordering::Acquire)
    }

    /// ⛔ **The product's**, its settings beside the application's data.
    #[must_use]
    pub fn on_this_machine(
        controls: Arc<Controls>,
        host: impl Fn() -> InputHost + Send + Sync + 'static,
        armed: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Arc<Self> {
        Self::new(controls, host, armed, store::data_dir())
    }

    /// ⛔ **The save a trigger from outside the page runs** — the seam's,
    /// once. `false` when one was already installed.
    pub fn on_trigger(&self, saver: impl Fn(Trigger) + Send + Sync + 'static) -> bool {
        self.saver.set(Box::new(saver)).is_ok()
    }

    /// The settings in force.
    #[must_use]
    pub fn settings(&self) -> RetroSettings {
        lock(&self.settings).clone()
    }

    /// ⛔ **New settings**, kept in range and written down. A new length,
    /// format or lane choice while something is held starts the buffer again
    /// (the panel says so before it is applied); the mode applies from the
    /// next block.
    ///
    /// # Errors
    /// The buffer could not be made again at the new size.
    pub fn set(self: &Arc<Self>, wanted: RetroSettings) -> Result<RetroStatus, String> {
        let wanted = wanted.sanitised();
        let before = std::mem::replace(&mut *lock(&self.settings), wanted.clone());
        if !wanted.consented {
            // ⛔ The consent taken back: nothing is kept a moment longer.
            self.release();
        }
        self.footswitch
            .store(footswitch_word(wanted.footswitch), Ordering::Relaxed);
        self.controls.retro.set_mode(wanted.mode.engine());
        self.remember();
        let reshaped = before.seconds != wanted.seconds
            || before.format != wanted.format
            || before.stereo != wanted.stereo
            || before.first_lane != wanted.first_lane;
        if reshaped && lock(&self.held).is_some() {
            let was_on = self.controls.retro.is_open();
            self.release();
            if was_on {
                self.capture(true)?;
            }
        }
        Ok(self.status())
    }

    /// Writes the settings down; a failure is said on the status.
    fn remember(&self) {
        let Some(dir) = self.data.as_deref() else {
            return;
        };
        let settings = self.settings();
        let written = serde_json::to_string_pretty(&settings)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                std::fs::create_dir_all(dir)
                    .and_then(|()| std::fs::write(dir.join(SETTINGS_FILE), text))
                    .map_err(|error| error.to_string())
            });
        if let Err(problem) = written {
            eprintln!("⛔ retro.json was not saved: {problem}");
            lock(&self.inner).problem = Some("retro.notRemembered".to_owned());
        }
    }

    /// ⛔ **The local time's offset from UTC** (minutes east), as the page
    /// knows it — a saved file's name and timestamp are local time.
    pub fn set_offset(&self, minutes: i32) {
        self.offset
            .store(minutes.clamp(-16 * 60, 16 * 60), Ordering::Relaxed);
    }

    /// ⛔⛔ **CAPTURE ON OR OFF** — the press.
    ///
    /// On: refused until the producer has consented; the buffer is made (or
    /// the one held is kept, if it still fits the input) and the tap opened.
    /// Off: the tap closed, what was heard still held until a wipe.
    ///
    /// # Errors
    /// Not consented, or the memory could not be had.
    pub fn capture(self: &Arc<Self>, on: bool) -> Result<RetroStatus, String> {
        if !on {
            self.controls.retro.close();
            // ⛔ TASK-679D: the worker drains what came before the close, then sleeps.
            self.waker.wake();
            return Ok(self.status());
        }
        let settings = self.settings();
        if !settings.consented {
            return Err("retro.notConsented".to_owned());
        }
        let host = (self.host)();
        let rate = host.rate_or_default();
        // ⚠ A lane past the device's own is not there: MIDI alone, said as
        // no channels held.
        let lanes = settings.lanes().min(
            host.channels
                .saturating_sub(settings.first_lane.min(host.channels)),
        );
        let fits = lock(&self.held).as_ref().is_some_and(|held| {
            let held = lock(held);
            held.rate() == rate && held.channels() == lanes
        });
        let made = if fits {
            None
        } else {
            Some(
                Store::new(settings.seconds, rate, lanes, settings.format.engine())
                    .map_err(|error| refusal_of(&error))?,
            )
        };
        let let_go = {
            // ⚠ `open` clears the rings: the reader's work. ⛔ R6-3: and the buffer is swapped
            // under the reader too, so the drain never writes into the one let go.
            let _reader = lock(&self.reader);
            let let_go = made.and_then(|made| lock(&self.held).replace(Arc::new(Mutex::new(made))));
            self.controls
                .retro
                .open(settings.first_lane, lanes, settings.mode.engine());
            let_go
        };
        // ⛔⛔ R6-3 (488.2): **a buffer that no longer fits is zeroed before it is let go**
        // (FR-025) — it was dropped as it was, minutes of what was heard freed unzeroed.
        if let Some(old) = let_go {
            lock(&old).wipe();
        }
        lock(&self.inner).problem = None;
        self.start_worker();
        // ⛔ TASK-679D: a worker already running, asleep, drains from now.
        self.waker.wake();
        Ok(self.status())
    }

    /// ⛔⛔ **THE PANIC WIPE** — capture off, every sample held zeroed, the
    /// MIDI let go, and the memory given back. Nothing of what was heard is
    /// left (FR-025).
    pub fn wipe(&self) -> RetroStatus {
        // ⚠ `release` closes the tap first.
        self.release();
        lock(&self.inner).calibration = None;
        self.status()
    }

    /// The buffer zeroed and dropped; the tap's rings zeroed and let go, and the worker's scratch
    /// zeroed on its next pass.
    ///
    /// ⛔ R6-3 (488.2): the buffer is taken under the reader, so a drain that took it a moment
    /// before finds it gone rather than writing what it drains into it after the wipe.
    fn release(&self) {
        self.controls.retro.close();
        let taken = {
            let _reader = lock(&self.reader);
            // ⛔ R6-10 (488.2): the tap's half of the wipe — see `RetroTap::wipe`.
            if !self.controls.retro.wipe() {
                eprintln!("⛔ Retro Record's hand-over rings could not be zeroed");
            }
            lock(&self.held).take()
        };
        if let Some(held) = taken {
            lock(&held).wipe();
        }
        // ⛔ R6-10: and the worker's own buffer, which held the last block it drained.
        self.scrub.store(true, Ordering::Release);
        // ⛔ TASK-679D: now, not when the worker next happens to wake.
        self.waker.wake();
    }

    /// ⛔ **Calibrate the gate**: the next three seconds are the room.
    pub fn calibrate(&self) -> RetroStatus {
        let window = lock(&self.held).as_ref().map(|held| {
            let held = lock(held);
            let from = held.written();
            (
                from,
                from + u64::from(CALIBRATION_SECONDS) * u64::from(held.rate()),
            )
        });
        lock(&self.inner).calibration = window;
        self.status()
    }

    /// ⛔ **The foot-switch learns**: the next controller pressed is it.
    pub fn learn(&self, on: bool) -> RetroStatus {
        self.learning.store(on, Ordering::Relaxed);
        self.status()
    }

    /// The global hotkey's registration and any problem with it or the tray,
    /// as the seam found them.
    pub fn note_triggers(&self, registered: bool, problem: Option<String>) {
        let mut inner = lock(&self.inner);
        inner.hotkey_registered = registered;
        inner.trigger_problem = problem;
    }

    // ── The MIDI door ─────────────────────────────────────────────────────

    /// ⛔⛔ **A RAW MESSAGE FROM THE HARDWARE KEYBOARD**, on the MIDI stack's
    /// thread, before the keyboard plays it: kept in the buffer when capture
    /// is, and heard for the foot-switch. ⛔ Atomics only — this thread never
    /// waits on a lock, never allocates. The message still plays; the
    /// foot-switch is never taken away from the instrument.
    pub fn hear_midi(&self, data: &[u8]) {
        let _ = self.controls.retro.midi(data);
        let [status, controller, value] = match data {
            [status, controller, value, ..] => [*status, *controller, *value],
            _ => return,
        };
        if status & 0xF0 != 0xB0 {
            return;
        }
        let down = value >= 64;
        if self.learning.load(Ordering::Relaxed) {
            if down && controller < 120 {
                self.learned
                    .store(u32::from(controller) + 1, Ordering::Relaxed);
                self.footswitch
                    .store(u32::from(controller) + 1, Ordering::Relaxed);
                self.learning.store(false, Ordering::Relaxed);
                // ⛔ TASK-679D: kept by the worker now. ⚠ An atomic store and an
                // `unpark`: no lock, no allocation, as this thread requires.
                self.waker.wake();
            }
            return;
        }
        if self.footswitch.load(Ordering::Relaxed) != u32::from(controller) + 1 {
            return;
        }
        let was = self.pedal_down.swap(down, Ordering::Relaxed);
        if !down || was {
            return;
        }
        let now = self.controls.retro.now_nanos();
        let last = self.pressed_at.load(Ordering::Relaxed);
        if last != 0 && now.saturating_sub(last) < DEBOUNCE_MS * 1_000_000 {
            return;
        }
        self.pressed_at.store(now, Ordering::Relaxed);
        self.trigger(Trigger::FootSwitch);
    }

    /// ⛔ **A trigger from outside the page** — a bit the worker reads; the
    /// save it asks for runs on a thread of its own.
    pub fn trigger(&self, trigger: Trigger) {
        self.waiting.fetch_or(trigger.bit(), Ordering::AcqRel);
        // ⛔ TASK-679D: answered now. ⚠ Lock-free, so the MIDI port's thread may ring it.
        self.waker.wake();
    }

    // ── The worker ────────────────────────────────────────────────────────

    /// ⛔ **The worker, once** — `main.rs` starts it at launch, so a trigger
    /// pressed with nothing held is answered (*nothing is held*) rather than
    /// lost; capture starts it too. ⚠ It holds only a weak reference: when
    /// Retro Record is dropped, the thread ends.
    pub fn start_worker(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::AcqRel) {
            return;
        }
        let weak = Arc::downgrade(self);
        let waker = Arc::clone(&self.waker);
        let spawned = std::thread::Builder::new()
            .name("wavelyne-retro".to_owned())
            .spawn(move || {
                waker.adopt();
                let mut scratch = vec![0.0_f32; retro::TRANSFER_SAMPLES];
                let mut grace = GRACE_PASSES;
                while let Some(this) = weak.upgrade() {
                    let busy = this.pass(&mut scratch);
                    this.passes.fetch_add(1, Ordering::AcqRel);
                    drop(this);
                    // ⛔⛔ TASK-679D: capturing, a pass every PASS_MS; stopped,
                    // a few more for what was on its way, then asleep until
                    // something rings (`waker`).
                    if busy {
                        grace = GRACE_PASSES;
                    } else if grace > 0 {
                        grace -= 1;
                    } else {
                        waker.sleep(None);
                        grace = GRACE_PASSES;
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(PASS_MS));
                }
            });
        if spawned.is_err() {
            self.running.store(false, Ordering::Release);
            lock(&self.inner).problem = Some("retro.noWorker".to_owned());
        }
    }

    /// ⛔⛔ **ONE PASS OF THE WORKER** — the tap drained into the store, the arm
    /// handed to the tap, a calibration finished, a learned foot-switch kept,
    /// and the triggers sent to their saves. `true` while capturing: something
    /// held and the tap open (TASK-679D: held with capture off, nothing comes in
    /// to drain, and the worker may sleep).
    /// ⚠ Public for the tests, which run it without the thread.
    pub fn pass(self: &Arc<Self>, scratch: &mut [f32]) -> bool {
        self.controls.retro.set_armed((self.armed)());
        let held = lock(&self.held).clone();
        let busy = held.is_some() && self.controls.retro.is_open();
        match held {
            Some(held) => self.drain(&held, scratch),
            None => {
                let _reader = lock(&self.reader);
                self.controls.retro.clear();
            }
        }
        // ⛔ R6-10 (488.2): after a wipe, nothing of what was heard in this buffer either.
        if self.scrub.swap(false, Ordering::AcqRel) {
            scratch.fill(0.0);
        }
        let learned = self.learned.swap(0, Ordering::Relaxed);
        if learned != 0 {
            // ⚠ In range already: `hear_midi` learns only a controller under 120.
            lock(&self.settings).footswitch = u8::try_from(learned - 1).ok();
            self.remember();
        }
        let waiting = self.waiting.swap(0, Ordering::AcqRel);
        for trigger in [Trigger::FootSwitch, Trigger::Hotkey, Trigger::Tray] {
            if waiting & trigger.bit() != 0 {
                self.dispatch(trigger);
            }
        }
        busy
    }

    /// Every waiting span into the store, and the MIDI after it.
    fn drain(&self, held: &Held, scratch: &mut [f32]) {
        let _reader = lock(&self.reader);
        // ⛔⛔ R6-3 (488.2): **only into the buffer that is held.** The pass took its buffer
        // before this lock; a wipe or a new buffer in between left it one that was let go, and
        // the drain wrote the newest input into it after its wipe — unzeroed again, and gone from
        // the buffer that is held. Swapped and taken under this lock, it is seen here.
        if !lock(&self.held)
            .as_ref()
            .is_some_and(|now| Arc::ptr_eq(now, held))
        {
            return;
        }
        let tap = &self.controls.retro;
        let generation = tap.generation();
        let mut store = lock(held);
        let lanes = usize::from(store.channels());
        // ⚠ The engine's rate moved under the buffer (a new device): what is
        // held cannot be stitched to what comes, so it starts again, said.
        if tap.rate() != 0 && tap.rate() != store.rate() && tap.is_open() {
            let settings = self.settings();
            if let Ok(made) = Store::new(
                settings.seconds,
                tap.rate(),
                store.channels(),
                settings.format.engine(),
            ) {
                store.wipe();
                *store = made;
                tap.clear();
                lock(&self.inner).problem = Some("retro.rateChanged".to_owned());
            }
            return;
        }
        while let Some(span) = tap.next_span() {
            let wanted = (span.taken as usize * lanes).min(scratch.len());
            let got = tap.read(&mut scratch[..wanted]);
            if span.generation == generation && got == wanted {
                store.take(&span, &scratch[..wanted]);
            }
        }
        while let Some(event) = tap.next_midi() {
            if event.generation == generation {
                store.note_midi(&event);
            }
        }
        let calibration = lock(&self.inner).calibration;
        if let Some((from, to)) = calibration {
            if store.written() >= to {
                let floor = store.level_db(from, to).max(retro::LOWEST_FLOOR_DB);
                let mut inner = lock(&self.inner);
                inner.measured = Some(floor);
                inner.calibration = None;
            }
        }
    }

    /// A trigger's save, on a thread of its own, at most one per
    /// [`TRIGGER_GAP_MS`].
    fn dispatch(self: &Arc<Self>, trigger: Trigger) {
        let now = self.controls.retro.now_nanos();
        {
            let mut inner = lock(&self.inner);
            if inner.last_trigger != 0
                && now.saturating_sub(inner.last_trigger) < TRIGGER_GAP_MS * 1_000_000
            {
                return;
            }
            inner.last_trigger = now;
        }
        if self.saver.get().is_none() {
            return;
        }
        let this = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("wavelyne-retro-save".to_owned())
            .spawn(move || {
                if let Some(saver) = this.saver.get() {
                    saver(trigger);
                }
            });
    }

    // ── What the page reads ───────────────────────────────────────────────

    /// ⛔⛔ **WHAT THE PANEL AND THE INDICATOR ARE TOLD.**
    #[must_use]
    pub fn status(&self) -> RetroStatus {
        let settings = self.settings();
        let host = (self.host)();
        let tap = &self.controls.retro;
        let inner = lock(&self.inner);
        let mut status = RetroStatus {
            settings: settings.clone(),
            device: host.device.clone(),
            input_channels: host.channels,
            no_input: host.device.is_none() || host.channels == 0,
            learning: self.learning.load(Ordering::Relaxed),
            saves: inner.saves,
            attempts: inner.attempts,
            last_saved: inner.last_saved.clone(),
            hotkey_registered: inner.hotkey_registered,
            trigger_problem: inner.trigger_problem.clone(),
            problem: inner.problem.clone(),
            calibrating: inner.calibration.is_some(),
            dropped: lossy(tap.dropped()),
            ..RetroStatus::default()
        };
        let measured = inner.measured;
        drop(inner);
        status.ram_for_settings = lossy(retro::bytes_for(
            settings.seconds,
            host.rate_or_default(),
            settings.lanes(),
            settings.format.engine(),
        ));
        let held = lock(&self.held).clone();
        let open = tap.is_open();
        status.state = match (&held, open, tap.capturing()) {
            (_, true, true) => RetroState::Capturing,
            (_, true, false) => RetroState::Waiting,
            (Some(_), false, _) => RetroState::Holding,
            (None, false, _) => RetroState::Off,
        };
        if let Some(held) = held {
            let store = lock(&held);
            let rate = f64::from(store.rate().max(1));
            status.rate = store.rate();
            status.channels = store.channels();
            status.oldest = lossy(store.oldest());
            status.newest = lossy(store.written());
            status.held_seconds = lossy(store.held()) / rate;
            #[allow(clippy::cast_precision_loss)]
            let capacity = store.capacity() as f64;
            status.capacity_seconds = capacity / rate;
            status.ram_bytes = lossy(store.held_bytes());
            status.midi_held = u32::try_from(store.midi_held()).unwrap_or(u32::MAX);
            let tenth = u64::from(store.rate()) / 10;
            let level = store.level_db(store.written().saturating_sub(tenth), store.written());
            status.level_db = level.is_finite().then_some(level);
            status.floor_db = measured.or_else(|| store.floor_db());
            status.silent_ms = lossy(store.zero_frames()) * 1_000.0 / rate;
        }
        status.threshold_db = threshold_of(&settings, status.floor_db);
        status.gate_open = status
            .level_db
            .is_some_and(|level| level >= status.threshold_db);
        status
    }

    /// ⛔ **The waveform of everything held**, in `columns` (at most
    /// [`MAX_COLUMNS`]) — from the summary, never the samples.
    #[must_use]
    pub fn wave(&self, columns: u32) -> RetroWave {
        let columns = columns.min(MAX_COLUMNS) as usize;
        let Some(held) = lock(&self.held).clone() else {
            return RetroWave::default();
        };
        let store = lock(&held);
        let (from, to) = (store.oldest(), store.written());
        RetroWave {
            from: lossy(from),
            to: lossy(to),
            rate: store.rate(),
            peaks: store.wave(from, to, columns),
        }
    }

    // ── A save ────────────────────────────────────────────────────────────

    /// ⛔⛔ **WHAT A SAVE TAKES OUT** — the range asked for, copied out while
    /// capture goes on, its MIDI as notes, where the song was, and its name.
    ///
    /// # Errors
    /// A catalogue key: nothing held, nothing in the range, or the range was
    /// overwritten.
    pub fn take(&self, ask: &RetroSaveAsk) -> Result<RetroTake, String> {
        let held = lock(&self.held)
            .clone()
            .ok_or_else(|| "retro.nothingHeld".to_owned())?;
        let settings = self.settings();
        let store = lock(&held);
        let (oldest, newest) = (store.oldest(), store.written());
        let (rate, channels) = (store.rate(), store.channels());
        let (from, to) = range_of(ask, &settings, oldest, newest, rate);
        if to <= from {
            return Err("retro.nothingInRange".to_owned());
        }
        let unix_ms = self.controls.retro.epoch_unix_ms() + store.nanos_at(from) / 1_000_000;
        let start_tick = store.tick_at(from);
        let (events, before) = (store.midi_in(from, to), store.midi_in(oldest, from));
        // ⛔⛔ R6-1 (488.2): **the copy begins under the hold the range was decided under.** Let
        // go between, the worker's next drain moved a full buffer's oldest frame past `from`, and
        // a save of everything held — one press's default — was refused as overwritten.
        let mut audio = if channels == 0 {
            drop(store);
            Vec::new()
        } else {
            copy_out_holding(&held, store, from, to).map_err(|error| refusal_of(&error))?
        };
        if settings.skip_silence && channels > 0 {
            // ⚠ The panel's own figure ([`Self::status`]'s), without the rest of a status. The
            // inner lock let go before the store's: the drain takes them the other way round.
            let measured = lock(&self.inner).measured;
            let threshold = threshold_of(&settings, measured.or_else(|| lock(&held).floor_db()));
            audio = retro::skip_silence(
                &audio,
                usize::from(channels),
                rate,
                threshold,
                f64::from(settings.max_gap),
            );
        }
        let pedal = settings.footswitch != Some(SUSTAIN);
        let notes = notes_of(&before, &events, from, to, rate, pedal);
        // ⛔ R6-4 (488.2): **a save of nothing is a refusal, said** — silence skipped over a
        // window of nothing but silence, or MIDI alone with no note in it — never a clip of
        // nothing counted as saved, nor a file that was never written.
        if audio.is_empty() && notes.is_empty() {
            return Err("retro.nothingInRange".to_owned());
        }
        let offset = self.offset.load(Ordering::Relaxed);
        #[allow(clippy::cast_precision_loss)]
        let seconds = (to - from) as f64 / f64::from(rate.max(1));
        Ok(RetroTake {
            name: name_at(unix_ms, offset),
            audio,
            channels,
            rate,
            start_tick,
            notes,
            seconds,
            unix_ms,
            offset_minutes: offset,
        })
    }

    /// ⛔ **A save, kept** — what the panel says about it, and the count.
    pub fn note_saved(&self, saved: RetroSaved) {
        let mut inner = lock(&self.inner);
        if saved.problem.is_none() {
            inner.saves = inner.saves.saturating_add(1);
        }
        inner.attempts = inner.attempts.saturating_add(1);
        inner.last_saved = Some(saved);
    }
}

/// ⛔ A store's refusal as the page's catalogue key.
fn refusal_of(error: &StoreError) -> String {
    match error {
        StoreError::Overwritten => "retro.overwritten",
        StoreError::OutOfMemory { .. } => "retro.outOfMemory",
        StoreError::Rate { .. } => "retro.rate",
    }
    .to_owned()
}

/// A count as the page's number.
#[allow(clippy::cast_precision_loss)]
const fn lossy(value: u64) -> f64 {
    value as f64
}

/// ⛔ **The frames a save asks for**, inside what is held.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn range_of(
    ask: &RetroSaveAsk,
    settings: &RetroSettings,
    oldest: u64,
    newest: u64,
    rate: u32,
) -> (u64, u64) {
    let last = |seconds: f64| {
        let frames = (seconds.max(0.0) * f64::from(rate)) as u64;
        (newest.saturating_sub(frames).max(oldest), newest)
    };
    match ask.range.as_str() {
        "all" => (oldest, newest),
        "last" => last(ask.seconds.unwrap_or(60.0)),
        "selection" => {
            let from = ask.from.unwrap_or(0.0).max(0.0) as u64;
            let to = ask.to.unwrap_or(0.0).max(0.0) as u64;
            let (from, to) = (from.min(to), from.max(to));
            (from.clamp(oldest, newest), to.clamp(oldest, newest))
        }
        _ if settings.key_saves == 0 => (oldest, newest),
        _ => last(f64::from(settings.key_saves)),
    }
}

/// ⛔⛔ **THE MIDI OF FRAMES `from..to` AS NOTES**, in seconds from `from`.
///
/// - A key down before the window and still down at its start begins at 0 —
///   FR-017's *"note-on synthesised at clip start"* — found in `before`.
/// - A key still down at the end ends there.
/// - ⚠ With `pedal`, the sustain pedal holds a released note until it lifts,
///   exactly as the keyboard's door plays it (`midiin`): the note is as long as
///   it was heard. Without (the pedal is the foot-switch), it holds nothing.
#[must_use]
pub fn notes_of(
    before: &[HeldMidi],
    events: &[HeldMidi],
    from: u64,
    to: u64,
    rate: u32,
    pedal: bool,
) -> Vec<wavelyne_explorer::smf::Note> {
    let mut keys = Keyboard {
        from,
        rate: f64::from(rate.max(1)),
        pedal,
        down: vec![None; 16 * 128],
        ringing: vec![false; 16 * 128],
        sustain: [false; 16],
        notes: Vec::new(),
    };
    for event in before {
        keys.play(event, false);
    }
    for event in events {
        keys.play(event, true);
    }
    for key in 0..keys.down.len() {
        keys.let_go(key, to, true);
    }
    let mut notes = keys.notes;
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.key.cmp(&b.key)));
    notes
}

/// [`notes_of`]'s keyboard, a key `channel × 128 + note`: which keys are down,
/// which a pedal keeps ringing, and the notes closed so far.
struct Keyboard {
    /// The window's first frame.
    from: u64,
    /// Frames a second.
    rate: f64,
    /// Whether the sustain pedal holds a released note.
    pedal: bool,
    /// A key down: when (frame) and how hard.
    down: Vec<Option<(u64, u8)>>,
    /// Released, and held by the pedal.
    ringing: Vec<bool>,
    /// The pedal, per channel.
    sustain: [bool; 16],
    notes: Vec<wavelyne_explorer::smf::Note>,
}

impl Keyboard {
    /// Seconds from the window's start.
    #[allow(clippy::cast_precision_loss)]
    fn seconds(&self, frame: u64) -> f64 {
        frame.saturating_sub(self.from) as f64 / self.rate
    }

    /// ⚠ `key` let go at `at`: a note when `keep` (the window's own events),
    /// only forgotten before the window.
    #[allow(clippy::cast_possible_truncation)]
    fn let_go(&mut self, key: usize, at: u64, keep: bool) {
        let Some((start, velocity)) = self.down[key].take() else {
            return;
        };
        if !keep {
            return;
        }
        let start = start.max(self.from);
        self.notes.push(wavelyne_explorer::smf::Note {
            start: self.seconds(start),
            duration: (self.seconds(at) - self.seconds(start))
                .max(wavelyne_explorer::smf::MIN_NOTE_SECONDS),
            key: (key % 128) as u8,
            velocity: velocity.clamp(1, 127),
        });
    }

    /// One message heard.
    fn play(&mut self, event: &HeldMidi, keep: bool) {
        let status = event.bytes[0] & 0xF0;
        let channel = usize::from(event.bytes[0] & 0x0F);
        let key = channel * 128 + usize::from(event.bytes[1] & 0x7F);
        let value = event.bytes[2] & 0x7F;
        match status {
            0x90 if value > 0 => {
                // ⚠ A key struck again while it rang: the old note ends here.
                self.let_go(key, event.frame, keep);
                self.down[key] = Some((event.frame, value));
                self.ringing[key] = false;
            }
            0x80 | 0x90 => {
                if self.pedal && self.sustain[channel] {
                    self.ringing[key] = true;
                } else {
                    self.let_go(key, event.frame, keep);
                }
            }
            0xB0 if event.bytes[1] == SUSTAIN && self.pedal => {
                let held = value >= 64;
                if self.sustain[channel] && !held {
                    for key in channel * 128..(channel + 1) * 128 {
                        if std::mem::take(&mut self.ringing[key]) {
                            self.let_go(key, event.frame, keep);
                        }
                    }
                }
                self.sustain[channel] = held;
            }
            _ => {}
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The files
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The local date and time of `unix_ms`**, `offset` minutes east of UTC:
/// `(year, month, day, hour, minute, second, milliseconds since midnight)`.
#[must_use]
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation
)]
pub fn local_time(unix_ms: u64, offset: i32) -> (i64, u32, u32, u32, u32, u32, u64) {
    let local = unix_ms as i64 + i64::from(offset) * 60_000;
    let days = local.div_euclid(86_400_000);
    let of_day = local.rem_euclid(86_400_000) as u64;
    let (year, month, day) = crate::calendar::civil_from_days(days);
    let seconds = of_day / 1_000;
    (
        year,
        month,
        day,
        (seconds / 3_600) as u32,
        (seconds / 60 % 60) as u32,
        (seconds % 60) as u32,
        of_day,
    )
}

/// ⛔ **A save's name**: `Wavelyne Retro Record YYYY-MM-DD HH-MM-SS`, local
/// time — legal on every system (no colon).
#[must_use]
pub fn name_at(unix_ms: u64, offset: i32) -> String {
    let (year, month, day, hour, minute, second, _) = local_time(unix_ms, offset);
    format!("{NAME} {year:04}-{month:02}-{day:02} {hour:02}-{minute:02}-{second:02}")
}

/// The most names [`free_path`] tries: the name, then ` 2` to ` 9999`.
const MAX_NAMES: u32 = 10_000;

/// ⛔⛔ **A FILE NAME IN `dir` NOBODY HAS, CLAIMED** — the name, then ` 2`, ` 3`… — R6-2 (488.2).
///
/// ▶ This looked for a free name with `exists()` and the save wrote it later, renaming over it:
/// a name taken in between — a save from the foot-switch and one from the panel in the same
/// second, which a take's name (its first frame's time) makes likely — was written over, and
/// after 9,999 taken names it wrote over the first. ⛔ `create_new` (`O_EXCL`) is the check and
/// the claim in one step, `pack::write_new`'s rule (S4-1): anything at a name — a file, a
/// directory, a link, which is refused rather than followed — makes it taken. What comes back
/// is an empty file this call made, for [`write_wav`] or [`write_mid`] to put the whole take
/// over; ⚠ a save that then fails removes it (it is its own).
///
/// # Errors
/// The folder refused the file, or every name is taken.
pub fn free_path(dir: &Path, name: &str, extension: &str) -> std::io::Result<PathBuf> {
    for n in 1..MAX_NAMES {
        let path = if n == 1 {
            dir.join(format!("{name}.{extension}"))
        } else {
            dir.join(format!("{name} {n}.{extension}"))
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            // ⚠ F2-7: Windows answers a name a directory or a junction holds with "Access is
            // denied", not "already exists". Anything at the name, by a look that follows no
            // link, makes it taken.
            Err(_) if std::fs::symlink_metadata(&path).is_ok() => {}
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::other(
        "every name for this take is taken in that folder, so nothing was written over",
    ))
}

/// ⛔⛔ **A SAVE'S FILE, WRITTEN WHOLE BESIDE `path` AND RENAMED OVER IT** — `path` the save's own
/// claim ([`free_path`]) — R6-2 (488.2).
///
/// ▶ `File::create` truncated whatever it found at `<name>.part`, so a link left there had the
/// take written into the file it named (the 425.2 class). ⛔ The export's rule
/// (`FileWriter::create`): a temporary a killed save left is removed, a link is removed rather
/// than followed, and the temporary is made new (`create_new` refuses should the name be taken
/// back in between). A full disk never leaves a half-file under the real name; a write that
/// fails takes its temporary away.
fn write_whole(
    path: &Path,
    write: impl FnOnce(&mut std::io::BufWriter<std::fs::File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    match std::fs::remove_file(&part) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)?;
    let mut out = std::io::BufWriter::new(file);
    let written = write(&mut out).and_then(|()| {
        out.into_inner()
            .map_err(std::io::IntoInnerError::into_error)?
            .sync_all()
    });
    let renamed = written.and_then(|()| std::fs::rename(&part, path));
    if renamed.is_err() {
        // ⚠ Ours — made a moment ago by `create_new` — so it may go.
        let _ = std::fs::remove_file(&part);
    }
    renamed
}

/// A fixed-width ASCII field, padded with zeros.
fn field_bytes(text: &str, width: usize) -> Vec<u8> {
    let mut out: Vec<u8> = text
        .bytes()
        .map(|byte| if byte.is_ascii() { byte } else { b'?' })
        .take(width)
        .collect();
    out.resize(width, 0);
    out
}

/// ⛔⛔ **THE BROADCAST-WAVE `bext` CHUNK** (EBU Tech 3285, version 1): who
/// made it, the local date and time its first sample was played, and
/// `TimeReference` — its first sample's number counted from that midnight
/// (FR-007).
#[must_use]
pub fn bext(take: &RetroTake) -> Vec<u8> {
    let (year, month, day, hour, minute, second, of_day) =
        local_time(take.unix_ms, take.offset_minutes);
    let mut chunk = Vec::with_capacity(602);
    chunk.extend(field_bytes(NAME, 256));
    chunk.extend(field_bytes("Freally Wavelyne", 32));
    chunk.extend(field_bytes(&take.name, 32));
    chunk.extend(field_bytes(&format!("{year:04}-{month:02}-{day:02}"), 10));
    chunk.extend(field_bytes(
        &format!("{hour:02}:{minute:02}:{second:02}"),
        8,
    ));
    let reference = of_day * u64::from(take.rate) / 1_000;
    chunk.extend_from_slice(&reference.to_le_bytes());
    chunk.extend_from_slice(&1_u16.to_le_bytes());
    chunk.resize(602, 0);
    chunk
}

/// ⛔⛔ **A TAKE'S AUDIO AS A BROADCAST WAVE** in `format`, at `path` (the save's claim,
/// [`free_path`]): written beside it as `.part` and renamed when whole ([`write_whole`]), so a
/// full disk never leaves a half-file under the real name.
///
/// # Errors
/// The file could not be written.
pub fn write_wav(take: &RetroTake, format: RetroFormat, path: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let format = format.engine();
    let channels = take.channels.max(1);
    let bytes = format.bytes();
    let data = take.audio.len() * bytes;
    let tag: u16 = if format == Format::F32 { 3 } else { 1 };
    let bext = bext(take);
    let riff = 4 + (8 + 16) + (8 + bext.len()) + (8 + data + data % 2);
    let too_long = || std::io::Error::other("the take is too long for one WAV file");
    let mut header = Vec::with_capacity(80 + bext.len());
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&u32::try_from(riff).map_err(|_| too_long())?.to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16_u32.to_le_bytes());
    header.extend_from_slice(&tag.to_le_bytes());
    header.extend_from_slice(&channels.to_le_bytes());
    header.extend_from_slice(&take.rate.to_le_bytes());
    let block = u32::from(channels) * u32::try_from(bytes).unwrap_or(4);
    header.extend_from_slice(&(take.rate * block).to_le_bytes());
    header.extend_from_slice(&u16::try_from(block).unwrap_or(0).to_le_bytes());
    header.extend_from_slice(&(u16::try_from(bytes).unwrap_or(4) * 8).to_le_bytes());
    header.extend_from_slice(b"bext");
    header.extend_from_slice(&u32::try_from(bext.len()).unwrap_or(0).to_le_bytes());
    header.extend_from_slice(&bext);
    header.extend_from_slice(b"data");
    header.extend_from_slice(&u32::try_from(data).map_err(|_| too_long())?.to_le_bytes());
    write_whole(path, |out| {
        out.write_all(&header)?;
        let mut sample = [0_u8; 4];
        for value in &take.audio {
            format.encode(*value, &mut sample[..bytes]);
            out.write_all(&sample[..bytes])?;
        }
        if data % 2 == 1 {
            out.write_all(&[0])?;
        }
        Ok(())
    })
}

/// ⛔ **A take's MIDI as a Standard MIDI File** ([`midi_file`]) at `path` (the save's claim,
/// [`free_path`]), written whole and renamed over it as [`write_wav`] is.
///
/// # Errors
/// The file could not be written.
pub fn write_mid(take: &RetroTake, path: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let bytes = midi_file(take);
    write_whole(path, |out| out.write_all(&bytes))
}

/// ⛔⛔ **A SAVE'S FILES IN `folder`** — the take's audio as a broadcast wave (when it has audio)
/// and, `with_mid`, its notes as a `.mid` beside it (when it has notes): each claimed under a free
/// name ([`free_path`]) and written whole ([`write_wav`], [`write_mid`]); the seam's one door
/// (`src-tauri/src/retro.rs`).
///
/// # Errors
/// A name could not be claimed or a file written.
pub fn write_files(
    folder: &Path,
    take: &RetroTake,
    format: RetroFormat,
    with_mid: bool,
) -> std::io::Result<(Option<PathBuf>, Option<PathBuf>)> {
    // ⚠ A claim whose write failed is this save's own, so it goes.
    let written = |path: PathBuf, write: &dyn Fn(&Path) -> std::io::Result<()>| match write(&path) {
        Ok(()) => Ok(path),
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            Err(error)
        }
    };
    let wav = if take.audio.is_empty() {
        None
    } else {
        let path = free_path(folder, &take.name, "wav")?;
        Some(written(path, &|path| write_wav(take, format, path))?)
    };
    let mid = if with_mid && !take.notes.is_empty() {
        // ⛔ R6-9 (488.2): **all or nothing.** A `.mid` that could not be written takes the
        // wave written a moment before with it: the save is refused, and a refusal leaves no
        // file nobody was told of.
        match free_path(folder, &take.name, "mid")
            .and_then(|path| written(path, &|path| write_mid(take, path)))
        {
            Ok(path) => Some(path),
            Err(error) => {
                if let Some(wav) = &wav {
                    let _ = std::fs::remove_file(wav);
                }
                return Err(error);
            }
        }
    } else {
        None
    };
    Ok((wav, mid))
}

/// ⛔ **A take's MIDI as a Standard MIDI File**, at 120 BPM — said in the
/// panel: a take has no tempo of its own (FR-018).
#[must_use]
pub fn midi_file(take: &RetroTake) -> Vec<u8> {
    use wavelyne_explorer::smf::{write, OutNote, OutSong, OutTrack};
    // 960 ticks a beat at 120 BPM: 1,920 a second.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = |seconds: f64| (seconds.max(0.0) * 1_920.0).round() as u64;
    write(&OutSong {
        ppq: 960,
        tempo: vec![(0, 120.0)],
        time_sig: vec![(0, 4, 4)],
        tracks: vec![OutTrack {
            name: take.name.clone(),
            notes: take
                .notes
                .iter()
                .map(|note| OutNote {
                    start_tick: ticks(note.start),
                    length_ticks: ticks(note.duration).max(1),
                    pitch: note.key,
                    velocity: note.velocity,
                })
                .collect(),
        }],
    })
}

/// ⛔ The folder a broadcast-wave save goes into.
#[must_use]
pub fn folder() -> Option<PathBuf> {
    store::sub_dir(FOLDER)
}

// ─────────────────────────────────────────────────────────────────────────────
// A take, landed as clips
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **What a take became in the project.**
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landed {
    /// The tick it landed on.
    pub at_tick: u64,
    /// The audio clip's track, when there was audio.
    pub audio_track: Option<wavelyne_project::TrackId>,
    /// The MIDI clip's track, when there were notes.
    pub midi_track: Option<wavelyne_project::TrackId>,
}

/// ⛔⛔ **A TAKE, LANDED AS CLIPS ON TRACKS** — its audio (already written to
/// `wav`, and read back through the same door a dropped file takes) on the
/// armed track when it is an audio track, a new one otherwise; its notes on
/// the armed track when it is a MIDI track, a new one otherwise. ⛔ At the tick
/// it was played on, or `playhead` for a take played with the song stopped.
/// Each planned and committed under the one session lock the caller holds.
///
/// # Errors
/// The file could not be read back, or the session refused the commit.
pub fn land(
    session: &mut crate::session::Session,
    take: &RetroTake,
    wav: Option<&Path>,
    playhead: u64,
    now: i64,
) -> Result<Landed, String> {
    use crate::drop::{commit_in, landing_for, plan_in, Landing, Onto};
    use wavelyne_project::TrackKind;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at_tick = take
        .start_tick
        .map_or(playhead, |tick| tick.max(0.0).round() as u64);
    let armed = crate::mixer::armed_track(session.project());
    let armed_kind = |session: &crate::session::Session| {
        armed.and_then(|id| session.project().track(id).map(|track| (id, track.kind)))
    };
    let mut landed = Landed {
        at_tick,
        ..Landed::default()
    };
    if let Some(path) = wav {
        let landing = landing_for(path)?;
        let onto = match armed_kind(session) {
            Some((id, TrackKind::Audio)) => Onto::Track(id),
            _ => Onto::NewTrack,
        };
        let planned = plan_in(session, &[landing], onto, at_tick).map_err(|r| r.message())?;
        commit_in(session, planned, now)?;
        landed.audio_track = Some(match onto {
            Onto::Track(id) => id,
            Onto::NewTrack => newest_track(session).ok_or("retro.notLanded")?,
        });
    }
    if !take.notes.is_empty() {
        let landing = Landing::Midi {
            name: take.name.clone(),
            notes: take.notes.clone(),
            seconds: take.seconds,
            shape: crate::smf_import::Shape::Clip { sound: None },
        };
        let onto = match armed_kind(session) {
            Some((id, TrackKind::Midi)) => Onto::Track(id),
            _ => Onto::NewTrack,
        };
        let planned = plan_in(session, &[landing], onto, at_tick).map_err(|r| r.message())?;
        commit_in(session, planned, now)?;
        landed.midi_track = Some(match onto {
            Onto::Track(id) => id,
            Onto::NewTrack => newest_track(session).ok_or("retro.notLanded")?,
        });
    }
    Ok(landed)
}

/// The track a landing just made: the last in the project.
fn newest_track(session: &crate::session::Session) -> Option<wavelyne_project::TrackId> {
    session.project().tracks().last().map(|track| track.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wrong_field_in_retro_json_keeps_the_rest() {
        let settings = RetroSettings::parse(
            r#"{ "consented": true, "seconds": "ten minutes", "format": "i16",
                 "mode": "armed", "footswitch": 67, "globalHotkey": true, "maxGap": 99 }"#,
        );
        assert!(settings.consented);
        assert_eq!(settings.seconds, RetroSettings::default().seconds);
        assert_eq!(settings.format, RetroFormat::I16);
        assert_eq!(settings.mode, RetroMode::Armed);
        assert_eq!(settings.footswitch, Some(67));
        assert!(settings.global_hotkey);
        assert!(!settings.tray, "⛔ the tray stays opt-in");
        assert!((settings.max_gap - 10.0).abs() < f32::EPSILON);
        assert_eq!(RetroSettings::parse("not json"), RetroSettings::default());
    }

    #[test]
    fn the_global_hotkey_and_the_tray_are_off_until_chosen() {
        let settings = RetroSettings::default();
        assert!(!settings.global_hotkey && !settings.tray && !settings.consented);
        assert_eq!(settings.footswitch, None);
    }

    #[test]
    fn a_name_is_local_time_and_legal_everywhere() {
        // 2026-11-04 14:22:07 UTC.
        let at = 1_793_802_127_000;
        assert_eq!(name_at(at, 0), "Wavelyne Retro Record 2026-11-04 14-22-07");
        assert_eq!(
            name_at(at, -300),
            "Wavelyne Retro Record 2026-11-04 09-22-07"
        );
        assert_eq!(
            name_at(at, 600),
            "Wavelyne Retro Record 2026-11-05 00-22-07"
        );
        assert!(!name_at(at, 0).contains(':'));
    }

    fn held(frame: u64, bytes: [u8; 3]) -> HeldMidi {
        HeldMidi {
            frame,
            bytes,
            len: 3,
        }
    }

    #[test]
    fn a_key_held_into_the_window_starts_at_its_start() {
        let before = [held(100, [0x90, 60, 90])];
        let events = [held(1_500, [0x80, 60, 0]), held(1_600, [0x90, 64, 70])];
        let notes = notes_of(&before, &events, 1_000, 2_000, 1_000, true);
        assert_eq!(notes.len(), 2);
        assert!((notes[0].start - 0.0).abs() < 1e-9 && notes[0].key == 60);
        assert!((notes[0].duration - 0.5).abs() < 1e-9);
        assert_eq!(notes[0].velocity, 90);
        // ⚠ Still down at the end: it ends there.
        assert!((notes[1].start - 0.6).abs() < 1e-9);
        assert!((notes[1].duration - 0.4).abs() < 1e-9);
    }

    #[test]
    fn the_pedal_holds_a_released_note_until_it_lifts() {
        let events = [
            held(0, [0xB0, 64, 127]),
            held(100, [0x90, 60, 100]),
            held(200, [0x80, 60, 0]),
            held(800, [0xB0, 64, 0]),
        ];
        let notes = notes_of(&[], &events, 0, 1_000, 1_000, true);
        assert!((notes[0].duration - 0.7).abs() < 1e-9, "{notes:?}");
        // ⚠ The pedal is the foot-switch: it holds nothing.
        let notes = notes_of(&[], &events, 0, 1_000, 1_000, false);
        assert!((notes[0].duration - 0.1).abs() < 1e-9, "{notes:?}");
    }

    fn controls_and_retro() -> (Arc<Controls>, Arc<RetroRecord>) {
        let controls = Arc::new(Controls::default());
        let retro = RetroRecord::new(
            Arc::clone(&controls),
            || InputHost {
                device: Some("Test".to_owned()),
                channels: 2,
                rate: 48_000,
            },
            || false,
            None,
        );
        (controls, retro)
    }

    #[test]
    fn nothing_is_captured_before_the_producer_says_yes() {
        let (controls, retro) = controls_and_retro();
        assert_eq!(retro.capture(true).unwrap_err(), "retro.notConsented");
        assert!(!controls.retro.is_open());
        assert_eq!(retro.status().state, RetroState::Off);
        assert!(retro.status().ram_bytes.abs() < f64::EPSILON);
    }

    #[test]
    fn the_wipe_gives_the_memory_back() {
        let (controls, retro) = controls_and_retro();
        retro
            .set(RetroSettings {
                consented: true,
                seconds: 30,
                ..RetroSettings::default()
            })
            .unwrap();
        let status = retro.capture(true).unwrap();
        assert!(controls.retro.is_open());
        assert!(
            (status.ram_bytes - 30.0 * 48_000.0 * 2.0 * 3.0).abs() < 1e6,
            "the RAM held is said: {}",
            status.ram_bytes
        );
        assert!((status.ram_for_settings - 30.0 * 48_000.0 * 2.0 * 3.0).abs() < 1.0);
        let status = retro.wipe();
        assert!(!controls.retro.is_open());
        assert_eq!(status.state, RetroState::Off);
        assert!(status.ram_bytes.abs() < f64::EPSILON);
    }

    #[test]
    fn the_foot_switch_is_one_press_debounced_and_learnable() {
        let (_controls, retro) = controls_and_retro();
        // None chosen: a pedal does nothing.
        retro.hear_midi(&[0xB0, 64, 127]);
        assert_eq!(retro.waiting.load(Ordering::Relaxed), 0);
        // Learn: the next controller pressed is it.
        retro.learn(true);
        retro.hear_midi(&[0xB0, 67, 127]);
        assert!(!retro.learning.load(Ordering::Relaxed));
        retro.hear_midi(&[0xB0, 67, 0]);
        retro.hear_midi(&[0xB0, 67, 127]);
        assert_eq!(
            retro.waiting.swap(0, Ordering::Relaxed),
            Trigger::FootSwitch.bit()
        );
        // ⚠ A bounce within 30 ms is the same press.
        retro.hear_midi(&[0xB0, 67, 0]);
        retro.hear_midi(&[0xB0, 67, 127]);
        assert_eq!(
            retro.waiting.load(Ordering::Relaxed),
            0,
            "a bounce is one press"
        );
        // ⚠ Held down is one press, not one per message.
        std::thread::sleep(Duration::from_millis(40));
        retro.hear_midi(&[0xB0, 67, 127]);
        assert_eq!(
            retro.waiting.load(Ordering::Relaxed),
            0,
            "held is not pressed again"
        );
        retro.hear_midi(&[0xB0, 67, 0]);
        retro.hear_midi(&[0xB0, 67, 127]);
        assert_eq!(
            retro.waiting.load(Ordering::Relaxed),
            Trigger::FootSwitch.bit()
        );
        // ⛔ And the worker keeps what was learned.
        let mut scratch = vec![0.0_f32; 16];
        retro.pass(&mut scratch);
        assert_eq!(retro.settings().footswitch, Some(67));
    }

    /// The worker's passes after `quiet` has gone by.
    fn passes_over(retro: &RetroRecord, quiet: Duration) -> u64 {
        let before = retro.worker_passes();
        std::thread::sleep(quiet);
        let passes = retro.worker_passes() - before;
        println!("[clock] the worker passed {passes} times in {quiet:?}");
        passes
    }

    /// Waits up to a second for the worker to pass again; answers how long it took.
    fn next_pass(retro: &RetroRecord, since: u64) -> Duration {
        let began = std::time::Instant::now();
        while retro.worker_passes() == since && began.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let took = began.elapsed();
        // ⚠ Printed, pass or fail, so a run on another machine shows how near the line it came.
        println!("[clock] the worker passed again {took:?} after it was rung (line: 50 ms)");
        took
    }

    /// ⛔⛔ TASK-679D: **the worker sleeps while nothing is captured** — it woke twenty times a
    /// second for the life of the application, and a hundred while a buffer was held with
    /// capture off — **and a trigger, a learned pedal, capture and a wipe wake it at once.**
    /// ⚠ Long enough for the worker's [`GRACE_PASSES`] to run out wherever it runs: a
    /// `PASS_MS` sleep is a whole system tick on Windows (15.6 ms) unless something in the
    /// process asked for a finer one, so the grace takes about 95 ms there, not 50. A 100 ms
    /// wait left one or two of its passes inside the window that counts the worker asleep.
    fn grace_ran_out() -> Duration {
        Duration::from_millis((u64::from(GRACE_PASSES) + 2) * PASS_MS.max(16) + 100)
    }

    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn the_worker_sleeps_until_something_needs_it() {
        use crate::pacing::clock_lines::{at_least, at_most, within};
        let (controls, retro) = controls_and_retro();
        retro.start_worker();
        std::thread::sleep(grace_ran_out());
        let idle = passes_over(&retro, Duration::from_millis(400));
        // ⚠ The old worker woke twenty times a second (8 in 400 ms), a hundred while a buffer
        // was held (40); `clock_lines` holds these lines everywhere but GitHub's Mac.
        assert!(
            at_most(idle, 1, 8),
            "{idle} passes in 400 ms with nothing held"
        );

        // ⚠ A hotkey with nothing held is still answered (*nothing is held*), at once.
        let since = retro.worker_passes();
        retro.trigger(Trigger::Hotkey);
        assert!(
            within(next_pass(&retro, since), Duration::from_millis(50)),
            "the hotkey woke it"
        );

        // ⚠ A pedal learned is kept at once, not at the next tick.
        retro.learn(true);
        let since = retro.worker_passes();
        retro.hear_midi(&[0xB0, 69, 127]);
        assert!(
            within(next_pass(&retro, since), Duration::from_millis(50)),
            "the pedal woke it"
        );

        // ⛔ Capture on: it drains every tick.
        retro.set(consented(5)).unwrap();
        retro.capture(true).unwrap();
        assert!(controls.retro.is_open());
        let capturing = passes_over(&retro, Duration::from_millis(300));
        assert!(
            at_least(capturing, 10),
            "{capturing} passes in 300 ms capturing"
        );

        // ⛔ Capture off, the minutes still held: nothing comes in, so it sleeps.
        retro.capture(false).unwrap();
        std::thread::sleep(grace_ran_out());
        let held = passes_over(&retro, Duration::from_millis(400));
        assert!(
            at_most(held, 1, 40),
            "{held} passes in 400 ms holding with capture off"
        );

        // ⛔ R6-10: a wipe wakes it, so its own scratch is zeroed now.
        let since = retro.worker_passes();
        retro.wipe();
        assert!(
            within(next_pass(&retro, since), Duration::from_millis(50)),
            "the wipe woke it"
        );
    }

    #[test]
    fn the_bext_chunk_says_when_and_from_which_sample() {
        let take = RetroTake {
            name: "Wavelyne Retro Record 2026-11-04 14-22-07".to_owned(),
            audio: vec![0.0; 4],
            channels: 2,
            rate: 48_000,
            start_tick: None,
            notes: Vec::new(),
            seconds: 0.0,
            unix_ms: 1_793_802_127_250,
            offset_minutes: 0,
        };
        let chunk = bext(&take);
        assert_eq!(chunk.len(), 602);
        assert_eq!(&chunk[..NAME.len()], NAME.as_bytes());
        assert_eq!(&chunk[320..330], b"2026-11-04");
        assert_eq!(&chunk[330..338], b"14:22:07");
        let reference = u64::from_le_bytes(chunk[338..346].try_into().unwrap());
        assert_eq!(reference, (14 * 3_600 + 22 * 60 + 7) * 48_000 + 12_000);
        assert_eq!(u16::from_le_bytes([chunk[346], chunk[347]]), 1);
    }

    // ── 488.2 (slice 6): the review's own, each watched red first. ──

    /// Retro Record on an input whose channel count the test can change, at `rate` — ⛔ with no
    /// worker thread: every test here drives `pass` and `drain` itself.
    ///
    /// ⛔ VA-1 (488.2): `capture(true)` starts the real worker, whose own `pass` every 10 ms
    /// raced the test's — it could drain the fed block first (the R6-10 fixture drained nothing,
    /// and R6-3's test passed with its fix taken out) or take the wipe's `scrub` before the
    /// test's pass (a false red). Marked running, `start_worker` never spawns it.
    fn retro_on(channels: &Arc<std::sync::atomic::AtomicU16>, rate: u32) -> Arc<RetroRecord> {
        let channels = Arc::clone(channels);
        let retro = RetroRecord::new(
            Arc::new(Controls::default()),
            move || InputHost {
                device: Some("Test".to_owned()),
                channels: channels.load(Ordering::Relaxed),
                rate,
            },
            || false,
            None,
        );
        retro.running.store(true, Ordering::Release);
        retro
    }

    /// One block of `input` (`channels` wide) through the tap, as the callback hands it.
    fn feed(
        retro: &RetroRecord,
        transport: &mut wavelyne_audio::transport::Transport,
        input: &[f32],
        channels: u16,
    ) {
        let frames = input.len() / usize::from(channels);
        let timeline = transport.advance(frames);
        retro.controls.retro.block(
            input,
            channels,
            frames,
            &timeline,
            transport.state(),
            transport,
        );
    }

    fn consented(seconds: u32) -> RetroSettings {
        RetroSettings {
            consented: true,
            seconds,
            ..RetroSettings::default()
        }
    }

    /// ⛔⛔ **R6-1: A SAVE OF EVERYTHING HELD, WHILE THE CAPTURE GOES ON, IS NEVER REFUSED.** ▶ The
    /// range was decided under one hold of the store and the copy began under another: once the
    /// buffer was full, a drain in between moved its oldest frame past the range's start, and
    /// the save — one press saves everything held, by default — answered *already overwritten*.
    #[test]
    fn a_save_of_everything_held_while_capturing_is_never_refused() {
        const RATE: u32 = 8_000;
        let channels = Arc::new(std::sync::atomic::AtomicU16::new(2));
        let retro = retro_on(&channels, RATE);
        retro.set(consented(30)).unwrap();
        retro.capture(true).unwrap();
        let running = Arc::new(AtomicBool::new(true));
        // ── The callback and the worker, together and flat out. ──
        let feeder = {
            let (retro, running) = (Arc::clone(&retro), Arc::clone(&running));
            std::thread::spawn(move || {
                let mut transport = wavelyne_audio::transport::Transport::new(RATE);
                let mut scratch = vec![0.0_f32; retro::TRANSFER_SAMPLES];
                let block = vec![0.25_f32; 480 * 2];
                while running.load(Ordering::Acquire) {
                    feed(&retro, &mut transport, &block, 2);
                    retro.pass(&mut scratch);
                    std::thread::yield_now();
                }
            })
        };
        // ⚠ Full, and rolling over: the oldest frame moves with every drain.
        let full = 30.0 * f64::from(RATE) + 48_000.0;
        while retro.status().newest < full {
            std::thread::sleep(Duration::from_millis(5));
        }
        let all = RetroSaveAsk {
            range: "all".to_owned(),
            ..RetroSaveAsk::default()
        };
        let mut refused = Vec::new();
        for _ in 0..60 {
            match retro.take(&all) {
                Ok(take) => assert_eq!(take.audio.len(), 30 * RATE as usize * 2),
                Err(key) => refused.push(key),
            }
        }
        running.store(false, Ordering::Release);
        feeder.join().unwrap();
        assert!(
            refused.is_empty(),
            "⛔ {} of 60 saves of everything held were refused: {:?}",
            refused.len(),
            refused.first()
        );
    }

    /// ⛔⛔ **R6-2: TWO SAVES AT ONCE ARE NEVER HANDED ONE NAME.** ▶ A name was picked by
    /// `exists()` and written later: a save from the foot-switch and one from the panel in the
    /// same second (a take is named by its first frame's time) both took the free name, and the
    /// second wrote over the first.
    #[test]
    fn two_saves_at_once_are_never_handed_one_name() {
        let dir = std::env::temp_dir().join(format!("wavelyne-retro-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = free_path(&dir, NAME, "wav");
        let second = free_path(&dir, NAME, "wav");
        // ⚠ And a name a directory holds is taken too (Windows answers it "access denied").
        std::fs::create_dir(dir.join(format!("{NAME} 3.wav"))).unwrap();
        let third = free_path(&dir, NAME, "wav");
        let _ = std::fs::remove_dir_all(&dir);
        let (first, second, third) = (first.unwrap(), second.unwrap(), third.unwrap());
        assert_ne!(first, second, "⛔ two saves were handed the one name");
        assert_eq!(
            third.file_name().and_then(|name| name.to_str()),
            Some(format!("{NAME} 4.wav").as_str())
        );
    }

    /// ⛔⛔ **R6-2: A LINK PLANTED AT THE TEMPORARY IS NEVER WRITTEN THROUGH.** ▶ `File::create`
    /// truncated whatever it found at `<name>.wav.part`, so a link left there had the take written
    /// into the file it named — the S4-1 / 425.2 class (`pack::write_new`, the export's
    /// `FileWriter::create`).
    #[test]
    fn a_link_planted_at_the_temporary_is_never_written_through() {
        let dir = std::env::temp_dir().join(format!("wavelyne-retro-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let victim = dir.join("the producer's own.wav");
        std::fs::write(&victim, b"the producer's own file").unwrap();
        let path = dir.join("take.wav");
        std::fs::hard_link(&victim, dir.join("take.wav.part")).unwrap();
        let take = RetroTake {
            name: "take".to_owned(),
            audio: vec![0.5; 64],
            channels: 2,
            rate: 48_000,
            start_tick: None,
            notes: Vec::new(),
            seconds: 0.0,
            unix_ms: 0,
            offset_minutes: 0,
        };
        let written = write_wav(&take, RetroFormat::F32, &path);
        let victim_now = std::fs::read(&victim).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        written.unwrap();
        assert_eq!(
            victim_now, b"the producer's own file",
            "⛔ the take was written through a link at its temporary"
        );
    }

    /// ⛔⛔ **R6-3: A BUFFER THAT NO LONGER FITS IS ZEROED BEFORE IT IS LET GO** (FR-025). ▶
    /// Capture pressed on an input that changed its channels made a new buffer and dropped the
    /// old one as it was — minutes of what was heard, freed unzeroed.
    #[test]
    fn a_buffer_that_no_longer_fits_is_zeroed_before_it_is_let_go() {
        let channels = Arc::new(std::sync::atomic::AtomicU16::new(2));
        let retro = retro_on(&channels, 48_000);
        retro.set(consented(30)).unwrap();
        retro.capture(true).unwrap();
        let mut transport = wavelyne_audio::transport::Transport::new(48_000);
        let mut scratch = vec![0.0_f32; retro::TRANSFER_SAMPLES];
        feed(&retro, &mut transport, &[0.5; 480 * 2], 2);
        retro.pass(&mut scratch);
        let old = lock(&retro.held).clone().unwrap();
        assert!(!lock(&old).is_zeroed(), "the fixture heard nothing");
        // ⚠ The interface now offers one lane: the buffer no longer fits.
        channels.store(1, Ordering::Relaxed);
        retro.capture(true).unwrap();
        assert!(!Arc::ptr_eq(&old, &lock(&retro.held).clone().unwrap()));
        assert!(
            lock(&old).is_zeroed(),
            "⛔ the buffer let go still holds what was heard"
        );
    }

    /// ⛔⛔ **R6-3: THE WORKER NEVER WRITES INTO A BUFFER THAT WAS LET GO.** ▶ The worker took its
    /// buffer, then the drain's locks: a wipe, or a new buffer, landing between them had the
    /// drain write the newest input into the old one after its wipe — unzeroed again, and gone
    /// from the buffer that is held.
    #[test]
    fn the_worker_never_writes_into_a_buffer_that_was_let_go() {
        let channels = Arc::new(std::sync::atomic::AtomicU16::new(2));
        let retro = retro_on(&channels, 48_000);
        retro.set(consented(30)).unwrap();
        retro.capture(true).unwrap();
        let mut transport = wavelyne_audio::transport::Transport::new(48_000);
        let mut scratch = vec![0.0_f32; retro::TRANSFER_SAMPLES];
        // ⚠ The worker's pass, begun: its buffer taken, its drain not yet.
        let stale = lock(&retro.held).clone().unwrap();
        // A new length while capturing: the buffer made again, the capture opened again.
        retro.set(consented(60)).unwrap();
        feed(&retro, &mut transport, &[0.5; 480 * 2], 2);
        // …and the worker's drain, on the buffer it took.
        retro.drain(&stale, &mut scratch);
        retro.pass(&mut scratch);
        assert!(
            lock(&stale).is_zeroed(),
            "⛔ the drain wrote into a buffer after its wipe"
        );
        assert!(
            (retro.status().newest - 480.0).abs() < 0.5,
            "⛔ the block went to the old buffer, not the one held: {}",
            retro.status().newest
        );
    }

    /// ⛔⛔ **R6-4: A SAVE WITH NOTHING IN IT IS A REFUSAL, NOT A SAVE.** ▶ Silence skipped over a
    /// window of nothing but silence left no audio and no notes, and the save went on to say
    /// *saved* — a clip of nothing, counted, or a file that was never written.
    #[test]
    fn a_save_with_nothing_in_it_is_a_refusal_not_a_save() {
        let channels = Arc::new(std::sync::atomic::AtomicU16::new(2));
        let retro = retro_on(&channels, 48_000);
        retro
            .set(RetroSettings {
                skip_silence: true,
                ..consented(30)
            })
            .unwrap();
        retro.capture(true).unwrap();
        let mut transport = wavelyne_audio::transport::Transport::new(48_000);
        let mut scratch = vec![0.0_f32; retro::TRANSFER_SAMPLES];
        for _ in 0..100 {
            feed(&retro, &mut transport, &[0.0; 480 * 2], 2);
            retro.pass(&mut scratch);
        }
        assert!(
            retro.status().held_seconds > 0.9,
            "the fixture held nothing"
        );
        let taken = retro.take(&RetroSaveAsk {
            range: "all".to_owned(),
            ..RetroSaveAsk::default()
        });
        assert_eq!(
            taken.map(|take| take.audio.len()),
            Err("retro.nothingInRange".to_owned()),
            "⛔ a save of nothing but silence was not refused"
        );
    }

    /// ⛔⛔ **R6-9: A SAVE THAT FAILS HALF-WAY LEAVES NO FILE OF ITSELF.** ▶ A broadcast-wave save
    /// wrote its wave, then its `.mid`; a `.mid` that could not be written refused the save as
    /// *not written* — and left the wave in the folder, a file the producer was told was never
    /// made.
    #[test]
    fn a_save_that_fails_half_way_leaves_no_file_of_itself() {
        let dir = std::env::temp_dir().join(format!("wavelyne-retro-half-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠ A folder where the `.mid`'s temporary goes: that write cannot be made.
        let blocker = format!("{NAME}.mid.part");
        std::fs::create_dir(dir.join(&blocker)).unwrap();
        let take = RetroTake {
            name: NAME.to_owned(),
            audio: vec![0.5; 64],
            channels: 2,
            rate: 48_000,
            start_tick: None,
            notes: vec![wavelyne_explorer::smf::Note {
                start: 0.0,
                duration: 0.25,
                key: 60,
                velocity: 100,
            }],
            seconds: 0.0,
            unix_ms: 0,
            offset_minutes: 0,
        };
        let written = write_files(&dir, &take, RetroFormat::F32, true);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(written.is_err(), "the .mid could not have been written");
        assert_eq!(
            left,
            vec![blocker],
            "⛔ a refused save left a file of itself"
        );
    }

    /// ⛔⛔ **R6-10: THE WIPE LEAVES NOTHING IN THE WORKER'S SCRATCH** (FR-025). ▶ The worker drains
    /// the tap through one buffer of its own for the whole session; *Wipe everything* zeroed the
    /// store and left that buffer holding the last block it drained, in memory.
    #[test]
    fn the_wipe_leaves_nothing_in_the_workers_scratch() {
        let channels = Arc::new(std::sync::atomic::AtomicU16::new(2));
        let retro = retro_on(&channels, 48_000);
        retro.set(consented(30)).unwrap();
        retro.capture(true).unwrap();
        let mut transport = wavelyne_audio::transport::Transport::new(48_000);
        let mut scratch = vec![0.0_f32; retro::TRANSFER_SAMPLES];
        feed(&retro, &mut transport, &[0.5; 480 * 2], 2);
        retro.pass(&mut scratch);
        assert!(
            scratch.iter().any(|sample| *sample != 0.0),
            "the fixture drained nothing"
        );
        retro.wipe();
        retro.pass(&mut scratch);
        assert!(
            scratch.iter().all(|sample| *sample == 0.0),
            "⛔ the worker's scratch still holds what was heard after the wipe"
        );
    }
}
