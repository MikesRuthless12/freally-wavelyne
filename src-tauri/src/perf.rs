//! ⛔⛔ **THE PERFORMANCE METER'S WORKER AND ITS TWO COMMANDS** — TASK-638, the
//! titlebar's meter.
//!
//! `wavelyne_app::perf` works out every figure; this is where they are read,
//! **off the audio thread, on one worker, once a second**:
//!
//! - ⛔ **Only while the page is asking.** The meter polls [`perf_reading`]
//!   once a second; a worker that has not been asked for [`IDLE_MS`] reads
//!   nothing — a meter Settings hid, or a page that went away, costs nothing —
//!   and lets its history go.
//! - ⛔ **Paused while the window is minimised**, or hidden.
//! - ⛔ **The per-track timing is armed by [`perf_detail`]**, while the ▾
//!   popover is open, and only then (the owner's answer to TASK-620). A page
//!   that stops asking with it open — closed, reloaded, crashed — is disarmed by
//!   the worker, so the engine never times on for nobody.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;

use tauri::Manager;
use wavelyne_app::perf::{History, Known, Machine, PerfAudio, PerfReading, HEAVIEST};

use crate::{now_ms, Audio, Plugins, MAIN_WINDOW};

/// ⛔ **How long the page may go without asking** before the worker stops
/// reading and the timing is disarmed — three missed polls.
const IDLE_MS: i64 = 3_000;

/// How often the worker reads.
const TICK_MS: u64 = 1_000;

/// ⛔⛔ **THE PUBLISHED PLAN'S TIMING** — every plan `publish_plan` hands the
/// audio thread leaves its profile here, so the reader takes from the plan that
/// is playing. ⚠ A leaf lock: an assignment or a clone, nothing else.
static PROFILE: Mutex<Option<wavelyne_audio::profile::Profile>> = Mutex::new(None);

/// ⛔ **A plan is going to the audio thread** — its timing is the one to read.
/// Called by `publish_plan`, the one door every plan goes through.
pub fn published(profile: wavelyne_audio::profile::Profile) {
    if let Ok(mut slot) = PROFILE.lock() {
        *slot = Some(profile);
    }
}

/// The published plan's timing, if a plan has been published.
fn profile() -> Option<wavelyne_audio::profile::Profile> {
    PROFILE.lock().ok().and_then(|slot| slot.clone())
}

/// ⛔ **What the worker and the commands share.**
#[derive(Default)]
pub struct Perf {
    /// The last reading, for the page to take.
    latest: Mutex<Option<PerfReading>>,
    /// ⛔ When the page last asked, in milliseconds since the epoch.
    asked: AtomicI64,
    /// ⛔ Whether the ▾ detail is open — the per-track timing armed.
    detail: AtomicBool,
}

impl Perf {
    /// Whether the page has asked within [`IDLE_MS`] of `now`.
    fn watched(&self, now: i64) -> bool {
        now.saturating_sub(self.asked.load(Ordering::Acquire)) <= IDLE_MS
    }
}

/// ⛔⛔ **THE LAST READING** — the compact readout and the detail both draw
/// from it. ⚠ Asking is what keeps the worker reading: see the module header.
/// `None` until the first second has been read.
#[tauri::command]
pub fn perf_reading(perf: tauri::State<'_, Perf>) -> Option<PerfReading> {
    perf.asked.store(now_ms(), Ordering::Release);
    perf.latest.lock().ok().and_then(|latest| latest.clone())
}

/// ⛔⛔ **THE ▾ DETAIL OPENED OR CLOSED** — arms or disarms the engine's
/// per-track timing (TASK-620's answer: timed only while the detail is open).
/// ⚠ Opening throws away whatever was timed before, so the first list is only
/// what the open detail saw.
#[tauri::command]
pub fn perf_detail(open: bool, perf: tauri::State<'_, Perf>, audio: tauri::State<'_, Audio>) {
    perf.asked.store(now_ms(), Ordering::Release);
    perf.detail.store(open, Ordering::Release);
    if open {
        if let Some(profile) = profile() {
            let _ = profile.take(HEAVIEST);
        }
    }
    audio.controls.set_profiling(open);
}

/// ⛔ **Every plugin sandbox, named by the plugin it hosts** — read from each
/// device's entry without ever taking the lock a slow plugin may be holding.
fn known(app: &tauri::AppHandle) -> Vec<Known> {
    app.try_state::<Plugins>()
        .map(|plugins| {
            crate::hosting::processes(&plugins.hosted)
                .into_iter()
                .map(|(pid, name)| Known {
                    pid,
                    kind: wavelyne_app::perf::PerfProcessKind::Plugin,
                    name,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// ⛔ **The audio thread's figures**, or `None` while no device renders.
fn audio_now(
    audio: &Audio,
    profile: Option<&wavelyne_audio::profile::Profile>,
) -> Option<PerfAudio> {
    let health = audio.health.lock().ok()?.clone();
    (health.running && !audio.controls.stopped()).then(|| PerfAudio {
        load: audio.controls.load().map(wavelyne_app::AudioLoad::from),
        // ⛔ The status bar's counter — one source.
        xruns: audio.controls.xruns(),
        sample_rate: health.sample_rate,
        latency_frames: profile.map_or(0, wavelyne_audio::profile::Profile::latency_frames),
    })
}

/// Whether the main window is out of sight — minimised or hidden.
fn out_of_sight(app: &tauri::AppHandle) -> bool {
    app.get_webview_window(MAIN_WINDOW).is_some_and(|window| {
        window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true)
    })
}

/// ⛔⛔ **THE WORKER** — started once, in the one `setup`.
pub fn start(app: tauri::AppHandle) {
    let _ = std::thread::Builder::new()
        .name("wavelyne-perf".to_owned())
        .spawn(move || {
            let Some(mut machine) = Machine::new() else {
                eprintln!("⛔ the performance meter cannot read this system");
                return;
            };
            let mut history = History::default();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(TICK_MS));
                let perf = app.state::<Perf>();
                let now = now_ms();
                if !perf.watched(now) {
                    // ⛔ Nobody is looking: read nothing, and never time on for
                    // nobody.
                    if perf.detail.swap(false, Ordering::AcqRel) {
                        app.state::<Audio>().controls.set_profiling(false);
                    }
                    history.clear();
                    continue;
                }
                if out_of_sight(&app) {
                    continue;
                }
                let audio = app.state::<Audio>();
                let profile = profile();
                let shown = audio_now(&audio, profile.as_ref());
                let sample = machine.sample(&known(&app));
                let heaviest = if perf.detail.load(Ordering::Acquire) {
                    let rate = shown.as_ref().map_or(0, |shown| shown.sample_rate);
                    let frames = shown
                        .as_ref()
                        .and_then(|shown| shown.load.as_ref())
                        .map_or(0, |load| load.frames);
                    profile.as_ref().and_then(|profile| {
                        wavelyne_app::perf::heaviest(&profile.take(HEAVIEST), rate, frames)
                    })
                } else {
                    None
                };
                let reading = wavelyne_app::perf::reading(shown, sample, &mut history, heaviest);
                // ⚠ The guard held in a binding of its own, so it is let go before
                // the state it borrows from, at the end of this pass.
                let latest = perf.latest.lock();
                if let Ok(mut latest) = latest {
                    *latest = Some(reading);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_watched_for_three_seconds_after_it_asks() {
        let perf = Perf::default();
        perf.asked.store(10_000, Ordering::Release);
        assert!(perf.watched(10_000));
        assert!(perf.watched(12_999));
        assert!(perf.watched(13_000));
        assert!(
            !perf.watched(13_001),
            "⛔ the worker reads on for a page that stopped asking"
        );
    }

    #[test]
    fn a_published_plans_timing_is_the_one_read() {
        let mixer = wavelyne_audio::mixer::Mixer::new();
        let plan = mixer
            .to_graph(256, &mut wavelyne_audio::mixer::NoVoices)
            .expect("an empty session builds");
        published(plan.profile());
        assert!(
            profile().is_some(),
            "⛔ the published plan's timing was not kept"
        );
    }
}
