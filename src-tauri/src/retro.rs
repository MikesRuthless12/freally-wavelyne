//! ⛔⛔ **WAVELYNE RETRO RECORD: THE COMMANDS, THE SAVE AND THE TRIGGERS** —
//! TASK-481–483 (PRD FR-144–146).
//!
//! `wavelyne_app::retro` keeps the minutes and takes a save out of them; this
//! file is where a save becomes a file and a clip (under the session's one
//! lock, through the same door a dropped file takes), and where the triggers
//! from outside the page are wired:
//!
//! - **The in-app key** is the page's (`record.retroSave` in the one shortcut
//!   table) and arrives as [`retro_save`].
//! - **The MIDI foot-switch** is heard on the keyboard's own thread
//!   (`RetroRecord::hear_midi`) and always works, inside the window.
//! - ⛔⛔ **The global hotkey and the tray are OPT-IN, OFF BY DEFAULT** (owner,
//!   2026-11-04, TASK-480's answer). Neither exists until its Settings switch is
//!   on: the global-shortcut plugin is not even added to the application until
//!   then ([`retro_triggers`]), so a producer who never asks has no system-wide
//!   key hook and no tray icon at all.
//!
//! ⚠ **Every refusal is a catalogue key** (`retro.*`), said in the producer's
//! language by the page — the folder a file went into is never sent.

use std::sync::Arc;

use wavelyne_app::retro::{
    self as retro_app, RetroDestination, RetroRecord, RetroSaveAnswer, RetroSaveAsk, RetroSaved,
    RetroSettings, RetroStatus, RetroTrayLabels, RetroWave, Trigger,
};
use tauri::Manager;

use crate::{now_ms, seam_state, with_session, Audio, Project};

/// The tray icon's id.
const TRAY: &str = "wavelyne-retro";
/// The tray's two items.
const TRAY_SAVE: &str = "wavelyne-retro-save";
const TRAY_SHOW: &str = "wavelyne-retro-show";

/// ⛔ Retro Record, as `main.rs` attached it.
fn attached() -> Result<&'static Arc<RetroRecord>, String> {
    retro_app::attached().ok_or_else(|| "retro.unavailable".to_owned())
}

/// What the panel and the indicator are told.
#[tauri::command]
pub fn retro_status() -> Result<RetroStatus, String> {
    Ok(attached()?.status())
}

/// ⛔ New settings — kept in range, written down. ⚠ The global hotkey and the
/// tray are NOT switched here: [`retro_triggers`] does that, with the chord and
/// the words it needs.
#[tauri::command]
pub fn retro_set(settings: RetroSettings) -> Result<RetroStatus, String> {
    let retro = attached()?;
    let current = retro.settings();
    retro.set(RetroSettings {
        global_hotkey: current.global_hotkey,
        tray: current.tray,
        ..settings
    })
}

/// ⛔⛔ **Capture on or off** — the press. `offset_minutes` is the local time's
/// offset from UTC, so a saved file is named in the producer's time.
#[tauri::command]
pub fn retro_capture(on: bool, offset_minutes: Option<i32>) -> Result<RetroStatus, String> {
    let retro = attached()?;
    if let Some(offset) = offset_minutes {
        retro.set_offset(offset);
    }
    retro.capture(on)
}

/// ⛔⛔ **The panic wipe**: capture off, everything held zeroed and released.
#[tauri::command]
pub fn retro_wipe() -> Result<RetroStatus, String> {
    Ok(attached()?.wipe())
}

/// The gate: the next three seconds are the room.
#[tauri::command]
pub fn retro_calibrate() -> Result<RetroStatus, String> {
    Ok(attached()?.calibrate())
}

/// The foot-switch learns the next controller pressed.
#[tauri::command]
pub fn retro_learn(on: bool) -> Result<RetroStatus, String> {
    Ok(attached()?.learn(on))
}

/// The waveform of everything held, in `columns` — peaks, never samples.
#[tauri::command]
pub fn retro_wave(columns: u32) -> Result<RetroWave, String> {
    Ok(attached()?.wave(columns))
}

/// ⛔⛔ **A SAVE** — the range asked for, as a clip on a track or as a
/// broadcast-wave file. ⚠ `async`: an hour written to disk never holds the
/// main thread.
#[tauri::command(async)]
pub fn retro_save(
    app: tauri::AppHandle,
    ask: RetroSaveAsk,
    offset_minutes: Option<i32>,
) -> Result<RetroSaveAnswer, String> {
    if let Some(offset) = offset_minutes {
        attached()?.set_offset(offset);
    }
    save(&app, &ask)
}

/// ⛔⛔ **ONE SAVE, WHEREVER IT WAS PRESSED** — the page's key and buttons, the
/// foot-switch, the global hotkey and the tray all come here.
fn save(app: &tauri::AppHandle, ask: &RetroSaveAsk) -> Result<RetroSaveAnswer, String> {
    let retro = attached()?;
    let by = ask.by.clone().unwrap_or_else(|| "panel".to_owned());
    let settings = retro.settings();
    let destination = ask.destination.unwrap_or(settings.destination);
    let refused = |key: &str| {
        retro.note_saved(RetroSaved {
            destination,
            by: by.clone(),
            problem: Some(key.to_owned()),
            ..RetroSaved::default()
        });
        key.to_owned()
    };
    let take = retro.take(ask).map_err(|key| refused(&key))?;
    let folder = match destination {
        RetroDestination::Clip => wavelyne_app::takes_dir(),
        RetroDestination::Wav => retro_app::folder(),
    }
    .ok_or_else(|| refused("retro.noFolder"))?;
    std::fs::create_dir_all(&folder).map_err(|_| refused("retro.notWritten"))?;
    // ⛔ R6-2 (488.2): each file's name claimed as it is chosen (`free_path`), written whole
    // beside it and renamed over the claim — never over a file already there, nor through a
    // link at its temporary. ⛔ R6-9: all or nothing — a refusal leaves no file of this save.
    // ⚠ The `.mid` beside the wave only for a broadcast-wave save: a clip's notes land in the
    // project.
    let (wav, mid) = retro_app::write_files(
        &folder,
        &take,
        settings.format,
        destination == RetroDestination::Wav,
    )
    .map_err(|problem| {
        eprintln!("⛔ Retro Record could not write its take: {problem}");
        refused("retro.notWritten")
    })?;
    let file = wav
        .as_ref()
        .or(mid.as_ref())
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let mut saved = RetroSaved {
        name: take.name.clone(),
        seconds: take.audio_seconds(),
        notes: u32::try_from(take.notes.len()).unwrap_or(u32::MAX),
        destination,
        file,
        at_tick: None,
        by: by.clone(),
        problem: None,
    };
    let seam = match destination {
        RetroDestination::Wav => None,
        RetroDestination::Clip => {
            let audio = app.state::<Audio>();
            let project = app.state::<Project>();
            let playhead =
                audio.controls.position() / wavelyne_audio::transport::SUBTICKS_PER_TICK;
            let landed = with_session(&project, |session| {
                retro_app::land(session, &take, wav.as_deref(), playhead, now_ms())
            });
            let landed = match landed {
                Ok(Ok(landed)) => landed,
                Ok(Err(problem)) | Err(problem) => {
                    // ⚠ A file no clip names is a file nothing will ever delete.
                    if let Some(path) = &wav {
                        let _ = std::fs::remove_file(path);
                    }
                    eprintln!("⛔ Retro Record's take did not land: {problem}");
                    return Err(refused("retro.notLanded"));
                }
            };
            saved.at_tick = Some(landed.at_tick);
            // ⚠ The peaks held straight away, so the clip draws on its first
            // frame — what a dropped file and a take both do.
            if let Some(path) = &wav {
                if let Ok(peaks) = wavelyne_explorer::peaks::scan(path) {
                    if let Ok(mut cache) = audio.peaks.lock() {
                        cache.insert(path, peaks);
                    }
                }
            }
            seam_state(&audio, &project).ok()
        }
    };
    retro.note_saved(saved.clone());
    Ok(RetroSaveAnswer { saved, seam })
}

// ─────────────────────────────────────────────────────────────────────────────
// The triggers from outside the page
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The save a trigger from outside the page runs**: what one press saves,
/// where the settings say. Installed once, at setup.
pub fn install(app: &tauri::AppHandle) {
    let Ok(retro) = attached() else {
        return;
    };
    let handle = app.clone();
    retro.on_trigger(move |trigger: Trigger| {
        let ask = RetroSaveAsk {
            range: "key".to_owned(),
            by: Some(trigger.by().to_owned()),
            ..RetroSaveAsk::default()
        };
        // ⚠ A refusal is already on the status for the panel to say.
        let _ = save(&handle, &ask);
    });
}

/// The page's chord (`Mod+Shift+R`) as the system's accelerator
/// (`CommandOrControl+Shift+R`).
fn accelerator(chord: &str) -> String {
    chord
        .split('+')
        .map(|part| match part {
            "Mod" => "CommandOrControl",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// ⛔⛔ **THE OPT-IN TRIGGERS** — the global hotkey (registered with the system
/// on `chord`, the in-app key's own chord from the one table) and the tray
/// (its two items in the page's words). Each on only while its switch is; both
/// are off by default.
#[tauri::command]
pub fn retro_triggers(
    app: tauri::AppHandle,
    hotkey: bool,
    tray: bool,
    chord: String,
    labels: RetroTrayLabels,
) -> Result<RetroStatus, String> {
    let retro = attached()?;
    let settings = retro.settings();
    if settings.global_hotkey != hotkey || settings.tray != tray {
        retro.set(RetroSettings {
            global_hotkey: hotkey,
            tray,
            ..settings
        })?;
    }
    let mut problem = None;
    let registered = match set_hotkey(&app, hotkey, &chord) {
        Ok(registered) => registered,
        Err(reason) => {
            problem = Some(reason);
            false
        }
    };
    if let Err(reason) = set_tray(&app, tray, &labels) {
        problem = Some(reason);
    }
    retro.note_triggers(registered, problem);
    Ok(retro.status())
}

/// The global hotkey on `chord`, or none. ⚠ The plugin is added to the
/// application the first time one is asked for, and never before.
fn set_hotkey(app: &tauri::AppHandle, on: bool, chord: &str) -> Result<bool, String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
    let added = app.try_state::<HotkeyAdded>().is_some();
    if !on && !added {
        return Ok(false);
    }
    if !added {
        app.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|_app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        if let Some(retro) = retro_app::attached() {
                            retro.trigger(Trigger::Hotkey);
                        }
                    }
                })
                .build(),
        )
        .map_err(|_| "retro.hotkeyUnavailable".to_owned())?;
        app.manage(HotkeyAdded);
    }
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    if !on {
        return Ok(false);
    }
    let shortcut: Shortcut = accelerator(chord)
        .parse()
        .map_err(|_| "retro.hotkeyUnreadable".to_owned())?;
    shortcuts
        .register(shortcut)
        .map_err(|_| "retro.hotkeyTaken".to_owned())?;
    Ok(shortcuts.is_registered(shortcut))
}

/// ⚠ Managed once the global-shortcut plugin has been added.
struct HotkeyAdded;

/// The tray icon, or none.
fn set_tray(app: &tauri::AppHandle, on: bool, labels: &RetroTrayLabels) -> Result<(), String> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::TrayIconBuilder;
    let _ = app.remove_tray_by_id(TRAY);
    if !on {
        return Ok(());
    }
    let unavailable = |_: tauri::Error| "retro.trayUnavailable".to_owned();
    let save =
        MenuItem::with_id(app, TRAY_SAVE, &labels.save, true, None::<&str>).map_err(unavailable)?;
    let show =
        MenuItem::with_id(app, TRAY_SHOW, &labels.show, true, None::<&str>).map_err(unavailable)?;
    let menu = Menu::with_items(app, &[&save, &show]).map_err(unavailable)?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip(&labels.tooltip)
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            TRAY_SAVE => {
                if let Some(retro) = retro_app::attached() {
                    retro.trigger(Trigger::Tray);
                }
            }
            TRAY_SHOW => crate::focus_existing(app),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app).map(|_| ()).map_err(unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_chord_is_the_systems_accelerator() {
        assert_eq!(accelerator("Mod+Shift+R"), "CommandOrControl+Shift+R");
        assert_eq!(accelerator("Alt+F9"), "Alt+F9");
        let parsed: Result<tauri_plugin_global_shortcut::Shortcut, _> =
            accelerator("Mod+Shift+R").parse();
        assert!(parsed.is_ok(), "the system reads the in-app key's chord");
    }
}
