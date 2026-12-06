//! ⛔⛔ **THE FINAL CHECK WINDOW'S COMMANDS** — Phase M6 (TASK-417, TASK-418,
//! TASK-419, TASK-422). The work is `wavelyne_app::finalcheck`'s; this is the
//! seam: the session copied, the plugins started, the folder or the file asked
//! of the operating system's own dialog, the progress on the meter snapshot.
//!
//! ⛔ **The page never names a path.** A master's folder, a file to check and a
//! report's destination are each the producer's answer to a dialog; a master
//! the Spec Gate checks is named by its destination's id and looked up in what
//! this machine remembers making.
//!
//! ⚠ **Every command that renders, asks a dialog or reaches the disk is
//! `async`** — see `pick_file`'s note: a dialog on the main thread waits on
//! itself, and a render on it freezes the window. ⛔ And a document read or
//! written (HR8, 425.2's review): a sync command runs on the thread that draws
//! the window. Held by `tests/the_final_check_keeps_its_ground.rs`.
//!
//! ⛔⛔ **`finalcheck.json` is written one part at a time** (CR8, 425.2's
//! review): every command changes only what it owns, on the document as it is
//! when it lands — `state::FinalCheckState::update`, under
//! `store::update_document`'s lock — never a whole state it read when it
//! started, which put back a destination unticked during a render.

use wavelyne_app::finalcheck::{
    masters, report, speakers, specgate, staircase, state, FinalCheckOpen, SpecTargets,
};
use wavelyne_app::store;

use crate::{
    hosting, mixer_snapshot, offline_plan_now, pick_file, pick_folder, pick_save_as,
    publish_exported, publish_exporting, with_session, Audio, Plugins, Project,
};

/// The window's state, as remembered on this machine — read only. ⛔ Written
/// through `state::FinalCheckState::update` alone (CR8).
fn remembered() -> state::FinalCheckState {
    state::FinalCheckState::read(store::read_document(state::FILE).as_deref())
}

fn spec_targets() -> SpecTargets {
    let document = store::read_document(specgate::USER_FILE);
    let (table, refused) = specgate::in_force(document.as_deref());
    let today = specgate::today();
    SpecTargets {
        unverified: table
            .targets
            .iter()
            .filter(|target| specgate::stale(target.last_verified.as_deref(), &today))
            .map(|target| target.id.clone())
            .collect(),
        edited: document.is_some() && refused.is_none(),
        table,
        refused,
    }
}

/// ⛔ **The Final check window, opened.** ⚠ `async` (HR8): it reads
/// `finalcheck.json` and the Spec Gate's edited table.
#[tauri::command(async)]
pub fn finalcheck_open(audio: tauri::State<'_, Audio>) -> Result<FinalCheckOpen, String> {
    let (rows, table_updated) = wavelyne_app::loudness::table_and_date()?;
    Ok(FinalCheckOpen {
        state: remembered(),
        destinations: rows
            .into_iter()
            .filter(|row| row.master.is_some())
            .collect(),
        table_updated,
        targets: spec_targets(),
        hear_as: speakers::heard(&audio.controls),
    })
}

/// ⛔⛔ TASK-417: **the masters the producer sets**, remembered on this machine — the masters
/// alone (CR8), off the window's thread (HR8), held to their ranges. ⛔ Numbers the producer
/// types, never a platform's row (the owner's *"Numbers you set"*, 2026-12-05 night).
#[tauri::command(async)]
pub fn finalcheck_targets(
    targets: Vec<state::MasterTarget>,
) -> Result<state::FinalCheckState, String> {
    state::FinalCheckState::update(|state| state.targets = targets)
}

/// The rows the masters are made from: the producer's own masters, in order.
fn producer_rows() -> Vec<wavelyne_app::loudness::LoudnessTarget> {
    remembered()
        .targets
        .iter()
        .enumerate()
        .map(|(index, target)| target.row(index))
        .collect()
}

/// ⛔⛔ TASK-417: **ONE MASTER PER MASTER THE PRODUCER SET, FROM THE SAME MIX,
/// EXPORTED TOGETHER** — into a folder of their own inside the one Settings ▸
/// Export names, or the one the producer picks. `None`: the picker was
/// cancelled.
#[tauri::command(async)]
pub fn finalcheck_masters(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
) -> Result<Option<masters::MastersReport>, String> {
    let rows = producer_rows();
    if rows.is_empty() {
        return Err(masters::MasterError::NothingTicked.to_string());
    }
    let settings = wavelyne_app::prefs::export_settings_in(
        store::read_document(store::PREFERENCES_FILE).as_deref(),
    );
    let chosen = if let Some(stored) = settings.stored_folder() {
        stored
    } else {
        let Some(picked) = pick_folder(&app) else {
            return Ok(None);
        };
        picked
    };
    let (mixer, projection) = mixer_snapshot(&audio)?;
    let copy = with_session(&project, |session| session.project().clone())?;
    let folder = masters::folder_in(&chosen, &copy);
    // ⛔ TASK-368's rule: the export's own instance of each plugin, never the
    // session's — started afresh for each sample rate the masters render at, since
    // a plugin is told its rate when it starts; each set closes when its render ends.
    let mut plugins_at = |rate: u32| -> Box<dyn wavelyne_app::bounce::Plugins> {
        let plan = offline_plan_now(&plugins, &copy);
        Box::new(hosting::OfflineVoices::start(
            plan,
            rate,
            hosting::spawn_offline,
        ))
    };
    let done = masters::export(
        &copy,
        &mixer,
        &projection,
        &folder,
        &rows,
        settings.tail_seconds,
        &mut plugins_at,
        &|progress| publish_exporting(&app, &progress),
    );
    publish_exported(&app);
    let made = done.map_err(|error| error.to_string())?;
    // ⛔ CR8: the masters alone, on the document as it is now — a master removed while
    // they rendered stays removed.
    state::FinalCheckState::update(|state| state.masters = Some(made.clone()))?;
    Ok(Some(made))
}

/// ⛔⛔ TASK-420: ***MIX IT FOR ME*** — every unlocked part's cards, each from its own part, worked
/// out on a copy (off the window's thread, the bar on the meter snapshot) and committed as ONE
/// `Operation`. ⛔ It never lands the master: that is [`finalcheck_land_master`], its own press
/// (the owner's *"One track at a time"*, 2026-12-05 night; Landr's US 9,654,869 B2).
///
/// ⛔⛔ **Committed only onto the project it was planned from** (G-R7, 425.2's review): an edit
/// made while it listened refuses it whole, and the producer is told to press again.
#[tauri::command(async)]
pub fn finalcheck_mix_it(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
) -> Result<wavelyne_app::suggest::mixit::MixReport, String> {
    mix_press(&app, &audio, &project, &plugins, None)
}

/// ⛔⛔ **LAND THE MASTER** — the whole mix landed on the producer's first master (its loudness,
/// its ceiling), through `Wavelyne Limiter` at the end of the master's chain, as ONE `Operation`.
/// Its own press, on the producer's own numbers (the owner's *"One track at a time"* and
/// *"Numbers you set"*, 2026-12-05 night).
#[tauri::command(async)]
pub fn finalcheck_land_master(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
) -> Result<wavelyne_app::suggest::mixit::MixReport, String> {
    let Some(row) = producer_rows().into_iter().next() else {
        return Err(wavelyne_app::suggest::mixit::MixError::NothingTicked.to_string());
    };
    mix_press(&app, &audio, &project, &plugins, Some(&row))
}

/// One press of either, on a copy, committed only onto the project it was planned from.
fn mix_press(
    app: &tauri::AppHandle,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    plugins: &tauri::State<'_, Plugins>,
    land: Option<&wavelyne_app::loudness::LoudnessTarget>,
) -> Result<wavelyne_app::suggest::mixit::MixReport, String> {
    use wavelyne_app::suggest::{self, mixit};
    let press = land.map_or(mixit::Press::Cards, mixit::Press::Land);
    let (copy, pressed) = with_session(project, |session| {
        (session.project().clone(), suggest::Pressed::at(session))
    })?;
    let plan = offline_plan_now(plugins, &copy);
    let mut voices = hosting::OfflineVoices::start(
        plan,
        wavelyne_app::suggest::listen::RATE,
        hosting::spawn_offline,
    );
    // ⛔ Its own name each run (review 425.2): two at once never share a spool,
    // and `Spool::create` never writes through what it finds there.
    let spool = wavelyne_app::spool::temporary("wavelyne-mix-it");
    let planned = mixit::plan(&copy, press, &mut voices, &spool, &|step, steps| {
        publish_exporting(
            app,
            &wavelyne_app::exporting::Bouncing {
                file: step,
                files: steps,
                permille: 0,
            },
        );
    });
    publish_exported(app);
    let planned = planned.map_err(String::from)?;
    with_session(project, |session| {
        suggest::commit_unmoved(
            session,
            pressed,
            |held| mixit::gesture(held, &planned),
            crate::now_ms(),
        )
    })??;
    crate::seam_state(audio, project)?;
    Ok(planned.report)
}

/// ⛔ TASK-418: **hear the monitor as a speaker** — the keys and the A/B.
/// Monitoring only: nothing that renders reads it.
#[tauri::command]
pub fn finalcheck_hear_as(
    audio: tauri::State<'_, Audio>,
    view: speakers::HearAsView,
) -> speakers::HearAsView {
    speakers::hear_as(&audio.controls, view);
    speakers::heard(&audio.controls)
}

/// ⛔ TASK-419: **the Loudness Staircase of the session's mix**, by `settings`
/// (remembered).
#[tauri::command(async)]
pub fn finalcheck_staircase(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    settings: staircase::StaircaseSettings,
) -> Result<staircase::StaircaseView, String> {
    // ⛔ CR8: the staircase's settings alone.
    let remembered_state =
        state::FinalCheckState::update(|state| state.staircase = settings.clamped())?;
    let (mixer, projection) = mixer_snapshot(&audio)?;
    let copy = with_session(&project, |session| session.project().clone())?;
    let plan = offline_plan_now(&plugins, &copy);
    let mut voices = hosting::OfflineVoices::start(plan, staircase::RATE, hosting::spawn_offline);
    let measured = staircase::measure(
        &copy,
        &mixer,
        &projection,
        &mut voices,
        &remembered_state.staircase,
        &|permille| {
            publish_exporting(
                &app,
                &wavelyne_app::exporting::Bouncing {
                    file: 1,
                    files: 1,
                    permille,
                },
            );
        },
    );
    publish_exported(&app);
    measured.map_err(|error| error.to_string())
}

/// ⛔ TASK-419: **the producer's edited Spec Gate targets**, validated whole and
/// kept on this machine. ⚠ `async` (HR8): it writes a document.
#[tauri::command(async)]
pub fn finalcheck_spec_targets_save(table: specgate::SpecTable) -> Result<SpecTargets, String> {
    specgate::validate(&table)?;
    let text = serde_json::to_string_pretty(&table).map_err(|error| error.to_string())?;
    store::write_document(specgate::USER_FILE, &text).map_err(|error| error.to_string())?;
    Ok(spec_targets())
}

/// ⛔ TASK-419: **back to the shipped targets** — the edited table removed.
/// ⚠ `async` (HR8): it removes a file and reads the table back.
#[tauri::command(async)]
pub fn finalcheck_spec_targets_reset() -> Result<SpecTargets, String> {
    if let Some(folder) = store::data_dir() {
        let path = folder.join(specgate::USER_FILE);
        if path.exists() {
            std::fs::remove_file(path).map_err(|error| error.to_string())?;
        }
    }
    Ok(spec_targets())
}

/// Which file the Spec Gate checks.
#[derive(Clone, Debug, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/")]
#[serde(tag = "from", rename_all = "camelCase")]
pub enum SpecSource {
    /// A file the producer picks.
    Pick,
    /// The last master made for this destination.
    Master {
        /// The destination's id.
        id: String,
    },
}

/// ⛔⛔ TASK-419: **THE SPEC GATE** — a file measured against a target. `None`:
/// the picker was cancelled.
#[tauri::command(async)]
pub fn finalcheck_spec_check(
    app: tauri::AppHandle,
    source: SpecSource,
    target: String,
) -> Result<Option<specgate::SpecReport>, String> {
    let remembered_state = remembered();
    let path = match source {
        SpecSource::Pick => {
            // ⚠ Every format the product reads in, which is every format the
            // Spec Gate measures.
            let Some(picked) = pick_file(&app, "Audio", &wavelyne_app::intake::AUDIO_EXTENSIONS)
            else {
                return Ok(None);
            };
            picked
        }
        SpecSource::Master { id } => {
            let Some(made) = remembered_state
                .masters
                .as_ref()
                .and_then(|report| report.masters.iter().find(|row| row.id == id))
            else {
                return Err("that destination has no master on this machine yet".to_owned());
            };
            std::path::PathBuf::from(&made.file)
        }
    };
    let targets = spec_targets();
    let Some(chosen) = targets.table.targets.iter().find(|each| each.id == target) else {
        return Err("that target is not in the table".to_owned());
    };
    let measured = specgate::measure_file(&path).map_err(|error| error.to_string())?;
    let answer = specgate::report(measured, chosen, &targets.table, &specgate::today());
    // ⛔ CR8: the target chosen alone, on the document as it is now.
    state::FinalCheckState::update(|state| state.spec_target = Some(target))?;
    Ok(Some(answer))
}

/// ⛔ TASK-419: **a Spec Gate report saved** — the page's bytes (HTML, JSON or
/// the sheets' PDF writer's PDF) as the request's raw body; its kind and a
/// suggested name in two headers; where it goes the producer's answer to the
/// save dialog. `None`: cancelled.
#[tauri::command(async)]
pub fn finalcheck_report_save(
    app: tauri::AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(report::Refusal::NoKind.to_string());
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let kind = report::accept(header("x-report-kind").as_deref(), bytes)
        .map_err(|refusal| refusal.to_string())?;
    let suggested = report::decode_name(&header("x-report-name").unwrap_or_default());
    let name = report::file_name(&suggested, kind);
    let Some(chosen) = pick_save_as(&app, kind.filter(), &[kind.extension()], &name) else {
        return Ok(None);
    };
    wavelyne_project::io::write_atomic(bytes, &chosen).map_err(|error| error.to_string())?;
    Ok(Some(chosen.display().to_string()))
}
