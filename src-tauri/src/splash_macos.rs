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
//! all three platforms** — [`LEAP_HOLD_MS`] and [`LEAP_DURATION_MS`] here are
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
/// everywhere else is the drift that gate exists to make impossible.
pub const LEAP_HOLD_MS: u64 = 320;

/// How long the leap itself takes. ⛔ Pinned to `--leap-duration`, as above.
pub const LEAP_DURATION_MS: u64 = 2200;

/// How long the figure takes to fade once it has landed.
///
/// ⛔ **Pinned to `window.css`'s exit and to `SPLASH_MS` in `main.rs`.** Without
/// it the native splash vanished between one frame and the next while the
/// webview one faded — and on macOS this window is also the *only* clock, so a
/// missing fade is 420 ms the application window appears too early into.
pub const LEAVE_MS: u64 = 420;

/// ⛔⛔ **THE ARC, AS `window.css` ACTUALLY DEFINES IT.**
///
/// ▶ The stylesheet states the law it samples: `arc(u) = 51 − 17u − 78·sin(πu)`,
/// a percentage of the **window's** height where **+ is down**. These three
/// numbers are that law's three terms.
///
/// ⚠ **What was here before was a symmetric parabola between 51 % and −35.64 %,
/// and it was a different animation.** It landed back at 51 % where the
/// stylesheet lands at 34 %, it put the apex at the midpoint where the
/// stylesheet puts it at 59 %, and a quarter of the way in it had the figure
/// 14 % *above* centre where the stylesheet still has it 10 % *below*. The two
/// platforms were playing two different jumps. `the_arc_is_the_stylesheets_arc`
/// now compares against the stylesheet's own key frames so that cannot recur.
const ARC_FROM: f64 = 51.0;
const ARC_DRIFT: f64 = 17.0;
const ARC_RISE: f64 = 78.0;

/// ⛔ **The approach: `scale(u) = 0.1333 × 15^u`**, again the stylesheet's own
/// law — laid out at the size it *ends* at and scaled down, never up past 2.
/// ⚠ Missing entirely before this, so the macOS figure never came toward you —
/// which is the one thing the owner's description of the splash is about.
const SCALE_FROM: f64 = 0.1333;
const SCALE_GROWTH: f64 = 15.0;

/// Where the apex sits on the timeline, and therefore the time remap's exponent.
///
/// ⛔ `t^(ln½ / ln 0.59)` — the stylesheet's note: the climb was right and the
/// fall toward the camera needed to be faster, so time is bent rather than
/// shortened.
const APEX_AT: f64 = 0.59;

/// The figure's laid-out height, as a fraction of the window's.
///
/// ⚠ `height: 117%` in `window.css`, and the scale runs from there — so at the
/// end the figure stands 234 % of the screen's height and is cropped by the
/// screen's edge. ⛔ That crop is the reason the window below is the **whole
/// display**: `main.rs` says it out loud — a smaller window crops against its
/// own edge, which is a hard straight line across the desktop with nothing to
/// explain it.
const FIGURE_HEIGHT: f64 = 1.17;

/// ⚠ **Twenty-one samples, which is exactly what the stylesheet uses** — every
/// 5 % of the timeline. ⛔ Matching its key frame count is what lets
/// `the_arc_is_the_stylesheets_arc` compare the two with no interpolation
/// between them: every sample here lands on a key frame there.
const STEPS: usize = 20;

/// The splash window, alive until it is [`closed`](Splash::close).
#[cfg(target_os = "macos")]
pub struct Splash {
    window: Retained<NSWindow>,
}

/// The timeline, bent so the descent is quicker than the climb.
///
/// ⚠ Not a constant because `ln` is not a `const fn`. It is two logarithms of
/// two literals; the optimiser folds it and it is called 42 times per launch.
fn remap(t: f64) -> f64 {
    t.powf(0.5_f64.ln() / APEX_AT.ln())
}

/// The leap's offset at `t` in `0.0..=1.0`, as a percentage of the **window's**
/// height, **positive downward** — the stylesheet's sign, not Core Animation's.
///
/// ⛔ The caller negates it. See [`show`]: CSS's `translateY` grows downward and
/// a `CALayer` on a non-flipped `NSView` grows upward, and getting that wrong
/// turns the leap into a dip.
///
/// ⚠ **Evaluated, rather than twenty-one numbers copied out of the stylesheet.**
/// Two hand-copied lists are two lists that part the first time somebody adjusts
/// the jump — and `the_arc_is_the_stylesheets_arc` proves this one has not.
fn arc_at(t: f64) -> f64 {
    let u = remap(t);
    ARC_FROM - ARC_DRIFT * u - ARC_RISE * (std::f64::consts::PI * u).sin()
}

/// How large the figure is at `t`, as a multiple of its laid-out size.
///
/// ⚠ Monotonic by construction — `SCALE_GROWTH > 1` — which is the owner's
/// requirement that the figure closes on you through the rise *and* the fall
/// without ever pausing or reversing.
fn scale_at(t: f64) -> f64 {
    SCALE_FROM * SCALE_GROWTH.powf(remap(t))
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
    // **stand still before the jump and stay put after it**. Without them Core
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

/// ⛔ **Opens the transparent splash window and starts the leap.**
///
/// `figure` is the splash artwork as PNG bytes — `src/assets/splash/` holds
/// them, downscaled at build time by `scripts/make-splash-assets.mjs`, because
/// § F-21 forbids decoding the 2 MB source on the startup path.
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

    // ⛔ **Laid out at the size the jump ENDS at, then scaled down** — the
    // stylesheet's note: "Scaling a raster far past 1 makes the compositor
    // re-rasterise the layer as it grows, and each re-raster is a visible snap."
    //
    // ⚠ The aspect ratio comes from the artwork rather than being assumed
    // square. `None` on a zero-height image: an asset that decoded to nothing is
    // not something to divide by.
    let intrinsic = image.size();
    if intrinsic.height <= 0.0 {
        return None;
    }
    let height = frame.size.height * FIGURE_HEIGHT;
    let width = height * intrinsic.width / intrinsic.height;

    let view = NSImageView::imageViewWithImage(&image, mtm);
    view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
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
        let hold = LEAP_HOLD_MS as f64 / 1000.0;
        #[allow(clippy::cast_precision_loss)]
        let duration = LEAP_DURATION_MS as f64 / 1000.0;
        #[allow(clippy::cast_precision_loss)]
        let leave = LEAVE_MS as f64 / 1000.0;

        // ⛔⛔ **THE ARC AND THE SCALE ARE TWO KEY PATHS ON ONE LAYER, AND THAT
        // IS SOUND HERE EVEN THOUGH IT WAS NOT IN CSS.**
        //
        // ▶ `window.css` had to split them across two elements: written as one
        // `scale(S) translateY(P)` the browser interpolates S and P
        // independently and then *multiplies* them, and the product of two
        // straight lines is a curve — a wobble that grows through the descent.
        //
        // ⚠ A `CATransform3D` assembled from components does not multiply them.
        // `transform.translation.y` writes the matrix's translation row and
        // `transform.scale` writes its diagonal, so a point lands at
        // `y·scale + translation`: the offset stays in window units whatever the
        // scale is doing. That is precisely the semantics splitting the elements
        // bought in CSS, so one layer is enough — and the arc percentages below
        // are of the **window**, exactly as the stylesheet means them.
        //
        // ⛔ The negation is the platform difference: CSS's `translateY` grows
        // *downward*, a `CALayer` on a non-flipped `NSView` grows *upward*.
        // Feeding the stylesheet's numbers in unchanged made the leap a dip.
        let arc = keyframes("transform.translation.y", hold, duration, |t| {
            -arc_at(t) / 100.0 * frame.size.height
        })?;
        let approach = keyframes("transform.scale", hold, duration, scale_at)?;

        // ⚠ **The exit, on the layer's opacity.** `SPLASH_MS` in `main.rs` is
        // `hold + duration + LEAVE_MS`, and on macOS that timer is the only
        // thing that closes this window — so without a fade the figure stood at
        // full strength and then ceased to exist.
        let leaving = keyframes("opacity", hold + duration, leave, |t| 1.0 - t)?;

        layer.addAnimation_forKey(&arc, Some(&NSString::from_str("leap")));
        layer.addAnimation_forKey(&approach, Some(&NSString::from_str("approach")));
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

    /// `window.css`, read at compile time.
    ///
    /// ⛔ **The stylesheet is the specification, and this is how that stops
    /// being a claim.** The module header says the two implementations "cannot
    /// drift into two different lengths of splash" because a gate pins their
    /// durations — but nothing pinned their *shapes*, and they had silently
    /// become two different animations: a symmetric parabola here against
    /// `51 − 17u − 78·sin(πu)` there, with no scaling at all on this side.
    const CSS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../src/splash/window.css"
    ));

    /// The body of one `@keyframes` rule, panicking loudly if it is not there.
    fn keyframe_block(name: &str) -> &'static str {
        // ⚠ The opening brace is part of the needle: without it `wavelyne-leap`
        // also matches `wavelyne-leap-arc`, which is the longer name and comes
        // first in the file.
        let header = format!("@keyframes {name} {{");
        let start = CSS
            .find(&header)
            .unwrap_or_else(|| panic!("⛔ window.css has no `{header}` — did the splash move?"));
        let rest = &CSS[start..];
        let end = rest
            .find("\n}\n")
            .unwrap_or_else(|| panic!("⛔ `{header}` is never closed at column 0"));
        &rest[..end]
    }

    /// Every `(percentage of the timeline, value)` pair in a key-frame block.
    fn samples(block: &str, needle: &str) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        let mut at: Option<f64> = None;
        for line in block.lines() {
            let line = line.trim();
            if let Some(head) = line.strip_suffix("% {") {
                at = head.parse::<f64>().ok();
                continue;
            }
            let Some(from) = line.find(needle).map(|index| &line[index + needle.len()..]) else {
                continue;
            };
            let end = from
                .find(|c: char| !matches!(c, '0'..='9' | '.' | '-'))
                .unwrap_or(from.len());
            if let (Some(time), Ok(value)) = (at, from[..end].parse::<f64>()) {
                out.push((time, value));
            }
        }
        out
    }

    #[test]
    fn the_arc_is_the_stylesheets_arc() {
        let arc = samples(keyframe_block("wavelyne-leap-arc"), "translateY(");

        // ⛔ **Anti-vacuity.** A parser that found nothing would agree with
        // anything. `STEPS + 1` is not a coincidence — `STEPS` is 20 *because*
        // the stylesheet samples every 5 %, so every sample this file takes
        // lands on a key frame over there and there is no interpolation in
        // between to excuse a difference.
        assert_eq!(
            arc.len(),
            STEPS + 1,
            "⛔ read {} key frames out of window.css's arc, expected {}. Either the stylesheet \
             changed its sampling — in which case STEPS must change with it — or this parser has \
             stopped reading it.",
            arc.len(),
            STEPS + 1
        );

        for (percent, expected) in arc {
            let here = arc_at(percent / 100.0);
            assert!(
                (here - expected).abs() < 0.01,
                "⛔⛔ THE TWO SPLASHES ARE PLAYING DIFFERENT JUMPS. At {percent} % of the \
                 timeline window.css puts the figure at {expected} % and this file puts it at \
                 {here:.2} %. One of the two was edited alone."
            );
        }
    }

    #[test]
    fn the_approach_is_the_stylesheets_approach() {
        let scale = samples(keyframe_block("wavelyne-leap"), "scale(");
        assert_eq!(
            scale.len(),
            STEPS + 1,
            "⛔ read {} scale key frames out of window.css, expected {}",
            scale.len(),
            STEPS + 1
        );

        for (percent, expected) in scale {
            let here = scale_at(percent / 100.0);
            assert!(
                (here - expected).abs() < 0.001,
                "⛔⛔ At {percent} % window.css scales the figure to {expected} and this file \
                 scales it to {here:.4}."
            );
        }
    }

    #[test]
    fn the_figure_starts_below_centre_and_lands_nearer_the_middle() {
        // ⚠ Both ends are *positive*, which in the stylesheet's sign means below
        // the middle — the figure rises out of the lower half and comes back
        // down past where it started. ⛔ The version this replaced landed back
        // at its exact starting height, which is a bounce, not a landing.
        assert!((arc_at(0.0) - ARC_FROM).abs() < 0.01, "the start moved");
        assert!((arc_at(1.0) - 34.0).abs() < 0.01, "the landing moved");
        assert!(
            arc_at(1.0) < arc_at(0.0),
            "the figure must land nearer the middle than it started"
        );
    }

    #[test]
    fn the_timeline_is_bent_so_the_descent_is_quicker() {
        // ⛔ **The remap's design point.** `APEX_AT` is defined by `t^(ln½/ln
        // 0.59)` mapping 0.59 to exactly one half, which is what moves the
        // sine's peak off the midpoint. Owner's note: the climb was right and
        // the fall toward the camera needed to be faster, so time is bent rather
        // than shortened. A remap that had been lost or garbled fails here.
        assert!(
            (remap(APEX_AT) - 0.5).abs() < 1e-9,
            "⛔ remap({APEX_AT}) is {:.6}, not one half — the exponent is wrong",
            remap(APEX_AT)
        );
        assert!(remap(0.5) < 0.5, "the timeline must be bent, not linear");
    }

    #[test]
    fn the_apex_is_where_the_stylesheet_puts_it() {
        // ⚠ **The visual apex is NOT the remap's design point, and 0.59 is the
        // wrong number to assert.** `−17u` tilts the whole arc, which carries the
        // minimum of `51 − 17u − 78·sin(πu)` past where the sine alone peaks: it
        // lands at u = 0.522, i.e. t = 0.610. The stylesheet's note calls it
        // "59 %" because that is the remap's construction, not the turning point.
        //
        // ⛔ So this asserts against the stylesheet's **own key frames** rather
        // than against its prose. Sampling every 5 % cannot resolve 61 %, so the
        // lowest key frame over there is 60 % — and agreeing with it to within
        // half a sampling step is the strongest claim the two files can make to
        // each other.
        let arc = samples(keyframe_block("wavelyne-leap-arc"), "translateY(");
        let (lowest, _) = arc
            .iter()
            .copied()
            .reduce(|best, here| if here.1 < best.1 { here } else { best })
            .expect("⛔ no key frames were read — see the anti-vacuity note above");

        let mut apex = 0.0_f64;
        for step in 0..=1000 {
            let t = f64::from(step) / 1000.0;
            // ⚠ A lower percentage is higher on screen.
            if arc_at(t) < arc_at(apex) {
                apex = t;
            }
        }

        assert!(
            (apex * 100.0 - lowest).abs() <= 2.5,
            "⛔ this file's figure is highest at {:.1} % of the timeline and window.css's lowest \
             key frame is at {lowest} %. More than half a sampling step apart means the two arcs \
             turn at different moments.",
            apex * 100.0
        );
        assert!(
            apex > 0.5,
            "⛔ the apex is at {apex:.3}; past the midpoint is what makes the descent quicker \
             than the climb"
        );
    }

    #[test]
    fn the_figure_only_ever_rises_then_falls() {
        // ⚠ Monotonic up to the apex and monotonic down after it. A wobble here
        // would be a figure that stutters mid-jump, which nobody would describe
        // as a bug — they would describe it as "it looks cheap".
        let mut previous = arc_at(0.0);
        let mut rising = true;
        for step in 1..=1000 {
            let here = arc_at(f64::from(step) / 1000.0);
            if rising && here > previous {
                // ⚠ The turn, and it may happen only once.
                rising = false;
            } else if rising {
                assert!(here < previous, "the rise reversed at {step}");
            } else {
                assert!(here > previous, "the descent reversed at {step}");
            }
            previous = here;
        }
        assert!(!rising, "the figure never came down");
    }

    #[test]
    fn the_approach_never_pauses_or_reverses() {
        // ⛔ Owner's description: the figure closes on you through the rise
        // *and* the fall. A scale that flattened anywhere would read as the
        // figure stopping in mid-air.
        let mut previous = scale_at(0.0);
        assert!(previous > 0.0, "the figure starts at no size at all");
        for step in 1..=1000 {
            let here = scale_at(f64::from(step) / 1000.0);
            assert!(here > previous, "the approach stalled at {step}");
            previous = here;
        }
        // ⚠ And it ends near 2, never far past it — the stylesheet's reason is
        // that scaling a raster well past 1 makes the compositor re-rasterise
        // the layer as it grows, and every re-raster is a visible snap.
        assert!(
            (previous - SCALE_FROM * SCALE_GROWTH).abs() < 0.001,
            "the approach ends at {previous:.4}, not {:.4}",
            SCALE_FROM * SCALE_GROWTH
        );
    }
}
