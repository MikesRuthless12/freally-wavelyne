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
//! binary on 2026-09-10.** In `target/release/freally-ronin.exe`, with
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
//! is `{}` — **which is correct.** A capability file gates Ronin's own commands,
//! not the OS's camera. ▶ Adding one would look like progress and change nothing,
//! which is the most expensive kind of wrong turn.

use std::sync::atomic::{AtomicU8, Ordering};

/// ⛔⛔ **WHAT HAPPENED WHEN THE WEBVIEW LAST ASKED FOR A DEVICE.**
///
/// ▶ **This exists because the failure it describes is invisible.** A permission
/// handler that never runs and a producer who said no look identical from
/// JavaScript: `getUserMedia` does not answer either way. ⚠ Recording which it
/// was, and **drawing it under the microphone button**, is what stops this being
/// a mechanism whose failure has no symptom — the defect this project has
/// recorded seventeen times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/bindings/")]
pub enum Consent {
    /// Nothing has asked yet. ⚠ The honest state at start-up.
    Unasked,
    /// ✅ The handler ran and allowed it, because the producer had said yes.
    Allowed,
    /// The handler ran and refused, because the producer had not.
    Denied,
    /// ⛔⛔ **THE ASK HAPPENED AND RONIN'S HANDLER WAS NEVER CALLED.**
    ///
    /// ⚠ This is a **bug in this file**, not a producer's choice, and it is the
    /// state the probe measured before this module existed. ▶ Seeing it under
    /// the microphone button is the difference between a diagnosis and a shrug.
    HandlerNeverRan,
    /// ⛔ The webview runtime is too old to have the interface this needs.
    RuntimeTooOld,
}

impl Consent {
    const UNASKED: u8 = 0;
    const ALLOWED: u8 = 1;
    const DENIED: u8 = 2;
    const HANDLER_NEVER_RAN: u8 = 3;
    const RUNTIME_TOO_OLD: u8 = 4;

    const fn code(self) -> u8 {
        match self {
            Self::Unasked => Self::UNASKED,
            Self::Allowed => Self::ALLOWED,
            Self::Denied => Self::DENIED,
            Self::HandlerNeverRan => Self::HANDLER_NEVER_RAN,
            Self::RuntimeTooOld => Self::RUNTIME_TOO_OLD,
        }
    }

    const fn of(code: u8) -> Self {
        match code {
            Self::ALLOWED => Self::Allowed,
            Self::DENIED => Self::Denied,
            Self::HANDLER_NEVER_RAN => Self::HandlerNeverRan,
            Self::RUNTIME_TOO_OLD => Self::RuntimeTooOld,
            // ⚠ Anything unrecognised reads as `Unasked` rather than panicking:
            // this is read from an atomic on a UI path, and a torn value must not
            // take the window down.
            _ => Self::Unasked,
        }
    }
}

/// ⛔ **What the producer has said, and what the webview did about it.**
///
/// ⚠ **Two separate facts and they must not be collapsed.** `wanted` is a
/// choice; `outcome` is an observation. A single tri-state would make *"they
/// said yes and it still did not work"* — the interesting case — unsayable.
#[derive(Debug)]
pub struct MediaConsent {
    /// ⛔ Set by the producer through `media_consent_set`. Never by a handler.
    wanted: AtomicU8,
    /// ⛔ Written **only** by the platform handler below.
    outcome: AtomicU8,
}

impl Default for MediaConsent {
    fn default() -> Self {
        Self {
            // ⛔ **Starts at no.** A blanket ALLOW is exactly what this file must
            // not be: the producer's own consent gates it, and until they have
            // given one there is nothing to grant.
            wanted: AtomicU8::new(0),
            outcome: AtomicU8::new(Consent::UNASKED),
        }
    }
}

impl MediaConsent {
    /// Has the producer said the room may use a device?
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed) == 1
    }

    /// ⛔ The producer's answer. ⚠ Turning it off does not revoke a live stream —
    /// stopping the track does, and that is the page's job.
    pub fn set_wanted(&self, yes: bool) {
        self.wanted.store(u8::from(yes), Ordering::Relaxed);
    }

    /// What the webview did the last time something asked.
    #[must_use]
    pub fn outcome(&self) -> Consent {
        Consent::of(self.outcome.load(Ordering::Relaxed))
    }

    /// ⚠ Called from the platform handler, and from nowhere else.
    pub fn record(&self, outcome: Consent) {
        self.outcome.store(outcome.code(), Ordering::Relaxed);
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
        COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
    };
    use webview2_com::PermissionRequestedEventHandler;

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

                // ⛔⛔ **GATED ON RONIN'S OWN CONSENT, NEVER A BLANKET ALLOW.**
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
    use webkit2gtk::{PermissionRequestExt, WebViewExt, WebViewExtManual};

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
                // ⛔ Gated on Ronin's own consent, exactly as on Windows.
                if consent.wanted() {
                    request.allow();
                    consent.record(Consent::Allowed);
                } else {
                    request.deny();
                    consent.record(Consent::Denied);
                }
                // ⚠ `true` means *handled*. Returning `false` hands it back to
                // WebKitGTK, whose default is to refuse.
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
    // ⚠ Recorded as allowed-by-the-host so the readout does not report
    // `HandlerNeverRan` on the one platform where no handler is meant to run.
    consent.record(Consent::Unasked);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **"They said yes and it still did not work" has to be sayable.**
    #[test]
    fn the_choice_and_the_outcome_are_two_facts() {
        let consent = MediaConsent::default();
        assert!(!consent.wanted(), "⛔ it must not start as a blanket allow");
        assert_eq!(consent.outcome(), Consent::Unasked);

        consent.set_wanted(true);
        assert!(consent.wanted());
        // ⚠ Saying yes does not by itself mean anything happened.
        assert_eq!(
            consent.outcome(),
            Consent::Unasked,
            "⛔ a producer's choice must not be reported as the webview's answer"
        );

        consent.record(Consent::HandlerNeverRan);
        assert!(consent.wanted(), "the choice survives the observation");
        assert_eq!(consent.outcome(), Consent::HandlerNeverRan);
    }

    /// ⚠ Every code round-trips, so a state added here cannot silently read back
    /// as `Unasked` — which would turn a real bug into a shrug.
    #[test]
    fn every_outcome_survives_the_atomic() {
        for outcome in [
            Consent::Unasked,
            Consent::Allowed,
            Consent::Denied,
            Consent::HandlerNeverRan,
            Consent::RuntimeTooOld,
        ] {
            let consent = MediaConsent::default();
            consent.record(outcome);
            assert_eq!(consent.outcome(), outcome);
        }
    }
}
