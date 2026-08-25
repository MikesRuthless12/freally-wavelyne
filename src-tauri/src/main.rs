//! # Freally Ronin
//!
//! The application binary, and the Tauri seam itself: the `#[tauri::command]`
//! wrappers and the window. What the commands *answer* lives in `ronin-app`,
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
//! keeps the rule in `ronin-app`'s doc comment true — the front end talks to
//! this seam and to nothing else.

// ⛔ Windows: without this, a release build opens a console window behind the
// app. `debug_assertions` keeps the console in dev builds, where `println!` from
// a Tauri command is how you find out what the front end asked for.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ronin_app::crash::{self, CrashKind, CrashReport};
use ronin_app::store;
use ronin_app::window::{DisplayBounds, WindowGeometry};
use ronin_app::BuildInfo;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// The label of the one window Ronin opens. ⚠ It matches `tauri.conf.json`'s
/// default; a second window arrives with FR-008 in a later phase.
const MAIN_WINDOW: &str = "main";

/// Returns what build the front end is running inside.
#[tauri::command]
fn build_info() -> BuildInfo {
    BuildInfo::current()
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
/// ⚠ The *shape* of the document is the front end's, not this crate's. Ronin
/// stores it and guarantees the write is atomic; `src/state/preferences.ts`
/// owns what is in it and validates every field on the way back in, because a
/// file on disk that a user can edit is untrusted input like any other.
#[tauri::command]
fn preferences_read() -> Option<String> {
    store::read_document(store::PREFERENCES_FILE)
}

/// Writes this machine's front-end preferences.
///
/// ⛔ **Rust's `window` key is put back before the write.** The front end sends
/// the whole document, carrying the geometry it read at startup — and on close
/// its `pagehide` flush and this process's `CloseRequested` save fire at the
/// same instant. Without the merge, whichever landed second won the file.
#[tauri::command]
fn preferences_write(document: String) -> Result<(), String> {
    let on_disk = store::read_document(store::PREFERENCES_FILE);
    let merged = ronin_app::window::merge_preferences(&document, on_disk.as_deref())
        .ok_or_else(|| "the preferences document was not a JSON object".to_owned())?;
    store::write_document(store::PREFERENCES_FILE, &merged).map_err(|error| error.to_string())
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

/// Opens the crash folder in the platform's file manager.
///
/// ⛔ **Ronin makes no network request here and never does.** This spawns the
/// operating system's own file manager, which is the same mechanism every
/// application uses and is what keeps the "nothing phones home" claim true.
#[tauri::command]
fn crash_open_folder() -> Result<(), String> {
    let dir = store::crash_dir().ok_or("this machine has no data directory")?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    open_path(&dir.to_string_lossy())
}

/// Hands a URL to the user's browser.
///
/// ⛔ **Ronin never makes the request.** F-28's "open a pre-filled GitHub
/// issue" hands the text to the browser through a URL; the browser is what
/// talks to GitHub. That is exactly what keeps the
/// no-HTTP-client-outside-`ronin-link` gate honest and the charter's third rule
/// true.
#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    // ⛔ Only ever `https:`. A `file:` or a shell-interpretable string
    // reaching the platform opener is arbitrary local execution, and the URL
    // comes from the front end.
    if !url.starts_with("https://") {
        return Err("only https URLs may be opened".to_owned());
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

/// Every display's usable rectangle, as `ronin-app` wants them.
///
/// ⚠ An error from the windowing system comes back as an empty list, and
/// `WindowGeometry::is_usable_on` treats that as "do not restore". Opening
/// centred because we could not ask is the safe failure; opening onto a
/// remembered coordinate we could not check is the unsafe one.
fn displays(window: &WebviewWindow) -> Vec<DisplayBounds> {
    window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let position = monitor.position();
            let size = monitor.size();
            DisplayBounds {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect()
}

/// What the window is doing right now, ready to be stored.
fn current_geometry(window: &WebviewWindow) -> Option<WindowGeometry> {
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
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
/// ⛔ The check is the point — see `ronin_app::window`. A geometry saved on a
/// monitor that has since been unplugged restores the application into nothing:
/// running, responding, and with no titlebar on screen to drag it back by,
/// because Ronin draws its own.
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
    ronin_app::window::geometry_in(&store::read_document(store::PREFERENCES_FILE)?)
}

/// Saves the window's geometry into the preferences document.
///
/// ⚠ The merge rule itself lives in `ronin_app::window`, where it has tests.
/// It is the invariant of a file two processes share — not of this seam — and
/// here it could not be unit-tested without a window.
fn save_geometry(window: &WebviewWindow) {
    let Some(geometry) = current_geometry(window) else {
        return;
    };
    let existing = store::read_document(store::PREFERENCES_FILE);
    // ⚠ What to store is `window`'s rule, not this seam's — quitting maximised
    // must not throw away the rectangle to un-maximise into.
    let stored = existing.as_deref().and_then(ronin_app::window::geometry_in);
    let geometry = ronin_app::window::to_store(geometry, stored);
    let Some(text) = ronin_app::window::merge_geometry(existing.as_deref(), geometry) else {
        return;
    };
    // ⚠ A failed write is not worth taking the application down for on the way
    // out — the cost is a window that opens in the wrong place next time. It is
    // deliberately not silent in the other direction: the front end's own writes
    // go through `preferences_write`, which reports.
    let _ = store::write_document(store::PREFERENCES_FILE, &text);
}

fn main() {
    install_panic_hook();

    // ⚠ `expect` rather than a graceful path: if the webview cannot be created
    // there is no window to show an error in, and a process with no UI and no
    // exit is worse than a crash somebody can report.
    #[allow(clippy::expect_used)]
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            build_info,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            window_start_drag,
            preferences_read,
            preferences_write,
            crash_list,
            crash_write_page,
            crash_open_folder,
            open_external,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                // ⛔ The minimum is set here rather than in `tauri.conf.json`
                // so it comes from `ronin_app::window`, which is also what the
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
                    ronin_app::window::MIN_WIDTH,
                    ronin_app::window::MIN_HEIGHT,
                )));
                restore_geometry(&window, stored_geometry());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // ⛔ Saved on the way out, not on every move. A DAW window is
            // dragged continuously during a resize and writing the file on each
            // frame is hundreds of writes a second on the same four numbers.
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                if let Some(webview) = window.get_webview_window(MAIN_WINDOW) {
                    save_geometry(&webview);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Freally Ronin could not start its window");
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
