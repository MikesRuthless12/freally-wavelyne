/// <reference types="vite/client" />

/**
 * The version this bundle was built from, injected by Vite from `package.json`.
 *
 * ⛔ **This is not a second source of truth, and the reason is a gate rather
 * than a promise.** `scripts/ci-local.mjs`'s pre-flight refuses to run at all
 * unless `package.json` and `Cargo.toml`'s `[workspace.package]` version are
 * the same string — so this constant and the `version` that `build_info`
 * reports out of `CARGO_PKG_VERSION` cannot disagree. Without that gate this
 * would be exactly the "two copies drift" mistake the rest of the codebase is
 * written against.
 *
 * ⚠ It exists because the titlebar has to name the build in **three** places
 * that are not all Tauri: the packaged application, `vite dev` in a browser,
 * and Playwright's Chromium. Only the first has a Rust side to ask, and a
 * titlebar reading "Freally Wavelyne" with a hole where the version goes is what
 * every e2e screenshot would show.
 */
declare const __APP_VERSION__: string;
