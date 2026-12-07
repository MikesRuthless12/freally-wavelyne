//! ⛔⛔ **THE SANDBOX'S OWN WINDOW, AND THE PUMP THAT MAKES IT REAL** — TASK-100.
//!
//! ▶ **A plugin's editor is a child of a window somebody pumps messages for.**
//! Wavelyne had neither half: it parented the view into the *host's* window, across
//! a process boundary, and no thread in the product ran a message loop.
//!
//! Traced on 2026-09-04 with `WAVELYNE_TRACE_EDITOR=1` against `Soundlab CL-2A`,
//! every VST 3 call succeeded and nothing appeared:
//!
//! ```text
//! createView              -> a view
//! isPlatformTypeSupported -> 0 (yes)
//! attached(0x1170842)     -> 0 (ok)
//! editor_size             -> (1428, 458)
//! ```
//!
//! ⛔ **And the DAW froze.** Parenting a window owned by process A into a window
//! owned by process B attaches the two threads' input queues — so Wavelyne's UI
//! thread waited on a queue nobody was servicing.
//!
//! ## What this is
//!
//! A plain top-level window owned by **this** process, and the loop that pumps
//! it. The plugin draws into this; Wavelyne never becomes its parent and therefore
//! can never be frozen by it. ⚠ That is also what a producer expects — a plugin
//! window in Ableton is its own window, not a panel welded into the main one.

#![cfg(all(windows, feature = "hosting"))]
// ⛔ **Unsafe, and every call is a Win32 one.** Registering a window class,
// creating a window, a window procedure, sizing and showing it, and draining the
// message queue — there is no safe Rust for any of them, and the alternative to
// this file is a plugin editor that cannot exist. ⚠ Each block names what makes
// it sound; the registry beside `unsafe_code = "warn"` in `Cargo.toml` names
// this file.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW, RegisterClassW,
    SetWindowTextW, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE, SW_HIDE,
    SW_SHOWNORMAL, WM_CLOSE, WNDCLASSW, WS_CAPTION, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU,
};

/// The class name. ⚠ Registered once per process, on first use.
const CLASS: PCWSTR = w!("WavelynePluginHost");

thread_local! {
    /// Whether this thread has registered the class yet.
    static REGISTERED: RefCell<bool> = const { RefCell::new(false) };
}

/// ⛔ **Register the window class, once.**
///
/// ⚠ A second `RegisterClassW` with the same name fails harmlessly, but asking
/// twice is a question with a known answer.
fn ensure_class(instance: HINSTANCE) {
    REGISTERED.with(|done| {
        if *done.borrow() {
            return;
        }
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: CLASS,
            ..WNDCLASSW::default()
        };
        // SAFETY: a well-formed class with a 'static name and a real procedure.
        unsafe { RegisterClassW(&class) };
        *done.borrow_mut() = true;
    });
}

/// ⛔⛔ **CLOSING A PLUGIN WINDOW HIDES IT. IT DOES NOT DESTROY IT.**
///
/// ▶ **This forwarded `WM_CLOSE` to `DefWindowProcW`, whose answer to it is
/// `DestroyWindow`.** So a producer clicking the X on their plugin destroyed the
/// window while the plugin still held a view inside it — and the sandbox went
/// down with it. The device then refused to open ever again.
///
/// ⚠ Owner, 2026-09-04: *"when i close a VST3 … it should reopen when i go to
/// reopen it within the UI card, not just say it cannot open it again, until i
/// delete the UI card, it should always reopen"*.
///
/// ⚠ **Hiding is what every DAW does**: the plugin stays loaded, its state is
/// untouched, and `Open` shows the same window again. The view is destroyed only
/// when the DEVICE is removed, which is the producer saying so.
unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if message == WM_CLOSE {
        // SAFETY: a live window this process owns.
        unsafe {
            let _ = ShowWindow(window, SW_HIDE);
        }
        return LRESULT(0);
    }
    // SAFETY: forwarding exactly what we were handed.
    unsafe { DefWindowProcW(window, message, w_param, l_param) }
}

/// ⛔⛔ **THE NAME A PRODUCER SHOULD READ ON THE TITLE BAR.**
///
/// ▶ **Some plugins name themselves twice.** `Soundlab 8BIT/1 - Soundlab 8BIT`
/// and `Freally MIDI Master/1 - Freally MIDI Master` are the plugin's own
/// sub-class naming leaking into a window caption, and what a producer wants
/// there is the product's name.
///
/// ⛔ **The caption for a plugin window** — one call, so the window and every
/// list that names the same plugin cannot disagree.
///
/// ⚠ **The rule lives on `PluginIdentity`**, not here: this module is behind
/// `#![cfg(all(windows, feature = "hosting"))]`, and a presentation rule kept in
/// a Windows-only file collapsed the caption while the browser row beside it
/// stayed doubled.
#[must_use]
pub fn display_title(name: &str) -> String {
    wavelyne_project::track::PluginIdentity::collapse_repeat(name)
}

/// ⛔⛔ **A TOP-LEVEL WINDOW THIS PROCESS OWNS.**
///
/// ⚠ **Not a child of anything.** That is the whole point: the plugin's view
/// goes inside this, and Wavelyne's window is never in the chain, so a plugin that
/// stops answering cannot take the DAW's input queue with it.
pub struct PluginWindow {
    handle: HWND,
    /// ⛔⛔ **THE LAST SIZE A PLUGIN ACTUALLY ASKED FOR.**
    ///
    /// ▶ **Reopening used to shrink the window.** The sandbox shows the window
    /// before handing it to the plugin — a CLAP will not attach to a hidden one —
    /// and that first `show` carried a placeholder size. On a REopen the window
    /// already existed at the right size and the placeholder shrank it; if the
    /// plugin then reported nothing back, it stayed shrunk. ⚠ Owner, 2026-09-04:
    /// *"when i first open it, it opens fine, but when i exit out of it and open
    /// it again using the UI card it opens small again"*.
    remembered: Cell<Option<(i32, i32)>>,
}

impl PluginWindow {
    /// ⛔ **Create it hidden**, at the size the plugin will ask for later.
    ///
    /// # Errors
    /// `None` when Windows refuses the window, which is a machine out of
    /// desktop heap rather than anything a producer did.
    #[must_use]
    pub fn new(title: &str) -> Option<Self> {
        // SAFETY: asking for this module's own instance handle.
        let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }.ok()?.into();
        ensure_class(instance);

        let wide: Vec<u16> = display_title(title)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: a registered class, a NUL-terminated title, no parent.
        let handle = unsafe {
            CreateWindowExW(
                Default::default(),
                CLASS,
                PCWSTR(wide.as_ptr()),
                // ⚠ **Not resizable.** A VST 3 view is sized by the plugin and
                // `onSize` is a conversation this host does not have yet; a
                // border a producer can drag would promise one.
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                0,
                0,
                480,
                320,
                None,
                None,
                Some(instance),
                None,
            )
        }
        .ok()?;

        // ⛔⛔ **NO ICON, RATHER THAN THE BLANK DEFAULT.**
        //
        // ▶ A class with no `hIcon` gets Windows' generic one, which reads as
        // *"this application forgot its icon"* rather than as a deliberate plain
        // window. ⚠ `WS_EX_DLGMODALFRAME` is the documented way to have none at
        // all — the frame has to be told it changed for the title bar to redraw
        // without it, which is what `SWP_FRAMECHANGED` is for.
        //
        // ⚠ Owner, 2026-09-04: *"remove the icon from the actual plugin window so
        // that it doesn't look like there is no icon associated with it"*.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, SWP_FRAMECHANGED, SWP_NOMOVE,
                SWP_NOSIZE, SWP_NOZORDER, WS_EX_DLGMODALFRAME,
            };
            let style = GetWindowLongPtrW(handle, GWL_EXSTYLE);
            #[allow(clippy::cast_possible_wrap)]
            SetWindowLongPtrW(handle, GWL_EXSTYLE, style | WS_EX_DLGMODALFRAME.0 as isize);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                handle,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }

        Some(Self {
            handle,
            remembered: Cell::new(None),
        })
    }

    /// The handle a plugin attaches its view to.
    ///
    /// ⚠ Not `const`: an `HWND` is a pointer, and a pointer cannot be cast to
    /// an integer at compile time.
    #[must_use]
    pub fn handle(&self) -> u64 {
        self.handle.0 as usize as u64
    }

    /// ⛔⛔ **SIZE IT TO THE PLUGIN'S OWN SIZE, FRAME INCLUDED.**
    ///
    /// ▶ **The plugin reports its CLIENT size and `SetWindowPos` takes the OUTER
    /// one.** Passing the first as the second makes the window short and narrow
    /// by exactly one caption and two borders, and the plugin's interface is
    /// clipped along the bottom and the right — which is what a producer sees as
    /// *"they need to open to their actual sizes"* (owner, 2026-09-04).
    ///
    /// ⚠ `AdjustWindowRectEx` is the conversion, and it is the whole fix: it
    /// answers what outer rectangle yields the client rectangle asked for, for
    /// this window's own style.
    pub fn show(&self, width: i32, height: i32, title: &str) {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{
            AdjustWindowRectEx, SetWindowPos, SWP_NOMOVE, SWP_NOZORDER, WINDOW_EX_STYLE,
        };

        // ⛔⛔ **A SIZE THE PLUGIN DID NOT GIVE US IS NOT A SIZE.**
        //
        // ▶ A plugin that answers `(0, 0)` — or a placeholder passed before it
        // has been asked — must not shrink a window that is already right. The
        // last real answer wins, and only a real answer replaces it.
        let (width, height) = match (width > 0 && height > 0, self.remembered.get()) {
            (true, _) => {
                self.remembered.set(Some((width, height)));
                (width, height)
            }
            (false, Some(last)) => last,
            (false, None) => (width.max(480), height.max(320)),
        };

        let shown = display_title(title);
        let wide: Vec<u16> = shown.encode_utf16().chain(std::iter::once(0)).collect();
        let mut wanted = RECT {
            left: 0,
            top: 0,
            right: width.max(120),
            bottom: height.max(80),
        };
        // SAFETY: a local rectangle and this window's own style bits.
        let outer = unsafe {
            AdjustWindowRectEx(
                &raw mut wanted,
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                false,
                WINDOW_EX_STYLE::default(),
            )
        };
        // ⚠ **A refusal is survivable**: fall back to the client numbers, which
        // is a slightly small window rather than no window.
        let (w, h) = if outer.is_ok() {
            (wanted.right - wanted.left, wanted.bottom - wanted.top)
        } else {
            (width.max(120), height.max(80))
        };

        // SAFETY: a live window this struct owns.
        unsafe {
            let _ = SetWindowTextW(self.handle, PCWSTR(wide.as_ptr()));
            let _ = SetWindowPos(self.handle, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER);
            let _ = ShowWindow(self.handle, SW_SHOWNORMAL);
        }
    }

    /// Take it off the screen without destroying the view inside it.
    pub fn hide(&self) {
        // SAFETY: a live window this struct owns.
        unsafe {
            let _ = ShowWindow(self.handle, SW_HIDE);
        }
    }
}

impl Drop for PluginWindow {
    fn drop(&mut self) {
        // SAFETY: created here, destroyed here, once.
        unsafe {
            let _ = DestroyWindow(self.handle);
        }
    }
}

/// ⛔⛔ **DRAIN EVERY PENDING WINDOWS MESSAGE.**
///
/// ▶ **This is the thing the product did not have.** Without it a plugin's view
/// is attached, correct, and blank: it never receives `WM_PAINT`, never sees a
/// click, and never redraws. ⚠ Called between protocol frames on the same
/// thread that owns the window, which is what Windows requires.
///
/// ⚠ **`PeekMessage`, not `GetMessage`.** This has to return so the sandbox can
/// serve the next audio block; a blocking pump would trade a dead editor for a
/// dead plugin.
pub fn pump() {
    let mut message = MSG::default();
    // SAFETY: a local out-parameter, drained until empty.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
