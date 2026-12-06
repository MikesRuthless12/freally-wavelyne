//! ⛔⛔ **HEADPHONE CORRECTION, IN THE SHELL** — TASK-868 (the owner, 2026-11-14: *"on master -
//! headphones toggle for picking your headphones that you own and it tuning the master to your
//! headphones type so mixes sound good everywhere"*).
//!
//! ▶ Two crates hold the rules, each tested without a window: `wavelyne_app::headphones` (what a
//! curve is) and `wavelyne_audio::correction` (the equaliser on what is heard, never in a
//! render). This file is the commands that carry them out, and the one handle the live publish
//! asks for a plan's correction.
//!
//! ## ⛔ The machine's, never the project's
//!
//! The setting is one file beside the preferences (`headphones.json`): the headphones are the
//! listener's. A project opened on another desk does not bring them, and nothing here is in
//! the project, its history or a room.
//!
//! ## ⛔⛔ A curve file of the producer's own, only
//!
//! No model list, no address and no download since 2026-12-05 (the owner's *"Your own curve
//! file only"*; Sonarworks' US 10,021,484 B2; `docs/legal/decisions-2026-12-05.md` § 15):
//! nothing here reaches the network.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use wavelyne_app::headphones::{
    self as rules, HeadphoneAnswer, HeadphoneCurve, HeadphoneSetting, HeadphoneView,
};
use wavelyne_app::store;
use wavelyne_audio::correction::Correction;
use wavelyne_audio::graph::RenderPlan;

use crate::Audio;

/// The machine's own file, beside the preferences.
const FILE: &str = "headphones.json";

/// ⛔⛔ **THE CORRECTION, AS THE SHELL HOLDS IT** — the setting, and what every live plan is
/// built its equaliser from.
pub struct Headphones {
    /// What the machine keeps.
    setting: Mutex<HeadphoneSetting>,
    /// ⛔ `Wavelyne EQ`'s whole control list for the curve and the phase — worked out once
    /// when the setting changes, never per plan. `None`: no curve yet.
    controls: Mutex<Option<Arc<[f64]>>>,
    /// ⛔ The key, shared with every plan's correction: flipping it is heard on the next
    /// block, with no plan rebuilt.
    key: Arc<AtomicBool>,
}

impl Headphones {
    /// ⛔ **The setting as the machine left it**, read from its file. A missing or broken file
    /// is off with no curve (`HeadphoneSetting::from_json`).
    pub fn open() -> Self {
        let setting = store::read_document(FILE).map_or_else(HeadphoneSetting::default, |text| {
            HeadphoneSetting::from_json(&text)
        });
        let this = Self {
            setting: Mutex::new(HeadphoneSetting::default()),
            controls: Mutex::new(None),
            key: Correction::key(),
        };
        this.follow(&setting);
        if let Ok(mut held) = this.setting.lock() {
            *held = setting;
        }
        this
    }

    /// ⛔⛔ **THE CORRECTION FOR ONE LIVE PLAN — built here, off the audio thread**, at that
    /// plan's rate and block; `None` while there is no curve, which leaves the plan as every
    /// export is. ⚠ Called by the live publish and by nothing else
    /// (`only_the_live_publish_attaches_a_correction`).
    pub fn for_plan(&self, plan: &RenderPlan) -> Option<Correction> {
        let controls = self.controls.lock().ok()?.clone()?;
        Correction::build(
            &controls,
            plan.sample_rate(),
            plan.max_frames(),
            Arc::clone(&self.key),
        )
    }

    /// The controls and the key brought to `setting`.
    fn follow(&self, setting: &HeadphoneSetting) {
        if let Ok(mut controls) = self.controls.lock() {
            *controls = setting
                .curve
                .as_ref()
                .map(|curve| Arc::from(curve.controls(setting.linear_phase)));
        }
        self.key
            .store(setting.on && setting.curve.is_some(), Ordering::Release);
    }
}

/// ⛔ **The setting changed, kept, told to the engine, and shown.** `rebuild` republishes the
/// live plan: a new curve or another phase is another equaliser, which is built with a plan;
/// the key alone needs none.
fn change(
    audio: &Audio,
    rebuild: bool,
    edit: impl FnOnce(&mut HeadphoneSetting),
) -> Result<HeadphoneView, String> {
    let headphones = &audio.headphones;
    let view = {
        let mut setting = headphones
            .setting
            .lock()
            .map_err(|_| "the headphones setting is unavailable".to_owned())?;
        edit(&mut setting);
        // ⚠ A setting that could not be written still holds for this session: the producer
        // hears what they chose, and the next start is as the file was.
        if let Err(error) = store::write_document(FILE, &setting.to_json()) {
            eprintln!("[headphones] the setting could not be saved: {error}");
        }
        headphones.follow(&setting);
        setting.view()
    };
    if rebuild {
        crate::republish(audio);
    }
    Ok(view)
}

/// The correction, as it stands.
#[tauri::command]
pub fn headphones_state(audio: tauri::State<'_, Audio>) -> Result<HeadphoneView, String> {
    audio
        .headphones
        .setting
        .lock()
        .map(|setting| setting.view())
        .map_err(|_| "the headphones setting is unavailable".to_owned())
}

/// ⛔ **The key.** Heard on the next block; no plan is rebuilt. ⚠ On with no curve is not on:
/// the page is shown what is true.
#[tauri::command]
pub fn headphones_set_on(
    on: bool,
    audio: tauri::State<'_, Audio>,
) -> Result<HeadphoneView, String> {
    change(&audio, false, |setting| setting.on = on)
}

/// ⛔ **The phase**: the sections as they are (zero latency), or linear phase. Another
/// equaliser, so the live plan is rebuilt; the two cross over.
#[tauri::command]
pub fn headphones_set_phase(
    linear_phase: bool,
    audio: tauri::State<'_, Audio>,
) -> Result<HeadphoneView, String> {
    change(&audio, true, |setting| setting.linear_phase = linear_phase)
}

/// A curve taken in: where it came from, and the key on, since asking for a correction is
/// asking to hear it.
fn take_in(
    audio: &Audio,
    name: String,
    from_file: bool,
    worst_db: Option<f64>,
    curve: HeadphoneCurve,
) -> Result<HeadphoneAnswer, String> {
    change(audio, true, |setting| {
        setting.name = Some(name);
        setting.from_file = from_file;
        setting.worst_db = worst_db;
        setting.curve = Some(curve);
        setting.on = true;
    })
    .map(|view| HeadphoneAnswer::Set { view })
}

/// ⛔⛔ **A CURVE FILE OF THE PRODUCER'S OWN** — the published text or a frequency/gain list.
/// No network at all.
///
/// ⛔ **It takes no path, for the reason `lyrics_import` takes none**: a page can hand a
/// command any string; it cannot pick a file for somebody. ⚠ The file's CONTENT is taken in;
/// only its name is kept, to say what is playing.
// ⛔ `async` — IT6: it opens a native dialog, which must never be opened from the main thread.
#[tauri::command(async)]
pub fn headphones_load(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
) -> Result<HeadphoneAnswer, String> {
    let Some(chosen) = crate::pick_file(&app, "Headphone curve", &["txt", "csv"]) else {
        return Ok(HeadphoneAnswer::Cancelled);
    };
    // ⚠ Its size first: a curve is small, and a file that is not is never read whole.
    let most = u64::try_from(rules::MAX_CURVE_BYTES).unwrap_or(u64::MAX);
    match std::fs::metadata(&chosen) {
        Ok(about) if about.len() <= most => {}
        Ok(_) => {
            return Ok(HeadphoneAnswer::Refused {
                refusal: rules::CurveRefusal::TooLarge,
            })
        }
        Err(_) => return Ok(HeadphoneAnswer::Unreadable),
    }
    let Ok(bytes) = std::fs::read(&chosen) else {
        return Ok(HeadphoneAnswer::Unreadable);
    };
    let text = String::from_utf8_lossy(&bytes);
    let name = chosen.file_stem().map_or_else(
        || "curve".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    match rules::load(&text) {
        Ok(loaded) => take_in(&audio, name, true, loaded.worst_db, loaded.curve),
        Err(refusal) => Ok(HeadphoneAnswer::Refused { refusal }),
    }
}
