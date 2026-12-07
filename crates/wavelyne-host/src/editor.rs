//! ⛔ **Plugin editors as native child windows** — TASK-071.
//!
//! The roadmap's note is one sentence and every word of it is a decision:
//! *"The plugin's own window, parented to a Wavelyne window, position remembered
//! per project. HiDPI and per-monitor scaling handled explicitly — this is where
//! hosts usually get it wrong."*
//!
//! ## ⛔ Where the window actually lives, and why it is not a choice
//!
//! **The plugin draws in the process it was loaded into**, which is the sandbox.
//! A plugin's UI toolkit owns a message loop, a graphics context and a pile of
//! thread-local state, and none of that crosses a process boundary. So the
//! window is *created* in `wavelyne-hostproc` and *parented* to a handle Wavelyne
//! sends it — which is what [`crate::sandbox::Sandbox::open_editor`] carries.
//!
//! ⚠ **Whether the parenting works at all is a platform fact, not a preference:**
//!
//! | Platform | What happens |
//! |---|---|
//! | Windows | ⛔ `SetParent` **works across processes**. The plugin's HWND becomes a child of Wavelyne's, and it moves, clips and closes with it |
//! | Linux / X11 | ⛔ XEmbed is designed for exactly this. The plugin's window ID is reparented into Wavelyne's |
//! | macOS | ⚠ **It does not work.** An `NSView` cannot be a subview of a view in another process, and no amount of API gets round it. A sandboxed plugin on macOS gets a **window of its own**, owned by the sandbox process and ordered above Wavelyne's |
//! | Wayland | ⚠ No embedding at all, by design of the protocol. Floating, as above |
//!
//! ⛔ **That is recorded here rather than discovered on a Mac at the gate.**
//! [`Embedding::native`] is the one place the answer is decided, and
//! [`Embedding::is_child_of_host`] is what a caller asks instead of asking what
//! platform it is on.
//!
//! ## ⛔ HiDPI, and the mistake every host makes
//!
//! A plugin reports its editor size in **its own** units, and the two formats
//! disagree about what those are:
//!
//! - **CLAP `win32` and `x11` are PHYSICAL pixels.** A 800×600 editor on a
//!   200 % display is 800×600 device pixels and Wavelyne must *not* multiply.
//! - **CLAP `cocoa` is LOGICAL points.** The same editor is 1600×1200 device
//!   pixels and the OS does the multiplying.
//! - **VST 3 `IPlugView::getSize` is physical** on Windows and X11 and logical
//!   on macOS, i.e. the same split.
//!
//! ⚠ **The mistake is applying the scale twice** — once because the plugin
//! reported physical and the host assumed logical, and once more because the
//! windowing layer scales the child. That is the host whose plugin windows are
//! enormous on a 4K laptop. [`Placement::physical_size`] and
//! [`Placement::logical_size`] are the two answers and the conversion happens in
//! exactly one place.
//!
//! ## ⛔ A window restored onto a display you have unplugged
//!
//! `Live-To-Do.md`'s multi-window matrix has the row already: *"a window
//! restored onto a display you have unplugged. That is unreachable, and
//! restarting is the fix a producer reaches for."* [`Placement::clamped_to`] is
//! why it does not happen — a remembered position that no longer intersects any
//! monitor is moved to the primary one rather than being obeyed.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::id::DeviceId;

/// The smallest a plugin editor may be drawn.
///
/// ⚠ A plugin that reports a zero or negative size is broken, and a zero-sized
/// window is one a producer cannot find, cannot move and cannot close.
pub const MIN_EDITOR_SIZE: i32 = 64;

/// The largest a plugin editor may be drawn.
///
/// ⛔ A bound before an allocation on somebody else's number. Sixteen thousand
/// pixels is larger than any real display wall and far short of a window that
/// costs a gigabyte of backing store.
pub const MAX_EDITOR_SIZE: i32 = 16_384;

/// How a plugin's window relates to Wavelyne's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Embedding {
    /// ⛔ The plugin's window is a **child** of a Wavelyne window — Windows, X11.
    ///
    /// It moves with it, clips to it and closes with it.
    Child,
    /// ⚠ The plugin's window is its **own**, ordered above Wavelyne's — macOS,
    /// Wayland. It does not move with the host window and it needs its own
    /// close handling.
    Floating,
}

impl Embedding {
    /// ⛔ **The one place the platform question is answered.**
    #[must_use]
    pub fn native() -> Self {
        // ⚠ `cfg!` rather than `#[cfg]`, so every branch is type-checked on
        // every platform and a change here cannot compile on Windows and break
        // the macOS runner.
        if cfg!(target_os = "windows") || cfg!(target_os = "linux") {
            Self::Child
        } else {
            Self::Floating
        }
    }

    /// ⛔⛔ **WHETHER A PLUGIN'S EDITOR CAN BE SHOWN AT ALL YET.**
    ///
    /// ▶ **`false`, and the honesty is the point.** Traced on 2026-09-04 with
    /// `WAVELYNE_TRACE_EDITOR=1` against `Soundlab CL-2A`, every VST 3 call
    /// succeeded — `createView` gave a view, `isPlatformTypeSupported` said yes,
    /// `attached` returned 0, and the plugin asked for **1428×458**. And nothing
    /// appeared, because of three things this product has not built:
    ///
    /// 1. ⛔ **No message pump.** `wavelyne-hostproc`'s only loop is the stdio one
    ///    in `run()`, blocked in `read_frame`. There is no `GetMessage` or
    ///    `DispatchMessage` anywhere in the product, so the view never paints.
    /// 2. ⛔ **The parent was Wavelyne's MAIN window**, whose whole client area is
    ///    covered by the WebView — so the view sat behind the interface.
    /// 3. ⛔⛔ **And that window belongs to another process.** Parenting across a
    ///    process boundary attaches the two input queues, so Wavelyne's UI thread
    ///    waited on a queue nobody services: **the DAW froze**, and had to be
    ///    killed.
    ///
    /// ⚠ **A refusal a producer can read beats a hang they cannot.** Until the
    /// sandbox owns a top-level window with a pump of its own, `Open` says what
    /// is missing instead of taking the application down with it. ▶ TASK-100.
    #[must_use]
    pub fn can_show_editors() -> bool {
        // ✅ **TASK-100 built the two missing halves**: the sandbox owns a
        // top-level window of its own, and `hostwindow::pump` drains its
        // messages on every protocol frame — so the view paints, and Wavelyne is
        // never in the window chain and can never be frozen by a plugin.
        cfg!(windows)
    }

    /// Whether the plugin's window is inside a Wavelyne window.
    #[must_use]
    pub fn is_child_of_host(self) -> bool {
        matches!(self, Self::Child)
    }

    /// Whether the plugin reports its editor size in **physical** pixels.
    ///
    /// ⚠ `false` only on macOS, where the OS scales and the numbers are points.
    #[must_use]
    pub fn reports_physical_pixels() -> bool {
        !cfg!(target_os = "macos")
    }
}

/// One display, as the windowing layer describes it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Monitor {
    /// Its left edge in the virtual desktop, in physical pixels.
    pub x: i32,
    /// Its top edge in the virtual desktop, in physical pixels.
    pub y: i32,
    /// Its width in physical pixels.
    pub width: i32,
    /// Its height in physical pixels.
    pub height: i32,
    /// ⛔ **Its own** scale factor. Per-monitor, not per-machine: a laptop at
    /// 200 % beside an external at 100 % is the ordinary case, not the exotic
    /// one.
    pub scale: f64,
    /// Whether it is the primary display.
    pub primary: bool,
}

impl Monitor {
    /// Whether a rectangle overlaps this monitor at all.
    #[must_use]
    pub fn intersects(&self, x: i32, y: i32, width: i32, height: i32) -> bool {
        x < self.x + self.width
            && x + width > self.x
            && y < self.y + self.height
            && y + height > self.y
    }
}

/// Where and how big a plugin's editor was left.
///
/// ⛔ **Remembered per project and per device**, which is what the roadmap asks
/// for: the same plugin on two tracks of the same session opens in two places,
/// and a different session remembers its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Placement {
    /// Left edge, in physical pixels on the virtual desktop.
    pub x: i32,
    /// Top edge, in physical pixels on the virtual desktop.
    pub y: i32,
    /// ⛔ Width **as the plugin reported it** — see [`Self::scale`].
    pub width: i32,
    /// ⛔ Height **as the plugin reported it**.
    pub height: i32,
    /// The scale factor of the monitor it was on when it was measured.
    ///
    /// ⚠ Stored so a window remembered on a 200 % display and reopened on a
    /// 100 % one is the same *apparent* size rather than half of it.
    pub scale: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
            scale: 1.0,
        }
    }
}

impl Placement {
    /// A placement from a size the plugin just reported, on a given monitor.
    #[must_use]
    pub fn from_reported(width: i32, height: i32, monitor: &Monitor) -> Self {
        Self {
            // ⚠ Centred on the monitor rather than at its origin. A window at
            // (0, 0) on a multi-monitor desktop lands in the top-left corner of
            // whichever display is leftmost, which is often not this one.
            x: monitor.x + (monitor.width - width.clamp(MIN_EDITOR_SIZE, MAX_EDITOR_SIZE)) / 2,
            y: monitor.y + (monitor.height - height.clamp(MIN_EDITOR_SIZE, MAX_EDITOR_SIZE)) / 2,
            width: width.clamp(MIN_EDITOR_SIZE, MAX_EDITOR_SIZE),
            height: height.clamp(MIN_EDITOR_SIZE, MAX_EDITOR_SIZE),
            scale: monitor.scale,
        }
    }

    /// ⛔ **The size in DEVICE pixels**, whatever the plugin's units were.
    ///
    /// On Windows and X11 the plugin already reported physical pixels and this
    /// is the identity. On macOS it reported points and the scale applies.
    #[must_use]
    pub fn physical_size(&self, monitor_scale: f64) -> (i32, i32) {
        if Embedding::reports_physical_pixels() {
            (self.width, self.height)
        } else {
            let scale = if monitor_scale.is_finite() && monitor_scale > 0.0 {
                monitor_scale
            } else {
                1.0
            };
            (
                scale_dimension(self.width, scale),
                scale_dimension(self.height, scale),
            )
        }
    }

    /// ⛔ **The size in LOGICAL units**, whatever the plugin's units were.
    #[must_use]
    pub fn logical_size(&self, monitor_scale: f64) -> (i32, i32) {
        let scale = if monitor_scale.is_finite() && monitor_scale > 0.0 {
            monitor_scale
        } else {
            1.0
        };
        if Embedding::reports_physical_pixels() {
            (
                scale_dimension(self.width, 1.0 / scale),
                scale_dimension(self.height, 1.0 / scale),
            )
        } else {
            (self.width, self.height)
        }
    }

    /// ⛔ **A remembered position that is no longer on any display comes back.**
    ///
    /// A window restored onto a monitor that has been unplugged is unreachable,
    /// and restarting is the fix a producer reaches for — `Live-To-Do.md` has
    /// the row. This moves it to the primary display instead.
    ///
    /// ⚠ It also handles the *partial* case: a window whose title bar is off the
    /// top of a display is one that cannot be dragged back, so an overlap of
    /// less than a title bar's worth counts as off-screen.
    #[must_use]
    pub fn clamped_to(&self, monitors: &[Monitor]) -> Self {
        const GRAB_MARGIN: i32 = 32;
        let visible = monitors.iter().any(|monitor| {
            monitor.intersects(
                self.x,
                self.y,
                self.width.max(GRAB_MARGIN),
                GRAB_MARGIN.min(self.height),
            )
        });
        if visible {
            return *self;
        }
        let Some(home) = monitors
            .iter()
            .find(|monitor| monitor.primary)
            .or_else(|| monitors.first())
        else {
            // ⚠ No monitors at all is a headless machine or a display asleep
            // mid-query. The origin is as good an answer as there is, and it is
            // better than obeying a position that is certainly wrong.
            return Self {
                x: 0,
                y: 0,
                ..*self
            };
        };
        Self::from_reported(self.width, self.height, home)
    }

    /// Whether these numbers could describe a window a producer can see.
    #[must_use]
    pub fn is_plausible(&self) -> bool {
        (MIN_EDITOR_SIZE..=MAX_EDITOR_SIZE).contains(&self.width)
            && (MIN_EDITOR_SIZE..=MAX_EDITOR_SIZE).contains(&self.height)
            && self.scale.is_finite()
            && self.scale > 0.0
    }
}

/// Multiply a dimension by a scale, staying inside the bounds.
fn scale_dimension(value: i32, scale: f64) -> i32 {
    let scaled = f64::from(value) * scale;
    if !scaled.is_finite() {
        return MIN_EDITOR_SIZE;
    }
    let rounded = scaled.round();
    if rounded > f64::from(MAX_EDITOR_SIZE) {
        MAX_EDITOR_SIZE
    } else if rounded < f64::from(MIN_EDITOR_SIZE) {
        MIN_EDITOR_SIZE
    } else {
        rounded as i32
    }
}

/// ⛔ **Where every editor in one project was left.**
///
/// ⚠ Per project, and it belongs beside the project rather than in global
/// preferences: opening a different session must not move the windows of the
/// one that is open.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorLayout {
    /// One placement per device, by its project id.
    ///
    /// ⚠ **No `#[ts(type = …)]` here.** `type` writes the TypeScript text
    /// verbatim and generates no import, so the binding referred to a
    /// `Placement` the file had never heard of and `tsc` rejected it — the same
    /// trap `wavelyne_project::track::DeviceChain` carries a note about. Letting
    /// `ts-rs` derive the map keeps the dependency tracking that writes the
    /// import line.
    pub placements: HashMap<DeviceId, Placement>,
}

impl EditorLayout {
    /// Where an editor should open, clamped to what is actually plugged in.
    ///
    /// ⚠ `reported` is the plugin's own size, used when this device has never
    /// been opened in this project before.
    #[must_use]
    pub fn opening_at(
        &self,
        device: DeviceId,
        reported: (i32, i32),
        monitors: &[Monitor],
    ) -> Placement {
        let home = monitors
            .iter()
            .find(|monitor| monitor.primary)
            .or_else(|| monitors.first())
            .copied()
            .unwrap_or(Monitor {
                x: 0,
                y: 0,
                width: 1_920,
                height: 1_080,
                scale: 1.0,
                primary: true,
            });
        match self.placements.get(&device) {
            Some(remembered) if remembered.is_plausible() => remembered.clamped_to(monitors),
            // ⚠ A remembered placement that is *not* plausible is discarded
            // rather than repaired. It came out of a file, and a file is
            // untrusted.
            _ => Placement::from_reported(reported.0, reported.1, &home),
        }
    }

    /// Remember where an editor was left.
    ///
    /// ⚠ Implausible values are refused rather than stored, so a broken plugin
    /// cannot write a window nobody can find into the project.
    pub fn remember(&mut self, device: DeviceId, placement: Placement) -> bool {
        if !placement.is_plausible() {
            return false;
        }
        self.placements.insert(device, placement);
        true
    }

    /// Forget one device's window — when the device is removed.
    pub fn forget(&mut self, device: DeviceId) -> bool {
        self.placements.remove(&device).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary() -> Monitor {
        Monitor {
            x: 0,
            y: 0,
            width: 1_920,
            height: 1_080,
            scale: 1.0,
            primary: true,
        }
    }

    fn second() -> Monitor {
        Monitor {
            x: 1_920,
            y: 0,
            width: 2_560,
            height: 1_440,
            scale: 2.0,
            primary: false,
        }
    }

    #[test]
    fn the_platform_decides_the_embedding_in_one_place() {
        let embedding = Embedding::native();
        if cfg!(target_os = "macos") {
            assert_eq!(
                embedding,
                Embedding::Floating,
                "an NSView cannot be a subview of a view in another process"
            );
            assert!(!embedding.is_child_of_host());
        } else {
            assert_eq!(embedding, Embedding::Child);
            assert!(embedding.is_child_of_host());
        }
    }

    #[test]
    fn a_new_editor_opens_centred_on_its_monitor_rather_than_at_the_origin() {
        let placement = Placement::from_reported(800, 600, &second());
        assert_eq!(placement.x, 1_920 + (2_560 - 800) / 2);
        assert_eq!(placement.y, (1_440 - 600) / 2);
        assert!((placement.scale - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn an_absurd_reported_size_is_clamped_rather_than_believed() {
        let huge = Placement::from_reported(i32::MAX, -4, &primary());
        assert_eq!(huge.width, MAX_EDITOR_SIZE);
        assert_eq!(huge.height, MIN_EDITOR_SIZE);
        assert!(huge.is_plausible());
    }

    #[test]
    fn the_scale_is_applied_exactly_once() {
        // ⛔ The mistake every host makes: multiplying by the scale when the
        // plugin already reported device pixels. On Windows and X11 the
        // physical size IS what the plugin said.
        let placement = Placement {
            width: 800,
            height: 600,
            ..Placement::default()
        };
        let (width, height) = placement.physical_size(2.0);
        if cfg!(target_os = "macos") {
            assert_eq!((width, height), (1_600, 1_200), "cocoa reports points");
        } else {
            assert_eq!(
                (width, height),
                (800, 600),
                "win32 and x11 report device pixels and must not be scaled again"
            );
        }
    }

    #[test]
    fn logical_and_physical_are_inverses_at_any_scale() {
        let placement = Placement {
            width: 800,
            height: 600,
            ..Placement::default()
        };
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let (physical_width, _) = placement.physical_size(scale);
            let (logical_width, _) = placement.logical_size(scale);
            let ratio = f64::from(physical_width) / f64::from(logical_width);
            assert!(
                (ratio - scale).abs() < 0.02,
                "at {scale}: {physical_width} physical over {logical_width} logical"
            );
        }
    }

    #[test]
    fn a_scale_of_zero_does_not_produce_a_window_of_nothing() {
        let placement = Placement {
            width: 800,
            height: 600,
            ..Placement::default()
        };
        let (width, height) = placement.physical_size(0.0);
        assert!(width >= MIN_EDITOR_SIZE && height >= MIN_EDITOR_SIZE);
        let (width, height) = placement.physical_size(f64::NAN);
        assert!(width >= MIN_EDITOR_SIZE && height >= MIN_EDITOR_SIZE);
    }

    #[test]
    fn a_window_on_a_display_that_has_been_unplugged_comes_back() {
        // ⛔ `Live-To-Do.md`'s row: unreachable, and restarting is the fix a
        // producer reaches for.
        let remembered = Placement {
            x: 3_000,
            y: 700,
            width: 800,
            height: 600,
            scale: 2.0,
        };
        let back = remembered.clamped_to(&[primary()]);
        assert!(
            primary().intersects(back.x, back.y, back.width, back.height),
            "{back:?}"
        );
    }

    #[test]
    fn a_window_on_a_display_that_is_still_there_is_left_alone() {
        let remembered = Placement {
            x: 2_400,
            y: 300,
            width: 800,
            height: 600,
            scale: 2.0,
        };
        assert_eq!(remembered.clamped_to(&[primary(), second()]), remembered);
    }

    #[test]
    fn a_window_whose_title_bar_is_off_the_top_is_treated_as_unreachable() {
        // ⚠ It overlaps the desktop — but only below the point a pointer could
        // grab it, which is the same as not being there.
        let remembered = Placement {
            x: 200,
            y: -400,
            width: 800,
            height: 600,
            scale: 1.0,
        };
        let back = remembered.clamped_to(&[primary()]);
        assert!(back.y >= 0, "{back:?}");
    }

    #[test]
    fn with_no_monitors_at_all_the_origin_is_the_answer() {
        let remembered = Placement {
            x: 9_000,
            y: 9_000,
            ..Placement::default()
        };
        let back = remembered.clamped_to(&[]);
        assert_eq!((back.x, back.y), (0, 0));
    }

    #[test]
    fn a_placement_is_remembered_per_device_and_per_project() {
        let mut layout = EditorLayout::default();
        let first = DeviceId::new();
        let other = DeviceId::new();
        let monitors = [primary(), second()];

        let opened = layout.opening_at(first, (800, 600), &monitors);
        assert!(layout.remember(first, opened));

        let moved = Placement {
            x: 2_100,
            y: 100,
            ..opened
        };
        assert!(layout.remember(first, moved));
        assert_eq!(layout.opening_at(first, (800, 600), &monitors), moved);

        // ⚠ The same plugin on another device opens where a new one would.
        let fresh = layout.opening_at(other, (800, 600), &monitors);
        assert_ne!(fresh, moved);
    }

    #[test]
    fn an_implausible_remembered_placement_is_discarded_rather_than_repaired() {
        // ⛔ It came out of a file, and a file is untrusted.
        let mut layout = EditorLayout::default();
        let device = DeviceId::new();
        layout.placements.insert(
            device,
            Placement {
                x: 0,
                y: 0,
                width: 0,
                height: -1,
                scale: 0.0,
            },
        );
        let opened = layout.opening_at(device, (800, 600), &[primary()]);
        assert!(opened.is_plausible(), "{opened:?}");
        assert_eq!(opened.width, 800);
    }

    #[test]
    fn a_broken_plugin_cannot_write_a_window_nobody_can_find() {
        let mut layout = EditorLayout::default();
        let device = DeviceId::new();
        assert!(!layout.remember(
            device,
            Placement {
                width: 0,
                height: 0,
                ..Placement::default()
            }
        ));
        assert!(layout.placements.is_empty());
    }

    #[test]
    fn removing_a_device_forgets_its_window() {
        let mut layout = EditorLayout::default();
        let device = DeviceId::new();
        layout.remember(device, Placement::default());
        assert!(layout.forget(device));
        assert!(!layout.forget(device));
    }

    #[test]
    fn a_layout_round_trips_through_the_project_file() {
        let mut layout = EditorLayout::default();
        let device = DeviceId::new();
        layout.remember(
            device,
            Placement {
                x: 100,
                y: 200,
                width: 640,
                height: 480,
                scale: 1.5,
            },
        );
        let json = serde_json::to_string(&layout).expect("serialises");
        let back: EditorLayout = serde_json::from_str(&json).expect("round trips");
        assert_eq!(back, layout);
    }
}
