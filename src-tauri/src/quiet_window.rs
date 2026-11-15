//! ⛔⛔ **EVERY WINDOW'S WEB VIEW, SWITCHED QUIET** — TASK-679A, charter rule 3,
//! *"Nothing phones home"*.
//!
//! ▶ Found 2026-11-14 by Freally MIDI Master's app leg: WebView2, left to
//! itself, holds HTTPS connections to Microsoft and HTTP to CDNs while the page
//! asks for nothing — component updates, the variations seed, domain
//! reliability, sync, network time, the optimisation hints. ⚠ None of it is the
//! page's doing, so nothing in `src/` could see it and the CSP cannot stop it:
//! it is the browser process's own traffic, and only its command line turns it
//! off.
//!
//! # ⛔ One string, every window
//!
//! - **Every window Wavelyne builds in Rust is built by [`builder`]**, which
//!   gives it [`BROWSER_ARGS`]. `tests/every_web_view_is_quiet.rs` fails if any
//!   other file names a web-view builder.
//! - **The main window is `tauri.conf.json`'s**, and its `additionalBrowserArgs`
//!   is this same string, pinned by a test below.
//! - ⛔ **They must be identical, not merely equivalent.** Every window shares
//!   one WebView2 environment (one user-data folder), and WebView2 refuses to
//!   create a second web view in it with different arguments: the window would
//!   simply fail to open.
//!
//! # ⛔ Setting the arguments REPLACES Tauri's own
//!
//! ▶ `wry` 0.57.1 (`src/webview2/mod.rs`, `create_environment`) passes, when
//! the application gives none:
//!
//! - `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection` — the
//!   text-selection *mini menu* (wry#535) and SmartScreen (tauri#1345);
//! - `--autoplay-policy=no-user-gesture-required`, because a web view's
//!   `autoplay` is on by default and Tauri never turns it off — an
//!   `AudioContext` that starts without a press.
//!
//! ⚠ Giving any arguments drops both, so both are written out again here. And
//! **one** `--disable-features` list: Chromium reads only the last one it is
//! given, so a second list would silently re-enable the first's features.
//!
//! # ⚠ What the switches cannot reach
//!
//! - **Windows only.** WKWebView and WebKitGTK take no browser arguments; Tauri
//!   ignores them there.
//! - **`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` is appended, not substituted**
//!   (Microsoft's `CreateCoreWebView2EnvironmentWithOptions`: *"it is appended
//!   to the corresponding values"*), so the CDP probes' `--remote-debugging-port`
//!   keeps these in force — the release window over CDP is the shipped one.

/// ⛔⛔ **WHAT EVERY WAVELYNE WEB VIEW IS STARTED WITH.**
///
/// ⚠ One literal, so the string a probe reads off `msedgewebview2.exe`'s
/// command line can be searched for here.
pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,NetworkTimeServiceQuerying,AutofillServerCommunication,OptimizationHints,msOneAuthWAM,msForceOneAuthWAM,DnsOverHttpsUpgrade --autoplay-policy=no-user-gesture-required --disable-background-networking --disable-component-update --disable-variations-seed-fetch --metrics-recording-only --disable-domain-reliability --no-pings --disable-sync";

/// ⛔ **A web-view window, quiet.** The only `WebviewWindowBuilder` in the
/// application: every window Wavelyne builds starts here, so none can be built
/// without [`BROWSER_ARGS`].
pub fn builder<'a, R: tauri::Runtime, M: tauri::Manager<R>>(
    manager: &'a M,
    label: impl Into<String>,
    url: tauri::WebviewUrl,
) -> tauri::WebviewWindowBuilder<'a, R, M> {
    tauri::WebviewWindowBuilder::new(manager, label, url).additional_browser_args(BROWSER_ARGS)
}

#[cfg(test)]
mod tests {
    use super::BROWSER_ARGS;

    /// ⛔ **Tauri's own features off**, as `wry` 0.57.1 passes them by default
    /// (`src/webview2/mod.rs`, `create_environment`).
    const TAURI_FEATURES: [&str; 3] = ["msWebOOUI", "msPdfOOUI", "msSmartScreenProtection"];

    /// ⛔ **Tauri's own switches**, the same place: autoplay is on by default in
    /// every web view Tauri builds.
    const TAURI_SWITCHES: [&str; 1] = ["--autoplay-policy=no-user-gesture-required"];

    /// ⛔ **The features that phone home**, joined to Tauri's in the one list.
    ///
    /// ▶ **And the three Freally MIDI Master's app leg found still talking** (its
    /// session, 2026-11-14 night, by disabling 32 candidates and halving): the
    /// webview's main browser process, outside Chromium's network stack, held
    /// HTTPS to Office's front door (`2603:1036:304::/48`) through Microsoft's
    /// account broker: `msOneAuthWAM` enables it and `msForceOneAuthWAM` forces
    /// it, so both must be off. And the network service upgraded name lookups to
    /// the ISP's DNS-over-HTTPS proxy: `DnsOverHttpsUpgrade`.
    const QUIET_FEATURES: [&str; 6] = [
        "NetworkTimeServiceQuerying",
        "AutofillServerCommunication",
        "OptimizationHints",
        "msOneAuthWAM",
        "msForceOneAuthWAM",
        "DnsOverHttpsUpgrade",
    ];

    /// ⛔ **The switches that stop the browser's own traffic.**
    const QUIET_SWITCHES: [&str; 7] = [
        "--disable-background-networking",
        "--disable-component-update",
        "--disable-variations-seed-fetch",
        "--metrics-recording-only",
        "--disable-domain-reliability",
        "--no-pings",
        "--disable-sync",
    ];

    const DISABLE_FEATURES: &str = "--disable-features=";

    fn switches() -> Vec<&'static str> {
        BROWSER_ARGS.split_whitespace().collect()
    }

    /// The one `--disable-features` list, split.
    fn disabled_features() -> Vec<&'static str> {
        let lists: Vec<&str> = switches()
            .into_iter()
            .filter_map(|switch| switch.strip_prefix(DISABLE_FEATURES))
            .collect();
        assert_eq!(
            lists.len(),
            1,
            "⛔ {} `--disable-features` lists — Chromium reads only the last, so every other \
             list's features are silently back on: {BROWSER_ARGS}",
            lists.len()
        );
        lists[0].split(',').collect()
    }

    #[test]
    fn there_is_one_disable_features_list() {
        let features = disabled_features();
        assert!(
            features.iter().all(|feature| !feature.is_empty()),
            "an empty entry in the list: {features:?}"
        );
        let mut unique = features.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(
            unique.len(),
            features.len(),
            "a feature named twice: {features:?}"
        );
    }

    #[test]
    fn every_quiet_feature_and_switch_is_passed() {
        let features = disabled_features();
        for feature in QUIET_FEATURES {
            assert!(
                features.contains(&feature),
                "⛔⛔ `{feature}` is not in the --disable-features list — the web view phones \
                 home for it (TASK-679A)"
            );
        }
        let switches = switches();
        for switch in QUIET_SWITCHES {
            assert!(
                switches.contains(&switch),
                "⛔⛔ `{switch}` is not passed — the web view's own traffic is back on \
                 (TASK-679A): {BROWSER_ARGS}"
            );
        }
    }

    #[test]
    fn tauris_own_defaults_are_kept() {
        let features = disabled_features();
        for feature in TAURI_FEATURES {
            assert!(
                features.contains(&feature),
                "⛔ Tauri's own `{feature}` is no longer disabled — giving any browser arguments \
                 replaces wry's defaults, so they are written out here or they are gone"
            );
        }
        let switches = switches();
        for switch in TAURI_SWITCHES {
            assert!(
                switches.contains(&switch),
                "⛔ Tauri's own `{switch}` is no longer passed — an `AudioContext` would wait for \
                 a press it never needed before"
            );
        }
    }

    #[test]
    fn the_string_is_one_space_between_switches() {
        // ⚠ WebView2 splits the string itself; a stray tab, newline or double
        // space is a switch nobody can read back off the command line.
        assert_eq!(BROWSER_ARGS, switches().join(" "));
        assert!(
            switches().iter().all(|switch| switch.starts_with("--")),
            "a word that is not a switch: {BROWSER_ARGS}"
        );
    }

    #[test]
    fn every_configured_window_carries_the_same_arguments() {
        // ⛔ The main window is `tauri.conf.json`'s, built by Tauri before the
        // setup closure runs. It shares the WebView2 environment with every
        // window `builder` makes, so its string must be this one exactly.
        let config = include_str!("../tauri.conf.json");
        let value: serde_json::Value = serde_json::from_str(config).expect("tauri.conf.json");
        let windows = value["app"]["windows"]
            .as_array()
            .expect("tauri.conf.json declares no windows");
        assert!(!windows.is_empty(), "no configured window to check");
        for window in windows {
            assert_eq!(
                window["additionalBrowserArgs"].as_str(),
                Some(BROWSER_ARGS),
                "⛔⛔ the `{}` window's `additionalBrowserArgs` is not `quiet_window::BROWSER_ARGS` \
                 — it phones home, or it fails to open beside the others",
                window["label"].as_str().unwrap_or("main")
            );
        }
    }
}
