//! The window's geometry, and the one rule about restoring it.
//!
//! ⛔ **A stored geometry is a claim about a display that may no longer be
//! connected.** Restore a window onto the coordinates of a monitor that has
//! been unplugged and the application is running, responding and completely
//! invisible — with no titlebar to drag it back by, because Wavelyne draws its own
//! and that is off-screen too. The only recovery is deleting a settings file
//! the user does not know exists.
//!
//! So the restore is guarded rather than trusted: [`WindowGeometry::is_usable_on`]
//! asks whether enough of the window — and specifically enough of its
//! **titlebar** — would land on a display that is actually there.
//!
//! ⚠ Everything here is pure. It takes display rectangles rather than asking
//! the operating system for them, because the interesting cases (an unplugged
//! second monitor, a display that moved to the other side of the primary, a
//! window half off the bottom edge) cannot be produced on a CI runner with one
//! virtual display. `src-tauri` supplies the real rectangles.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The narrowest window Wavelyne lays out for — `product-vision.md` § Layout system.
pub const MIN_WIDTH: u32 = 1280;
/// The shortest window Wavelyne lays out for.
pub const MIN_HEIGHT: u32 = 720;
/// The width a first run opens at.
pub const DEFAULT_WIDTH: u32 = 1440;
/// The height a first run opens at.
pub const DEFAULT_HEIGHT: u32 = 900;

/// How much of the window has to be on a real display for the restore to be
/// allowed, horizontally.
///
/// ⚠ Deliberately small. This is not "is the window nicely placed" — it is "can
/// the user see it and grab it", and a user who left the window mostly off the
/// right-hand edge meant to.
const VISIBLE_WIDTH: i64 = 240;

/// How deep the strip of window that has to be visible is.
///
/// ⛔ Measured from the **top** of the window, because that is where the drag
/// region is. A window whose bottom half is visible and whose titlebar is above
/// the top of the screen cannot be moved with a mouse at all.
const VISIBLE_HEIGHT: i64 = 64;

/// How much of that strip has to be **on screen** for the window to be usable.
///
/// ⛔ **Enough of it, not all of it** — and the difference is not academic.
/// Windows gives a maximised window an invisible resize frame that hangs about
/// 11 px off every edge, so a maximised window's stored `y` is `-11` and its
/// height is larger than the screen. Demanding the whole 64 px strip therefore
/// rejected **every maximised window ever stored**: Wavelyne quit maximised and
/// reopened centred at 1440×900, every time, with no error and nothing to fail.
/// Found by building the release binary and running it.
///
/// ⚠ 24 px is WCAG 2.1's minimum target size, which is the right question here:
/// this asks whether a person can actually grab the drag region and move the
/// window. The horizontal half of the guard has always asked "does enough
/// show?"; this makes the vertical half ask the same thing.
const GRABBABLE_HEIGHT: i64 = 24;

/// Where the window was and how big it was, in physical pixels.
///
/// ⚠ Physical, not logical: the numbers come from and go back to the operating
/// system, and round-tripping them through a scale factor that may have changed
/// between sessions is how a window creeps larger every launch on a 150 %
/// display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct WindowGeometry {
    /// Left edge, in the virtual desktop's coordinates. May be negative — a
    /// display to the left of the primary one has negative x.
    pub x: i32,
    /// Top edge, in the virtual desktop's coordinates.
    pub y: i32,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// Whether the window was maximised. ⚠ Stored **beside** the restored
    /// position rather than instead of it, so un-maximising lands where it did
    /// last time instead of in the middle of the screen.
    pub maximized: bool,
}

/// A display's usable rectangle, in the same coordinates as [`WindowGeometry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayBounds {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

/// The overlap of two one-dimensional spans, never negative.
fn overlap(a_start: i64, a_len: i64, b_start: i64, b_len: i64) -> i64 {
    let start = a_start.max(b_start);
    let end = (a_start + a_len).min(b_start + b_len);
    (end - start).max(0)
}

impl WindowGeometry {
    /// The geometry a first run opens at, centred on `display`.
    #[must_use]
    pub fn centered_on(display: DisplayBounds) -> Self {
        let width = DEFAULT_WIDTH.min(display.width);
        let height = DEFAULT_HEIGHT.min(display.height);
        let inset = |available: u32, taken: u32| -> i32 {
            i32::try_from((i64::from(available) - i64::from(taken)) / 2).unwrap_or(0)
        };
        Self {
            x: display.x.saturating_add(inset(display.width, width)),
            y: display.y.saturating_add(inset(display.height, height)),
            width,
            height,
            maximized: false,
        }
    }

    /// ⛔⛔ **WHAT A FIRST RUN OPENS AT: THE CENTRED RECT, MAXIMISED.**
    ///
    /// ▶ **Owner, 2026-09-10:** *"for the first load, the app needs to start
    /// maximized, not half or 1/4 the size of full-sized"* — and the measurement
    /// that followed was worse than the report. On a 1707×1019 desktop the
    /// shipped application opened its webview at **975×609**, a third of the
    /// screen.
    ///
    /// ⛔ **The size was never 1440 CSS pixels.** [`DEFAULT_WIDTH`] is applied
    /// through `PhysicalSize`, so at 150 % scaling 1440 *physical* is 960
    /// *logical* — and [`MIN_WIDTH`]'s 1280 is 853, which is the number this
    /// project already knows as "the laptop that could not open a room". ⚠ A
    /// window below the design width collapses the explorer on its own, so the
    /// producer did not merely get a small window: they got one with the File
    /// Explorer missing, which is where three of the four reports were made.
    ///
    /// ⛔ **The centred rectangle is KEPT, not replaced.** It is where the
    /// window un-maximises to, and a first run that opened maximised over a
    /// zeroed rect would restore to nothing the first time the button was
    /// pressed. Only the flag differs from [`Self::centered_on`].
    ///
    /// ⚠ **Used for the off-screen fallback too**, deliberately. That path is
    /// reached precisely when a stored position could not be honoured, and a
    /// maximised window is the one geometry guaranteed to be somewhere the
    /// producer can see — which is the whole point of the fallback.
    #[must_use]
    pub fn first_run_on(display: DisplayBounds) -> Self {
        Self {
            maximized: true,
            ..Self::centered_on(display)
        }
    }

    /// Is this geometry big enough, and would enough of it land somewhere a
    /// person can see?
    ///
    /// ⛔ Both halves matter and the second one is the one that bites. A stored
    /// 1920×1080 at `x = 1920` is a perfectly valid size on a machine that no
    /// longer has a second monitor, and restoring it opens the window into
    /// nothing.
    #[must_use]
    pub fn is_usable_on(&self, displays: &[DisplayBounds]) -> bool {
        if self.width < MIN_WIDTH || self.height < MIN_HEIGHT {
            return false;
        }
        self.is_reachable_on(displays)
    }

    /// ⛔ **Would enough of it — its titlebar strip above all — land on a display
    /// that is there?** The half of [`Self::is_usable_on`] that is not about the
    /// application window's own minimum size, so a panel's smaller window is
    /// checked by the same rule (TASK-398B).
    #[must_use]
    pub fn is_reachable_on(&self, displays: &[DisplayBounds]) -> bool {
        // ⚠ An empty display list means "we could not ask". Refusing the
        // restore is the safe answer: the worst case is a window that opens
        // centred, which is annoying; the other worst case is invisible.
        displays.iter().any(|display| {
            let horizontal = overlap(
                i64::from(self.x),
                i64::from(self.width),
                i64::from(display.x),
                i64::from(display.width),
            );
            // ⛔ The window's TOP STRIP, not the whole window — that is where
            // the drag region is.
            let strip = VISIBLE_HEIGHT.min(i64::from(self.height));
            let vertical = overlap(
                i64::from(self.y),
                strip,
                i64::from(display.y),
                i64::from(display.height),
            );
            horizontal >= VISIBLE_WIDTH.min(i64::from(self.width))
                && vertical >= GRABBABLE_HEIGHT.min(strip)
        })
    }

    /// The geometry to actually open at: this one if it is usable, otherwise a
    /// centred default on the first display given.
    ///
    /// ⚠ Returns the default when there are no displays at all rather than
    /// propagating an error — there is nothing useful a caller could do with
    /// that failure except open a window anyway.
    #[must_use]
    pub fn restore_or_default(stored: Option<Self>, displays: &[DisplayBounds]) -> Self {
        let fallback = displays.first().copied().unwrap_or(DisplayBounds {
            x: 0,
            y: 0,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        });
        match stored {
            Some(geometry) if geometry.is_usable_on(displays) => geometry,
            // ⛔ **Maximised, because there is nothing to restore.** See
            // [`Self::first_run_on`] — the centred rect is still what the window
            // un-maximises to, so nothing is lost by opening over it.
            _ => Self::first_run_on(fallback),
        }
    }
}

/// What to store, given what the window is doing and what was stored before.
///
/// ⛔ **A maximised window's rectangle is not where it un-maximises to.**
/// `outer_position`/`outer_size` report the *maximised* rect, so storing them
/// makes `maximized: true` and the geometry describe the same thing — and
/// un-maximising then restores to the size it already is, a visual no-op. The
/// rect the user actually arranged is lost permanently after one maximised
/// quit, which is precisely what [`WindowGeometry::maximized`] promises will
/// not happen.
///
/// ⚠ So when the window is maximised, the previously stored rectangle is kept
/// and only the flag is updated. A first run that is maximised before it is
/// ever moved has nothing better to keep, and stores what it has.
#[must_use]
pub fn to_store(current: WindowGeometry, stored: Option<WindowGeometry>) -> WindowGeometry {
    if !current.maximized {
        return current;
    }
    match stored {
        Some(previous) => WindowGeometry {
            maximized: true,
            ..previous
        },
        None => current,
    }
}

/// ⛔ **What to write on close — [`to_store`]'s rule, and nothing while
/// minimised** — CRAPP18.
///
/// ▶ Windows parks a minimised window at `(-32000, -32000)` with a sliver of a
/// size, and that rectangle was saved as the geometry. The next launch found it
/// on no display, fell back to the first-run default, and the window the
/// producer had arranged was gone. ⚠ Minimised says nothing about where the
/// window should open, so what was stored is kept — and with nothing stored,
/// nothing is written.
#[must_use]
pub fn geometry_to_save(
    current: WindowGeometry,
    stored: Option<WindowGeometry>,
    minimized: bool,
) -> Option<WindowGeometry> {
    if minimized {
        return stored;
    }
    Some(to_store(current, stored))
}

/// The keys in `preferences.json` that **Rust** owns.
///
/// ⛔ One owner per key is the whole rule. `window` is the geometry, saved on
/// close; `splashSeen` records that the splash played all the way through, and
/// is written from `hand_over` because the splash lives in its own window with
/// its own document and must not become a third writer of this file.
///
/// ⚠ A key here is **preserved through every front-end write**. Without that,
/// the first `update()` after a first run sends a document assembled from state
/// read *before* Rust wrote the flag — and quietly sets it back to absent, so the
/// splash becomes mandatory again for ever.
///
/// ⛔ `panelWindows` (TASK-398B) is where each panel's own window was left —
/// written when it hides and on the way out, the same way and for the same
/// reason as `window`.
const RUST_OWNED: &[&str] = &["window", "splashSeen", PANEL_WINDOWS_KEY];

/// The front end's document, with **Rust's own keys** put back.
///
/// ⛔ **The mirror of [`merge_geometry`], and the other half of one rule.**
/// Two processes write this file and each owns part of it. Rust's write already
/// preserved the front end's keys; without this, the front end's write — which
/// carries the `window` value it read at startup — clobbered any geometry saved
/// since. On close both fire at once (`pagehide` and `CloseRequested`), so
/// whichever landed second won the whole file: either the window position was
/// lost, or the last 250 ms of theme, layout and even a fresh acceptance were.
///
/// With both halves in place the order stops mattering, which is the only kind
/// of fix worth having for a race.
///
/// ⚠ An incoming document that is not a JSON object is refused rather than
/// replaced: it came from our own front end, so it is a bug rather than a file
/// a user damaged, and overwriting the good copy on disk with it is worse than
/// dropping the write.
#[must_use]
pub fn merge_preferences(incoming: &str, on_disk: Option<&str>) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(incoming).ok()?;
    if !value.is_object() {
        return None;
    }
    let stored: Option<serde_json::Value> =
        on_disk.and_then(|text| serde_json::from_str(text).ok());

    for key in RUST_OWNED {
        // ⚠ Only when there IS one on disk. With nothing stored yet the front
        // end may still be carrying a value it read this session, and dropping
        // it would forget the geometry on the first write after a first run.
        let Some(kept) = stored
            .as_ref()
            .and_then(|document| document.get(key))
            .cloned()
        else {
            continue;
        };
        value.as_object_mut()?.insert((*key).to_owned(), kept);
    }
    keep_export_folder(&mut value, stored.as_ref());
    serde_json::to_string_pretty(&value).ok()
}

/// ⛔⛔ **WHERE EXPORTS GO IS RUST'S, ONE PART DEEP** (Gemini's review, S-8).
///
/// ▶ `export.folder` was any page's to write, so a script could send every
/// export to a folder nobody chose, or to a network share whose asking hands
/// over the producer's NetNTLMv2 hash. The native picker writes it
/// (`prefs::set_export_folder`); a page may only clear it to *ask each time*
/// (an empty string, or `null` to take it away), which Restore Defaults does.
/// Any other value a page sends is replaced by the one on disk, or taken away
/// when none is there.
fn keep_export_folder(value: &mut serde_json::Value, stored: Option<&serde_json::Value>) {
    let Some(export) = value
        .get_mut("export")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };
    let cleared = export
        .get("folder")
        .is_none_or(|folder| folder.as_str() == Some(""));
    if cleared {
        return;
    }
    match stored
        .and_then(|document| document.get("export"))
        .and_then(|held| held.get("folder"))
    {
        Some(kept) => {
            export.insert("folder".to_owned(), kept.clone());
        }
        None => {
            export.remove("folder");
        }
    }
}

/// The preferences document's `window` key, if it holds one.
///
/// ⚠ Every failure is the same answer — no file, unreadable JSON, a document
/// that is not an object, a `window` key of the wrong shape. All of them mean
/// "this machine has no remembered geometry", and the window opens centred.
pub fn geometry_in(document: &str) -> Option<WindowGeometry> {
    let value: serde_json::Value = serde_json::from_str(document).ok()?;
    serde_json::from_value(value.get("window")?.clone()).ok()
}

/// Puts `geometry` into the document under `window`, leaving every other key
/// alone, and hands back the text to write.
///
/// ⛔ **Read-modify-write, never a blind overwrite.** The front end owns every
/// other key in this file and writes it on its own schedule; replacing the whole
/// document from the Rust side would drop the theme, the language and the layout
/// every time somebody moved the window.
///
/// ⚠ A document that is not a JSON object — truncated, hand-edited, `null` — is
/// replaced rather than refused. The alternative is a window that can never
/// remember its position again, on a file the user cannot see to repair.
pub fn merge_geometry(document: Option<&str>, geometry: WindowGeometry) -> Option<String> {
    crate::prefs::merge_key(document, "window", serde_json::to_value(geometry).ok()?)
}

/// Which window a **second** launch of Wavelyne should bring to the front.
///
/// ⛔ **A second launch must never die silently** — TASK-036A. A double-click
/// that appears to do nothing is a bug report, and the user's very next move is
/// to double-click again. So the process that already exists has to visibly
/// answer for the one that refused to start.
///
/// ⛔ **The rule is "focus what is already visible", never "show something".**
/// The main window starts hidden and stays hidden until the splash hands over,
/// so a second launch during the splash that called `show()` on `main` would
/// put a half-drawn application on screen underneath the title card and race
/// the hand-over for which window ends up focused.
///
/// ⚠ Pure, and here rather than in `src-tauri`, for the reason the rest of this
/// module is: the interesting cases are "the splash is up and `main` is hidden"
/// and "neither is visible yet", and neither can be produced on a CI runner.
/// `src-tauri` supplies the real visibility and maps the answer back to a
/// window label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget {
    /// The splash is up: it is the only visible window, and it is the one to raise.
    Splash,
    /// The hand-over has happened: raise the application itself.
    Main,
    /// ⛔ **Neither window is visible — raise nothing.** The first process is
    /// still starting up, and the correct answer is to leave it alone rather
    /// than to force a window into existence early.
    Neither,
}

/// Picks the window a second launch should raise. See [`FocusTarget`].
#[must_use]
pub fn focus_target(splash_visible: bool, main_visible: bool) -> FocusTarget {
    if splash_visible {
        FocusTarget::Splash
    } else if main_visible {
        FocusTarget::Main
    } else {
        FocusTarget::Neither
    }
}

/// ⛔ **The six regions that may be detached into a window of their own** —
/// TASK-063A, FR-008.
///
/// ⛔ **A LIST, not "any string the page sends".** A window label is a Tauri
/// identity and its URL is what the front end routes on; accepting an arbitrary
/// one would let a page open a window at a URL nobody wrote. This is the same
/// rule `no_command_opens_a_path_from_the_page` enforces for the filesystem,
/// applied to windows.
///
/// ⛔⛔ **THE ARRANGEMENT IS DETACHABLE AND STILL NOT HIDEABLE, AND THOSE ARE
/// TWO DIFFERENT THINGS.**
///
/// ▶ Owner instruction, 2026-09-02: *"i want the arrangment view to be able to
/// pop out ... by pop out, i mean detach from the app"*.
///
/// ⚠ **It was absent from this list because it has no panel button**, and the
/// reason it has no panel button is that hiding it would leave a DAW with
/// nowhere to put a clip. That reasoning is still right — and it says nothing
/// about *detaching*, which moves the arrangement to another display rather than
/// taking it away. A producer with two screens wants the timeline on the big one.
///
/// ⛔ **So `PANEL_IDS` (what the titlebar can hide) and this list (what can be
/// moved to its own window) are deliberately different lengths**, and the front
/// end's `DETACHABLE_IDS` is this list. ⚠ **In the same order**, because
/// `broadcast_panels` builds the detached-region bitmask by position in it — a
/// list that disagreed would light the wrong region's bit in every window.
/// ⛔⛔ **`generators` LEFT THIS LIST WITH THE FEATURE — TASK-099.** Removing it
/// from the front end alone would have shifted every later region's bit by one
/// and lit the wrong one in every window, which is the failure the paragraph
/// above describes. ⚠ The two lists move together or not at all.
/// ⛔⛔ **`prompter` IS APPENDED, NEVER INSERTED — TASK-119.** § F-14's third
/// display mode is *"a detached window for a second display"*, and a prompter
/// is a region in exactly the sense this list means: one surface, in a window
/// of its own, on the screen the singer is looking at. ⚠ It goes **last**
/// because `broadcast_panels` packs `1 << index` over this array — putting it
/// anywhere else would shift the arrangement's bit and hide the timeline in
/// every window, which is the failure the `generators` paragraph above records.
/// ⛔⛔ **`patterns` WAS INSERTED, AND BOTH LISTS MOVED IN THE SAME COMMIT —
/// OWNER-B3.** ▶ The paragraphs above say *append, never insert*, and that rule
/// is about changing ONE side: the Pattern Rack sits beside the File Explorer in
/// the titlebar row because that is where a producer looks for it, so it is
/// second in `PANEL_IDS` and therefore second here. ⚠ Every later region's bit
/// shifted by one, on both sides, together — which is what
/// `the mask bit order is the same on both sides` exists to check and what it
/// caught within a minute of the front end moving alone.
/// ⛔⛔ **`finalcheck` IS APPENDED, ON BOTH SIDES AT ONCE** — Phase M6 (TASK-410's
/// answer: *"One Final check window, like the Mixer"*). ⚠ Last, so no earlier
/// region's bit moves.
pub const DETACHABLE: [&str; 8] = [
    "explorer",
    "patterns",
    "editor",
    "mixer",
    "room",
    "arrangement",
    "prompter",
    "finalcheck",
];

/// ⛔ **The window label prefix every detached panel carries.**
///
/// ⚠ It is what tells a `CloseRequested` handler that this window is a panel
/// rather than the application — the difference between hiding it and quitting.
pub const PANEL_PREFIX: &str = "panel-";

/// Whether the page may ask for this region in a window of its own.
#[must_use]
pub fn is_detachable(region: &str) -> bool {
    DETACHABLE.contains(&region)
}

/// The window label for one detached region.
///
/// ⚠ One function, because the label is built when the window is created and
/// parsed when it is closed — and two spellings of it would be a window that can
/// be opened and never put back.
#[must_use]
pub fn panel_label(region: &str) -> String {
    format!("{PANEL_PREFIX}{region}")
}

/// ⛔ **Which region a window label names**, or `None` for the application's.
///
/// ⛔ **The LABEL is what says which panel a window is, not its URL.** A query
/// string was tried first and does not survive `WebviewUrl::App`, which resolves
/// against the bundle as a PATH — so the panel window loaded `about:blank` in
/// the built application while working perfectly under `vite dev`. ⚠ Found by
/// driving the shipped binary at Phase Gate 5; nothing else could have seen it.
///
/// ⚠ **And the label is Tauri's, not the page's**, which makes it the more
/// trustworthy of the two: a window cannot claim to be a region it is not.
#[must_use]
pub fn region_of_label(label: &str) -> Option<&str> {
    let region = label.strip_prefix(PANEL_PREFIX)?;
    is_detachable(region).then_some(region)
}

/// ⛔ **Whether a window label belongs to a detached panel.**
///
/// ⚠ `main` is excluded explicitly rather than by relying on the prefix: a
/// `prevent_close` that could not tell *"the producer closed a panel"* from
/// *"the application is exiting"* would be an application that cannot be quit.
#[must_use]
pub fn is_panel_window(label: &str, main: &str) -> bool {
    label != main && label.starts_with(PANEL_PREFIX)
}

// ── ⛔⛔ TASK-398B: WHERE A PANEL'S OWN WINDOW OPENS, AND WHERE IT REOPENS ──────
//
// ▶ Owner, 2026-11-02: the Mixer, the Explorer, the Editor and the Room start as
// windows of their own, and a popped-out window first opens *"beside the main
// window, cascaded so none stacks on another; once moved, it reopens where it
// was left"* — *"remembered per machine"*.
//
// ⛔ **The old rule's fear is kept.** Detaching used to be a session gesture
// because a window restored onto an unplugged display is running, responding
// and invisible. So a remembered place is used only while a display still holds
// its titlebar ([`WindowGeometry::is_reachable_on`]); otherwise the window opens
// beside the main window again. ⚠ Pure, over rectangles, like everything above:
// `src-tauri` supplies the monitors' work areas and the main window's rectangle.

/// The preferences key Rust keeps each panel window's place under — see
/// [`RUST_OWNED`].
pub const PANEL_WINDOWS_KEY: &str = "panelWindows";

/// ⛔⛔ **THE EDITOR'S WINDOW, FIRST OPENED: 1360 × 928 LOGICAL PIXELS.**
///
/// ▶ Owner, 2026-11-02: it *"FIRST opens tall enough to show the piano roll's
/// toolbar, two octaves of notes, its automation lane and its take lanes all at
/// once"*. ⚠ **Measured, not guessed**: each part's height was read off the real
/// components in Chromium (WebView2's engine) at the window's own scale, and
/// `src/components/layout/editorwindow.test.ts` holds this number to that sum —
/// and to the stylesheet values the measurement rests on, so a change to any of
/// them fails there and asks for the measurement again.
///
/// ⚠ **1360 wide** because from 1350 the automation lane's head fits one row
/// (149 px, not 197). ⛔ THE LAYOUT PASS (TASK-437D, 2026-11-04): the toolbar is
/// ONE row of icons (41 px; it was three rows of keys, 235 px) and the rows are
/// 18 px (were 14), so 1014 became 928 — computed from the stylesheet, and
/// measured again by the release probe. 1360 × 928 fits the owner's 2560 × 1600
/// screen at 150 % (a 1707 × 1019 work area) whole.
pub const EDITOR_WINDOW_WIDTH: u32 = 1360;
/// See [`EDITOR_WINDOW_WIDTH`].
pub const EDITOR_WINDOW_HEIGHT: u32 = 928;

/// The smallest window a remembered place may have and still be reopened.
///
/// ⚠ A sliver is not a window anybody chose: it is a minimised window's parking
/// spot, or a hand-edited file.
const PANEL_MIN_WIDTH: u32 = 240;
/// See [`PANEL_MIN_WIDTH`].
const PANEL_MIN_HEIGHT: u32 = 160;

/// ⛔ **The size a region's own window first opens at, in LOGICAL pixels.**
///
/// ⚠ By region, because one size suited none of them: the editor is the
/// measured one above; the mixer is wide and short (a row of strips); the
/// explorer and the room are a column of keys (`KEY_COLUMN_MIN` plus room to
/// read); the rack is a compact band; the arrangement is a timeline.
#[must_use]
pub fn panel_window_size(region: &str) -> (u32, u32) {
    match region {
        "editor" => (EDITOR_WINDOW_WIDTH, EDITOR_WINDOW_HEIGHT),
        "mixer" => (1100, 520),
        "explorer" => (380, 680),
        "room" => (380, 640),
        "patterns" => (980, 380),
        "arrangement" => (1280, 720),
        // ⚠ The Final check: its destinations over a tab of tables and a chart.
        "finalcheck" => (1000, 780),
        _ => (720, 520),
    }
}

/// ⛔ **The distances the cascade is built from**, in physical pixels at the
/// main window's scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelPlacement {
    /// How far each region's window sits from the one before it, down and
    /// across — a titlebar's height, so every one stays grabbable.
    pub step: i32,
    /// The gap between the main window and a window opened beside it.
    pub gap: i32,
    /// ⚠ How far below the main window's top a window opened OVER it starts —
    /// its titlebar (32 px) and a margin, so the panel buttons that open and
    /// hide these windows are never covered by one.
    pub chrome: i32,
}

/// ⚠ **A display scale as the placement reads it**: what the windowing system
/// said, or 1 for anything that is not a positive number — read once, here, by
/// [`PanelPlacement::at_scale`] and [`panel_first_place`] alike.
fn sane_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

impl PanelPlacement {
    /// The distances at a display scale (1.5 at 150 %).
    #[must_use]
    pub fn at_scale(scale: f64) -> Self {
        let scale = sane_scale(scale);
        let px = |logical: f64| -> i32 {
            // ⚠ Bounded logical sizes at a sane scale: always well inside i32.
            #[allow(clippy::cast_possible_truncation)]
            let physical = (logical * scale).round() as i32;
            physical
        };
        Self {
            step: px(32.0),
            gap: px(12.0),
            chrome: px(40.0),
        }
    }
}

/// A region's place in the cascade: its position in [`DETACHABLE`], so no two
/// regions ever share one.
fn cascade_slot(region: &str) -> i32 {
    let at = DETACHABLE
        .iter()
        .position(|each| *each == region)
        .unwrap_or(0);
    i32::try_from(at).unwrap_or(0)
}

/// The right edge of a rectangle, widened so the sums cannot overflow.
fn right_of(x: i32, width: u32) -> i64 {
    i64::from(x) + i64::from(width)
}

/// Its bottom edge, the same way.
fn bottom_of(y: i32, height: u32) -> i64 {
    i64::from(y) + i64::from(height)
}

/// Whether a rectangle lies wholly inside one of `areas`.
fn fits_in_one(x: i64, y: i64, width: u32, height: u32, areas: &[DisplayBounds]) -> bool {
    areas.iter().any(|area| {
        x >= i64::from(area.x)
            && y >= i64::from(area.y)
            && x + i64::from(width) <= right_of(area.x, area.width)
            && y + i64::from(height) <= bottom_of(area.y, area.height)
    })
}

/// Back into `i32`, clamped — every value here started as one.
fn narrow(value: i64) -> i32 {
    i32::try_from(value.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0)
}

/// ⛔⛔ **WHERE A REGION'S WINDOW FIRST OPENS: BESIDE THE MAIN WINDOW, CASCADED.**
///
/// `main` is the main window's outer rectangle and `work` every display's work
/// area (the screen less its taskbar), in physical pixels; `scale` is the main
/// window's. In order:
///
/// 1. **to the right of the main window**, top-aligned with it, if the whole
///    window fits on a display there (a second screen, or room left over);
/// 2. **to its left**, the same way;
/// 3. ⚠ **over it** — the owner's own case, a maximised main window — at the
///    right of its display and below its titlebar, so the buttons that open and
///    hide these windows stay in reach.
///
/// ⛔ **Cascaded in every case**: each region is offset by its slot in
/// [`DETACHABLE`] times [`PanelPlacement::step`], down and away from the main
/// window, so no two open on top of each other. ⚠ A window bigger than its
/// display is shrunk to it, and one that would hang off an edge is pulled back
/// on — the titlebar stays reachable whatever the screen.
#[must_use]
pub fn panel_first_place(
    region: &str,
    main: WindowGeometry,
    work: &[DisplayBounds],
    scale: f64,
) -> WindowGeometry {
    let PanelPlacement { step, gap, chrome } = PanelPlacement::at_scale(scale);
    let (logical_w, logical_h) = panel_window_size(region);
    let scale = sane_scale(scale);
    let size = |logical: u32| -> u32 {
        // ⚠ A bounded logical size at a sane scale: always well inside u32.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let physical = (f64::from(logical) * scale).round() as u32;
        physical
    };
    let (width, height) = (size(logical_w), size(logical_h));
    let offset = i64::from(cascade_slot(region)) * i64::from(step);
    let place = |x: i64, y: i64, width: u32, height: u32| WindowGeometry {
        x: narrow(x),
        y: narrow(y),
        width,
        height,
        maximized: false,
    };

    // 1. To the right, then 2. to the left — whole, on a display.
    let top = i64::from(main.y) + offset;
    let right = right_of(main.x, main.width) + i64::from(gap) + offset;
    if fits_in_one(right, top, width, height, work) {
        return place(right, top, width, height);
    }
    let left = i64::from(main.x) - i64::from(gap) - i64::from(width) - offset;
    if fits_in_one(left, top, width, height, work) {
        return place(left, top, width, height);
    }

    // 3. Over it: on the display that holds the main window's centre.
    let centre_x = i64::from(main.x) + i64::from(main.width) / 2;
    let centre_y = i64::from(main.y) + i64::from(main.height) / 2;
    let fallback = DisplayBounds {
        x: main.x,
        y: main.y,
        width: main.width,
        height: main.height,
    };
    let host = work
        .iter()
        .copied()
        .find(|area| {
            centre_x >= i64::from(area.x)
                && centre_x < right_of(area.x, area.width)
                && centre_y >= i64::from(area.y)
                && centre_y < bottom_of(area.y, area.height)
        })
        .or_else(|| work.first().copied())
        .unwrap_or(fallback);
    let width = width.min(host.width);
    let height = height.min(host.height);
    let host_right = right_of(host.x, host.width);
    let host_bottom = bottom_of(host.y, host.height);
    let x =
        right_of(main.x, main.width).min(host_right) - i64::from(width) - i64::from(gap) - offset;
    let y = i64::from(main.y).max(i64::from(host.y)) + i64::from(chrome) + offset;
    // ⚠ Pulled back on: never off the left or the top, then never off the
    // right or the bottom — the top-left wins, where the titlebar is.
    let x = x.min(host_right - i64::from(width)).max(i64::from(host.x));
    let y = y
        .min(host_bottom - i64::from(height))
        .max(i64::from(host.y));
    place(x, y, width, height)
}

/// ⛔⛔ **WHERE A REGION'S WINDOW OPENS THIS TIME: WHERE IT WAS LEFT, IF A
/// DISPLAY STILL HOLDS IT** — else [`panel_first_place`].
///
/// ⚠ A remembered place is checked as the application window's is
/// ([`WindowGeometry::is_reachable_on`]): a window left on a screen that has
/// since been unplugged opens beside the main window rather than into nothing.
#[must_use]
pub fn panel_place(
    region: &str,
    stored: Option<WindowGeometry>,
    main: WindowGeometry,
    work: &[DisplayBounds],
    scale: f64,
) -> WindowGeometry {
    match stored {
        Some(left)
            if left.width >= PANEL_MIN_WIDTH
                && left.height >= PANEL_MIN_HEIGHT
                && left.is_reachable_on(work) =>
        {
            left
        }
        _ => panel_first_place(region, main, work, scale),
    }
}

/// ⛔ **The size to put back on a panel's window that moved off its place** —
/// TASK-430A. `placed` is what [`panel_place`] said and the seam set; `width`
/// and `height` are the window's inner size a moment after it showed. Some
/// size when it drifted, `None` when it is where it was put or maximised (a
/// maximised window's size is the display's, not drift).
#[must_use]
pub fn drifted(
    placed: WindowGeometry,
    width: u32,
    height: u32,
    maximized_now: bool,
) -> Option<(u32, u32)> {
    if placed.maximized || maximized_now {
        return None;
    }
    (width != placed.width || height != placed.height).then_some((placed.width, placed.height))
}

/// Where `region`'s window was left, if the document remembers it.
///
/// ⚠ Every failure is the same answer — no memory, and the window opens beside
/// the main window.
#[must_use]
pub fn panel_geometry_in(document: &str, region: &str) -> Option<WindowGeometry> {
    let value: serde_json::Value = serde_json::from_str(document).ok()?;
    serde_json::from_value(value.get(PANEL_WINDOWS_KEY)?.get(region)?.clone()).ok()
}

/// Puts where `region`'s window is into the document, leaving every other
/// region's place and every other key alone — the read-modify-write rule of
/// [`merge_geometry`].
pub fn merge_panel_geometry(
    document: Option<&str>,
    region: &str,
    geometry: WindowGeometry,
) -> Option<String> {
    let mut held = document
        .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        .and_then(|value| value.get(PANEL_WINDOWS_KEY).cloned())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    held.as_object_mut()?
        .insert(region.to_owned(), serde_json::to_value(geometry).ok()?);
    crate::prefs::merge_key(document, PANEL_WINDOWS_KEY, held)
}

// ── ⛔⛔ TASK-408A: THE WINDOWS OPEN AT QUIT, REOPENED AT LAUNCH ─────────────────
//
// ▶ Owner, 2026-11-04, asked *"Should open windows reopen at launch?"*: **reopened
// as left** — each panel window that was open when Wavelyne quit comes back
// where it was; one that was hidden stays hidden.
//
// ⛔ **The page says WHICH, Rust says WHEN.** The page keeps the record
// (`Preferences.openWindows`, `src/state/reopen.ts`): only it knows where each
// panel lives and what the walkthrough has borrowed. Rust holds the request
// until the main window is up, so nothing opens under the splash — the page
// boots in the hidden main window long before the hand-over. ⚠ Each window then
// opens through `panel_detach`, so it opens where it was left, and one left on
// a screen that is gone opens beside the main window ([`panel_place`]).

/// ⛔ **The panel windows asked to reopen, held until the main window is up.**
///
/// ⚠ Pure, so the two orders it exists for — asked under the splash, and asked
/// after the hand-over (a launch with the splash switched off) — are tested
/// without a window; `src-tauri` keeps one of these behind a lock.
#[derive(Debug, Default)]
pub struct Reopening {
    /// Whether the main window has been shown this launch.
    handed_over: bool,
    /// What waits for it, each region once.
    waiting: Vec<&'static str>,
}

impl Reopening {
    /// A launch's start: the main window not yet shown, nothing asked.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            handed_over: false,
            waiting: Vec::new(),
        }
    }

    /// ⛔ **The page asks for `regions` to reopen**: every one at once if the
    /// main window is up; otherwise none now, each held for [`Self::hand_over`].
    #[must_use]
    pub fn ask(&mut self, regions: &[String]) -> Vec<&'static str> {
        let asked = reopenable(regions);
        if self.handed_over {
            return asked;
        }
        for region in asked {
            if !self.waiting.contains(&region) {
                self.waiting.push(region);
            }
        }
        Vec::new()
    }

    /// ⛔ **The main window is up**: what was held opens now, once, in
    /// [`DETACHABLE`]'s order.
    #[must_use]
    pub fn hand_over(&mut self) -> Vec<&'static str> {
        self.handed_over = true;
        let mut now = std::mem::take(&mut self.waiting);
        now.sort_by_key(|region| cascade_slot(region));
        now
    }
}

/// ⛔ **The regions of a reopen request that are regions** — each once, in
/// [`DETACHABLE`]'s order. ⚠ A name the page invented is dropped, as
/// `panel_detach` refuses it: the same allowlist, so neither door is wider.
#[must_use]
pub fn reopenable(regions: &[String]) -> Vec<&'static str> {
    DETACHABLE
        .iter()
        .copied()
        .filter(|region| regions.iter().any(|asked| asked == region))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: DisplayBounds = DisplayBounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    /// A second monitor to the right of the primary one.
    const SECOND: DisplayBounds = DisplayBounds {
        x: 1920,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn geometry(x: i32, y: i32) -> WindowGeometry {
        WindowGeometry {
            x,
            y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: false,
        }
    }

    #[test]
    fn a_window_on_the_primary_display_is_usable() {
        assert!(geometry(100, 100).is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn a_window_on_a_display_that_was_unplugged_is_not() {
        // ⛔ The whole reason this module exists. Saved on the second monitor,
        // reopened with only the primary connected.
        let stored = geometry(2000, 200);
        assert!(stored.is_usable_on(&[PRIMARY, SECOND]));
        assert!(!stored.is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn a_window_whose_titlebar_is_above_the_screen_is_not_usable() {
        // The body is visible; the drag region is not. There is no way to move
        // this window with a mouse.
        assert!(!geometry(100, -200).is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn a_maximised_windows_frame_overhang_does_not_make_it_unusable() {
        // ⛔ FOUND BY RUNNING THE REAL APPLICATION. Windows gives a maximised
        // window an invisible resize frame that hangs ~11 px off **every** edge,
        // so `outer_position` reports `y = -11` and the stored rectangle is
        // slightly bigger than the screen. Requiring the *whole* top strip to be
        // on screen therefore rejected every maximised window that had ever been
        // stored: Wavelyne quit maximised and reopened centred at 1440×900, every
        // time, and nothing failed. The horizontal half of this guard already
        // asked "does enough show?"; the vertical half asked "does all of it?".
        let maximised = WindowGeometry {
            x: -11,
            y: -11,
            width: 2582,
            height: 1550,
            maximized: true,
        };
        let display = DisplayBounds {
            x: 0,
            y: 0,
            width: 2560,
            height: 1600,
        };
        assert!(maximised.is_usable_on(&[display]));
    }

    #[test]
    fn a_titlebar_too_thin_to_grab_is_still_not_usable() {
        // ⚠ The other side of the same rule. 11 px of overhang is a window
        // manager's frame; 56 px of overhang leaves 8 px of drag region, which
        // is not something a person can hit.
        assert!(!geometry(100, -56).is_usable_on(&[PRIMARY]));
        assert!(geometry(100, -40).is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn a_window_hanging_off_the_right_edge_is_still_usable_if_enough_shows() {
        // A user who parked the window mostly off-screen meant to, and that is
        // not this guard's business.
        assert!(geometry(1920 - 300, 100).is_usable_on(&[PRIMARY]));
        assert!(!geometry(1920 - 100, 100).is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn a_window_smaller_than_the_minimum_is_never_restored() {
        let tiny = WindowGeometry {
            width: MIN_WIDTH - 1,
            ..geometry(0, 0)
        };
        assert!(!tiny.is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn no_displays_means_no_restore() {
        assert!(!geometry(100, 100).is_usable_on(&[]));
    }

    #[test]
    fn the_default_is_centred_and_fits() {
        let centred = WindowGeometry::centered_on(PRIMARY);
        assert_eq!(centred.width, DEFAULT_WIDTH);
        assert_eq!(centred.height, DEFAULT_HEIGHT);
        assert_eq!(centred.x, (1920 - 1440) / 2);
        assert_eq!(centred.y, (1080 - 900) / 2);
        assert!(centred.is_usable_on(&[PRIMARY]));
    }

    #[test]
    fn the_default_is_centred_on_the_display_it_is_given_not_on_the_origin() {
        // ⚠ A machine whose primary display is the right-hand one has a
        // negative-x secondary, and a "centred" window computed from the size
        // alone lands on the wrong monitor.
        let centred = WindowGeometry::centered_on(SECOND);
        assert_eq!(centred.x, 1920 + (1920 - 1440) / 2);
        assert!(centred.is_usable_on(&[PRIMARY, SECOND]));
    }

    #[test]
    fn a_default_on_a_display_smaller_than_the_default_shrinks_to_it() {
        let small = DisplayBounds {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let centred = WindowGeometry::centered_on(small);
        assert_eq!(centred.width, 1280);
        assert_eq!(centred.height, 800);
    }

    #[test]
    fn restore_falls_back_when_the_stored_geometry_is_off_screen() {
        let stored = geometry(2000, 200);
        assert_eq!(
            WindowGeometry::restore_or_default(Some(stored), &[PRIMARY]),
            WindowGeometry::first_run_on(PRIMARY)
        );
        assert_eq!(
            WindowGeometry::restore_or_default(Some(stored), &[PRIMARY, SECOND]),
            stored
        );
    }

    #[test]
    fn restore_with_nothing_stored_is_the_default() {
        assert_eq!(
            WindowGeometry::restore_or_default(None, &[PRIMARY]),
            WindowGeometry::first_run_on(PRIMARY)
        );
    }

    /// ⛔⛔ **THE OWNER OPENED IT AND GOT A THIRD OF THE SCREEN.**
    ///
    /// ▶ *"for the first load, the app needs to start maximized, not half or
    /// 1/4 the size of full-sized"* — 2026-09-10, and the shipped binary
    /// measured 975×609 inside a 1707×1019 desktop.
    ///
    /// ⛔ **This is the assertion the old code failed.** Every other test here
    /// compared `restore_or_default` against `centered_on`, so the flag both
    /// sides carried was `false` and no amount of that family could see it —
    /// two expressions of the same wrong answer agreeing with each other.
    #[test]
    fn a_first_run_opens_maximised() {
        let first = WindowGeometry::restore_or_default(None, &[PRIMARY]);
        assert!(
            first.maximized,
            "a producer who has never opened this before must not get a window \
             a third the size of their screen"
        );
    }

    /// ⛔ **And the rectangle underneath it survives**, or the first press of
    /// *restore* un-maximises into whatever `Default` happened to leave behind.
    #[test]
    fn the_rect_a_first_run_un_maximises_to_is_the_centred_one() {
        let first = WindowGeometry::restore_or_default(None, &[PRIMARY]);
        let centred = WindowGeometry::centered_on(PRIMARY);
        assert_eq!(
            (first.x, first.y, first.width, first.height),
            (centred.x, centred.y, centred.width, centred.height)
        );
    }

    /// ⛔ **A stored geometry still wins.** ⚠ The negative control for the two
    /// above: if `first_run_on` were reached unconditionally, a producer who
    /// arranged their window would be maximised every launch for ever, and the
    /// two assertions above would be just as green.
    #[test]
    fn a_window_that_was_arranged_is_not_maximised_over() {
        let stored = geometry(300, 200);
        let restored = WindowGeometry::restore_or_default(Some(stored), &[PRIMARY]);
        assert!(!restored.maximized);
        assert_eq!(restored, stored);
    }

    #[test]
    fn maximised_is_remembered_beside_the_position_not_instead_of_it() {
        // ⚠ Un-maximising has to land where it was, which means the position
        // has to survive being maximised.
        let stored = WindowGeometry {
            maximized: true,
            ..geometry(300, 200)
        };
        let restored = WindowGeometry::restore_or_default(Some(stored), &[PRIMARY]);
        assert!(restored.maximized);
        assert_eq!((restored.x, restored.y), (300, 200));
    }

    // ── The shared document ────────────────────────────────────────────

    const SAVED: WindowGeometry = WindowGeometry {
        x: 100,
        y: 200,
        width: 1280,
        height: 720,
        maximized: false,
    };

    #[test]
    fn a_merge_keeps_every_key_the_front_end_owns() {
        // ⛔ THE test for this pair. The front end writes this file on its own
        // schedule and Rust owns exactly one key of it; a blind overwrite here
        // drops the theme, the language and the layout every time the window
        // moves — which looks like the application forgetting its settings at
        // random, and would be blamed on the front end.
        let before = r#"{"theme":"dark","locale":"ja","panels":{"mixer":false}}"#;
        let after = merge_geometry(Some(before), SAVED).expect("merged");
        let value: serde_json::Value = serde_json::from_str(&after).expect("valid json");

        assert_eq!(value["theme"], "dark");
        assert_eq!(value["locale"], "ja");
        assert_eq!(value["panels"]["mixer"], false);
        assert_eq!(value["window"]["width"], 1280);
    }

    #[test]
    fn a_merge_replaces_a_geometry_that_is_already_there() {
        let before = r#"{"window":{"x":0,"y":0,"width":800,"height":600,"maximized":true}}"#;
        let after = merge_geometry(Some(before), SAVED).expect("merged");
        let read_back = geometry_in(&after).expect("a geometry");
        assert_eq!(read_back, SAVED);
    }

    #[test]
    fn a_document_that_is_not_an_object_is_replaced_rather_than_refused() {
        // ⚠ Truncated, hand-edited, or `null`. Refusing would leave a window
        // that can never remember its position again, on a file the user cannot
        // see to repair.
        for broken in ["", "not json at all", "null", "[1,2,3]", "{\"a\":"] {
            let after = merge_geometry(Some(broken), SAVED).expect("merged anyway");
            assert_eq!(geometry_in(&after), Some(SAVED), "for {broken:?}");
        }
    }

    #[test]
    fn no_document_at_all_is_a_first_run_and_not_a_failure() {
        let after = merge_geometry(None, SAVED).expect("merged");
        assert_eq!(geometry_in(&after), Some(SAVED));
    }

    #[test]
    fn a_window_key_of_the_wrong_shape_reads_as_no_memory() {
        // Every failure is the same answer: open centred.
        assert_eq!(geometry_in(""), None);
        assert_eq!(geometry_in("{}"), None);
        assert_eq!(geometry_in(r#"{"window":null}"#), None);
        assert_eq!(geometry_in(r#"{"window":"1280x720"}"#), None);
        assert_eq!(geometry_in(r#"{"window":{"x":1}}"#), None);
    }

    #[test]
    fn quitting_maximised_keeps_the_rectangle_to_un_maximise_into() {
        // ⛔ THE test. Without it the arranged size is gone after one maximised
        // quit, and un-maximising lands on the size it already was.
        let arranged = WindowGeometry {
            x: 300,
            y: 120,
            width: 1600,
            height: 1000,
            maximized: false,
        };
        let now_maximised = WindowGeometry {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
            maximized: true,
        };
        let stored = to_store(now_maximised, Some(arranged));
        assert!(stored.maximized);
        assert_eq!(stored.width, 1600);
        assert_eq!(stored.height, 1000);
        assert_eq!(stored.x, 300);
    }

    #[test]
    fn quitting_un_maximised_stores_exactly_what_is_on_screen() {
        let on_screen = WindowGeometry {
            x: 42,
            y: 84,
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert_eq!(to_store(on_screen, Some(SAVED)), on_screen);
        assert_eq!(to_store(on_screen, None), on_screen);
    }

    /// ⛔⛔ **CRAPP18 — QUITTING MINIMISED KEEPS WHAT WAS STORED.** Windows
    /// parks a minimised window at `(-32000, -32000)` with a sliver of a size,
    /// and that was saved as the geometry — so the next launch found it on no
    /// display, fell back to the first-run default, and the arranged window was
    /// gone.
    #[test]
    fn quitting_minimised_does_not_store_the_parked_rectangle() {
        let parked = WindowGeometry {
            x: -32_000,
            y: -32_000,
            width: 160,
            height: 28,
            maximized: false,
        };
        assert_eq!(
            geometry_to_save(parked, Some(SAVED), true),
            Some(SAVED),
            "⛔ the minimised window's parking spot was saved over the real one"
        );
        // ⚠ With nothing stored there is nothing worth writing.
        assert_eq!(geometry_to_save(parked, None, true), None);
        // ⚠ And not minimised is exactly the old rule.
        let on_screen = geometry(42, 84);
        assert_eq!(
            geometry_to_save(on_screen, Some(SAVED), false),
            Some(on_screen)
        );
    }

    #[test]
    fn a_first_run_that_is_maximised_stores_what_it_has() {
        // Nothing better to keep, and storing nothing would mean no memory at all.
        let maximised = WindowGeometry {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            maximized: true,
        };
        assert_eq!(to_store(maximised, None), maximised);
    }

    #[test]
    fn the_front_ends_write_keeps_the_geometry_rust_saved() {
        // ⛔ THE test for the other direction. On close both processes write
        // this file; the front end's copy of `window` is whatever it read at
        // startup, so without this the window position is lost every time the
        // window moved during the session.
        let on_disk = r#"{"theme":"light","window":{"x":7,"y":8,"width":1000,"height":700,"maximized":false}}"#;
        let incoming =
            r#"{"theme":"dark","window":{"x":0,"y":0,"width":1,"height":1,"maximized":false}}"#;
        let merged = merge_preferences(incoming, Some(on_disk)).expect("merged");
        let value: serde_json::Value = serde_json::from_str(&merged).expect("valid json");

        assert_eq!(value["theme"], "dark", "the front end's own key was lost");
        assert_eq!(
            value["window"]["x"], 7,
            "the geometry on disk was clobbered"
        );
        assert_eq!(value["window"]["width"], 1000);
    }

    #[test]
    fn the_two_merges_are_order_independent() {
        // Whichever lands second, both keys survive — which is the only kind of
        // fix worth having for a race.
        let start = r#"{"theme":"light"}"#;
        let geometry = WindowGeometry {
            x: 11,
            y: 22,
            width: 1280,
            height: 800,
            maximized: false,
        };
        let front_end_first = merge_geometry(
            Some(&merge_preferences(r#"{"theme":"dark"}"#, Some(start)).expect("a")),
            geometry,
        )
        .expect("b");
        let rust_first = merge_preferences(
            r#"{"theme":"dark"}"#,
            Some(&merge_geometry(Some(start), geometry).expect("c")),
        )
        .expect("d");

        for text in [&front_end_first, &rust_first] {
            let value: serde_json::Value = serde_json::from_str(text).expect("valid json");
            assert_eq!(value["theme"], "dark");
            assert_eq!(geometry_in(text), Some(geometry));
        }
    }

    #[test]
    fn a_first_write_with_nothing_on_disk_keeps_what_the_front_end_carries() {
        let incoming =
            r#"{"theme":"dark","window":{"x":5,"y":5,"width":900,"height":600,"maximized":false}}"#;
        let merged = merge_preferences(incoming, None).expect("merged");
        assert_eq!(geometry_in(&merged).map(|g| g.x), Some(5));
    }

    #[test]
    fn a_document_the_front_end_could_not_have_produced_is_refused() {
        // ⚠ Refused, not replaced: overwriting the good copy on disk with a
        // broken one is worse than dropping the write.
        assert_eq!(merge_preferences("not json", Some("{}")), None);
        assert_eq!(merge_preferences("[1,2]", Some("{}")), None);
        assert_eq!(merge_preferences("null", Some("{}")), None);
    }

    #[test]
    fn the_front_ends_write_keeps_every_key_rust_owns() {
        // ⛔ THE test for `splashSeen`. The front end's copy of the document is
        // read at startup — before the splash has finished and before Rust has
        // recorded it — so without this the first theme change after a first run
        // sets the flag back to absent and the splash is mandatory for ever.
        let on_disk = r#"{"theme":"light","splashSeen":true,"window":{"x":7,"y":8,"width":1000,"height":700,"maximized":false}}"#;
        let incoming = r#"{"theme":"dark"}"#;
        let merged = merge_preferences(incoming, Some(on_disk)).expect("merged");
        let value: serde_json::Value = serde_json::from_str(&merged).expect("valid json");

        assert_eq!(value["theme"], "dark", "the front end's own key was lost");
        assert_eq!(value["splashSeen"], true, "Rust's flag was clobbered");
        assert_eq!(value["window"]["x"], 7, "the geometry was clobbered");
    }

    // ── TASK-036A: what a second launch raises ──────────────────────────────

    #[test]
    fn a_second_launch_during_the_splash_raises_the_splash() {
        // ⛔ The case that matters. `main` is hidden here *because* the
        // hand-over has not run; answering `Main` would mean showing a
        // half-drawn application under the title card.
        assert_eq!(focus_target(true, false), FocusTarget::Splash);
    }

    #[test]
    fn a_second_launch_after_the_handover_raises_the_application() {
        assert_eq!(focus_target(false, true), FocusTarget::Main);
    }

    #[test]
    fn the_splash_wins_while_both_are_somehow_visible() {
        // ⚠ Should not happen — `hand_over` closes the splash before showing
        // `main` — but the ordering has to be decided rather than left to
        // whichever window a lookup happened to return first.
        assert_eq!(focus_target(true, true), FocusTarget::Splash);
    }

    #[test]
    fn a_second_launch_before_any_window_exists_raises_nothing() {
        // ⛔ Never "show the main window" as a fallback. The first process is
        // mid-startup and will show its own window; forcing one here is the
        // early half-drawn window this whole rule exists to prevent.
        assert_eq!(focus_target(false, false), FocusTarget::Neither);
    }

    // ── ⛔ Detachable panels — TASK-063A, FR-008 ─────────────────────────────

    #[test]
    fn every_listed_region_may_be_detached_and_the_arrangement_is_one() {
        for region in DETACHABLE {
            assert!(is_detachable(region), "{region} should be detachable");
        }

        // ⛔⛔ **THE ARRANGEMENT DETACHES, SINCE 2026-09-02.** This test asserted
        // the opposite, and the old reasoning was only half right: *hiding* the
        // arrangement would leave a DAW with nowhere to put a clip, which is why
        // it still has no titlebar button. **Detaching** moves it to another
        // display, which is the first thing a producer with two screens wants.
        // Owner: *"i want the arrangment view to be able to pop out ... i mean
        // detach from the app"*.
        assert!(is_detachable("arrangement"));

        // ⛔ **AND THE PROMPTER, SINCE TASK-119.** § F-14's third display mode
        // is a window on a second display, and a `panel_detach` that refused it
        // would be a button that opened nothing with no error anywhere.
        assert!(is_detachable("prompter"));

        // ⚠ **And the list is still a list.** The point of having one is that a
        // page cannot name a region nobody wrote.
        assert!(!is_detachable("transport"));
        assert!(!is_detachable("titlebar"));
        assert!(!is_detachable("lyrics"), "the region is called `prompter`");
    }

    #[test]
    fn a_region_the_page_invented_is_refused() {
        // ⛔ A window label is a Tauri identity and its URL is what the front
        // end routes on. Accepting an arbitrary one would let a page open a
        // window at a URL nobody wrote.
        assert!(!is_detachable("../../etc/passwd"));
        assert!(!is_detachable("index.html?panel=mixer&x=1"));
        assert!(!is_detachable(""));
        assert!(
            !is_detachable("Mixer"),
            "the check is exact, not case-folded"
        );
    }

    #[test]
    fn a_panel_label_names_its_region_and_nothing_else() {
        assert_eq!(panel_label("mixer"), "panel-mixer");
        for region in DETACHABLE {
            assert!(panel_label(region).starts_with(PANEL_PREFIX));
            assert_eq!(&panel_label(region)[PANEL_PREFIX.len()..], region);
        }
    }

    #[test]
    fn the_main_window_is_never_mistaken_for_a_panel() {
        // ⛔ **The application must still be quittable.** A `prevent_close` that
        // could not tell a panel from the application would be a window that
        // cannot be closed — and Wavelyne draws its own titlebar, so there is no OS
        // chrome to fall back on.
        assert!(!is_panel_window("main", "main"));
        assert!(!is_panel_window("splash", "main"));
        assert!(is_panel_window("panel-mixer", "main"));
    }

    #[test]
    fn every_detachable_region_makes_a_panel_window() {
        for region in DETACHABLE {
            assert!(
                is_panel_window(&panel_label(region), "main"),
                "{region} would not be hidden on close"
            );
        }
    }

    #[test]
    fn a_window_label_says_which_region_it_is() {
        // ⛔ The label is what carries it — a query string does not survive
        // `WebviewUrl::App`, which resolves against the bundle as a path.
        for region in DETACHABLE {
            assert_eq!(region_of_label(&panel_label(region)), Some(region));
        }
    }

    #[test]
    fn the_application_window_is_no_region_at_all() {
        assert_eq!(region_of_label("main"), None);
        assert_eq!(region_of_label("splash"), None);
    }

    // ── ⛔ TASK-398B: where a panel's window opens, and where it reopens ─────

    /// The main window, maximised on the owner's 2560 × 1600 screen (its
    /// taskbar takes 72 physical pixels at the bottom).
    const OWNERS_WORK: DisplayBounds = DisplayBounds {
        x: 0,
        y: 0,
        width: 2560,
        height: 1528,
    };

    fn main_at(x: i32, y: i32, width: u32, height: u32) -> WindowGeometry {
        WindowGeometry {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    /// Whether `inner` lies wholly inside `outer`.
    fn inside(inner: WindowGeometry, outer: DisplayBounds) -> bool {
        i64::from(inner.x) >= i64::from(outer.x)
            && i64::from(inner.y) >= i64::from(outer.y)
            && i64::from(inner.x) + i64::from(inner.width)
                <= i64::from(outer.x) + i64::from(outer.width)
            && i64::from(inner.y) + i64::from(inner.height)
                <= i64::from(outer.y) + i64::from(outer.height)
    }

    #[test]
    fn a_panel_opens_beside_the_main_window_when_there_is_room() {
        // ⛔ Owner, 2026-11-02: *"beside the main window"* — here, with room for
        // the mixer's 1100 px (and its cascade step) to the right of it.
        let main = main_at(100, 80, 1200, 1000);
        let placed = panel_first_place("mixer", main, &[OWNERS_WORK], 1.0);
        assert!(
            placed.x >= main.x + i32::try_from(main.width).unwrap_or(i32::MAX),
            "the mixer opened over the main window though there was room beside it: {placed:?}"
        );
        assert!(inside(placed, OWNERS_WORK), "off the screen: {placed:?}");
    }

    #[test]
    fn on_a_second_display_to_the_right_they_open_there() {
        let main = main_at(0, 0, 1920, 1040);
        let placed = panel_first_place("room", main, &[PRIMARY, SECOND], 1.0);
        assert!(
            inside(placed, SECOND),
            "not on the second display: {placed:?}"
        );
    }

    #[test]
    fn panels_cascade_so_none_stacks_on_another() {
        // ⛔ *"cascaded so none stacks on another"* — on a maximised main window,
        // where every one of them has to share the same screen.
        let main = WindowGeometry {
            maximized: true,
            ..main_at(-11, -11, 2582, 1550)
        };
        let step = PanelPlacement::at_scale(1.5).step;
        let placed: Vec<WindowGeometry> = DETACHABLE
            .iter()
            .map(|region| panel_first_place(region, main, &[OWNERS_WORK], 1.5))
            .collect();
        for (i, a) in placed.iter().enumerate() {
            assert!(
                inside(*a, OWNERS_WORK),
                "{} is off the screen: {a:?}",
                DETACHABLE[i]
            );
            for (j, b) in placed.iter().enumerate().skip(i + 1) {
                let apart = (a.x - b.x).abs().max((a.y - b.y).abs());
                assert!(
                    apart >= step,
                    "{} and {} open on top of each other: {a:?} {b:?}",
                    DETACHABLE[i],
                    DETACHABLE[j]
                );
            }
        }
    }

    #[test]
    fn over_a_maximised_main_window_they_leave_its_titlebar_showing() {
        // ⚠ The titlebar holds the panel buttons that open and hide them.
        let main = WindowGeometry {
            maximized: true,
            ..main_at(0, 0, 2560, 1528)
        };
        let chrome = PanelPlacement::at_scale(1.5).chrome;
        for region in ["explorer", "mixer", "room"] {
            let placed = panel_first_place(region, main, &[OWNERS_WORK], 1.5);
            assert!(
                placed.y >= chrome,
                "{region} covers the main titlebar: {placed:?}"
            );
        }
    }

    #[test]
    fn a_panel_bigger_than_its_display_shrinks_to_it() {
        let laptop = DisplayBounds {
            x: 0,
            y: 0,
            width: 1366,
            height: 728,
        };
        let main = WindowGeometry {
            maximized: true,
            ..main_at(0, 0, 1366, 728)
        };
        let placed = panel_first_place("editor", main, &[laptop], 1.0);
        assert!(inside(placed, laptop), "{placed:?}");
    }

    /// ⛔⛔ **THE EDITOR'S WINDOW OPENS TALL ENOUGH FOR ALL OF IT, ON THE OWNER'S
    /// SCREEN** (owner, 2026-11-02) — the toolbar, two octaves, the automation
    /// lane and the take lanes; measured in `src/components/layout/editorwindow.test.ts`.
    #[test]
    fn the_editor_opens_whole_on_the_owners_screen() {
        assert_eq!(
            panel_window_size("editor"),
            (EDITOR_WINDOW_WIDTH, EDITOR_WINDOW_HEIGHT)
        );
        let main = WindowGeometry {
            maximized: true,
            ..main_at(-11, -11, 2582, 1550)
        };
        let placed = panel_first_place("editor", main, &[OWNERS_WORK], 1.5);
        assert_eq!(placed.height, EDITOR_WINDOW_HEIGHT * 3 / 2, "{placed:?}");
        assert_eq!(placed.width, EDITOR_WINDOW_WIDTH * 3 / 2, "{placed:?}");
        assert!(inside(placed, OWNERS_WORK), "{placed:?}");
    }

    #[test]
    fn a_moved_panel_reopens_where_it_was_left() {
        // ⛔ *"once moved, it reopens where it was left"*.
        let main = main_at(0, 0, 1920, 1040);
        let left = main_at(2100, 300, 700, 500);
        assert_eq!(
            panel_place("mixer", Some(left), main, &[PRIMARY, SECOND], 1.0),
            left
        );
    }

    #[test]
    fn a_panel_left_on_an_unplugged_display_opens_beside_the_main_window_again() {
        // ⛔ The old rule's fear (a window restored into nothing), kept.
        let main = main_at(0, 0, 1280, 900);
        let left = main_at(2100, 300, 700, 500);
        let placed = panel_place("mixer", Some(left), main, &[PRIMARY], 1.0);
        assert_eq!(placed, panel_first_place("mixer", main, &[PRIMARY], 1.0));
        assert!(inside(placed, PRIMARY));
    }

    #[test]
    fn a_stored_sliver_is_not_a_place_to_reopen() {
        let main = main_at(0, 0, 1280, 900);
        let sliver = main_at(100, 100, 40, 12);
        assert_eq!(
            panel_place("room", Some(sliver), main, &[PRIMARY], 1.0),
            panel_first_place("room", main, &[PRIMARY], 1.0)
        );
    }

    #[test]
    fn where_each_window_was_is_kept_per_region_and_alongside_everything_else() {
        let a = main_at(10, 20, 700, 500);
        let b = main_at(900, 40, 400, 600);
        let doc = r#"{"theme":"dark","window":{"x":1,"y":2,"width":1280,"height":720,"maximized":false}}"#;
        let once = merge_panel_geometry(Some(doc), "mixer", a).expect("merged");
        let twice = merge_panel_geometry(Some(&once), "room", b).expect("merged");
        assert_eq!(panel_geometry_in(&twice, "mixer"), Some(a));
        assert_eq!(panel_geometry_in(&twice, "room"), Some(b));
        assert_eq!(panel_geometry_in(&twice, "editor"), None);
        let value: serde_json::Value = serde_json::from_str(&twice).expect("json");
        assert_eq!(value["theme"], "dark");
        assert_eq!(geometry_in(&twice).map(|g| g.width), Some(1280));
    }

    #[test]
    fn the_front_ends_write_keeps_where_the_windows_were() {
        // ⛔ Rust's key, like `window`: a page's write must never drop it.
        let on_disk =
            merge_panel_geometry(Some("{}"), "mixer", main_at(5, 6, 700, 500)).expect("merged");
        let merged = merge_preferences(r#"{"theme":"light"}"#, Some(&on_disk)).expect("merged");
        assert_eq!(
            panel_geometry_in(&merged, "mixer"),
            Some(main_at(5, 6, 700, 500))
        );
    }

    #[test]
    fn a_label_naming_something_that_is_not_a_region_is_refused() {
        // ⚠ The same allowlist `panel_detach` checks, so a label that got past
        // one cannot get past the other.
        assert_eq!(region_of_label("panel-"), None);
        assert_eq!(region_of_label("panel-../../etc"), None);
        assert_eq!(region_of_label("panel-transport"), None);

        // ⛔ **And the arrangement's own label now resolves**, because its window
        // has to recognise itself — one that did not would draw the whole
        // application inside the popped-out timeline.
        assert_eq!(region_of_label("panel-arrangement"), Some("arrangement"));
    }

    // ── ⛔⛔ TASK-408A: the windows open at quit, reopened at launch ─────────

    fn asked(regions: &[&str]) -> Vec<String> {
        regions.iter().map(|region| (*region).to_owned()).collect()
    }

    /// ⛔⛔ **Never under the splash.** The page asks from the hidden main
    /// window while the title card plays; the windows wait for the hand-over.
    #[test]
    fn windows_asked_for_under_the_splash_open_only_when_the_main_window_is_up() {
        let mut reopening = Reopening::new();
        assert_eq!(
            reopening.ask(&asked(&["mixer", "editor"])),
            Vec::<&str>::new(),
            "⛔ a window opened under the splash"
        );
        // ⚠ In `DETACHABLE`'s order, whatever order they were asked in.
        assert_eq!(reopening.hand_over(), vec!["editor", "mixer"]);
        // ⚠ Once: the watchdog's second hand-over opens nothing again.
        assert_eq!(reopening.hand_over(), Vec::<&str>::new());
    }

    /// ⚠ A launch with the splash switched off hands over before the page has
    /// read anything: its request opens at once.
    #[test]
    fn windows_asked_for_after_the_hand_over_open_at_once() {
        let mut reopening = Reopening::new();
        assert_eq!(reopening.hand_over(), Vec::<&str>::new());
        assert_eq!(
            reopening.ask(&asked(&["room", "explorer"])),
            vec!["explorer", "room"]
        );
    }

    /// ⛔ Only real regions, each once — the allowlist `panel_detach` checks.
    #[test]
    fn a_reopen_names_only_regions_and_each_once() {
        let mut reopening = Reopening::new();
        let none = reopening.ask(&asked(&[
            "mixer",
            "mixer",
            "../../etc",
            "transport",
            "",
            "panel-room",
        ]));
        assert!(none.is_empty());
        assert_eq!(reopening.hand_over(), vec!["mixer"]);
        // ⚠ Every region the page can ask for is one Rust will open — the
        // Final check's window too (Phase M6), with nothing here to change.
        for region in DETACHABLE {
            assert_eq!(reopenable(&asked(&[region])), vec![region], "{region}");
        }
    }

    /// ⛔⛔ **A window reopened at launch whose place is on no screen any more
    /// is brought back onto one** — the main window's own check
    /// ([`WindowGeometry::is_reachable_on`]) through [`panel_place`], for every
    /// region: a screen unplugged since, and a titlebar left above the top.
    #[test]
    fn a_window_reopened_off_every_screen_is_brought_back_on() {
        let main = main_at(0, 0, 1920, 1040);
        let unplugged = main_at(2100, 300, 700, 500);
        let titlebar_above = main_at(400, -600, 700, 500);
        for region in DETACHABLE {
            for left in [unplugged, titlebar_above] {
                let placed = panel_place(region, Some(left), main, &[PRIMARY], 1.0);
                assert!(
                    inside(placed, PRIMARY),
                    "{region} left at {left:?} reopened off the screen: {placed:?}"
                );
            }
            // ⚠ And one whose place is still on a screen comes back exactly there.
            let on_screen = main_at(300, 200, 700, 500);
            assert_eq!(
                panel_place(region, Some(on_screen), main, &[PRIMARY], 1.0),
                on_screen,
                "{region}"
            );
        }
    }

    /// ⛔⛔ **A PANEL'S WINDOW KEEPS THE SIZE IT WAS PLACED AT** — TASK-430A
    /// (carried from M5 and M6's closeout). ▶ On the signed 0.12.0, once in two
    /// probe runs, the third launch brought the Mixer back where it was left but
    /// 100 px taller, and that launch's quit stored 1650×986 where every other
    /// run stores 1650×780: something sized the window after it was placed. The
    /// window is settled back to its place, unless it is maximised.
    #[test]
    fn a_panel_window_that_drifted_after_its_placing_is_put_back() {
        let placed = WindowGeometry {
            x: 100,
            y: 80,
            width: 1650,
            height: 780,
            maximized: false,
        };
        assert_eq!(drifted(placed, 1650, 986, false), Some((1650, 780)));
        assert_eq!(drifted(placed, 1665, 780, false), Some((1650, 780)));
        assert_eq!(
            drifted(placed, 1650, 780, false),
            None,
            "a window where it was put stays"
        );
        assert_eq!(
            drifted(placed, 2560, 1500, true),
            None,
            "maximised is not drift"
        );
        let maximised = WindowGeometry {
            maximized: true,
            ..placed
        };
        assert_eq!(drifted(maximised, 2560, 1500, false), None);
    }
}
