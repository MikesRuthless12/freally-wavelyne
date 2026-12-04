//! ⛔⛔ **EVERY DEPENDENCY THIS BINARY'S TEST CRATES LINK, ACKNOWLEDGED ONCE.**
//!
//! ## ▶ Why this file exists
//!
//! `[workspace.lints.rust] unused_crate_dependencies = "warn"` plus CI's
//! `-D warnings` means a crate that links a dependency it never names is a
//! build failure. ⛔ **An integration test is its own crate** and inherits
//! `src-tauri/Cargo.toml`'s whole dependency list, so each of the nine test
//! binaries beside this file has to acknowledge all of them — even the ones
//! only one test actually calls.
//!
//! ⚠ **That was twenty-one `use … as _;` lines copied into nine files.**
//! TASK-128 added six crates and the edit was the same ten lines, nine times,
//! for one dependency; TASK-134A's four macOS bindings would have been another
//! thirty-six. ▶ `unused_crate_dependencies` is a **per-crate** lint, so a
//! `use` anywhere in the crate satisfies it — including inside a module — and
//! one file does the job of nine.
//!
//! ## ⚠ Why `tests/common/mod.rs` and not `tests/common.rs`
//!
//! ⛔ Cargo compiles every `.rs` file **directly** in `tests/` as its own test
//! binary. `tests/common.rs` would therefore become a tenth test binary with no
//! tests in it; a file in a subdirectory is not.
//!
//! ## ⛔ The rule
//!
//! **A dependency added to `src-tauri/Cargo.toml` is added here, once.** If a
//! test crate then fails with *"extern crate X is unused"*, the fix is a line
//! in this file and not a line in that test.

// ⚠ Not `pub`: nothing imports anything from here. The file's entire purpose is
// that these names are *mentioned* in the crate, which is what the lint asks
// for. ⛔ `as _` rather than a real binding, so nothing can start depending on
// the import and make this file load-bearing for a reason it was not written
// for.
use wavelyne_app as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_ledger as _;
use wavelyne_project as _;
use serde as _;
// ⚠ `serde_json` was NOT in the nine hand-written blocks, because the tests
// that needed it used it directly and the ones that did not were never told.
// ⛔ That is the cost of a copied list: it was correct per file and incomplete
// as a set, and only collapsing it into one place made the gap visible.
use serde_json as _;
use tauri as _;
use tauri_plugin_dialog as _;
use tauri_plugin_single_instance as _;
use ts_rs as _;

// ⛔ TASK-128 — the updater and the verifier `updater_signature.rs` drives.
use minisign_verify as _;
// ⛔ TASK-155: the updater's own comparator, which `an_rc_install_is_offered_stable.rs` drives.
use semver as _;
use tauri_plugin_updater as _;
// ⛔ TASK-483 — Retro Record's opt-in global hotkey.
use tauri_plugin_global_shortcut as _;
// ⛔ TASK-868 — the one door a headphone's correction curve is fetched through, when the
// producer has allowed it (`src/headphones.rs`).
use wavelyne_fetch as _;

// ⛔ TASK-437 — MixSir's one-session secret, from the operating system.
use getrandom as _;

// ⛔ TASK-134A — the native macOS splash's AppKit bindings. ⚠ Gated, because
// they are only in the graph on macOS; an ungated `use` here would be a build
// failure on Windows and Linux.
#[cfg(target_os = "macos")]
use objc2 as _;
#[cfg(target_os = "macos")]
use objc2_app_kit as _;
#[cfg(target_os = "macos")]
use objc2_foundation as _;
#[cfg(target_os = "macos")]
use objc2_quartz_core as _;

// ⛔ TASK-109A — WebView2's COM permission API, Windows only, same reasoning.
#[cfg(windows)]
use webview2_com as _;
#[cfg(windows)]
use windows_core as _;

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ READING `main.rs` AS TEXT — TASK-137, from the Phase 11 code review.
//
// ▶ Several gates beside this file reason about `src-tauri/src/main.rs` by
// searching it. That is legitimate — the properties they check are about the
// *shape* of the file, which no type can express — but a naive search is
// defeated in two ways, and both were live:
//
//   ⛔ **(a) A comment answers the question.** `reaches_the_door` asked whether a
//      body `contains("load_device(")`, so `// see load_device(` in a command
//      would have satisfied it. The same shape bit from the other side in
//      `splash.window.test.ts`, where a note explaining why a constant is *not*
//      used failed an assertion that it was absent.
//
//   ⛔ **(b) An indented `fn` is taken for a free function.** `body` looked for
//      the first `fn NAME(` *anywhere* and ended at the first `\n}\n` at column
//      0 — so a name that is also a method inside an `impl` resolved to that
//      method, whose closing brace is indented, and the "body" then ran to the
//      end of the whole `impl`. ⚠ `main.rs` has exactly one such name today:
//      `fn new(` at line 5864, inside an `impl`.
//
// ⚠ Both live here rather than in either test, because the two copies of `body`
// had already drifted and a third would have made it three.
// ─────────────────────────────────────────────────────────────────────────────

/// `rust` with its `//` comments removed.
///
/// ⛔ **A comment must never be able to answer a gate.** See (a) above.
///
/// ⚠ Quote-aware, so a `//` inside a string literal survives. Block comments are
/// not handled: this project's Rust uses none, and leaving a `/*` in place is a
/// visible failure where half-removing one would not be.
#[must_use]
pub fn without_comments(rust: &str) -> String {
    let mut out = String::with_capacity(rust.len());
    for line in rust.lines() {
        let bytes: Vec<char> = line.chars().collect();
        let mut quoted = false;
        let mut cut = bytes.len();
        let mut at = 0;
        while at + 1 < bytes.len() {
            if bytes[at] == '"' && (at == 0 || bytes[at - 1] != '\\') {
                quoted = !quoted;
            } else if !quoted && bytes[at] == '/' && bytes[at + 1] == '/' {
                cut = at;
                break;
            }
            at += 1;
        }
        out.extend(bytes.iter().take(cut));
        out.push('\n');
    }
    out
}

/// Where `name` is **declared at column 0**, if it is.
///
/// ⛔ Column 0 and modifiers only — see (b) above. This is what makes the result
/// a free function in `main.rs` rather than "the first place those characters
/// appear", which could be a method inside an `impl` or a mention in a doc
/// comment.
#[must_use]
pub fn declaration_at(source: &str, name: &str) -> Option<usize> {
    let needle = format!("fn {name}(");
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        if let Some(at) = line.find(&needle) {
            // ⚠ Nothing but `pub`, `pub(crate)`, `async`, `const` or `unsafe` may
            // stand between the start of the line and the `fn`.
            let modifiers_only = line[..at].split_whitespace().all(|word| {
                matches!(word, "pub" | "async" | "const" | "unsafe") || word.starts_with("pub(")
            });
            if !line.starts_with(char::is_whitespace) && modifiers_only {
                return Some(offset);
            }
        }
        offset += line.len();
    }
    None
}

/// The body of one column-0 function, **with its comments stripped**.
///
/// ⚠ Panics if the function is not there, because every caller is asserting
/// about a function it believes exists: a silent empty body would turn a
/// rename into a pass.
#[must_use]
pub fn body(source: &str, name: &str) -> String {
    let at = declaration_at(source, name).unwrap_or_else(|| {
        panic!("`{name}` is not declared at column 0 in main.rs — did it get renamed or move into an impl?")
    });
    let rest = &source[at..];
    let end = rest.find("\n}\n").unwrap_or(rest.len());
    without_comments(&rest[..end])
}

/// ⛔ **A file's PRODUCTION half** — everything before its test module.
///
/// ⚠ Anchored on the two lines that can only be the module itself, both at
/// column 0. Cutting at the first `#[cfg(test)]` *anywhere* meant a prose
/// mention of the attribute ended the slice early — `main.rs` carries a loud
/// warning that names it — and three gates then lost the last stretch of
/// production code.
#[must_use]
pub fn production_half(text: &str) -> &str {
    text.find("\n#[cfg(test)]\nmod tests")
        .map_or(text, |at| &text[..at])
}

#[cfg(test)]
mod reading_main_rs {
    use super::{body, declaration_at, production_half, without_comments};

    #[test]
    fn a_comment_is_not_code() {
        let source = "fn wrapper() {\n    // see load_device( over there\n    other();\n}\n";
        assert!(
            !body(source, "wrapper").contains("load_device("),
            "⛔ a comment answered a gate — see (a) in this module's header"
        );
        assert!(body(source, "wrapper").contains("other()"));
    }

    #[test]
    fn a_double_slash_inside_a_string_survives() {
        let source = "fn wrapper() {\n    let url = \"https://x.test/y\";\n}\n";
        assert!(body(source, "wrapper").contains("https://x.test/y"));
    }

    #[test]
    fn an_indented_method_is_not_a_free_function() {
        // ⛔ (b). `new` exists only as a method here, so there is no column-0
        // declaration to find and `declaration_at` must say so rather than
        // pointing into the `impl`.
        let source = "impl Thing {\n    fn new(x: u8) -> Self {\n        Self(x)\n    }\n}\n";
        assert!(declaration_at(source, "new").is_none());
    }

    #[test]
    fn a_mention_in_a_doc_comment_is_not_a_declaration() {
        let source = "/// See fn helper( for the rest.\nfn real() {\n    ok();\n}\n";
        assert!(declaration_at(source, "helper").is_none());
        assert!(declaration_at(source, "real").is_some());
    }

    #[test]
    fn modifiers_are_allowed_in_front() {
        for line in [
            "fn f() {\n}\n",
            "pub fn f() {\n}\n",
            "async fn f() {\n}\n",
            "pub async fn f() {\n}\n",
            "pub(crate) fn f() {\n}\n",
        ] {
            assert!(declaration_at(line, "f").is_some(), "missed: {line}");
        }
    }

    #[test]
    fn the_production_half_stops_at_the_module_not_at_a_mention() {
        let source =
            "fn a() {}\n// nothing #[cfg(test)] above this line\nfn b() {}\n#[cfg(test)]\nmod tests {\n}\n";
        let half = production_half(source);
        assert!(half.contains("fn b()"), "⛔ the slice ended at the comment");
        assert!(!half.contains("mod tests"));
    }

    #[test]
    fn without_comments_keeps_the_line_count() {
        // ⚠ Offsets are not preserved, but line structure is — a body that
        // collapsed to one line would break every `lines()` walk over it.
        assert_eq!(without_comments("a // x\nb\nc // y\n").lines().count(), 3);
    }
}
