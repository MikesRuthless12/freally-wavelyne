//! # `ronin-app`
//!
//! The application layer behind the Tauri seam — what the commands *answer*,
//! separated from the macro plumbing that exposes them.
//!
//! The front end never talks to `ronin-audio` or `ronin-project` directly.
//! Every call crosses this seam, which is what makes the command surface
//! something a ts-rs drift gate can check.
//!
//! ⚠ **Where the `#[tauri::command]` wrappers live, and why it is not here.**
//! `tauri::generate_context!` reads `tauri.conf.json` and the permission
//! manifest that `tauri_build::build()` produced, and it resolves both relative
//! to *the crate being compiled*. Only `src-tauri` runs that build script, so
//! only `src-tauri` can host the wrappers. Keeping the answers here rather than
//! there is the useful half of the split anyway: this crate has no `tauri`
//! dependency, so it compiles and tests in a fraction of the time and without a
//! window.
//!
//! ⚠ A meter never comes back through this seam. Build Philosophy §5: a readout
//! that can lie will, and a meter through a JSON IPC channel lies under load —
//! meters read a shared-memory ring instead, from Phase 2.

pub mod crash;
pub mod prefs;
pub mod store;
pub mod window;

use serde::Serialize;
use ts_rs::TS;

/// What the front end is told about the build it is running inside.
///
/// ⛔ Every field here is a fact about *this build*. Nothing about the machine,
/// the user or the session belongs in it — charter rule 3, and the legal and
/// privacy matrix packet-captures a whole session to check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct BuildInfo {
    /// The version, read from `Cargo.toml` at compile time so it cannot drift
    /// from the tag the way a hand-maintained constant does.
    pub version: &'static str,
    /// The target triple this binary was compiled for.
    pub target: &'static str,
}

impl BuildInfo {
    /// The build's own facts.
    #[must_use]
    pub fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            target: current_target(),
        }
    }
}

/// The target triple, resolved at compile time.
///
/// `std` has no stable way to ask, and a build script that writes one is a
/// build script to keep working; the five triples Ronin ships to are named here
/// and anything else is honest about not knowing.
const fn current_target() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "aarch64-pc-windows-msvc"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else {
        "unknown"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_info_reports_the_crate_version() {
        // ⛔ Not a tautology: `ronin-app` and `freally-ronin` both inherit
        // `version.workspace`, so this fails the moment one of them stops doing
        // that — which is how a bundle ends up carrying the previous version
        // number, the classic release bug and step 2 of the release build.
        assert_eq!(BuildInfo::current().version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn build_info_carries_nothing_about_the_machine() {
        // Charter rule 3. If a field is ever added that names the user, the
        // host or a path, this test is where it should become a conversation.
        let json = serde_json::to_string(&BuildInfo::current()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let object = value.as_object().unwrap();
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["target", "version"]);
    }

    #[test]
    fn the_target_triple_is_one_ronin_ships_to() {
        assert_ne!(
            current_target(),
            "unknown",
            "this build is for a target the packaging matrix does not cover"
        );
    }
}
