//! ⛔⛔ **THE DRUM PACKS ARE REACHABLE, AND THE SHIPPED ROOT DID NOT OPEN A DOOR.**
//!
//! ▶ Owner instruction, 2026-09-02: *"don't forget the 'Drum Packs' and 'Drum
//! One Shots' libraries that 'Freally MIDI Master' has, so that way i can have
//! an actual good 'Drum' library for my app"*.
//!
//! ## ⚠ Two things this has to prove, and the second is the important one
//!
//! 1. **The packs are listed and their samples can be previewed.** A library
//!    that draws eleven names and plays nothing is this project's most repeated
//!    defect, and it has shipped that way before.
//! 2. ⛔⛔ **The shipped root did not widen `preview_browse`'s security rule.**
//!    `SECURITY.md`'s rule is that a path arriving from the page is accepted
//!    only if Wavelyne already has a record of it, and until today the only record
//!    was a folder chosen in a **native dialog the page cannot open**. Adding a
//!    second kind of record is exactly the change that quietly turns a closed
//!    door into an open one — so these check that a shipped root answers
//!    `knows` for its own contents and for **nothing else**, and that it never
//!    appears in the list a producer can add to, count against, or remove from.

use wavelyne_app::preview::{home, Place, Roots};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

use std::path::{Path, PathBuf};

/// The kits as they sit in the workspace. ⚠ `None` on a machine without them, so
/// these skip loudly rather than failing — `HANDOFF.md` trap 15.
fn kits() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .parent()?
        .join("src-tauri")
        .join("assets")
        .join("kits");
    root.is_dir().then_some(root)
}

#[test]
fn the_home_screen_lists_all_eleven_packs() {
    let Some(kits) = kits() else {
        eprintln!("⚠ `src-tauri/assets/kits` is not on this machine — the pack gate did not run.");
        return;
    };
    let screen = home(&[], &kits);
    assert_eq!(screen.kits.len(), 11, "a drum pack went missing");

    for kit in &screen.kits {
        assert!(!kit.name.is_empty(), "{} has no name", kit.id);
        // ⛔ **A pack with no pads is a row that plays nothing.**
        assert!(kit.pads > 0, "{} lists no pads", kit.id);
        assert!(
            Path::new(&kit.path).is_dir(),
            "{} points at something that is not a folder",
            kit.id
        );
    }
}

#[test]
fn the_place_counts_the_packs_rather_than_the_devices() {
    // ⚠ A pack is not a device, so `devices_in` answers zero for this place —
    // and a place that said "0" beside eleven kits would read as an empty
    // library. The count is the packs'.
    let Some(kits) = kits() else { return };
    let screen = home(&[], &kits);
    let packs = screen
        .places
        .iter()
        .find(|row| row.place == Place::DrumPacks)
        .expect("the Drum Packs place is missing from the home screen");
    assert_eq!(packs.count, 11);
    assert_eq!(packs.label_key, "places.drumPacks");
}

#[test]
fn a_shipped_root_makes_its_own_samples_browsable() {
    // ⛔ Without this every one of the 407 one-shots is a row that refuses to
    // play: `preview_file` asks `knows` before it opens anything.
    let Some(kits) = kits() else { return };
    let mut roots = Roots::new();
    roots
        .remember_shipped(&kits)
        .expect("the kits folder was not accepted");

    let sample = kits.join("trap-default").join("kick.wav");
    assert!(sample.exists(), "the fixture sample is missing");
    assert!(
        roots.knows(&sample).is_some(),
        "⛔ a bundled one-shot is not browsable, so the whole library is silent"
    );
}

#[test]
fn a_shipped_root_answers_for_nothing_outside_itself() {
    // ⛔⛔ **THE SECURITY HALF.** A record that answered for its parent — or for
    // a path that walks out of it — would be the open door.
    let Some(kits) = kits() else { return };
    let mut roots = Roots::new();
    roots.remember_shipped(&kits).expect("not accepted");

    // ⚠ The parent of the kits folder holds the whole bundle. It must not be
    // browsable just because one directory inside it is.
    let parent = kits.parent().expect("no parent").to_path_buf();
    assert!(
        roots.knows(&parent).is_none(),
        "⛔ the shipped root answered for its own parent"
    );

    // ⚠ And `knows` canonicalises, so a walk back out resolves and is refused.
    let escape = kits.join("trap-default").join("..").join("..").join("..");
    assert!(
        roots.knows(&escape).is_none(),
        "⛔ a path that walks out of the shipped root was accepted"
    );

    // ⚠ Something that does not exist at all is refused rather than guessed at.
    assert!(roots.knows(kits.join("no-such-pack")).is_none());
}

#[test]
fn a_shipped_root_is_not_a_folder_the_producer_can_manage() {
    // ⛔ It is not theirs: it must not be listed among the folders they added,
    // must not count against the five-folder limit, and must not be removable.
    // ⚠ Each of those is a different answer `Roots` gives, so each is checked —
    // one of them being right proves nothing about the others.
    let Some(kits) = kits() else { return };
    let mut roots = Roots::new();
    roots.remember_shipped(&kits).expect("not accepted");

    assert!(
        roots.all().is_empty(),
        "⛔ the shipped root appeared in the producer's own folder list"
    );

    let screen = home(roots.all(), &kits);
    assert!(
        screen.roots.is_empty(),
        "⛔ the shipped root was drawn as a folder the producer added"
    );

    // ⛔ And `forget` cannot take it away — a producer who deleted the drum
    // library by right-clicking it would have no way to get it back.
    let path = kits.to_string_lossy().into_owned();
    assert!(!roots.forget(&path), "⛔ the shipped root was removable");
    assert!(
        roots
            .knows(kits.join("trap-default").join("kick.wav"))
            .is_some(),
        "⛔ the library stopped being browsable after a forget"
    );
}

#[test]
fn remembering_the_same_shipped_root_twice_does_not_duplicate_it() {
    // ⚠ `browser_home` records it on **every call**, because the resource path
    // is only known once the app handle exists. That has to be idempotent or the
    // list grows without bound while the application runs.
    let Some(kits) = kits() else { return };
    let mut roots = Roots::new();
    for _ in 0..5 {
        roots.remember_shipped(&kits).expect("not accepted");
    }
    assert!(roots.knows(&kits).is_some());
    assert!(roots.all().is_empty());
}

#[test]
fn a_folder_that_is_not_there_is_refused_rather_than_recorded() {
    // ⚠ A development checkout with no bundled kits must not end up with a
    // record pointing at nothing — `knows` would then answer for a path that
    // resolves somewhere unexpected the moment the directory appears.
    let mut roots = Roots::new();
    assert!(roots
        .remember_shipped(Path::new("no-such-directory-anywhere"))
        .is_none());
    assert!(roots
        .knows(Path::new("no-such-directory-anywhere"))
        .is_none());
}
