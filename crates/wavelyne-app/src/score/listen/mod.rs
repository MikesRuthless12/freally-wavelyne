//! ⛔⛔ **LIVE LISTENING THROUGH WAVELYNE'S INPUT** — TASK-405 (PRD FR-115, § 7 *Listening*;
//! Freally Handscore's FR-157–166, its `plugin/src/bridge/listen.rs` and `plugin/src/listen.rs`).
//!
//! Handscore's listening commands, under Handscore's names and answer shapes —
//! `listen_status`, `listen_devices`, `listen_set`, `listen_open`, `listen_close`,
//! `listen_calibrate`, `listen_calibrate_keep` — answered from Wavelyne's own input, plus
//! Wavelyne's `listen_monitor` (the lesson bar's Monitor switch, TASK-400's answer).
//!
//! - ⛔ **Handscore's capture is retired**: a lesson hears the input Wavelyne records from —
//!   the open device's inputs, through the engine's listening tap
//!   (`wavelyne_audio::listentap`) — at the latency calibrated for that input, or, until one
//!   is, at the round trip Wavelyne's own buffering gives (labelled an estimate). The device
//!   itself is chosen in Settings ▸ Audio; here only its lane — a mono input or a stereo pair.
//! - **Off the audio thread**: the tap copies the lane into a ring; a worker ([`worker`])
//!   drains it and runs only the detectors the open's kind needs
//!   (`wavelyne_score::listen::hearing`). Its results are polled by `listen_status`, and a
//!   lesson takes its detections with [`Listening::drain`].
//! - ⛔ **Open only while something listens** (Handscore's instruction 37): a purpose opens it
//!   and closes it, and a page that stops asking for its status has it closed by a watchdog
//!   within [`WATCHDOG`]. **The light is the tap's own open**, and nothing else (FR-165).
//! - **Who may take it and close it** is Handscore's rule: a lesson's listening is never closed
//!   nor taken by the Listen dialog (its input, the tuner, a calibration), nor the dialog's by a
//!   lesson's end.
//! - ⛔⛔ **No audio is ever saved**: samples are read and numbers come out. The one file is
//!   `listen.json` ([`settings`]), numbers and names only; `scripts/check-listen-private.mjs`
//!   fails the build if listening's code reaches for anything else.

mod monitor;
mod settings;
mod worker;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use wavelyne_audio::engine::Controls;
use wavelyne_project::id::DeviceId;
use wavelyne_project::TrackId;
use wavelyne_score::follow::heard::{Detection, NAME};
use wavelyne_score::listen::frames::samples;
use wavelyne_score::listen::latency::{measure, play_along, Latency as Measured};
use wavelyne_score::listen::tuner::{string_of, OpenString, Strings, A4_RANGE};
use wavelyne_score::listen::{Detected, ListenKind};

pub use monitor::{amped, routed, Routed, AMP};
pub use settings::{is_course, Latency, ListenSettings, Method, Store, FILE};

use super::registry::{Gesture, Reading};
use super::wire::{keys, parse_args, BridgeError};

/// How long the input stays open with nobody asking for its status (Handscore FR-157: 3 s).
pub const WATCHDOG: Duration = Duration::from_secs(3);
/// The refusal of an input that could not be opened; `reason` says why.
pub const FAILED: &str = "listen.failed";
/// The reason given when the device Wavelyne has open has no input: the page names the device
/// that needs one (PRD § 8.12's error state).
pub const NO_INPUT: &str = "no input device";
/// A calibration's clicks (FR-162: eight, refused with fewer than six back).
pub const CLICKS: usize = wavelyne_audio::listentap::CLICKS;
/// A calibration's first click this long (ms) after it starts …
const LEAD_MS: f32 = 500.0;
/// … one every this long (ms; room for a 500 ms loop between two) …
const EVERY_MS: f32 = 600.0;
/// … and after the last, this long (ms) to hear it back.
const TAIL_MS: f32 = 800.0;
/// A calibration whose clicks never all came in by then is refused.
const CALIBRATION_GIVE_UP: Duration = Duration::from_secs(10);

/// What the input is open for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Purpose {
    /// The Listen dialog: the input chosen, its meter, the chord heard.
    Dialog,
    /// A lesson listening to the learner (FR-164).
    Lesson,
    /// The tuner (FR-163).
    Tuner,
    /// A latency calibration (FR-162).
    Calibrate,
}

impl Purpose {
    /// Whether it is the Listen dialog's — its input, the tuner, a calibration — not a lesson's.
    #[must_use]
    pub fn of_dialog(self) -> bool {
        self != Self::Lesson
    }

    /// What a purpose listens for when it does not say.
    #[must_use]
    pub fn kind(self) -> ListenKind {
        match self {
            Self::Dialog | Self::Lesson => ListenKind::Notes,
            Self::Tuner => ListenKind::Tuner,
            Self::Calibrate => ListenKind::Latency,
        }
    }
}

impl Method {
    /// What a calibration this way listens for: the clicks come back, or the learner's onsets.
    fn kind(self) -> ListenKind {
        match self {
            Self::Loopback => ListenKind::Latency,
            Self::PlayAlong => ListenKind::Onsets,
        }
    }
}

/// ⛔ **The input Wavelyne has open**, as listening reads it — the engine's own facts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputInfo {
    /// What the input device is called (`None`: no input opened).
    pub device: Option<String>,
    /// How many input channels it carries (`0`: none).
    pub channels: u16,
    /// The engine's rate (Hz), `0` before it runs.
    pub rate: u32,
    /// What the output device is called — the device a missing input is named against.
    pub output: Option<String>,
}

/// Where listening asks what the engine has open (`src-tauri` answers from its device
/// thread's health; the tests answer what they please).
pub trait InputHost: Send + Sync {
    /// The input as the engine has it now.
    fn input(&self) -> InputInfo;
}

impl<F: Fn() -> InputInfo + Send + Sync> InputHost for F {
    fn input(&self) -> InputInfo {
        self()
    }
}

/// The tuner as the page reads it: the pitch, its note and how far from it (whole cents,
/// positive is sharp), how clear, and the nearest open string (its cents whole too).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunerView {
    /// The pitch, Hz.
    pub hz: f32,
    /// Its nearest note.
    pub midi: u8,
    /// How far from it, whole cents.
    pub cents: i8,
    /// How clear, 0–255.
    pub clarity: u8,
    /// The nearest open string, when the tuner names strings.
    pub string: Option<OpenString>,
}

/// The notes the Listen dialog's input heard at its last strum or chord (FR-159): their pitch
/// classes (0 = C), from the bass up. ⛔ Never a chord's name (US 10,283,101 B2: a chord named by
/// comparing what was heard with stored templates).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordView {
    /// The pitch classes heard, from the bass up.
    pub notes: Vec<u8>,
}

/// A calibration as the bridge follows it (FR-162).
#[derive(Clone, Debug, Default)]
enum Calibration {
    #[default]
    Idle,
    /// Asked of the tap as `run`, on the input keyed `input`, at `since`.
    Running {
        run: u32,
        method: Method,
        input: String,
        since: Instant,
    },
    /// Measured, for the learner to keep or try again.
    Done {
        method: Method,
        input: String,
        latency: Measured,
    },
    /// Too few of the clicks came back (fewer than six of eight) to measure.
    Refused { method: Method, found: usize },
}

/// A calibration's state, as the page reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum CalibrationState {
    Idle,
    Running,
    Done,
    Refused,
}

/// A calibration as the page reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CalibrationView {
    state: CalibrationState,
    method: Option<Method>,
    sent: usize,
    found: usize,
    of: usize,
    ms: Option<f32>,
    spread_ms: Option<f32>,
}

/// What `listen_status` (and `listen_open`, `listen_close`) answer — Handscore's shape, with
/// Wavelyne's `device`, `latencySource` and `dropped`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListenStatus {
    /// The light: on exactly while the input is open (FR-165).
    open: bool,
    purpose: Option<Purpose>,
    kind: Option<ListenKind>,
    /// The input's peak since the last status, linear.
    peak: f32,
    clip: bool,
    /// How long it has been exact zeros (a privacy setting, a lane the device lacks).
    silent_ms: u32,
    tuner: Option<TunerView>,
    /// The input open, as its latency is kept.
    input: Option<String>,
    /// Its latency (ms; `None` while closed).
    latency_ms: Option<f32>,
    /// ⛔ Wavelyne's: `measured` (a calibration kept for this input) or `estimated` (the
    /// round trip Wavelyne's buffering gives — a floor, never a measurement).
    latency_source: Option<&'static str>,
    calibration: CalibrationView,
    chord: Option<ChordView>,
    /// ⛔ Wavelyne's: the input device's name, as the engine has it.
    device: Option<String>,
    /// ⛔ Wavelyne's: detections the page or a lesson did not take in time, this open.
    dropped: u64,
}

/// The input open now.
struct Opened {
    purpose: Purpose,
    kind: ListenKind,
    /// As `listen.json` keys its latency.
    input: String,
    /// The latency taken off every detection (samples), and whether it was measured.
    latency: u32,
    measured: bool,
    generation: u32,
    shared: Arc<worker::Shared>,
    worker: worker::Worker,
}

/// The watchdog's thread, and what stops it at once.
struct Watchdog {
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

impl Watchdog {
    fn stop(self) {
        drop(self.stop);
        let _ = self.thread.join();
    }
}

/// What the Monitor switch last did, for its answer.
#[derive(Clone, Debug, Default)]
struct Monitoring {
    course: Option<String>,
    on: bool,
    track: Option<TrackId>,
    amp: Option<DeviceId>,
}

/// ⛔⛔ **LISTENING**: the settings, the open input and its worker, the watchdog, the
/// calibration — one per application, beside the engine it hears.
pub struct Listening {
    controls: Arc<Controls>,
    host: Box<dyn InputHost>,
    settings: Store,
    open: Mutex<Option<Opened>>,
    /// When the page last asked for the status (or opened the input).
    asked: Arc<Mutex<Instant>>,
    watchdog: Mutex<Option<Watchdog>>,
    timeout: Duration,
    calibration: Mutex<Calibration>,
    chord: Mutex<Option<ChordView>>,
    /// ⛔ The lesson's own instrument track — the only track the Monitor switch may touch.
    lesson_track: Mutex<Option<TrackId>>,
    monitoring: Mutex<Monitoring>,
    /// A detection on a sample before this is let go unread ([`Self::discard`]).
    heard_from: AtomicU64,
}

impl Listening {
    /// ⛔ **Listening to the engine whose controls are `controls`**, asking `host` what it has
    /// open, its settings kept in `dir` (`None`: in memory — the tests').
    #[must_use]
    pub fn new(
        controls: Arc<Controls>,
        host: impl InputHost + 'static,
        dir: Option<std::path::PathBuf>,
    ) -> Self {
        Self {
            controls,
            host: Box::new(host),
            settings: Store::at(dir),
            open: Mutex::new(None),
            asked: Arc::new(Mutex::new(Instant::now())),
            watchdog: Mutex::new(None),
            timeout: WATCHDOG,
            calibration: Mutex::new(Calibration::Idle),
            chord: Mutex::new(None),
            lesson_track: Mutex::new(None),
            monitoring: Mutex::new(Monitoring::default()),
            heard_from: AtomicU64::new(0),
        }
    }

    /// How long the input stays open with no `listen_status` asked ([`WATCHDOG`]; the tests'
    /// shorter).
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The settings, read.
    pub fn settings<R>(&self, f: impl FnOnce(&ListenSettings) -> R) -> R {
        self.settings.with(f)
    }

    // ── For the lessons (Handscore's `lessons.rs` consumed these) ────────────────────────────

    /// ⛔ **Whether the input is open: the light, exactly** (FR-165).
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.settle();
        self.controls.listen.is_open() && self.lock_open().is_some()
    }

    /// What the input is open for.
    #[must_use]
    pub fn purpose(&self) -> Option<Purpose> {
        self.settle();
        self.lock_open().as_ref().map(|o| o.purpose)
    }

    /// What it listens for.
    #[must_use]
    pub fn kind(&self) -> Option<ListenKind> {
        self.settle();
        self.lock_open().as_ref().map(|o| o.kind)
    }

    /// Whether Listen is switched on for course `id` on this machine (off until the learner
    /// turns it on).
    #[must_use]
    pub fn course_on(&self, id: &str) -> bool {
        self.settings
            .with(|s| s.courses.get(id).copied().unwrap_or(false))
    }

    /// Whether the lesson bar's Monitor is on for course `id` on this machine (off by default).
    #[must_use]
    pub fn monitor_on(&self, id: &str) -> bool {
        self.settings
            .with(|s| s.monitor.get(id).copied().unwrap_or(false))
    }

    /// ⛔ **The lesson's instrument track** — named by the lesson run when its scratch project
    /// fills the arrangement, cleared when the producer's comes back. The Monitor switch routes
    /// this track and no other: never a producer's.
    pub fn set_lesson_track(&self, track: Option<TrackId>) {
        *self
            .lesson_track
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = track;
        if track.is_none() {
            *self.lock_monitoring() = Monitoring::default();
        }
    }

    /// ⛔⛔ **The lesson's instrument track as the lesson stages it for `course`** — the lessons'
    /// desk, as an exercise comes on (`lessons::Ears::stage`): named as the one track the Monitor
    /// switch may touch, and — Monitor on for `course` — answered **routed** (the input's lane
    /// patched and monitored; the stock amp for the guitar and the bass, [`routed`]) for the desk
    /// to stage in the same `Operation`, the amp it put on remembered so the switch turned off
    /// takes it away. `None`: Monitor off, the track staged as it is.
    #[must_use]
    pub fn stage_lesson_track(
        &self,
        course: &str,
        track: &wavelyne_project::Track,
    ) -> Option<wavelyne_project::Track> {
        self.set_lesson_track(Some(track.id));
        let next = self
            .monitor_on(course)
            .then(|| routed(track, self.lane(), true, amped(course), None))
            .flatten();
        *self.lock_monitoring() = match &next {
            Some(next) => Monitoring {
                course: Some(course.to_owned()),
                on: true,
                track: Some(track.id),
                amp: next.amp,
            },
            None => Monitoring::default(),
        };
        next.map(|next| next.track)
    }

    /// The input's latency (ms) every detection is placed less — a lesson's take settles for
    /// it (and a moment more) before it is judged.
    #[must_use]
    pub fn latency_ms(&self) -> f32 {
        let rate = self.rate();
        self.lock_open()
            .as_ref()
            .map_or(0.0, |o| latency_ms(o.latency, rate))
    }

    /// ⛔ **Every detection since the last call, in order**, to `each` — as a lesson reads it
    /// (`wavelyne_score::follow::heard::keys` turns them into the keys its checks take).
    /// Those heard before the last [`Self::discard`] are let go.
    pub fn drain(&self, mut each: impl FnMut(Detection)) {
        let Some(shared) = self.lock_open().as_ref().map(|o| Arc::clone(&o.shared)) else {
            return;
        };
        let from = self.heard_from.load(Ordering::Acquire);
        shared.with(|heard| {
            for placed in heard.detections.drain(..) {
                if placed.sample >= from {
                    each(placed.detection());
                }
            }
        });
    }

    /// ⛔ **What was heard so far let go unread** — the detections waiting, and those the
    /// listener has yet to tell of sounds heard before now (a run, or an answer, starts
    /// afresh). A detection is placed less the latency, and so is now.
    pub fn discard(&self) {
        let open = self.lock_open();
        let latency = open.as_ref().map_or(0, |o| u64::from(o.latency));
        self.heard_from.store(
            self.controls.listen.position().saturating_sub(latency),
            Ordering::Release,
        );
        if let Some(o) = open.as_ref() {
            o.shared.with(|heard| heard.detections.clear());
        }
    }

    /// ⛔ **The input open for `purpose`, listening for `kind`**: open already, only the purpose
    /// and the kind move — a live setting, the input left open; closed, it opens.
    ///
    /// # Errors
    /// `listen.failed`, with the reason: no input on the device Wavelyne has open (and the
    /// device named), or no engine at all.
    pub fn ensure(&self, purpose: Purpose, kind: ListenKind) -> Result<(), BridgeError> {
        self.settle();
        {
            let mut open = self.lock_open();
            if let Some(o) = open.as_mut() {
                o.purpose = purpose;
                o.kind = kind;
                o.shared.set_kind(kind);
                // ⚠ Turned from a calibration: its clicks stop at the next block.
                if purpose != Purpose::Calibrate {
                    self.controls.listen.stop_calibrating();
                    o.shared.follow(0);
                }
                drop(open);
                self.asked_now();
                return Ok(());
            }
        }
        self.start(purpose, kind)
    }

    /// A lesson's listening over (a take judged, Halt, Exit): the input closed if a lesson has
    /// it open — never the dialog's, the tuner's or a calibration's.
    pub fn lesson_off(&self) {
        self.close_for(Some(Purpose::Lesson));
    }

    /// ⛔ **The input closed**: the light off, nothing more heard, the worker stopped, and what
    /// was heard let go — a calibration with it, measured or not.
    pub fn off(&self) {
        self.set_watchdog(None);
        self.controls.listen.close();
        if let Some(opened) = self.lock_open().take() {
            opened.worker.stop();
        }
        *self.lock_calibration() = Calibration::Idle;
        *self.lock_chord() = None;
    }

    // ── The commands ─────────────────────────────────────────────────────────────────────────

    /// `listen_status`: the light, the meter, the tuner, the calibration. Asking keeps the
    /// input open.
    fn status(&self) -> Value {
        self.asked_now();
        self.reply()
    }

    /// `listen_devices`: the input Wavelyne has open — one device, its lanes as mono inputs
    /// and stereo pairs — and the settings. ⚠ A device with no input answers no devices and
    /// names the output device that has none (PRD § 8.12's error state).
    fn devices(&self) -> Value {
        let info = self.host.input();
        let devices: Vec<Value> = info
            .device
            .iter()
            .filter(|_| info.channels > 0)
            .map(|name| json!({ "name": name, "channels": info.channels, "default": true }))
            .collect();
        let mut inputs = Vec::new();
        for channel in 1..=info.channels.min(settings::MAX_CHANNEL) {
            inputs.push(json!({ "channel": channel, "pair": false }));
            if channel % 2 == 1 && channel < info.channels {
                inputs.push(json!({ "channel": channel, "pair": true }));
            }
        }
        json!({
            "sidechain": false,
            "devices": devices,
            "settings": self.view(&info),
            "inputs": inputs,
            "output": info.output,
            "rate": info.rate,
            "needsInput": info.channels == 0,
        })
    }

    /// `listen_set`: the lane, A4, the tuner's strings and the per-course Listen switches —
    /// each only if given. The Listen dialog's own input moves to a new lane at once; a lesson's
    /// never mid-run (its take would be thrown away).
    fn set(&self, set: ListenSet) -> Result<Value, BridgeError> {
        let refused = || BridgeError::bad_args("listen_set");
        let info = self.host.input();
        // ⚠ The device is Wavelyne's (Settings ▸ Audio): only the one open may be named.
        if let Some(Some(device)) = &set.device {
            if info.device.as_deref() != Some(device.as_str()) {
                return Err(refused());
            }
        }
        let moves_input = set.channel.is_some() || set.pair.is_some();
        if set
            .channel
            .is_some_and(|c| c.is_some_and(|c| !(1..=settings::MAX_CHANNEL).contains(&c)))
            || set
                .a4
                .is_some_and(|a4| !a4.is_finite() || !(A4_RANGE.0..=A4_RANGE.1).contains(&a4))
            || set.courses.as_ref().is_some_and(|courses| {
                courses.len() > settings::MAX_COURSES || courses.keys().any(|id| !is_course(id))
            })
        {
            return Err(refused());
        }
        let (view, a4) = self.settings.update(|s| {
            if let Some(channel) = set.channel {
                s.channel = channel;
            }
            if let Some(pair) = set.pair {
                s.pair = pair;
            }
            if let Some(a4) = set.a4 {
                s.a4 = a4;
            }
            if let Some(strings) = set.strings {
                s.strings = strings;
            }
            // A course's Listen is on, or not there: on and off again is exactly as it was.
            if let Some(courses) = set.courses {
                for (id, on) in courses {
                    if on {
                        s.courses.insert(id, true);
                    } else {
                        s.courses.remove(&id);
                    }
                }
            }
            (s.clone(), s.a4)
        });
        let open = self.lock_open();
        if let Some(o) = open.as_ref() {
            o.shared.set_a4(a4);
            let (purpose, kind) = (o.purpose, o.kind);
            drop(open);
            if moves_input && purpose.of_dialog() {
                self.start(purpose, kind)?;
            }
        }
        Ok(view.bounded().view(info.device.as_deref()))
    }

    /// `listen_open`: the input open for `purpose`, listening for `kind` (or the purpose's own)
    /// — a lesson's listening left as it is for the Listen dialog.
    fn open_for(&self, open: &ListenOpen) -> Result<Value, BridgeError> {
        if !self.lessons_have_it(open.purpose) {
            let kind = open.kind.unwrap_or_else(|| open.purpose.kind());
            self.ensure(open.purpose, kind)?;
        }
        Ok(self.reply())
    }

    /// `listen_close`: the input closed — with a purpose, only while it is open for that
    /// purpose's own.
    fn close(&self, close: Option<&ListenClose>) -> Value {
        self.close_for(close.and_then(|c| c.purpose));
        self.reply()
    }

    /// `listen_calibrate`: the input opened for a calibration and eight clicks asked of the
    /// tap. A lesson listening keeps the input: nothing is run.
    fn calibrate(&self, calibrate: &ListenCalibrate) -> Result<Value, BridgeError> {
        let method = calibrate.method;
        if self.lessons_have_it(Purpose::Calibrate) {
            return Ok(self.reply());
        }
        self.ensure(Purpose::Calibrate, method.kind())?;
        let open = self.lock_open();
        let Some(o) = open.as_ref() else {
            return Err(BridgeError::new(FAILED));
        };
        let rate = self.rate();
        let lead = u32::try_from(samples(LEAD_MS, rate)).unwrap_or(u32::MAX);
        let every = u32::try_from(samples(EVERY_MS, rate)).unwrap_or(u32::MAX);
        let run = self.controls.listen.calibrate(lead, every);
        o.shared.follow(run);
        let input = o.input.clone();
        drop(open);
        *self.lock_calibration() = Calibration::Running {
            run,
            method,
            input,
            since: Instant::now(),
        };
        Ok(self.reply())
    }

    /// `listen_calibrate_keep`: the latency measured, kept for its input alone and — that input
    /// open now — taken off every detection from now on. The settings, as `listen_set` answers.
    fn calibrate_keep(&self, keep: &ListenCalibrateKeep) -> Result<Value, BridgeError> {
        // ⚠ Taken and let go before the open is locked: `reply` locks the two the other way.
        let (method, input, latency) = {
            let mut calibration = self.lock_calibration();
            match std::mem::take(&mut *calibration) {
                Calibration::Done {
                    method,
                    input,
                    latency,
                } => (method, input, latency),
                // ⚠ Nothing measured to keep: what there was stays as it was.
                other => {
                    *calibration = other;
                    return Err(BridgeError::bad_args("listen_calibrate_keep"));
                }
            }
        };
        let kept = Latency {
            ms: tenth(latency.ms),
            spread_ms: tenth(latency.spread_ms),
            method,
            day: keep.today,
        };
        let ms = kept.ms;
        let info = self.host.input();
        let view = self.settings.update(|s| {
            s.keep_latency(&input, kept);
            s.view(info.device.as_deref())
        });
        let rate = self.rate();
        if let Some(o) = self.lock_open().as_mut() {
            if o.input == input {
                o.latency = latency_samples(ms, rate);
                o.measured = true;
                o.shared.set_latency(o.latency);
            }
        }
        Ok(view)
    }

    // ── Opening and closing ──────────────────────────────────────────────────────────────────

    /// Open the input with a new worker, its latency read for its key, and its watchdog set.
    fn start(&self, purpose: Purpose, kind: ListenKind) -> Result<(), BridgeError> {
        self.asked_now();
        let info = self.host.input();
        if info.channels == 0 || info.device.is_none() {
            self.off();
            let mut refusal = BridgeError::new(FAILED).with("reason", NO_INPUT);
            if let Some(output) = info.output.as_deref() {
                refusal = refusal.with("device", output);
            }
            return Err(refusal);
        }
        // The open before, let go first: one worker at a time.
        if let Some(before) = self.lock_open().take() {
            before.worker.stop();
        }
        let (channel, pair, a4) = self.settings.with(|s| (s.channel, s.pair, s.a4));
        let (first, count, lanes) = match channel.filter(|c| *c <= info.channels) {
            Some(c) if pair && c < info.channels => (c - 1, 2, format!("{c}/{}", c + 1)),
            Some(c) => (c - 1, 1, c.to_string()),
            None => (0, info.channels, "all".to_owned()),
        };
        let device = info.device.as_deref().unwrap_or_default();
        let block = self.controls.listen.block_frames();
        let key = format!("device:{device}#{lanes}@{}/{block}", info.rate);
        let rate = self.rate();
        let kept = self
            .settings
            .with(|s| s.latency.get(&key).map(|l| latency_samples(l.ms, rate)));
        let (latency, measured) = match kept {
            Some(latency) => (latency, true),
            None => (self.controls.listen.estimated_round_trip(), false),
        };
        let shared = Arc::new(worker::Shared::new(kind, a4, latency));
        let generation = self.controls.listen.open(first, count);
        let worker =
            worker::Worker::start(Arc::clone(&self.controls), Arc::clone(&shared), generation);
        self.heard_from.store(0, Ordering::Release);
        *self.lock_calibration() = Calibration::Idle;
        *self.lock_open() = Some(Opened {
            purpose,
            kind,
            input: key,
            latency,
            measured,
            generation,
            shared,
            worker,
        });
        self.watch(generation);
        Ok(())
    }

    /// ⛔ The tap closed under an open (the watchdog's doing): its worker stopped, and nothing
    /// open any more.
    fn settle(&self) {
        let tap = &self.controls.listen;
        let mut open = self.lock_open();
        let gone = open
            .as_ref()
            .is_some_and(|o| !tap.is_open() || tap.generation() != o.generation);
        if gone {
            if let Some(opened) = open.take() {
                opened.worker.stop();
            }
            drop(open);
            *self.lock_calibration() = Calibration::Idle;
            *self.lock_chord() = None;
        }
    }

    /// Whether a lesson listens and `purpose` is the Listen dialog's: the lesson keeps the
    /// input (the dialog only shows it).
    fn lessons_have_it(&self, purpose: Purpose) -> bool {
        purpose.of_dialog() && self.purpose() == Some(Purpose::Lesson)
    }

    /// The input closed — with a purpose, only while it is open for that purpose's own: a
    /// lesson's for a lesson, the Listen dialog's for the dialog.
    fn close_for(&self, purpose: Option<Purpose>) {
        let open = self.purpose();
        if purpose.is_none_or(|p| open.is_some_and(|o| o.of_dialog() == p.of_dialog())) {
            self.off();
        }
    }

    /// The page asked (or opened the input): the watchdog's clock starts again.
    fn asked_now(&self) {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    /// The watchdog for open `generation`: it closes the tap once nobody has asked for the
    /// status for the timeout.
    fn watch(&self, generation: u32) {
        let (stop, stopped) = mpsc::channel::<()>();
        let controls = Arc::clone(&self.controls);
        let asked = Arc::clone(&self.asked);
        let timeout = self.timeout;
        let thread = std::thread::Builder::new()
            .name("wavelyne-listen-watch".into())
            .spawn(move || loop {
                let since = asked
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .elapsed();
                if since >= timeout {
                    if controls.listen.generation() == generation {
                        controls.listen.close();
                    }
                    return;
                }
                match stopped.recv_timeout(timeout - since) {
                    Err(RecvTimeoutError::Timeout) => {}
                    _ => return,
                }
                if !controls.listen.is_open() || controls.listen.generation() != generation {
                    return;
                }
            });
        self.set_watchdog(thread.ok().map(|thread| Watchdog { stop, thread }));
    }

    /// The watchdog replaced by `next`, the one before stopped and waited for.
    fn set_watchdog(&self, next: Option<Watchdog>) {
        let before = std::mem::replace(
            &mut *self.watchdog.lock().unwrap_or_else(PoisonError::into_inner),
            next,
        );
        if let Some(before) = before {
            before.stop();
        }
    }

    // ── The answer ───────────────────────────────────────────────────────────────────────────

    fn reply(&self) -> Value {
        self.settle();
        let info = self.host.input();
        let rate = self.rate();
        let (strings, a4) = self.settings.with(|s| (s.strings, s.a4));
        let open = self.lock_open();
        let (mut peak, mut clip, mut silent, mut tuning, mut dropped) = (0.0, false, 0, None, 0);
        if let Some(o) = open.as_ref() {
            o.shared.with(|heard| {
                peak = std::mem::take(&mut heard.peak);
                clip = std::mem::take(&mut heard.clip);
                silent = heard.silent;
                tuning = heard.tuning;
                dropped = heard.dropped;
            });
        }
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let silent_ms = (silent as f64 * 1_000.0 / f64::from(rate)).min(f64::from(u32::MAX)) as u32;
        let status = ListenStatus {
            open: open.is_some() && self.controls.listen.is_open(),
            purpose: open.as_ref().map(|o| o.purpose),
            kind: open.as_ref().map(|o| o.kind),
            peak,
            clip,
            silent_ms,
            tuner: tuning.map(|t| tuner_view(&t, a4, strings)),
            input: open.as_ref().map(|o| o.input.clone()),
            latency_ms: open.as_ref().map(|o| tenth(latency_ms(o.latency, rate))),
            latency_source: open
                .as_ref()
                .map(|o| if o.measured { "measured" } else { "estimated" }),
            calibration: self.calibration_view(open.as_ref(), rate),
            chord: None,
            device: info.device,
            dropped,
        };
        drop(open);
        json!(ListenStatus {
            chord: self.chord(),
            ..status
        })
    }

    /// The calibration followed: a run whose clicks are all in measured; one the input was
    /// turned from let go; one that never finished refused.
    fn calibration_view(&self, open: Option<&Opened>, rate: f32) -> CalibrationView {
        let mut calibration = self.lock_calibration();
        let mut so_far = (0, 0);
        if let Calibration::Running {
            run,
            method,
            input,
            since,
        } = &*calibration
        {
            let here = open.is_some_and(|o| o.purpose == Purpose::Calibrate && o.input == *input);
            let sounding = self.controls.listen.sounding();
            // ⚠ What the worker has HEARD, not where the audio thread has played to: a
            // worker a moment behind would have a calibration judged before its last clicks
            // were found.
            let (found_run, found, heard_to) = open.map_or((0, Vec::new(), 0), |o| {
                o.shared
                    .with(|heard| (heard.found_run, heard.found.clone(), heard.heard_to))
            });
            let found = if found_run == *run { found } else { Vec::new() };
            let taken = sounding.run == *run;
            let tail = samples(TAIL_MS, rate) as u64;
            let finished =
                taken && sounding.sounded >= CLICKS && heard_to >= sounding.sent[CLICKS - 1] + tail;
            let next = if !here {
                Some(Calibration::Idle)
            } else if finished {
                Some(measured(*method, input, &sounding.sent, &found, rate))
            } else if since.elapsed() >= CALIBRATION_GIVE_UP {
                Some(Calibration::Refused {
                    method: *method,
                    found: found.len().min(CLICKS),
                })
            } else {
                so_far = if taken {
                    (sounding.sounded, found.len().min(CLICKS))
                } else {
                    (0, 0)
                };
                None
            };
            if let Some(next) = next {
                if !matches!(next, Calibration::Running { .. }) {
                    self.controls.listen.stop_calibrating();
                    if let Some(o) = open {
                        o.shared.follow(0);
                    }
                }
                *calibration = next;
            }
        }
        let view = |state, method, (sent, found), latency: Option<&Measured>| CalibrationView {
            state,
            method,
            sent,
            found,
            of: CLICKS,
            ms: latency.map(|l| tenth(l.ms)),
            spread_ms: latency.map(|l| tenth(l.spread_ms)),
        };
        match &*calibration {
            Calibration::Idle => view(CalibrationState::Idle, None, (0, 0), None),
            Calibration::Running { method, .. } => {
                view(CalibrationState::Running, Some(*method), so_far, None)
            }
            Calibration::Done {
                method, latency, ..
            } => view(
                CalibrationState::Done,
                Some(*method),
                (CLICKS, latency.found),
                Some(latency),
            ),
            Calibration::Refused { method, found } => view(
                CalibrationState::Refused,
                Some(*method),
                (CLICKS, *found),
                None,
            ),
        }
    }

    /// The notes the Listen dialog's input heard last, as they arrive. While it listens
    /// for the dialog, its detections are the dialog's to read (a lesson's are the lesson's,
    /// never taken here).
    fn chord(&self) -> Option<ChordView> {
        let mut chord = self.lock_chord();
        let open = self.lock_open();
        let Some(o) = open.as_ref().filter(|o| o.purpose == Purpose::Dialog) else {
            *chord = None;
            return None;
        };
        let mut newest = None;
        o.shared.with(|heard| {
            for placed in heard.detections.drain(..) {
                if let Detected::Chord { chroma, bass, .. } = placed.detected {
                    newest = Some((chroma, bass));
                }
            }
        });
        if let Some((chroma, bass)) = newest {
            *chord = notes_heard(&chroma, bass);
        }
        chord.clone()
    }

    /// The settings as the page reads them, the device being the one open.
    fn view(&self, info: &InputInfo) -> Value {
        self.settings.with(|s| s.view(info.device.as_deref()))
    }

    /// The engine's rate, or 48 kHz before it runs.
    fn rate(&self) -> f32 {
        worker::rate_of(&self.controls)
    }

    /// The lane listening hears (0-based): the one chosen, a pair's first, or the first when
    /// every lane is mixed — the lane the Monitor switch patches.
    fn lane(&self) -> u16 {
        self.settings
            .with(|s| s.channel.map_or(0, |c| c.saturating_sub(1)))
    }

    fn lock_open(&self) -> std::sync::MutexGuard<'_, Option<Opened>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_calibration(&self) -> std::sync::MutexGuard<'_, Calibration> {
        self.calibration
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_chord(&self) -> std::sync::MutexGuard<'_, Option<ChordView>> {
        self.chord.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_monitoring(&self) -> std::sync::MutexGuard<'_, Monitoring> {
        self.monitoring
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Listening {
    /// ⛔ The watchdog and the worker ended and waited for, and the tap closed.
    fn drop(&mut self) {
        self.off();
    }
}

/// One decimal place: what a latency is kept and shown to.
fn tenth(ms: f32) -> f32 {
    (ms * 10.0).round() / 10.0
}

/// A latency of `ms` milliseconds in samples at `rate`.
fn latency_samples(ms: f32, rate: f32) -> u32 {
    u32::try_from(samples(ms, rate)).unwrap_or(u32::MAX)
}

/// A latency of `samples` at `rate`, in milliseconds.
#[allow(clippy::cast_precision_loss)]
fn latency_ms(samples: u32, rate: f32) -> f32 {
    samples as f32 * 1_000.0 / rate
}

/// The refusal of a bridge, or ears, with no engine to listen with.
fn no_engine() -> BridgeError {
    BridgeError::new(FAILED).with("reason", "this build has no audio engine to listen with")
}

/// A calibration run all in, measured at `rate`: looped back, the clicks' delay; played along,
/// the learner's offset — refused with fewer than six of eight. A sound can't come back before
/// it left: a learner ahead of the click reads as none.
fn measured(method: Method, input: &str, sent: &[u64], found: &[u64], rate: f32) -> Calibration {
    let latency = match method {
        Method::Loopback => measure(sent, found, rate),
        Method::PlayAlong => play_along(sent, found, rate),
    };
    match latency {
        Some(latency) => Calibration::Done {
            method,
            input: input.to_owned(),
            latency: Measured {
                ms: latency.ms.max(0.0),
                ..latency
            },
        },
        None => Calibration::Refused {
            method,
            found: found.len().min(CLICKS),
        },
    }
}

/// ⛔ **The notes a chord's chroma holds**, from `bass` up: each pitch class at least
/// [`NAME`] of the strongest (the share a lesson counts a note as heard) — measured, never
/// matched against a chord. `None` when none is.
fn notes_heard(chroma: &[u8; 12], bass: Option<u8>) -> Option<ChordView> {
    let from = bass.unwrap_or(0) % 12;
    let notes: Vec<u8> = (0..12u8)
        .map(|step| (from + step) % 12)
        .filter(|&pc| chroma[usize::from(pc)] >= NAME)
        .collect();
    (!notes.is_empty()).then_some(ChordView { notes })
}

/// The tuner's reading as the page reads it, with A4 at `a4` and the open string of `strings`
/// nearest it.
#[allow(clippy::cast_possible_truncation)]
fn tuner_view(
    t: &wavelyne_score::listen::tuner::Tuning,
    a4: f32,
    strings: Option<Strings>,
) -> TunerView {
    TunerView {
        hz: t.hz,
        midi: t.midi,
        cents: t.cents.round().clamp(-128.0, 127.0) as i8,
        clarity: t.clarity,
        string: strings.map(|strings| {
            let string = string_of(t.hz, a4, strings);
            OpenString {
                cents: string.cents.round(),
                ..string
            }
        }),
    }
}

// ── The arguments ────────────────────────────────────────────────────────────────────────────

/// `Some(None)` for a `null`, `None` for a field not there.
fn some<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// `listen_set`: Handscore's fields, and Wavelyne's `pair`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListenSet {
    /// ⚠ Only the device Wavelyne has open (or `null`): the device is Settings ▸ Audio's.
    #[serde(default, deserialize_with = "some")]
    device: Option<Option<String>>,
    #[serde(default, deserialize_with = "some")]
    channel: Option<Option<u16>>,
    #[serde(default)]
    pair: Option<bool>,
    #[serde(default)]
    a4: Option<f32>,
    #[serde(default, deserialize_with = "some")]
    strings: Option<Option<Strings>>,
    #[serde(default)]
    courses: Option<std::collections::BTreeMap<String, bool>>,
}

/// `listen_open`: what for, and (if not the purpose's own) what to listen for.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListenOpen {
    purpose: Purpose,
    #[serde(default)]
    kind: Option<ListenKind>,
}

/// `listen_close`: whose input it closes (none said: whoever's).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListenClose {
    #[serde(default)]
    purpose: Option<Purpose>,
}

/// `listen_calibrate`: how.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListenCalibrate {
    method: Method,
}

/// `listen_calibrate_keep`: the learner's date (days since 1970 in their time zone).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListenCalibrateKeep {
    today: u32,
}

/// `listen_monitor` (Wavelyne's own): a course's Monitor switch.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListenMonitor {
    course: String,
    on: bool,
}

/// `args` as a `T`, or refused as arguments `command` does not take.
fn args_of<T: for<'de> Deserialize<'de>>(
    command: &str,
    args: Option<&Value>,
) -> Result<T, BridgeError> {
    let args = args
        .cloned()
        .unwrap_or(Value::Object(serde_json::Map::new()));
    T::deserialize(args).map_err(|_| BridgeError::bad_args(command))
}

/// The listening a reading carries, or the refusal of a bridge with none.
fn listening<'a>(reading: &Reading<'a>) -> Result<&'a Listening, BridgeError> {
    reading.listen.ok_or_else(no_engine)
}

// ── The registry's handlers ──────────────────────────────────────────────────────────────────

/// ⛔ **`listen_status`** — with no engine, the closed input's.
pub(super) fn status(reading: &Reading<'_>, _args: Option<&Value>) -> Result<Value, BridgeError> {
    Ok(reading.listen.map_or_else(closed, Listening::status))
}

/// ⛔ **`listen_devices`**.
pub(super) fn devices(reading: &Reading<'_>, _args: Option<&Value>) -> Result<Value, BridgeError> {
    Ok(listening(reading)?.devices())
}

/// ⛔ **`listen_set`**.
pub(super) fn set(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let set = args_of::<ListenSet>("listen_set", args)?;
    listening(reading)?.set(set)
}

/// ⛔ **`listen_open`** — its purpose required.
pub(super) fn open(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let open: ListenOpen = parse_args("listen_open", args)?;
    listening(reading)?.open_for(&open)
}

/// ⛔ **`listen_close`** — whoever's, or one purpose's.
pub(super) fn close(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let close = match args {
        None => None,
        Some(args) => Some(
            ListenClose::deserialize(args).map_err(|_| BridgeError::bad_args("listen_close"))?,
        ),
    };
    Ok(reading
        .listen
        .map_or_else(closed, |l| l.close(close.as_ref())))
}

/// ⛔ **`listen_calibrate`**.
pub(super) fn calibrate(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let calibrate: ListenCalibrate = parse_args("listen_calibrate", args)?;
    listening(reading)?.calibrate(&calibrate)
}

/// ⛔ **`listen_calibrate_keep`**.
pub(super) fn calibrate_keep(
    reading: &Reading<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let keep: ListenCalibrateKeep = parse_args("listen_calibrate_keep", args)?;
    listening(reading)?.calibrate_keep(&keep)
}

/// ⛔⛔ **`listen_monitor`** (Wavelyne's own, TASK-400's answer): a course's Monitor switch,
/// remembered on this machine, and the lesson's instrument track monitoring the input — or
/// not — as **one** `Operation` the bridge commits. The input's lane is the one listening
/// hears (a pair's first); the guitar's and the bass's go through the stock amp.
///
/// # Errors
/// Arguments it does not take; `listen.failed` with no engine, or no lesson track to route.
pub(super) fn monitor_plan(
    reading: &Reading<'_>,
    args: Option<&Value>,
) -> Result<Gesture, BridgeError> {
    let asked = args
        .and_then(|args| ListenMonitor::deserialize(args).ok())
        .filter(|asked| is_course(&asked.course))
        .ok_or_else(|| BridgeError::bad_args("listen_monitor"))?;
    let listen = listening(reading)?;
    listen.settings.update(|s| {
        if asked.on {
            s.monitor.insert(asked.course.clone(), true);
        } else {
            s.monitor.remove(&asked.course);
        }
    });
    let failed = |reason: &str| BridgeError::new(FAILED).with("reason", reason);
    // ⛔ Only a lesson's project: never the producer's (the switch is remembered either way).
    if !reading.lesson {
        return Err(failed("no lesson is open"));
    }
    let project = reading.session.project();
    let named = *listen
        .lesson_track
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let id = named
        .filter(|id| project.track(*id).is_some())
        .or_else(|| lesson_track_of(project))
        .ok_or_else(|| failed("the lesson has no instrument track"))?;
    let track = project
        .track(id)
        .ok_or_else(|| failed("the lesson's track is gone"))?;
    let lane = listen.lane();
    let mut monitoring = listen.lock_monitoring();
    let added = monitoring.amp.filter(|_| monitoring.track == Some(id));
    let next = routed(track, lane, asked.on, amped(&asked.course), added).ok_or_else(|| {
        BridgeError::new(keys::REFUSED)
            .with("command", "listen_monitor")
            .with("reason", "the stock amp could not be made")
    })?;
    *monitoring = Monitoring {
        course: Some(asked.course),
        on: asked.on,
        track: Some(id),
        amp: next.amp,
    };
    // ⚠ One whole-track replace — the input's patch, the monitor and the amp, one undo step —
    // as `mixer_set_input` patches a track.
    Ok(wavelyne_project::ops::replace_track(next.track))
}

/// The lesson's instrument track when the lesson has not named it: the exercise's — armed so
/// the learner's keyboard plays it (`lessons::scratch::exercise`) — else its first MIDI track.
fn lesson_track_of(project: &wavelyne_project::Project) -> Option<TrackId> {
    use wavelyne_project::TrackKind;
    let tracks = project.tracks();
    tracks
        .iter()
        .find(|t| t.kind == TrackKind::Midi && t.armed)
        .or_else(|| tracks.iter().find(|t| t.kind == TrackKind::Midi))
        .map(|t| t.id)
}

/// `listen_monitor`'s answer, once the gesture landed: the switches, and what it routed.
pub(super) fn monitor_reply(reading: &Reading<'_>) -> Value {
    let Some(listen) = reading.listen else {
        return Value::Null;
    };
    let monitoring = listen.lock_monitoring().clone();
    let track = monitoring
        .track
        .and_then(|id| reading.session.project().track(id));
    json!({
        "monitor": listen.settings.with(|s| s.monitor.clone()),
        "course": monitoring.course,
        "on": monitoring.on,
        "track": monitoring.track.map(|id| id.to_string()),
        "input": track.and_then(|t| t.input.device_input),
        "monitoring": track.is_some_and(|t| t.monitor),
        "amp": monitoring.amp.is_some(),
    })
}

/// The closed input's status (Handscore's `CLOSED`).
fn closed() -> Value {
    json!({
        "open": false,
        "purpose": null,
        "kind": null,
        "peak": 0.0,
        "clip": false,
        "silentMs": 0,
        "tuner": null,
        "input": null,
        "latencyMs": null,
        "latencySource": null,
        "calibration": {
            "state": "idle", "method": null, "sent": 0, "found": 0, "of": CLICKS,
            "ms": null, "spreadMs": null,
        },
        "chord": null,
        "device": null,
        "dropped": 0,
    })
}

// ── The application's listening, and the lessons' ears ───────────────────────────────────────

/// ⛔ **The listening `src-tauri` attached at start-up** — one engine, one listening, for the
/// life of the process (as `lessons::keys::attach_clock` attaches the transport).
static ATTACHED: std::sync::OnceLock<Arc<Listening>> = std::sync::OnceLock::new();

/// ⛔ **Attach the application's listening**, once: the shipped bridge and the lessons' ears
/// hear through it from then on. Answers whether it was attached (a second is refused).
pub fn attach(listening: Arc<Listening>) -> bool {
    ATTACHED.set(listening).is_ok()
}

/// The listening attached, if any.
#[must_use]
pub fn attached() -> Option<&'static Listening> {
    ATTACHED.get().map(|listening| &**listening)
}

/// ⛔⛔ **THE LESSONS' EARS** (`score::lessons::Ears`, the desk's seam for TASK-405): a run with
/// Listen on opens the input for a lesson, takes what it heard on its own clock, and closes it.
pub struct LessonEars {
    /// `None`: the attached listening.
    listening: Option<Arc<Listening>>,
}

impl LessonEars {
    /// Ears on the attached listening (none attached: every run on the keys).
    #[must_use]
    pub fn attached() -> Self {
        Self { listening: None }
    }

    /// Ears on `listening` — a test's engine of its own.
    #[must_use]
    pub fn on(listening: Arc<Listening>) -> Self {
        Self {
            listening: Some(listening),
        }
    }

    fn get(&self) -> Option<&Listening> {
        match self.listening.as_deref() {
            Some(listening) => Some(listening),
            None => attached(),
        }
    }
}

impl super::lessons::Ears for LessonEars {
    fn listens(&self, course: &str) -> bool {
        self.get().is_some_and(|l| l.course_on(course))
    }

    fn monitors(&self, course: &str) -> bool {
        self.get().is_some_and(|l| l.monitor_on(course))
    }

    fn stage(
        &mut self,
        course: &str,
        track: &wavelyne_project::Track,
    ) -> Option<wavelyne_project::Track> {
        self.get().and_then(|l| l.stage_lesson_track(course, track))
    }

    fn unstage(&mut self) {
        if let Some(listening) = self.get() {
            listening.set_lesson_track(None);
        }
    }

    /// The input opened for a lesson listening for `kind` — and what it heard before let go:
    /// a run starts afresh (Handscore's `lesson_stale`).
    fn open(&mut self, kind: ListenKind) -> Result<(), BridgeError> {
        let listening = self.get().ok_or_else(no_engine)?;
        listening.ensure(Purpose::Lesson, kind)?;
        listening.discard();
        Ok(())
    }

    fn close(&mut self) {
        if let Some(listening) = self.get() {
            listening.lesson_off();
        }
    }

    /// What was heard since the last call, each tick on the run's own clock (the project's
    /// less `start`): `None` while the clock stood, or before the run began.
    fn drain(&mut self, start: u64, into: &mut Vec<Detection>) {
        if let Some(listening) = self.get() {
            listening.drain(|d| {
                into.push(Detection {
                    detected: d.detected,
                    tick: d
                        .tick
                        .and_then(|t| u64::from(t).checked_sub(start))
                        .and_then(|t| u32::try_from(t).ok()),
                });
            });
        }
    }

    fn latency_ms(&self) -> f64 {
        self.get().map_or(0.0, |l| f64::from(l.latency_ms()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ The Listen dialog's readout: the notes a chord's chroma holds, from its bass up, each by
    /// its measured strength — never a chord's name (US 10,283,101 B2).
    #[test]
    fn the_readout_says_the_notes_from_the_bass_up() {
        let mut chroma = [0u8; 12];
        for pc in [0, 4, 7, 9] {
            chroma[pc] = 200;
        }
        chroma[2] = NAME - 1;
        assert_eq!(
            notes_heard(&chroma, Some(9)),
            Some(ChordView {
                notes: vec![9, 0, 4, 7]
            })
        );
        assert_eq!(
            notes_heard(&chroma, None),
            Some(ChordView {
                notes: vec![0, 4, 7, 9]
            })
        );
        assert_eq!(notes_heard(&[0; 12], None), None);
    }
}
