//! A picture of the app's own window on the clipboard, for a bug report (the owner,
//! 2026-12-03).
//!
//! ⛔ **Reports with no server.** When the person presses Report, the app calls
//! [`copy_window`] with **its own window** (never the screen, never another
//! program's), then opens its report page with `&c=1`; the page tells the person
//! the picture is waiting, and they paste it into the GitHub issue or the email
//! the page filled in, seeing it before anything leaves. Nothing is sent from here.
//!
//! Windows only: elsewhere [`copy_window`] is `false`, the app leaves `c=1` out,
//! and the page says how to take a screenshot instead.

#![cfg_attr(not(windows), forbid(unsafe_code))]

/// The largest side of a window picture, in pixels.
pub const MAX_SIDE: u32 = 16_384;

const HEADER: u32 = 40;

/// The clipboard's `CF_DIB` bytes of a `width` x `height` picture whose pixels
/// are 32-bit BGRA rows, bottom-up (as Windows' `GetDIBits` gives them): a
/// 40-byte `BITMAPINFOHEADER`, then the rows, every pixel made opaque (a 32-bit
/// picture whose alpha is 0 pastes as nothing in some apps). `None` for no size,
/// a side past [`MAX_SIDE`], or pixels that are not exactly that size.
pub fn dib(width: u32, height: u32, bgra_bottom_up: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }
    let size = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if bgra_bottom_up.len() != size {
        return None;
    }
    let mut out = Vec::with_capacity(HEADER as usize + size);
    out.extend_from_slice(&HEADER.to_le_bytes());
    out.extend_from_slice(&i32::try_from(width).ok()?.to_le_bytes());
    // positive: the rows are bottom-up
    out.extend_from_slice(&i32::try_from(height).ok()?.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&u32::try_from(size).ok()?.to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette: none
    for pixel in bgra_bottom_up.chunks_exact(4) {
        out.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 0xff]);
    }
    Some(out)
}

/// Copies a picture of window `hwnd` (Windows' `HWND`, as an integer: the app's
/// own window) to the clipboard. `true` when it is there; `false`, with the
/// clipboard untouched, for no window, a window that would not draw itself, or a
/// system that is not Windows.
pub fn copy_window(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        win::capture(hwnd)
            .and_then(|(width, height, pixels)| dib(width, height, &pixels))
            .is_some_and(|bytes| win::to_clipboard(hwnd, &bytes))
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Copies a picture of the window in front, when it is **this program's own**
/// (the app's window, or a plugin's editor in its host's frame): the window the
/// person just pressed Report in. `false`, with the clipboard untouched, when
/// another program's window is in front, or on a system that is not Windows.
pub fn copy_foreground_window() -> bool {
    #[cfg(windows)]
    {
        win::foreground_of_this_process().is_some_and(copy_window)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
mod win {
    //! ⚠ The Win32 calls, declared here (no `windows` crate, so any app's version
    //! is fine). Handles are pointer-sized, passed as `isize`.

    use std::ffi::c_void;
    use std::time::Duration;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct BitmapInfo {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_pels_per_meter: i32,
        y_pels_per_meter: i32,
        colors_used: u32,
        colors_important: u32,
        // room for the three masks a driver may write after the header
        masks: [u32; 3],
    }

    const PW_RENDERFULLCONTENT: u32 = 2;
    const DIB_RGB_COLORS: u32 = 0;
    const CF_DIB: u32 = 8;
    const GMEM_MOVEABLE: u32 = 2;

    #[link(name = "user32")]
    extern "system" {
        fn IsWindow(hwnd: isize) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, process: *mut u32) -> u32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
        fn PrintWindow(hwnd: isize, hdc: isize, flags: u32) -> i32;
        fn OpenClipboard(owner: isize) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, memory: isize) -> isize;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn CreateCompatibleBitmap(hdc: isize, width: i32, height: i32) -> isize;
        fn SelectObject(hdc: isize, object: isize) -> isize;
        fn DeleteObject(object: isize) -> i32;
        fn DeleteDC(hdc: isize) -> i32;
        fn GetDIBits(
            hdc: isize,
            bitmap: isize,
            start: u32,
            lines: u32,
            bits: *mut c_void,
            info: *mut BitmapInfo,
            usage: u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
        fn GlobalLock(memory: isize) -> *mut c_void;
        fn GlobalUnlock(memory: isize) -> i32;
        fn GlobalFree(memory: isize) -> isize;
        fn GetCurrentProcessId() -> u32;
    }

    /// The window in front, when this process owns it.
    pub(super) fn foreground_of_this_process() -> Option<isize> {
        // SAFETY: `GetForegroundWindow` takes nothing; the process id is written
        // into a live local.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd == 0 {
                return None;
            }
            let mut process = 0u32;
            GetWindowThreadProcessId(hwnd, &mut process);
            (process == GetCurrentProcessId()).then_some(hwnd)
        }
    }

    /// The window drawn into a bitmap: its size and its BGRA rows, bottom-up.
    pub(super) fn capture(hwnd: isize) -> Option<(u32, u32, Vec<u8>)> {
        if hwnd == 0 {
            return None;
        }
        // SAFETY: every call takes handles by value and checks them itself; the
        // rectangle and the bitmap header are live locals of the declared layout;
        // the pixel buffer holds exactly `height` rows of `width` 32-bit pixels,
        // which is what `GetDIBits` is asked to write; every object made here is
        // released on every path below.
        unsafe {
            if IsWindow(hwnd) == 0 {
                return None;
            }
            let mut rect = Rect::default();
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return None;
            }
            let side = |length: i32| {
                u32::try_from(length)
                    .ok()
                    .filter(|n| (1..=super::MAX_SIDE).contains(n))
            };
            let width = side(rect.right - rect.left)?;
            let height = side(rect.bottom - rect.top)?;
            let window_dc = GetDC(hwnd);
            if window_dc == 0 {
                return None;
            }
            let memory_dc = CreateCompatibleDC(window_dc);
            let bitmap = if memory_dc == 0 {
                0
            } else {
                CreateCompatibleBitmap(window_dc, width as i32, height as i32)
            };
            let mut pixels = None;
            if bitmap != 0 {
                let previous = SelectObject(memory_dc, bitmap);
                // the full content first (a WebView2 window composes on the GPU), then the classic way
                let drawn = PrintWindow(hwnd, memory_dc, PW_RENDERFULLCONTENT) != 0
                    || PrintWindow(hwnd, memory_dc, 0) != 0;
                // GetDIBits wants the bitmap out of every device context
                SelectObject(memory_dc, previous);
                if drawn {
                    let mut info = BitmapInfo {
                        size: 40,
                        width: width as i32,
                        height: height as i32,
                        planes: 1,
                        bit_count: 32,
                        compression: 0,
                        size_image: 0,
                        x_pels_per_meter: 0,
                        y_pels_per_meter: 0,
                        colors_used: 0,
                        colors_important: 0,
                        masks: [0; 3],
                    };
                    let mut buffer = vec![0u8; width as usize * height as usize * 4];
                    let lines = GetDIBits(
                        memory_dc,
                        bitmap,
                        0,
                        height,
                        buffer.as_mut_ptr().cast(),
                        &mut info,
                        DIB_RGB_COLORS,
                    );
                    if u32::try_from(lines).ok() == Some(height) {
                        pixels = Some(buffer);
                    }
                }
                DeleteObject(bitmap);
            }
            if memory_dc != 0 {
                DeleteDC(memory_dc);
            }
            ReleaseDC(hwnd, window_dc);
            pixels.map(|pixels| (width, height, pixels))
        }
    }

    /// `bytes` on the clipboard as a `CF_DIB`, owned by the app's window `hwnd`.
    pub(super) fn to_clipboard(hwnd: isize, bytes: &[u8]) -> bool {
        // SAFETY: the global block is `bytes.len()` long and locked while it is
        // written; once `SetClipboardData` takes it the system owns it, and it is
        // freed here only when the clipboard did not take it.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if memory == 0 {
                return false;
            }
            let target = GlobalLock(memory);
            if target.is_null() {
                GlobalFree(memory);
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast::<u8>(), bytes.len());
            GlobalUnlock(memory);
            // another program may hold the clipboard for a moment
            let mut opened = false;
            for _ in 0..10 {
                if OpenClipboard(hwnd) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if !opened {
                GlobalFree(memory);
                return false;
            }
            let placed = EmptyClipboard() != 0 && SetClipboardData(CF_DIB, memory) != 0;
            CloseClipboard();
            if !placed {
                GlobalFree(memory);
            }
            placed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    /// ⛔ The owner, 2026-12-03: the same picture in the issue and the email. It is
    /// pasted from the clipboard as a `CF_DIB`: a 40-byte header, then the rows as
    /// Windows gave them, every pixel opaque (a 32-bit picture whose alpha is 0
    /// pastes as nothing in some apps).
    #[test]
    fn a_picture_is_a_dib_every_app_can_paste() {
        let pixels = [10, 20, 30, 0, 40, 50, 60, 0, 70, 80, 90, 0, 1, 2, 3, 0];
        let out = dib(2, 2, &pixels).expect("a 2 x 2 picture");
        assert_eq!(out.len(), 40 + 16);
        assert_eq!(u32_at(&out, 0), 40, "header size");
        assert_eq!(u32_at(&out, 4), 2, "width");
        assert_eq!(u32_at(&out, 8), 2, "height: positive, rows bottom-up");
        assert_eq!(u16_at(&out, 12), 1, "planes");
        assert_eq!(u16_at(&out, 14), 32, "bits per pixel");
        assert_eq!(u32_at(&out, 16), 0, "BI_RGB");
        assert_eq!(u32_at(&out, 20), 16, "image size");
        assert_eq!(
            &out[40..],
            &[10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 1, 2, 3, 255]
        );
    }

    #[test]
    fn a_picture_of_no_size_or_the_wrong_size_is_none() {
        assert_eq!(dib(0, 2, &[]), None);
        assert_eq!(dib(2, 2, &[0; 12]), None, "fewer pixels than the size");
        assert_eq!(
            dib(MAX_SIDE + 1, 1, &vec![0; (MAX_SIDE as usize + 1) * 4]),
            None
        );
    }

    /// The window in front is a terminal's while tests run, another program's:
    /// no picture, and the clipboard is never touched.
    #[test]
    fn another_programs_window_in_front_is_no_picture() {
        assert!(!copy_foreground_window());
    }

    /// No window, no picture, and the clipboard is never touched.
    #[test]
    fn no_window_is_no_picture() {
        assert!(!copy_window(0));
        assert!(!copy_window(-1));
    }
}
