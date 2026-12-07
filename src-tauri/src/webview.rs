//! ⛔⛔ **THE CAMERA AND MICROPHONE PERMISSION PLUMBING** — TASK-109A.
//!
//! # ⛔ WHY THIS FILE IS ALLOWED `unsafe`, AND WHAT THE UNSAFETY IS
//!
//! ▶ The WebView2 permission API is **COM**, so every call through
//! `ICoreWebView2` is a C ABI crossing Rust cannot see across — exactly the bar
//! the workspace registry sets for the other seven sites. ⚠ The blocks here are
//! the four calls the handler needs and nothing else: `CoreWebView2()`,
//! `PermissionKind`, `SetState` and `add_PermissionRequested`.
//!
//! ⛔ **The pointers are all owned by the webview**, which outlives this handler
//! for the life of the window — nothing here allocates, frees, or keeps a raw
//! pointer past the call that produced it.
//!
//! ⛔ TASK-679D adds two more, in [`tell_shown`] and nowhere else:
//! `ICoreWebView2Controller::SetIsVisible` and
//! `ICoreWebView2_19::SetMemoryUsageTargetLevel` — a minimised or hidden window
//! tells its page it is not seen ([`Sight`]).
#![allow(unsafe_code)]
//!
//! # ⛔⛔ THIS IS NOT OPTIONAL, AND IT WAS MEASURED RATHER THAN READ ABOUT
//!
//! ▶ Phase 9.5's media rides the webview's own WebRTC stack — owner's decision,
//! 2026-09-09. ⚠ **An embedded webview is not a browser**: the host application
//! decides whether `getUserMedia` is allowed, and if the host never answers,
//! neither does the call.
//!
//! ⛔ **`scripts/probe-webview.mjs` proved it against the shipped Windows
//! binary on 2026-09-10.** In `target/release/freally-wavelyne.exe`, with
//! `isSecureContext === true` and `navigator.mediaDevices` a real object,
//! `getUserMedia({ audio: true })`:
//!
//! - never resolved,
//! - never rejected,
//! - and a screenshot taken 2.5 s into the call shows **no permission dialog of
//!   any kind** — just the application, looking completely normal.
//!
//! ⚠ **That is the whole failure mode in one sentence: a camera button that does
//! nothing, with nothing in any log.** Every catch arm in `src/lib/room/` would
//! fold it into a generic problem, and it would have shipped.
//!
//! # ⚠ WHAT EACH PLATFORM NEEDS, AND WHY THEY ARE NOT THE SAME
//!
//! | **Windows / WebView2** | `add_PermissionRequested`. ⛔ Without it the request hangs, as measured above. |
//! | **Linux / WebKitGTK** | `enable-media-stream` and `enable-webrtc` are **off by default in many distribution builds**, and a `permission-request` handler that returns `false` — or is absent — falls through to WebKitGTK's default **deny**. |
//! | **macOS / WKWebView** | ✅ **Nothing.** `wry` 0.55.1 already implements `requestMediaCapturePermissionForOrigin` and grants. Adding a delegate here would fight it. |
//!
//! # ⛔ NO NEW DEPENDENCIES, AND THAT WAS CHECKED
//!
//! `webview2-com`, `windows` and `webkit2gtk` are **already in `Cargo.lock`** —
//! `wry` pulls all three. ⚠ Naming them here adds **zero** crates to the
//! supply-chain graph, so `deny.toml`, `THIRD-PARTY-NOTICES.md` and
//! `credits.generated.json` are unchanged. ▶ That is what keeps the media
//! decision's *"zero new licence exposure"* true.
//!
//! # ⛔⛔ AND TAURI CAPABILITIES HAVE NOTHING TO DO WITH ANY OF THIS
//!
//! ⚠ `src-tauri/capabilities/` does not exist and `gen/schemas/capabilities.json`
//! is `{}` — **which is correct.** A capability file gates Wavelyne's own commands,
//! not the OS's camera. ▶ Adding one would look like progress and change nothing,
//! which is the most expensive kind of wrong turn.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// ⛔⛔ **WHAT HAPPENED WHEN THE WEBVIEW LAST ASKED FOR A DEVICE.**
///
/// ▶ **This exists because the failure it describes is invisible.** A permission
/// handler that never runs and a producer who said no look identical from
/// JavaScript: `getUserMedia` does not answer either way. ⚠ Recording which it
/// was, and **drawing it under the microphone button**, is what stops this being
/// a mechanism whose failure has no symptom — the defect this project has
/// recorded seventeen times.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/bindings/")]
// ⚠ `Allowed` and `Denied` are recorded by the WebView2 and WebKitGTK permission
// handlers; macOS has no handler yet, so there they are never constructed — but
// the type is the page's too (its binding), so every variant exists everywhere.
// `clippy -D warnings` on GitHub's macOS runner, 2026-09-30.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub enum Consent {
    /// Nothing has asked yet. ⚠ The honest state at start-up.
    #[default]
    Unasked,
    /// ✅ The handler ran and allowed it, because the producer had said yes.
    Allowed,
    /// The handler ran and refused, because the producer had not.
    Denied,
    /// ⛔⛔ **THE ASK HAPPENED AND WAVELYNE'S HANDLER WAS NEVER CALLED.**
    ///
    /// ⚠ This is a **bug in this file**, not a producer's choice, and it is the
    /// state the probe measured before this module existed. ▶ Seeing it under
    /// the microphone button is the difference between a diagnosis and a shrug.
    HandlerNeverRan,
    /// ⛔ The webview runtime is too old to have the interface this needs.
    RuntimeTooOld,
    /// ⚠ **`allow(dead_code)` because it is constructed under
    /// `#[cfg(target_os = "macos")]` only**, so on Windows and Linux clippy
    /// correctly sees no constructor. ⛔ Deleting it to satisfy that would break
    /// the macOS build, which is the cross-platform trap this project has
    /// already been bitten by — see `[[lesson-cfg-feature-of-another-crate]]`.
    #[allow(dead_code)]
    /// ✅ **This platform's host grants it and Wavelyne installs no handler** —
    /// macOS, where `wry` already implements
    /// `requestMediaCapturePermissionForOrigin`.
    ///
    /// ⚠ **Its own variant rather than `Unasked` with a comment.** Borrowing an
    /// unrelated state to mean *"correct, and nothing to report"* made the macOS
    /// readout unable to say anything at all — and made `HandlerNeverRan`
    /// indistinguishable from a platform that is behaving.
    GrantedByHost,
}

/// ⛔ **What the producer has said, and what the webview did about it.**
///
/// ⚠ **Two separate facts and they must not be collapsed.** `wanted` is a
/// choice; `outcome` is an observation. A single tri-state would make *"they
/// said yes and it still did not work"* — the interesting case — unsayable.
#[derive(Debug, Default)]
pub struct MediaConsent {
    /// ⛔ **Starts at no.** Set by the producer through `media_consent_set`,
    /// never by a handler. ⚠ A blanket ALLOW is exactly what this file must not
    /// be.
    wanted: AtomicBool,
    /// ⛔⛔ **THAT AN ASK HAPPENED AT ALL — the second recorded fact.**
    ///
    /// ▶ Without it, [`Consent::HandlerNeverRan`] is a state the product cannot
    /// enter: a handler that never runs leaves `outcome` at `Unasked`, which is
    /// also what start-up looks like. ⚠ The whole point of that variant is to
    /// make a bug in **this file** visible, and it could not.
    asked: AtomicBool,
    /// ⛔ Written **only** by the platform handler below.
    ///
    /// ⚠ **A `Mutex`, not a hand-rolled `AtomicU8`.** The first draft encoded
    /// five variants into a `u8` with two mapping functions, five constants, a
    /// catch-all arm that turns any newly added variant into a *wrong answer*,
    /// and a test whose only job was to guard the mapping. ▶ Contention here is
    /// a button press against a settings poll — there is no audio thread and no
    /// hot path — so the lock costs nothing and the type system does what the
    /// test was doing.
    outcome: Mutex<Consent>,
}

impl MediaConsent {
    /// Has the producer said the room may use a device?
    // ⚠ Asked by the WebView2 and WebKitGTK permission handlers; macOS has none
    // yet (see `Consent`).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    /// ⛔ **The producer's answer, and the record that they gave one.**
    ///
    /// ⚠ Turning it off does not revoke a live stream — stopping the track does,
    /// and that is the page's job.
    ///
    /// ⚠ **Saying yes clears the previous outcome**, because the interesting
    /// question is always *what happened to the ask I just made*.
    pub fn set_wanted(&self, yes: bool) {
        self.wanted.store(yes, Ordering::Relaxed);
        if !yes {
            return;
        }
        self.asked.store(true, Ordering::Relaxed);
        if let Ok(mut outcome) = self.outcome.lock() {
            // ⛔⛔ **`GrantedByHost` SURVIVES A FRESH ASK, AND THAT IS macOS.**
            //
            // ▶ On macOS `install` records it once at start-up and there is no
            // handler to record anything again — so clearing it here made
            // `outcome()` derive `HandlerNeverRan`, and **every macOS producer
            // was told Wavelyne's permission handler was broken while their
            // microphone worked perfectly.**
            //
            // ⚠ Only the states a handler writes are cleared, because only those
            // can be written again.
            if *outcome != Consent::GrantedByHost {
                *outcome = Consent::Unasked;
            }
        }
    }

    /// ⛔⛔ **WHAT THE WEBVIEW DID — AND `HandlerNeverRan` IS DERIVED, NOT
    /// STORED.**
    ///
    /// ▶ Two recorded facts, one diagnosis: if the producer asked and the
    /// handler wrote nothing, the handler did not run. ⚠ That is a bug in this
    /// module, and it is now sayable — which is the only reason the variant
    /// exists.
    #[must_use]
    pub fn outcome(&self) -> Consent {
        let Ok(outcome) = self.outcome.lock() else {
            // ⚠ A poisoned lock means a handler panicked. Reporting that as
            // "nobody asked" would be the most misleading answer available.
            return Consent::RuntimeTooOld;
        };
        if *outcome == Consent::Unasked && self.asked.load(Ordering::Relaxed) {
            return Consent::HandlerNeverRan;
        }
        *outcome
    }

    /// ⚠ Called from the platform handler, and from nowhere else.
    pub fn record(&self, outcome: Consent) {
        if let Ok(mut held) = self.outcome.lock() {
            *held = outcome;
        }
    }
}

/// ⛔⛔ **INSTALL THE HANDLER ON A WINDOW'S WEBVIEW.**
///
/// ⚠ **Called from the `setup` closure**, because that is the only place with a
/// `WebviewWindow` before anything can ask for a device.
///
/// Answers whether a platform handler was actually installed, so a caller can
/// record [`Consent::RuntimeTooOld`] rather than assume success.
#[cfg(windows)]
pub fn install(
    window: &tauri::WebviewWindow,
    consent: std::sync::Arc<MediaConsent>,
) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Profile4, ICoreWebView2_13, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        COREWEBVIEW2_PERMISSION_STATE_DEFAULT, COREWEBVIEW2_PERMISSION_STATE_DENY,
    };
    use webview2_com::{PermissionRequestedEventHandler, SetPermissionStateCompletedHandler};
    use windows_core::Interface;

    /// ⛔ **The origin the installed build loads from**, which is what a saved
    /// permission decision is keyed on. ⚠ It is `allowed_origin`'s own
    /// constant, not a second spelling of it: the two are the same fact, and
    /// Windows is the only platform where this half of it matters.
    const ORIGIN: &str = crate::APP_ORIGIN;

    window
        .with_webview(move |webview| {
            // ⚠ Every failure below is folded into `RuntimeTooOld` rather than
            // panicking: this runs during window creation, and a panic here
            // leaves a producer with no window and no message.
            let Ok(core) = (unsafe { webview.controller().CoreWebView2() }) else {
                consent.record(Consent::RuntimeTooOld);
                return;
            };

            // ⚠ A bare `i64`, which is what this version of the interface takes —
            // older bindings used an `EventRegistrationToken` struct. ⛔ The token
            // is deliberately dropped: the handler lives as long as the webview,
            // and there is no point in this product's life at which it should be
            // removed.
            // ⛔⛔ **CLEAR ANY SAVED DECISION, OR WAVELYNE'S CONSENT IS OVERRULED
            // FOR EVER** — found on 2026-09-10 by driving the shipped binary.
            //
            // ▶ WebView2 saves a permission decision into its user-data profile
            // and then answers matching requests **from the saved state, without
            // raising `PermissionRequested` at all**. ⚠ So one recorded BLOCK —
            // and the probe recorded one before `SetSavesInProfile(false)`
            // existed — makes the microphone permanently unopenable, across
            // restarts, with `outcome()` correctly reporting `HandlerNeverRan`
            // because the handler genuinely never runs.
            //
            // ⛔ **A producer cannot recover from that inside the application.**
            // Nothing in Wavelyne's interface reaches the profile, so the door is
            // shut and the button that should open it is the one being ignored.
            //
            // ⚠ **Reset to DEFAULT, not to ALLOW.** DEFAULT means *"ask me"* —
            // which is what routes the decision back through the handler and
            // therefore back through the producer's own consent. Granting here
            // would be the blanket allow this whole module refuses to be.
            //
            // ⚠ Best-effort: `ICoreWebView2Profile4` is newer than the base
            // interface, and a runtime without it has no saved state to clear.
            if let Ok(profile) = core.cast::<ICoreWebView2_13>()
                .and_then(|thirteen| unsafe { thirteen.Profile() })
                .and_then(|profile| profile.cast::<ICoreWebView2Profile4>())
            {
                for kind in [
                    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                    COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                ] {
                    let origin: Vec<u16> = ORIGIN.encode_utf16().chain(Some(0)).collect();
                    let _ = unsafe {
                        profile.SetPermissionState(
                            kind,
                            windows_core::PCWSTR(origin.as_ptr()),
                            COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                            &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))),
                        )
                    };
                }
            }

            let mut token = 0_i64;
            // ⚠ One handle for the closure, one for the failure path below. The
            // closure outlives this function; `consent` here does not.
            let asked = std::sync::Arc::clone(&consent);
            let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };

                // ⛔ **Only the two kinds this product asks for.** Anything else
                // is left to WebView2's own default — refusing geolocation by
                // hand would be this file claiming a policy it does not have.
                let mut kind = COREWEBVIEW2_PERMISSION_KIND_MICROPHONE;
                unsafe { args.PermissionKind(&mut kind)? };
                if kind != COREWEBVIEW2_PERMISSION_KIND_MICROPHONE
                    && kind != COREWEBVIEW2_PERMISSION_KIND_CAMERA
                {
                    return Ok(());
                }

                // ⛔⛔ **GATED ON WAVELYNE'S OWN CONSENT, NEVER A BLANKET ALLOW.**
                // ▶ The producer pressed something in this application; the OS
                // dialog is not the consent, this is.
                //
                // ⚠ **Setting the state IS the suppression.** WebView2 shows its
                // own prompt only while the state is left at `DEFAULT`, so an
                // explicit ALLOW or DENY both answers and silences it — and it is
                // on the base interface, so this works on older runtimes that do
                // not have `ICoreWebView2PermissionRequestedEventArgs2`.
                let allow = asked.wanted();
                unsafe {
                    // ⛔⛔ **DO NOT LET WEBVIEW2 REMEMBER THIS DECISION.**
                    //
                    // ▶ `ICoreWebView2PermissionRequestedEventArgs2::SavesInProfile`
                    // defaults to **TRUE**, so a state set here is written into
                    // the user-data profile and every later request for the same
                    // origin and kind is answered from it **without raising this
                    // event at all**. ⚠ That would mean Wavelyne's consent is
                    // consulted exactly once, ever — and the published promise
                    // *"refused by default and gated on Wavelyne's own consent"*
                    // would hold for one request and then never again, across
                    // restarts, for the life of the profile.
                    //
                    // ⚠ `cast` rather than a hard dependency: the interface is
                    // newer than the base one, and a runtime without it simply
                    // does not persist anything we would be turning off.
                    if let Ok(saving) = windows_core::Interface::cast::<
                        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs3,
                    >(&args)
                    {
                        let _ = saving.SetSavesInProfile(false);
                    }
                    args.SetState(if allow {
                        COREWEBVIEW2_PERMISSION_STATE_ALLOW
                    } else {
                        COREWEBVIEW2_PERMISSION_STATE_DENY
                    })?;
                }
                asked.record(if allow {
                    Consent::Allowed
                } else {
                    Consent::Denied
                });
                Ok(())
            }));

            if unsafe { core.add_PermissionRequested(&handler, &mut token) }.is_err() {
                consent.record(Consent::RuntimeTooOld);
            }
        })
        .map_err(|error| format!("the webview could not be reached: {error}"))
}

/// ⛔⛔ **LINUX — TWO SETTINGS THAT DEFAULT TO OFF, AND A HANDLER THAT MUST SAY
/// YES OUT LOUD.**
///
/// ⚠ `WebKitSettings:enable-media-stream` and `:enable-webrtc` default to
/// **false** in many distribution builds, and `wry`'s own `set_webview_settings`
/// touches neither. ⛔ A `permission-request` handler that returns `false`, or is
/// simply absent, falls through to WebKitGTK's default, which is **deny**.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn install(
    window: &tauri::WebviewWindow,
    consent: std::sync::Arc<MediaConsent>,
) -> Result<(), String> {
    // ⛔⛔ **`Cast` COMES THROUGH `webkit2gtk`, NOT FROM A BARE `glib`.**
    //
    // ⚠ This read `use glib::object::Cast;` — and `src-tauri` does not depend on
    // `glib` directly, so the path resolved to nothing and took
    // `downcast_ref` with it. ▶ **It had never been compiled**: the only route
    // to a Linux build on this machine is `docker/linux-release.Dockerfile`, and
    // that image could not build at all (it copied a directory that no longer
    // exists and missed a workspace member). Two broken things hid each other.
    use webkit2gtk::glib::object::Cast;
    // ⚠ **`WebViewExtManual` was imported and never used**, and under
    // `-D warnings` that is a Linux BUILD FAILURE, not a lint. ▶ It could only
    // ever be seen by a real Linux compile — `ci:linux` found it the first time
    // it ran against this file. `inner()` comes from Tauri's `PlatformWebview`,
    // and `settings`/`connect_permission_request` both come from `WebViewExt`.
    use webkit2gtk::{PermissionRequestExt, UserMediaPermissionRequestExt, WebViewExt};

    window
        .with_webview(move |webview| {
            let view = webview.inner();
            if let Some(settings) = WebViewExt::settings(&view) {
                use webkit2gtk::SettingsExt;
                settings.set_enable_media_stream(true);
                settings.set_enable_webrtc(true);
                settings.set_enable_mediasource(true);
            }
            view.connect_permission_request(move |_, request| {
                // ⛔⛔ **ONLY A MICROPHONE OR A CAMERA, AND THAT FILTER IS NOT
                // OPTIONAL.**
                //
                // ▶ The first draft called `allow()` for **any** request kind
                // whenever the microphone was on. ⚠ WebKitGTK routes far more
                // through this signal than Windows does: geolocation, pointer
                // lock, notifications, `WebKitDeviceInfoPermissionRequest` —
                // which yields `enumerateDevices()` with **full hardware labels
                // for every camera and microphone on the machine** — and a
                // user-media request for a **display**, which would have
                // authorised screen capture on the strength of microphone
                // consent, bypassing `startCapture('screen')` entirely.
                //
                // ⛔ The Windows arm restricts itself to two kinds and says that
                // refusing others *"would be this file claiming a policy it does
                // not have"*. The same reasoning applies here, and the asymmetry
                // was the bug.
                let Some(media) = request.downcast_ref::<webkit2gtk::UserMediaPermissionRequest>()
                else {
                    // ⚠ `false` hands it back to WebKitGTK, whose default is to
                    // refuse — which is the right answer for a kind this
                    // application never asks for.
                    return false;
                };
                // ⛔⛔ **AN ALLOW-LIST, NOT A DENY-LIST, AND THE FIRST ATTEMPT WAS
                // THE WRONG WAY ROUND.**
                //
                // ⚠ This asked `is_for_display_device()`, which **does not exist**
                // in `webkit2gtk` 2.0 — so the Linux build did not compile, and
                // nothing on this machine could see that until the container
                // build was repaired. ▶ The method arrived in a later WebKitGTK
                // than this project pins.
                //
                // ▶ **Naming the two kinds Wavelyne actually asks for is better than
                // naming the one it refuses**: a screen-capture request is
                // neither an audio nor a video *device*, so it falls out
                // automatically — and so does any kind a future WebKitGTK adds.
                // ⚠ A screen share is `getDisplayMedia`, which shows the OS's own
                // picker and is its own consent; it must never be granted on the
                // strength of a microphone permission.
                if !media.is_for_audio_device() && !media.is_for_video_device() {
                    media.deny();
                    return true;
                }

                // ⛔ Gated on Wavelyne's own consent, exactly as on Windows.
                if consent.wanted() {
                    media.allow();
                    consent.record(Consent::Allowed);
                } else {
                    media.deny();
                    consent.record(Consent::Denied);
                }
                true
            });
        })
        .map_err(|error| format!("the webview could not be reached: {error}"))
}

/// ⛔ **macOS needs nothing here, and that is a finding rather than an omission.**
///
/// ▶ `wry` 0.55.1 already implements `requestMediaCapturePermissionForOrigin` and
/// grants it. ⚠ Installing a second delegate would replace the one that works.
///
/// ⛔⛔ **What macOS DOES need is `Info.plist`** — without
/// `NSCameraUsageDescription` and `NSMicrophoneUsageDescription` the system
/// **kills the process** at capture rather than denying it. See
/// `src-tauri/Info.plist` and the gate in `tests/the_bundle_carries_the_sandbox.rs`.
#[cfg(target_os = "macos")]
pub fn install(
    _window: &tauri::WebviewWindow,
    consent: std::sync::Arc<MediaConsent>,
) -> Result<(), String> {
    // ⚠ Its own variant: on this platform the host grants it and Wavelyne installs
    // no handler, which is neither "nobody asked" nor "our handler failed".
    consent.record(Consent::GrantedByHost);
    Ok(())
}

/// ⛔⛔ **WHETHER EACH WINDOW'S PAGE HAS BEEN TOLD IT IS SEEN** — TASK-679D
/// (L1, L6; the owner, 2026-11-14: *"fast and nimble, not slow and hogging the
/// ram and cpu usage across the board e2e"*).
///
/// ▶ wry 0.57.1 skips `WM_SIZE` with `SIZE_MINIMIZED` and never calls
/// `SetIsVisible(false)`, and a panel window's ✕ hides the native window
/// (TASK-063A: never destroyed, so it comes back at once) without telling
/// WebView2. So a minimised main window and every hidden panel kept a page that
/// believed it was on screen: its animation frames, its meter and face pollers,
/// its timers at full rate. Microsoft's guidance for a minimised or hidden host
/// is `put_IsVisible(FALSE)` and a low memory target; the page then reads
/// `document.visibilityState === 'hidden'`, which every poller here already
/// rests on (`isPanelAwake`).
///
/// ⛔⛔ **Never while a microphone or camera is live** ([`MediaConsent::wanted`],
/// which the page derives from what it holds open). A hidden page's timers are
/// cut to once a second unless it is audible, and the room's noise gate decides
/// every 10 ms (`src/lib/room/gate.ts`): a call minimised would gate the
/// producer's voice once a second.
///
/// ⚠ Once per change, per window: a page is told only when what it should
/// believe differs from what it was last told. A window's page starts shown.
#[derive(Debug, Default)]
pub struct Sight {
    told: Mutex<std::collections::HashMap<String, bool>>,
}

impl Sight {
    /// ⛔ **Whether `label`'s page must be told it is seen**, the window being
    /// `minimised` or not, `visible` (not hidden) or not, and a device `live`
    /// or not: `Some(shown)` to tell it, `None` when it was already told.
    pub fn follow(&self, label: &str, minimised: bool, visible: bool, live: bool) -> Option<bool> {
        let shown = live || (visible && !minimised);
        let mut told = self
            .told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let was = told.get(label).copied().unwrap_or(true);
        if was == shown {
            return None;
        }
        told.insert(label.to_owned(), shown);
        Some(shown)
    }

    /// ⚠ The window is gone, and its page with it: a new window by that label
    /// starts shown.
    pub fn forget(&self, label: &str) {
        self.told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(label);
    }
}

/// ⛔ **Tells `window`'s page whether it is seen** — `SetIsVisible`, and the
/// memory target low while it is not. See [`Sight`].
///
/// ⚠ Best-effort, like the permission handler: a runtime too old for
/// `ICoreWebView2_19` still gets the visibility, and a failure costs only the
/// saving.
#[cfg(windows)]
pub fn tell_shown(window: &tauri::WebviewWindow, shown: bool) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    window
        .with_webview(move |webview| {
            let controller = webview.controller();
            // SAFETY: the controller is the webview's own, alive for this call
            // (see the module header); `SetIsVisible` takes a plain bool.
            let _ = unsafe { controller.SetIsVisible(shown) };
            // SAFETY: as above; the core webview is the controller's own.
            let Ok(core) = (unsafe { controller.CoreWebView2() }) else {
                return;
            };
            if let Ok(nineteen) = core.cast::<ICoreWebView2_19>() {
                let level = if shown {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                };
                // SAFETY: an interface the cast just proved the runtime has.
                let _ = unsafe { nineteen.SetMemoryUsageTargetLevel(level) };
            }
        })
        .map_err(|error| format!("the webview could not be reached: {error}"))
}

/// ⚠ macOS and Linux: WKWebView and WebKitGTK follow their window's visibility
/// themselves, so there is nothing to tell.
#[cfg(not(windows))]
pub fn tell_shown(_window: &tauri::WebviewWindow, _shown: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ TASK-679D (L1): **minimised, the page is told it is not seen;
    /// restored, that it is** — once each, however many events arrive.
    #[test]
    fn a_minimised_window_tells_its_page_and_a_restored_one_too() {
        let sight = Sight::default();
        // ⚠ Shown from the start: nothing to say.
        assert_eq!(sight.follow("main", false, true, false), None);
        // Minimised.
        assert_eq!(sight.follow("main", true, true, false), Some(false));
        assert_eq!(sight.follow("main", true, true, false), None, "once");
        // Restored.
        assert_eq!(sight.follow("main", false, true, false), Some(true));
        assert_eq!(sight.follow("main", false, true, false), None, "once");
    }

    /// ⛔ TASK-679D (L6): **a panel's ✕ hides its window, and its page is told**;
    /// shown again, told again. Each window is its own.
    #[test]
    fn a_hidden_panel_tells_its_page_and_each_window_is_its_own() {
        let sight = Sight::default();
        assert_eq!(
            sight.follow("panel-mixer", false, false, false),
            Some(false)
        );
        assert_eq!(sight.follow("main", false, true, false), None);
        assert_eq!(sight.follow("panel-mixer", false, true, false), Some(true));
        // ⚠ Gone and made again: it starts shown.
        sight.follow("panel-mixer", false, false, false);
        sight.forget("panel-mixer");
        assert_eq!(sight.follow("panel-mixer", false, true, false), None);
    }

    /// ⛔⛔ TASK-679D: **never hidden while a microphone or camera is live** — the
    /// room's noise gate decides every 10 ms, and a hidden page's timers run
    /// once a second. ⚠ And when the device is let go, a window still minimised
    /// is told then.
    #[test]
    fn a_live_microphone_keeps_every_page_seen() {
        let sight = Sight::default();
        assert_eq!(
            sight.follow("main", true, true, true),
            None,
            "minimised mid-call"
        );
        assert_eq!(
            sight.follow("panel-peers", false, false, true),
            None,
            "hidden mid-call"
        );
        // The call ends, the window still minimised.
        assert_eq!(sight.follow("main", true, true, false), Some(false));
        // ⛔ A call that starts while a page is hidden shows it again.
        assert_eq!(sight.follow("main", true, true, true), Some(true));
    }

    /// ⛔ **"They said yes and it still did not work" has to be sayable.**
    #[test]
    fn the_choice_and_the_outcome_are_two_facts() {
        let consent = MediaConsent::default();
        assert!(!consent.wanted(), "⛔ it must not start as a blanket allow");
        assert_eq!(consent.outcome(), Consent::Unasked);

        consent.set_wanted(true);
        assert!(consent.wanted());
    }

    /// ⛔⛔ **THE STATE THAT COULD NOT BE REACHED, AND NOW CAN.**
    ///
    /// ▶ The first draft stored `HandlerNeverRan` and nothing in production ever
    /// wrote it: a handler that never ran left `outcome` at `Unasked`, which is
    /// also what start-up looks like. ⚠ So the UI branch, its translation in
    /// eighteen catalogues and its own test all guarded a state the product
    /// could not enter — a gate green over the one failure it existed to show.
    #[test]
    fn a_handler_that_never_runs_is_reported_as_a_bug_not_as_a_refusal() {
        let consent = MediaConsent::default();
        // ⚠ Before anybody asks, silence is silence.
        assert_eq!(consent.outcome(), Consent::Unasked);

        // ▶ The page says yes, and the platform handler writes nothing.
        consent.set_wanted(true);
        assert_eq!(
            consent.outcome(),
            Consent::HandlerNeverRan,
            "⛔⛔ an ask with no answer is a bug in webview.rs, and the readout \
             under the microphone button is the only place it can be seen"
        );

        // ⛔ **THE NEGATIVE CONTROL.** A handler that DID run must not read as a
        // bug — otherwise the warning appears beside every ordinary refusal and
        // a producer learns to ignore it.
        consent.record(Consent::Denied);
        assert_eq!(consent.outcome(), Consent::Denied);
    }

    /// ⚠ A fresh ask clears the last answer, because the question is always
    /// *what happened to the one I just made*.
    #[test]
    fn asking_again_forgets_the_previous_answer() {
        let consent = MediaConsent::default();
        consent.set_wanted(true);
        consent.record(Consent::Allowed);
        assert_eq!(consent.outcome(), Consent::Allowed);

        consent.set_wanted(false);
        assert_eq!(
            consent.outcome(),
            Consent::Allowed,
            "saying no answers nothing"
        );

        consent.set_wanted(true);
        assert_eq!(
            consent.outcome(),
            Consent::HandlerNeverRan,
            "a new ask with no answer yet is not the old answer"
        );
    }

    /// ⛔⛔ **macOS: THE PLATFORM'S ANSWER SURVIVES A FRESH ASK.**
    ///
    /// ▶ `install` records this once at start-up on macOS and no handler ever
    /// records again. ⚠ The first draft cleared it in `set_wanted`, so the very
    /// first press of the microphone button derived `HandlerNeverRan` — and
    /// **every macOS producer was told Wavelyne's handler was broken while their
    /// microphone worked**. ⛔ The old test dodged it by building a *fresh*
    /// `MediaConsent`, which is exactly the sequence the product does not run.
    #[test]
    fn the_hosts_grant_survives_the_producer_asking() {
        let consent = MediaConsent::default();
        // ▶ What `install` does on macOS, at start-up.
        consent.record(Consent::GrantedByHost);
        assert_eq!(consent.outcome(), Consent::GrantedByHost);

        // ▶ What the producer does next, which is the path that was broken.
        consent.set_wanted(true);
        assert_eq!(
            consent.outcome(),
            Consent::GrantedByHost,
            "⛔⛔ pressing the microphone button must not turn the platform's \
             own grant into a report that Wavelyne is broken"
        );

        // ⛔ **THE NEGATIVE CONTROL.** On a platform that DOES install a
        // handler, a fresh ask must still clear the last answer — or a stale
        // `Allowed` would hide a handler that has since stopped running.
        let windows = MediaConsent::default();
        windows.set_wanted(true);
        windows.record(Consent::Allowed);
        windows.set_wanted(false);
        windows.set_wanted(true);
        assert_eq!(windows.outcome(), Consent::HandlerNeverRan);
    }
}
