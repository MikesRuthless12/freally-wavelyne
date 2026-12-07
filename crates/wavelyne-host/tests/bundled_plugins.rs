//! ⛔⛔ **WAVELYNE KNOWS ITS THREE BUNDLED PLUGINS ON A FRESH PROFILE, WITH NO
//! SCAN** — TASK-361A.
//!
//! ▶ Owner, 2026-10-27/28: Freally MIDI Master, Flipcopy and Takelight ship in
//! Wavelyne's installer, and Wavelyne lists them in its browser as stock
//! plugins. ⚠ A first launch has no `plugins.json` and has run no scan, so the
//! three have to be known from what the installer put down, without opening
//! any of them: `scan::bundled_plugins` over Common Files.
//!
//! ⚠ Each version is the one `bundled-plugins.lock` pins, which is what the
//! installer carries — read here from the lock itself, so the two can never be
//! two answers.

use std::path::{Path, PathBuf};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use thiserror as _;
use ts_rs as _;
// ⚠ And the plugin loaders, which `hosting` links into every target of this
// crate — `wavelyne-hostproc` turns it on, so a workspace build or a clippy
// of the two together compiles this test with them (TASK-368B's gate found
// `unused_crate_dependencies` failing it under `-D warnings`).
#[cfg(feature = "hosting")]
use clack_extensions as _;
#[cfg(feature = "hosting")]
use clack_host as _;
#[cfg(feature = "hosting")]
use libloading as _;
#[cfg(feature = "hosting")]
use vst3 as _;
#[cfg(all(feature = "hosting", target_os = "windows"))]
use windows as _;

use wavelyne_host::device::{DeviceDescriptor, PluginFormat};
use wavelyne_host::scan::{self, CacheKey, PluginIndex, ScannedPlugin};
use wavelyne_project::track::{Domain, PluginIdentity};

// ⚠ `allow-expect-in-tests` reaches `#[test]` bodies only; these two helpers
// have no other caller, and the policy is already "expect is fine in a test".

/// The lock, as the installer reads it.
#[allow(clippy::expect_used)]
fn lock() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("bundled-plugins.lock");
    let text = std::fs::read_to_string(&path).expect("the lock is at the repository root");
    serde_json::from_str(&text).expect("the lock is JSON")
}

/// A Common Files of the test's own, with the `.clap` of each name in `names`
/// — what the installer leaves, and nothing a scan would have to open.
#[allow(clippy::expect_used)]
fn common_files(label: &str, names: &[&str]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("wavelyne-bundled-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("CLAP")).expect("makes CLAP");
    for name in names {
        std::fs::write(
            root.join("CLAP").join(format!("{name}.clap")),
            b"a bundled build",
        )
        .expect("writes it");
    }
    root
}

const THREE: [&str; 3] = [
    "Freally MIDI Master",
    "Freally Flipcopy",
    "Freally Takelight",
];

#[test]
fn the_lock_names_the_three_and_their_clap_ids() {
    let pins = lock();
    let pins = pins["plugins"].as_array().expect("a plugins list");
    let known = scan::bundled();
    assert_eq!(known.len(), 3, "{known:?}");
    for (pin, plugin) in pins.iter().zip(known) {
        assert_eq!(plugin.file_name, pin["name"].as_str().unwrap_or_default());
        assert_eq!(plugin.version, pin["version"].as_str().unwrap_or_default());
        assert_eq!(plugin.uid, pin["clap"]["id"].as_str().unwrap_or_default());
        assert_eq!(
            plugin.name,
            pin["clap"]["name"].as_str().unwrap_or_default()
        );
        assert_eq!(
            plugin.vendor,
            pin["clap"]["vendor"].as_str().unwrap_or_default()
        );
    }
    let names: Vec<&str> = known
        .iter()
        .map(|plugin| plugin.file_name.as_str())
        .collect();
    assert_eq!(names, THREE);
    // ⚠ MIDI Master generates notes; the other two take audio.
    assert_eq!(known[0].domain, Domain::Note);
    assert_eq!(known[1].domain, Domain::Audio);
    assert_eq!(known[2].domain, Domain::Audio);
}

#[test]
fn a_fresh_profile_knows_all_three_without_a_scan() {
    let root = common_files("fresh", &THREE);
    // ⛔ A fresh profile: nothing scanned, nothing cached.
    let found = scan::bundled_plugins(&root, &PluginIndex::default());

    assert_eq!(found.len(), 3, "{found:?}");
    let pins = lock();
    for (plugin, pin) in found
        .iter()
        .zip(pins["plugins"].as_array().expect("a list"))
    {
        let descriptor = &plugin.descriptor;
        assert_eq!(descriptor.format, PluginFormat::Clap);
        assert_eq!(
            descriptor.identity.uid,
            pin["clap"]["id"].as_str().unwrap_or_default()
        );
        assert_eq!(
            descriptor.identity.name,
            pin["clap"]["name"].as_str().unwrap_or_default()
        );
        // ⛔ **No version before a scan reads the file** — M2's review reversed
        // "each version matches the pin": the installer keeps a newer copy it
        // did not put down, and nothing here opens the binary, so the pin's
        // version could name a build that is not on disk
        // (`a_newer_copy_the_installer_kept_is_never_listed_with_the_pins_version`).
        assert_eq!(descriptor.identity.version, "", "unknown, never a guess");
        let clap = root
            .join("CLAP")
            .join(format!("{}.clap", pin["name"].as_str().unwrap_or_default()));
        assert_eq!(descriptor.path, clap.display().to_string());
        // ⚠ The same offer a scanned CLAP makes: the window is asked for on load.
        assert!(descriptor.has_editor);
        // ⛔ **Marked stock**, by the one rule the browser asks.
        assert!(
            scan::is_bundled(descriptor),
            "{} is not marked",
            descriptor.identity.name
        );
        // ⛔ And never the key a real file reads as: the first scan describes it
        // for real rather than taking this from the cache.
        assert_ne!(Some(plugin.key.clone()), CacheKey::read(&clap));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// ⛔⛔ **A COPY THE INSTALLER KEPT IS NEVER LISTED AS THE PIN** — `/code-review`,
/// Phase M2.
///
/// ▶ The installer never downgrades: a user's own Freally MIDI Master 1.2
/// stays where it is over a 1.0.0 pin (`packaging/installer/bundled-plugins.nsh`,
/// *keep*). Listed with the lock's version, the browser, the project and the
/// rack card all called it the pin. ⚠ The browse path opens nothing, and
/// nothing in a bundled binary says which build it is without opening it — they
/// carry no version resource (the installer's own header, verified 2026-10-29)
/// — so it is listed with NO version until a scan describes the file for real
/// (`a_scan_that_already_found_one_is_not_doubled`): unknown, never wrong.
#[test]
fn a_newer_copy_the_installer_kept_is_never_listed_with_the_pins_version() {
    let root = common_files("kept", &[]);
    std::fs::write(
        root.join("CLAP").join("Freally MIDI Master.clap"),
        b"Freally MIDI Master 1.2, the user's own build",
    )
    .expect("writes it");
    let pin = &scan::bundled()[0];
    assert_eq!(pin.file_name, "Freally MIDI Master");

    let found = scan::bundled_plugins(&root, &PluginIndex::default());

    assert_eq!(found.len(), 1, "{found:?}");
    let version = &found[0].descriptor.identity.version;
    assert_ne!(
        version, &pin.version,
        "⛔ the copy on disk was named the lock's build without anything having read it"
    );
    assert_eq!(
        version, "",
        "a version nothing read is unknown, never a guess"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn one_the_installer_did_not_put_down_is_not_offered() {
    // ⚠ A machine without the installer — a build from source — or one where a
    // plugin was removed: an Add that can only fail to load is not offered.
    let root = common_files("partial", &["Freally Takelight"]);
    let found = scan::bundled_plugins(&root, &PluginIndex::default());
    let names: Vec<&str> = found
        .iter()
        .map(|plugin| plugin.descriptor.identity.name.as_str())
        .collect();
    assert_eq!(names, ["Freally Takelight"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_scan_that_already_found_one_is_not_doubled() {
    let root = common_files("scanned", &THREE);
    let takelight = &scan::bundled()[2];
    let scanned = PluginIndex {
        plugins: vec![ScannedPlugin {
            descriptor: DeviceDescriptor {
                identity: PluginIdentity {
                    uid: takelight.uid.clone(),
                    name: takelight.name.clone(),
                    vendor: takelight.vendor.clone(),
                    version: "9.9.9".to_owned(),
                },
                format: PluginFormat::Clap,
                path: "where the scan found it".to_owned(),
                domain: Domain::Audio,
                has_editor: true,
                what_it_is: String::new(),
            },
            key: CacheKey {
                path: "where the scan found it".to_owned(),
                modified: 1,
                size: 1,
            },
        }],
        blocked: Vec::new(),
    };
    let found = scan::bundled_plugins(&root, &scanned);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found
        .iter()
        .all(|plugin| plugin.descriptor.identity.uid != takelight.uid));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_their_clap_is_marked_stock() {
    let flipcopy = &scan::bundled()[1];
    let descriptor = |uid: &str, format: PluginFormat| DeviceDescriptor {
        identity: PluginIdentity {
            uid: uid.to_owned(),
            name: "x".to_owned(),
            vendor: "x".to_owned(),
            version: "1".to_owned(),
        },
        format,
        path: String::new(),
        domain: Domain::Audio,
        has_editor: true,
        what_it_is: String::new(),
    };
    assert!(scan::is_bundled(&descriptor(
        &flipcopy.uid,
        PluginFormat::Clap
    )));
    // ⚠ A VST3 carries a class id, never the CLAP id; one that did is not ours.
    assert!(!scan::is_bundled(&descriptor(
        &flipcopy.uid,
        PluginFormat::Vst3
    )));
    assert!(!scan::is_bundled(&descriptor(
        "org.surge-synth-team.surge-xt",
        PluginFormat::Clap
    )));
}

#[test]
fn common_files_is_where_windows_puts_them_and_nowhere_else_has_any() {
    let root = scan::bundled_root();
    if cfg!(windows) {
        let root = root.expect("Windows says where Common Files is");
        assert_eq!(
            Some(root.as_os_str()),
            std::env::var_os("COMMONPROGRAMFILES").as_deref()
        );
    } else {
        assert_eq!(root, None, "the installers that carry them are Windows'");
    }
}
