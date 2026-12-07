//! ⛔⛔ **THE MACOS SPLASH, IN PUBLIC APPKIT — TASK-134A, § F-21.**
//!
//! ▶ Owner's decision, 2026-08-25: *"I want that feature to hit by the time it
//! gets to `v1.0.0b`, not just in `v1.8.0` after the product's been out a few
//! months."*
//!
//! # ⛔ What this replaces, and what was actually private
//!
//! ⚠ **`NSWindow.isOpaque = false` is public and always was.** The private call
//! was `_setDrawsBackground` on `WKWebView`, which is how Tauri stops a
//! *webview* painting its own background — and anything placed **inside** the
//! page sits above that layer and cannot avoid it. So there was no way to keep
//! the webview splash and lose the private API: removing the webview from the
//! splash is the only thing that removes the call.
//!
//! ⛔ That is what this module is. There is no `WKWebView` in the macOS splash
//! any more, `macos-private-api` is gone from `src-tauri/Cargo.toml`, and
//! `app.macOSPrivateApi` is gone from `tauri.conf.json`.
//!
//! ⚠ **Why it had to happen before the beta, and not after.** A private call is
//! a call Apple can remove in a point release. If it went while the beta was in
//! testers' hands, the splash would paint an opaque rectangle over the desktop
//! on every Mac — a support incident nobody can fix remotely, during the one
//! phase whose whole purpose is external feedback.
//!
//! ⚠ It is also a cold-start win: the splash exists to cover the first paint and
//! it used to cost a second `WKWebView` to do it. A native window needs no web
//! engine, so the thing covering the delay stops contributing to it.
//!
//! # ⛔ Windows and Linux keep the webview splash
//!
//! Two implementations of one screen is a real cost and it is only worth paying
//! where the private API is. ⛔ **`splash.window.test.ts` holds the schedule for
//! all three platforms** — [`PLAY_MS`] and [`LEAVE_MS`] here are
//! pinned to `window.css`'s `--leap-hold` and `--leap-duration` by that gate, so
//! the two implementations cannot drift into two different lengths of splash.
//!
//! # ⚠⚠ WHAT HAS AND HAS NOT BEEN VERIFIED — READ BEFORE TRUSTING THIS
//!
//! | | |
//! |---|---|
//! | ✅ **It compiles for `aarch64-apple-darwin`** | `cargo check --target aarch64-apple-darwin`, which type-checks every AppKit and Core Animation call here. ⚠ The AppKit bindings are pure Rust, so this works from Windows; the rest of the workspace does not cross-check because `coreaudio-sys` wants the macOS SDK headers |
//! | ⛔ **Nobody has SEEN it** | No CI job on this project runs macOS without a manual dispatch, and a transparent window over a desktop is not something a headless runner can photograph. `Live-To-Do.md` carries the row |
//!
//! ⛔ **The four things to look at on a real Mac**, in the order they break:
//! the window is genuinely transparent (no white or black rectangle); the
//! figure leaps once and holds; it sits above full-screen spaces; and it closes
//! rather than being left behind when the application window appears.

// ⛔ **`unsafe` is allowed in this file and nowhere near it**, which is the
// workspace rule: every site opts in at file level with a written reason.
//
// ▶ The reason: AppKit is an Objective-C API. Every call below is a message
// send, and `objc2` models that as `unsafe` wherever the framework's own
// contract — main-thread affinity, object lifetimes, the generic type of an
// `NSArray` — is something the Rust type system cannot check for us. ⚠ Each
// individual `unsafe` block below still carries what it is asserting.
#![allow(unsafe_code)]
// ⛔ **On Windows and Linux the arc has no caller, and that is the design.**
// `show` is gated and `main.rs` only reaches it on macOS — but the maths, the
// constants and their tests compile here on purpose, so that `cargo test`
// actually runs them somewhere other than a machine nobody has. Without this
// the file is dead code on two platforms out of three and `-D warnings` stops
// the build.
//
// ⚠ It is scoped to `not(macos)`: on macOS an unused constant here is a real
// finding, and this must not hide it.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

// ⛔⛔ **THE MODULE COMPILES EVERYWHERE; ONLY THE APPKIT HALF IS macOS-ONLY.**
//
// ▶ The obvious shape — `#[cfg(target_os = "macos")] mod splash_macos;` in
// `main.rs` — was the first one, and it put the **only part of this file a test
// can reach** behind a `cfg` that is false on every machine this project is
// developed and gated on. The arc's shape would have been checked by nobody
// until somebody dispatched the macOS job by hand, which is this project's
// signature defect wearing a platform attribute.
//
// ⚠ So the maths, the constants and their tests build on Windows and Linux too.
// Everything that needs a framework is gated, one item at a time.
#[cfg(target_os = "macos")]
use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
#[cfg(target_os = "macos")]
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSImage, NSImageScaling, NSImageView, NSScreen, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
#[cfg(target_os = "macos")]
use objc2_foundation::{NSArray, NSData, NSNumber, NSPoint, NSRect, NSSize, NSString};
#[cfg(target_os = "macos")]
use objc2_quartz_core::{kCAFillModeBoth, CAKeyframeAnimation, CALayer, CAMediaTiming};

// ⛔⛔ **WHY `msg_send!` AND NOT THE TYPED WRAPPERS BELOW.**
//
// ▶ `ci.yml`'s macOS job is the FIRST real compile this file has ever had, and
// it failed on four counts: `setBeginTime`, `setDuration` and `layer` were "not
// found", and `CACurrentMediaTime` was missing from the crate. ⚠ The Cargo
// features are right (`CAMediaTiming`, `CAAnimation`, `NSView`, `NSControl`,
// `NSCell` are all enabled) and `CAMediaTiming` is imported — so which typed
// surface objc2 0.3.2 exposes for a protocol method is not something this
// machine can determine, and guessing costs a whole macOS run per attempt.
//
// ✅ `msg_send!` is the message send those wrappers generate. It resolves at
// runtime through the Objective-C runtime rather than through Rust trait
// lookup, so it compiles whatever the binding surface turns out to be.
#[cfg(target_os = "macos")]
use objc2::msg_send;

// ⛔ `CACurrentMediaTime` is a C function in QuartzCore, and it was not reachable
// as `objc2_quartz_core::CACurrentMediaTime` despite the `CABase` feature.
// ▶ Declared directly against the framework, which cannot depend on a binding's
// re-export decisions. ⚠ The framework is already linked — this file is full of
// QuartzCore types.
#[cfg(target_os = "macos")]
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}

/// How long the figure stands still before it jumps.
///
/// ⛔ **Pinned to `window.css`'s `--leap-hold` by `splash.window.test.ts`.** One
/// schedule, three files; a splash that is 320 ms shorter on macOS than
/// ⛔⛔ **HOW LONG THE LOGO PLAYS, IN MILLISECONDS.**
///
/// ▶ **Two loops of `splash.gif`: the Freally intro's two sweeps of 2 s** (TASK-1342, the owner
/// 2026-12-04: the website's scanner over the icon, *"2 times … 2 seconds for each one"*,
/// silent, first run only). `scripts/make-splash-assets.mjs` renders the intro kit's band into
/// one 2 s sweep (25 frames of 80 ms) and this window loops it twice: the same intro the page
/// plays everywhere else. `main.rs`'s macOS `open_splash` hands over at this plus `LEAVE_MS`;
/// `splash.window.test.ts` holds it to the kit's `SCAN_MS`. ⚠ It was 3900, two loops of the old
/// 1.95 s logo animation.
///
/// ⚠ **It replaced `LEAP_HOLD_MS` and `LEAP_DURATION_MS`** on 2026-09-17. The
/// splash used to stand still for 320 ms and then jump for 2200; a GIF has no
/// hold and no jump, so there is one number instead of two.
pub const PLAY_MS: u64 = 4000;

/// How long the figure takes to fade once it has landed.
///
/// ⛔ **Pinned to `window.css`'s exit and to `SPLASH_MS` in `main.rs`.** Without
/// it the native splash vanished between one frame and the next while the
/// webview one faded — and on macOS this window is also the *only* clock, so a
/// missing fade is 420 ms the application window appears too early into.
pub const LEAVE_MS: u64 = 420;

// ⛔⛔ **THE ARC'S THREE TERMS AND THE APEX EXPONENT WERE HERE, AND THEY ARE
// GONE.** ▶ `arc(u) = 51 − 17u − 78·sin(πu)` and its time remap were this
// file's copy of `window.css`'s hand-authored leap, sampled by a gate that
// compared the two. A GIF has no curve to port, so both constants and the gate
// went with the artwork on 2026-09-17. ⚠ Their doc comments did NOT — three
// `///` blocks stayed behind attached to nothing, which is `empty_line_after_doc_comments`
// and a `-D warnings` build failure on macOS. This comment is what is left of
// them, deliberately a `//` so it documents the absence rather than the next item.

/// ⛔⛔ **THE LOGO'S SIZE ON SCREEN, IN POINTS.**
///
/// ▶ `.wavelyne-splash-logo` in `window.css` draws it at 300 x 300 and this
/// is the same number for the same reason: the artwork IS 300 x 300, and
/// drawing it larger resamples a raster the owner supplied.
///
/// ⚠ **It was `1.17`, a FRACTION of the window's height** — the figure was laid
/// out at 117 % and scaled up from 0.13 by the jump, ending at 234 % and
/// cropped by the screen's edge. A GIF is not scaled at all, so a fraction here
/// would have drawn a 300 px logo across the whole display.
const LOGO_POINTS: f64 = 300.0;

/// ⚠ **Twenty-one samples across the fade.** ▶ It was matched to the
/// stylesheet's key frame count so a gate could compare the two curves sample
/// for sample; that gate and those curves are gone, and what is left is a
/// linear opacity ramp, for which twenty-one points is simply smooth.
const STEPS: usize = 20;

/// The splash window, alive until it is [`closed`](Splash::close).
#[cfg(target_os = "macos")]
pub struct Splash {
    window: Retained<NSWindow>,
}

/// ⛔ **One sampled key-frame animation, built from a curve.**
///
/// `path` is the Core Animation key path, `begin` and `duration` are seconds,
/// and `sample` is evaluated at `STEPS + 1` points across `0.0..=1.0`.
///
/// ⚠ **Three animations were three copies of this before**, which is how the
/// scale came to be missing: adding it meant repeating twenty lines of
/// `NSNumber` marshalling and an `unsafe` block, so it was not added at all.
///
/// ⚠ Returns `None` only if Core Animation hands back an array that is not an
/// `NSArray`, which cannot happen — but it is a `downcast` and this file does
/// not assert its way past framework boundaries.
#[cfg(target_os = "macos")]
fn keyframes(
    path: &str,
    begin: f64,
    duration: f64,
    sample: impl Fn(f64) -> f64,
) -> Option<Retained<CAKeyframeAnimation>> {
    let animation = CAKeyframeAnimation::animationWithKeyPath(Some(&NSString::from_str(path)));

    let mut values: Vec<Retained<NSNumber>> = Vec::with_capacity(STEPS + 1);
    let mut times: Vec<Retained<NSNumber>> = Vec::with_capacity(STEPS + 1);
    for step in 0..=STEPS {
        #[allow(clippy::cast_precision_loss)]
        let t = step as f64 / STEPS as f64;
        values.push(NSNumber::new_f64(sample(t)));
        times.push(NSNumber::new_f64(t));
    }
    let value_array = NSArray::from_retained_slice(&values);
    let time_array = NSArray::from_retained_slice(&times);

    // SAFETY: `setValues:` is typed as an untyped `NSArray` because Core
    // Animation cannot say what is in it. These are `NSNumber`s, which is what
    // every key path this file uses expects.
    unsafe {
        animation.setValues(Some(value_array.downcast_ref::<NSArray>()?));
        animation.setKeyTimes(Some(&time_array));
    }

    // ⚠ `CFTimeInterval` is `f64`. Both are `CAMediaTiming` protocol methods —
    // see the note beside the imports for why they go through `msg_send!`.
    unsafe {
        let start: f64 = CACurrentMediaTime() + begin;
        let _: () = msg_send![&*animation, setBeginTime: start];
        let _: () = msg_send![&*animation, setDuration: duration];
    }

    // ⛔ `Both` plus `removedOnCompletion = false` is what makes the figure
    // **stay put before the fade and after it**. Without them Core
    // Animation snaps the layer back to its model position the instant the
    // animation ends, so the figure would appear at the bottom, jump, and
    // teleport back — which is the shape of the bug § F-21's amendment was
    // written to prevent in the CSS version.
    //
    // SAFETY: `kCAFillModeBoth` is an `extern static` — reading one is unsafe
    // because the Rust type system cannot vouch for a symbol the linker
    // supplies. It is a constant `NSString` Core Animation has exported since
    // 10.5.
    animation.setFillMode(unsafe { kCAFillModeBoth });
    animation.setRemovedOnCompletion(false);
    Some(animation)
}

/// ⛔ **Opens the transparent splash window and plays the logo.**
///
/// `figure` is the splash artwork as **GIF** bytes — `src/assets/splash/splash.gif`,
/// which is the same file the webview loads on every other platform, copied
/// there at build time by `scripts/make-splash-assets.mjs`.
///
/// ⚠ **It said PNG, and it was true until 2026-09-17.** The still-frame PNGs
/// this used to take are gone; `setAnimates` below is what plays the frames,
/// and it does nothing at all to a single-frame image.
///
/// ⚠ Returns `None` rather than panicking on every failure it can meet: not on
/// the main thread, no screen, artwork that will not decode. A splash that does
/// not appear is a cosmetic loss; a splash that takes the process down on
/// launch is the worst bug this application could have.
#[cfg(target_os = "macos")]
pub fn show(figure: &[u8]) -> Option<Splash> {
    // ⛔ **AppKit is main-thread-only and `MainThreadMarker` is how that is
    // checked rather than assumed.** `None` here means somebody called this
    // from a worker, and the honest answer is no splash — not a crash inside
    // AppKit two frames later.
    let mtm = MainThreadMarker::new()?;

    // ⛔⛔ **THE WHOLE DISPLAY, AND THAT IS NOT A DETAIL.**
    //
    // ▶ `main.rs` states the rule: the figure ends larger than the screen, so it
    // *has* to be cropped — and "a window smaller than the display would crop it
    // against the window's own edge, which is a hard straight line down the
    // middle of the user's desktop with nothing to explain it."
    //
    // ⚠ This window used to be `0.62 × height` square. The figure was drawn at
    // full size inside it and then translated by 51 % of it, so half the figure
    // was cut off against an invisible box in the middle of the desktop, in the
    // exact shape that comment forbids.
    let frame = NSScreen::mainScreen(mtm)?.frame();

    // SAFETY: a plain designated initialiser on a freshly allocated NSWindow,
    // on the main thread, with the screen's own frame.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            // ⛔ Borderless: no title bar, no traffic lights, nothing to press.
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // ⛔ **Not released on close** (Gemini's review, S-9): a window made in code
    // releases itself when closed, and `Splash::close` drops the `Retained`
    // after `close()` — a second release of a freed window, a crash on launch.
    // SAFETY: a plain setter on the window just made, on the main thread.
    unsafe { window.setReleasedWhenClosed(false) };

    // ⛔⛔ **THESE THREE LINES ARE THE WHOLE POINT OF THE TASK.** All public,
    // all available since 10.0, and together they are the transparent window
    // that `_setDrawsBackground` was being used to fake.
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(false);

    // ⚠ A splash is a picture, not a control. It must never take a click that
    // was meant for whatever is behind it.
    window.setIgnoresMouseEvents(true);
    // ⚠ `NSFloatingWindowLevel` is 3. It is above ordinary windows and below
    // the menu bar, which is where a title card belongs.
    window.setLevel(3);
    // ⚠ So it appears over whichever space the producer is on, including a
    // full-screen one — otherwise launching Wavelyne from a full-screen app
    // shows a splash on a desktop nobody is looking at.
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );

    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(figure))?;

    // ⛔ **Laid out at the size it is drawn at.** ▶ Nothing scales it any
    // more: the jump that grew a raster from 0.13 to 2.0 is gone, so there is no
    // re-rasterisation to avoid and no end-size to lay out for.
    //
    // ⚠ The aspect ratio comes from the artwork rather than being assumed
    // square. `None` on a zero-height image: an asset that decoded to nothing is
    // not something to divide by.
    let intrinsic = image.size();
    if intrinsic.height <= 0.0 {
        return None;
    }
    // ⚠ The aspect ratio comes from the artwork rather than being assumed
    // square, so a logo that is not 1:1 is letterboxed rather than stretched.
    let height = LOGO_POINTS;
    let width = height * intrinsic.width / intrinsic.height;

    let view = NSImageView::imageViewWithImage(&image, mtm);
    view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    // [X2] **THIS IS WHAT PLAYS THE LOGO.** [!] An `NSImageView` holding an
    // animated GIF shows its FIRST FRAME and nothing else until `animates` is
    // set -- so without this line the Mac splash is a still picture for 3.9
    // seconds and nobody on Windows or Linux can see that it is.
    view.setAnimates(true);
    // ⚠ Centred in the window, because the scale below is about the layer's own
    // centre (`anchorPoint` is 0.5, 0.5) — which is what CSS's
    // `translate(-50%, -50%) scale(…)` means.
    view.setFrame(NSRect::new(
        NSPoint::new(
            (frame.size.width - width) / 2.0,
            (frame.size.height - height) / 2.0,
        ),
        NSSize::new(width, height),
    ));
    // ⛔ Core Animation needs a layer to animate, and an `NSView` has none
    // until it is asked for one.
    view.setWantsLayer(true);

    // ⚠ `-[NSView layer]` returns nil until `setWantsLayer:` has been called,
    // which the line above does. Same reason for `msg_send!` as the setters.
    let layer: Option<Retained<CALayer>> = unsafe { msg_send![&*view, layer] };
    if let Some(layer) = layer {
        #[allow(clippy::cast_precision_loss)]
        let play = PLAY_MS as f64 / 1000.0;
        #[allow(clippy::cast_precision_loss)]
        let leave = LEAVE_MS as f64 / 1000.0;

        // ⛔⛔ **NOTHING ANIMATES THE LOGO HERE. THE GIF DOES THAT ITSELF.**
        //
        // ▶ This block used to attach two `CAKeyframeAnimation`s sampled from
        // `arc(u) = 51 - 17u - 78*sin(pi*u)` and `scale(u) = 0.1333 * 15^u` --
        // the stylesheet's curves, reimplemented in Core Animation because
        // macOS draws this window natively. A test sampled both sides to prove
        // they had not drifted apart.
        //
        // ⚠ Owner, 2026-09-17: the splash is now `splash.gif`, played twice.
        // `NSImageView` animates a GIF from its own frame delays, so both curve
        // implementations and the gate over them are DELETED rather than
        // ported. What is left is the fade, which the GIF does not do.

        // ⚠ **The exit, on the layer's opacity.** `main.rs` hands over at
        // `PLAY_MS + LEAVE_MS`, and on macOS that timer is the only thing that
        // closes this window -- so without this the logo stands at full strength
        // and then ceases to exist.
        let leaving = keyframes("opacity", play, leave, |t| 1.0 - t)?;
        layer.addAnimation_forKey(&leaving, Some(&NSString::from_str("leaving")));
    }

    window.setContentView(Some(&view));
    // ⚠ `orderFrontRegardless` rather than `makeKeyAndOrderFront:` — the splash
    // must never steal the keyboard from whatever the producer was typing in.
    window.orderFrontRegardless();

    Some(Splash { window })
}

#[cfg(target_os = "macos")]
impl Splash {
    /// ⛔ **Closes it.** Taking `self` is the point: a splash that can be closed
    /// twice is a splash somebody closes from the watchdog *and* from the
    /// hand-off, and AppKit is not amused by the second one.
    pub fn close(self) {
        self.window.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), S-9: an `NSWindow` made in code releases
    /// itself when closed (`isReleasedWhenClosed` is YES), and the
    /// `Retained<NSWindow>` that `Splash::close` consumes releases it again when
    /// it drops: a double release, a crash on every macOS start that plays the
    /// splash. The window is told not to, right after it is made and before
    /// anything can close it. ⚠ Read from this file, because no machine of the
    /// owner's runs AppKit (the hosted macOS run is where it runs for real).
    #[test]
    fn the_splash_window_does_not_release_itself_on_close() {
        let source = include_str!("splash_macos.rs");
        let made = source
            .find("NSWindow::alloc(mtm)")
            .expect("the window is made");
        let told = source
            .find(concat!("setReleasedWhen", "Closed(false)"))
            .expect("the window is told not to release itself");
        let closed = source
            .find("self.window.close()")
            .expect("the splash closes");
        assert!(
            made < told && told < closed,
            "made at {made}, told at {told}, closed at {closed}"
        );
    }

    /// ⛔⛔ **WHAT THIS MODULE USED TO HOLD, AND WHY IT IS SEVEN TESTS SHORTER.**
    ///
    /// ▶ macOS draws this splash natively, so until 2026-09-17 it carried a
    /// second implementation of the stylesheet's two curves -- `arc(u) = 51 -
    /// 17u - 78*sin(pi*u)` and `scale(u) = 0.1333 * 15^u` -- and seven tests
    /// that sampled `window.css`'s twenty-one keyframes to prove the two had
    /// not drifted apart. They were a good gate: they caught the divergence the
    /// moment the web splash changed.
    ///
    /// ⚠ The splash is now a GIF that `NSImageView` plays from its own frame
    /// delays. There are no curves on either side to compare, so the gate is
    /// deleted rather than weakened -- and what IS still shared, the schedule,
    /// is pinned by `src/splash/splash.window.test.ts`, which reads this file.
    ///
    /// ⛔ **The schedule this file publishes is the one the page plans.**
    ///
    /// ⚠ `splash.window.test.ts` asserts the same equality from the other
    /// side, reading `PLAY_MS` out of this source. This one is here so a Rust
    /// change that breaks it fails a Rust test too, rather than only failing a
    /// front-end suite a Rust author may not run.
    #[test]
    fn the_logo_plays_for_two_whole_loops_of_the_artwork() {
        // ⚠ The GIF is one sweep of the intro kit's scanner, 25 frames of 80 ms -- 2 s -- and loops
        // forever (TASK-1342; it was the 1.95 s logo animation before).
        const LOOP_MS: u64 = 2_000;
        assert_eq!(
            PLAY_MS % LOOP_MS,
            0,
            "PLAY_MS is {PLAY_MS} ms and one loop is {LOOP_MS} ms, so the splash              fades out part way through the logo drawing itself"
        );
        // ⛔ The owner, 2026-12-04: two sweeps of 2 s, 4 s in all.
        assert_eq!(
            PLAY_MS,
            2 * LOOP_MS,
            "PLAY_MS is {PLAY_MS} ms, not the two sweeps the owner asked for"
        );
    }

    /// ⛔ **The fade is real.** ⚠ On macOS the watchdog in `main.rs` is the
    /// only thing that closes this window, so a zero-length fade means the logo
    /// stands at full strength and then ceases to exist.
    ///
    /// ⚠ A `const` block, because `LEAVE_MS` is a constant and clippy is
    /// right that a runtime `assert!` over one proves nothing at run time. In a
    /// `const` block it is checked while the file COMPILES, which is strictly
    /// stronger — the build fails rather than a test.
    #[test]
    fn there_is_a_fade_to_close_on() {
        const { assert!(LEAVE_MS > 0, "the splash has no fade out") }
    }
}
