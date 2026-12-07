//! ⛔⛔ **A PLUGIN'S DLLS ARE NEVER LOOKED FOR IN THE WORKING DIRECTORY** — Gemini's review, S-13.
//!
//! ▶ The sandbox runs `wavelyne-hostproc` with `%TEMP%` as its working directory
//! (`sandbox.rs`, `scan.rs`), and Windows' default DLL search order looks in the working
//! directory for a plugin's dependent DLLs. Anything able to write a DLL into the user's own
//! `%TEMP%` could have it loaded into a plugin's process under a name the plugin asks for.
//! [`wavelyne_host::vst3::no_dll_from_the_working_directory`], called first thing in
//! `wavelyne-hostproc`'s `main`, takes the working directory out of the search
//! (`SetDllDirectoryW("")`) and nothing else, so a plugin that leans on `PATH` or the system
//! folders still finds what it finds today.
//!
//! ⚠ Its own binary: the call changes the whole process, and so does the working directory this
//! test moves into.

// ⚠ Windows only, and only with `hosting`: everywhere else this file holds nothing, so the
// dependencies every test binary links are all unused there. A crate-level `#![cfg]` would
// empty the file *and* drop its attributes, and clippy's `-D warnings` then failed on Linux
// and macOS (GitHub's first public run, 2026-12-07); the test sits in a module instead.
#![cfg_attr(
    not(all(windows, feature = "hosting")),
    allow(unused_crate_dependencies)
)]
#![allow(clippy::expect_used)]

#[cfg(all(windows, feature = "hosting"))]
mod on_windows {
    // ⚠ Workspace dependencies this test does not use — see `bundled_plugins.rs`.
    use clack_extensions as _;
    use clack_host as _;
    use serde as _;
    use serde_json as _;
    use thiserror as _;
    use ts_rs as _;
    use vst3 as _;
    use wavelyne_project as _;
    use windows as _;

    /// Loads a DLL by its bare name, the way a plugin asks for a dependency.
    ///
    /// ⚠ `unsafe` here only: loading a library runs its initialisation, and these are copies of a
    /// system DLL (as `a_keyed_voice_allocates_nothing.rs` allows its one item).
    #[allow(unsafe_code)]
    fn loads_by_name(name: &str) -> bool {
        // SAFETY: the DLL is a copy of a system DLL with no initialisation of its own beyond the
        // system's; it is loaded and dropped at once.
        unsafe { libloading::Library::new(name) }.is_ok()
    }

    #[test]
    fn a_dll_in_the_working_directory_is_not_loaded() {
        let system = std::env::var_os("SystemRoot").map_or_else(
            || std::path::PathBuf::from(r"C:\Windows"),
            std::path::PathBuf::from,
        );
        let source = system.join("System32").join("version.dll");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after 1970")
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("wavelyne-s13-{}-{now}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        std::fs::copy(&source, folder.join("s13-before.dll")).expect("a probe DLL");
        std::fs::copy(&source, folder.join("s13-after.dll")).expect("a second probe DLL");
        std::env::set_current_dir(&folder).expect("into the scratch folder");

        // The probe works: before the call, a DLL in the working directory is found by name.
        assert!(
            loads_by_name("s13-before.dll"),
            "the probe itself is broken: Windows did not find a DLL in the working directory"
        );

        assert!(
            wavelyne_host::vst3::no_dll_from_the_working_directory(),
            "SetDllDirectoryW(\"\") failed"
        );
        assert!(
            !loads_by_name("s13-after.dll"),
            "⛔ a DLL in the working directory was still loaded by name"
        );
    }
}
