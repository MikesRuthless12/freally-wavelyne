//! The slot, the spool and the sweep, tested without any product's render.
//!
//! ⚠ **Moved with the code from MIDI Master's `plugin/src/drag.rs`** (Unloop
//! TASK-059). The tests that are about *what* MIDI Master drags — lane names,
//! part files, byte-equal SMFs — stayed there; these are the ones about the
//! mechanism, driven by a closure that "renders" fixed bytes.

use super::*;

/// The product name these tests spool under — its own folder, so a test run
/// never counts or sweeps a real product's drags.
const PRODUCT: &str = "Freally Drag Tests";

fn root() -> PathBuf {
    spool_root(PRODUCT).expect("the test product is a plain name")
}

/// A render of one small MIDI file, as a product's closure would hand it over.
fn one_file(
    name: &'static str,
) -> impl FnOnce(&Progress) -> Result<Rendered, String> + Send + 'static {
    move |progress| {
        progress.step(1, 1);
        Ok(Rendered {
            files: vec![(name.to_owned(), b"MThd".to_vec())],
            alternative: Vec::new(),
        })
    }
}

/// Exclusive use of the spool root, for the tests that count what is in it.
///
/// ⛔⛔ **The spool root is ONE directory shared by every test in this module,
/// and `cargo test` runs them on parallel threads in a single process — so they
/// also share the `{pid}-` prefix the folder names are built from.** A test that
/// asserts no folder with that prefix survives is only making a statement about
/// *its own* render if nothing else is spooling at the time.
///
/// ⚠ **Holding the guard is not enough on its own — a test must also let its
/// render finish before releasing it**, because `prepare` spawns a thread that
/// claims its folder later. That is what [`settle`] is for, and every holder of
/// this guard calls it. ⛔⛔ **And `settle` is not enough for a *cancelled*
/// render**: a disowned render publishes no terminal status by design, so any
/// test that ends with a render still disowned calls [`settle_spool`].
///
/// ⚠ The poison is deliberately ignored: a sibling test failing while holding
/// this must not turn every other test in the module red as well.
fn spool_guard() -> MutexGuard<'static, ()> {
    static SPOOL: Mutex<()> = Mutex::new(());
    held(&SPOOL)
}

/// Every spool folder this process owns right now.
fn spool_folders() -> Vec<PathBuf> {
    let prefix = format!("{}-", std::process::id());
    std::fs::read_dir(root())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
        })
        .collect()
}

/// Wait until no disowned render is still holding a folder. See [`spool_guard`].
fn settle_spool() {
    for _ in 0..600 {
        if spool_folders().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("a disowned render never gave its spool folder back");
}

/// Wait for the prepare thread, without a fixed sleep that would either be
/// flaky or slow.
fn settle(drags: &Drags) -> Status {
    for _ in 0..600 {
        let status = drags.status();
        // ⚠ Matched on the variant rather than compared, since `Preparing`
        // carries how far it has got — any `done` is still preparing.
        if !matches!(status, Status::Preparing { .. }) {
            return status;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the prepare thread never published a terminal status");
}

#[test]
fn preparing_writes_the_files_where_the_drop_target_can_read_them() {
    let _spool = spool_guard();
    let drags = Drags::new(PRODUCT);
    if !supported_in(false) {
        // Off the three desktops this is a refusal, and that is the tested
        // behaviour.
        assert!(drags.prepare(false, one_file("Kick.mid")).is_err());
        return;
    }
    drags
        .prepare(false, one_file("Kick.mid"))
        .expect("a render must be preparable");
    assert_eq!(settle(&drags), Status::Ready);

    // ⛔ The bytes really are on disk under the name the caller gave —
    // `Ready` is a claim about the filesystem, and a status that said so
    // without it being true is the readout-that-lies failure.
    let prepared = drags.prepared().expect("ready with a payload");
    assert_eq!(
        prepared
            .paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        ["Kick.mid"]
    );
    assert!(prepared.paths[0].is_file(), "the file was not written");
    let dir = prepared
        .dir
        .clone()
        .expect("a rendered drag has a spool folder");
    assert!(
        dir.starts_with(root()),
        "spooled outside the product's own folder"
    );

    // And abandoning the gesture takes the folder back with it.
    drags.cancel();
    assert!(!dir.exists(), "an abandoned drag left its render on disk");
}

#[test]
fn two_drags_do_not_write_over_each_other() {
    let _spool = spool_guard();
    // ⛔ The reason the spool folder is a counter and not anything about the
    // content: the same name can carry different bytes.
    let first = fresh_spool_dir(&root()).expect("a spool folder must be claimable");
    let second = fresh_spool_dir(&root()).expect("and a second one");
    assert_ne!(first, second);
    assert!(
        first.is_dir() && second.is_dir(),
        "both are claimed on disk"
    );
    remove(&first);
    remove(&second);
}

#[test]
fn a_render_that_finishes_after_being_cancelled_takes_its_own_folder_back() {
    let _spool = spool_guard();
    // ⛔⛔ **The leak a review found, and the one most likely to happen:**
    // releasing before the bytes exist is the ordinary abandonment. `cancel`
    // cannot reach into a running render, so without the generation the files
    // landed in the slot and nothing ever removed them — and for audio the
    // sweep is forbidden to, at any age.
    if !supported_in(false) {
        return;
    }
    let drags = Drags::new(PRODUCT);
    drags
        .prepare(false, |progress: &Progress| {
            // Long enough that the cancel lands first.
            std::thread::sleep(Duration::from_millis(50));
            progress.step(1, 1);
            Ok(Rendered {
                files: vec![("Kick.wav".to_owned(), b"RIFF".to_vec())],
                alternative: Vec::new(),
            })
        })
        .expect("a render must be preparable");
    // The producer lets go while the render is still running.
    drags.cancel();

    for _ in 0..600 {
        if matches!(drags.status(), Status::Idle) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(drags.status(), Status::Idle, "a disowned render published");
    settle_spool();
    assert!(
        spool_folders().is_empty(),
        "an abandoned render left its folder behind"
    );
}

#[test]
fn a_render_that_panics_is_reported_failed_rather_than_preparing_for_ever() {
    // ⛔ Found by the RC mark, 2026-11-12: a panic in a product's render killed
    // the thread before it published, so the slot said `Preparing` for the rest
    // of the session. Freally Flipcopy and Wavelyne unwind on a panic; this
    // plugin aborts, where nothing here can help.
    let _spool = spool_guard();
    let drags = Drags::new(PRODUCT);
    let render = |_: &Progress| -> Result<Rendered, String> { panic!("a render's own bug") };
    if drags.prepare(false, render).is_err() {
        return; // No drag source on this platform.
    }
    assert!(
        matches!(settle(&drags), Status::Failed { .. }),
        "a panicked render was not reported"
    );
}

#[test]
fn a_second_press_during_a_cancelled_render_is_allowed() {
    let _spool = spool_guard();
    // ⛔ The refusal used to fire here: `cancel` leaves a running render
    // alone, so the producer was told "a drag is already being prepared" for
    // the drag they were currently making.
    if !supported_in(false) {
        return;
    }
    let drags = Drags::new(PRODUCT);
    drags.prepare(false, one_file("Kick.mid")).unwrap();
    drags.cancel();
    drags
        .prepare(false, one_file("Kick.mid"))
        .expect("a second press must not be refused");
    settle(&drags);
    drags.cancel();
    // ⛔ Disowned renders may still be running here; see `settle_spool`.
    settle_spool();
}

/// ⛔⛔ **The Windows standalone is allowed, and it is the one that had to be
/// earned** (MIDI Master TASK-063D). The abort was real, and it was fixed by
/// moving the message pump off baseview's window procedure — **not** by deciding
/// the risk was acceptable. ⚠ If this ever fails, the likely cause is a drain
/// put back on a borrowed stack, and the correct response is to fix that.
#[test]
fn the_windows_standalone_may_drag_now_that_the_pump_is_off_the_borrowed_stack() {
    if !cfg!(windows) {
        return;
    }
    assert!(
        supported_in(true),
        "the Windows standalone is refused again — was the pump moved back into `on_frame`?"
    );
}

/// ⛔⛔ **Which platforms may drag out of the standalone, pinned.**
#[test]
fn every_platform_allows_the_standalone_now() {
    // ⛔ **A `const` block, so drift fails the BUILD rather than the test run.**
    const {
        assert!(
            platform::STANDALONE_SAFE,
            "a platform changed its mind about the standalone without saying why"
        )
    };

    // ⚠ And the gate composes: a platform with no drag source at all must stay
    // refused in the standalone regardless of this flag.
    if !platform::SUPPORTED {
        assert!(!supported_in(true));
        assert!(!supported_in(false));
    }
}

#[test]
fn a_standalone_that_can_drag_is_not_told_it_cannot() {
    let _spool = spool_guard();
    // ⚠ The other direction of the same rule, driven through `prepare` rather
    // than the flag — a gate that answers correctly while the code path still
    // refuses would be worse than no gate.
    if !supported_in(true) {
        return;
    }
    let drags = Drags::new(PRODUCT);
    assert!(
        drags.prepare(true, one_file("Kick.mid")).is_ok(),
        "the standalone was refused on a platform where it is safe"
    );
    settle(&drags);
    drags.cancel();
}

/// ⛔⛔ **Which platforms offer a handle, pinned so it cannot drift quietly.**
///
/// ⚠ **macOS is ON without anybody having watched a file land, and that is
/// Mike's call, made on 2026-08-06**: *"i thought you were going to build the
/// macOS drag-and-drop and let my Discord users test it for me totally?"* A flag
/// that hides the handle leaves testers nothing to try.
#[test]
fn only_the_platforms_somebody_has_decided_to_offer_are_offered() {
    let offered = supported_in(false);
    if cfg!(windows) || cfg!(target_os = "linux") || cfg!(target_os = "macos") {
        assert!(offered, "a platform with a drag source stopped offering it");
    } else {
        assert!(!offered, "a platform with no drag source is offering one");
    }
}

/// The Ctrl alternative is spooled up front, or it cannot exist at all.
#[test]
fn an_alternative_layout_is_spooled_beside_the_first_in_its_own_folder() {
    let _spool = spool_guard();
    let drags = Drags::new(PRODUCT);
    let prepared = drags.prepare(false, |_: &Progress| {
        Ok(Rendered {
            files: vec![("Kick.mid".to_owned(), b"MThd-a".to_vec())],
            alternative: vec![("Kick.mid".to_owned(), b"MThd-b".to_vec())],
        })
    });
    if prepared.is_err() {
        return; // No drag source on this platform; covered above.
    }
    assert_eq!(settle(&drags), Status::Ready);
    let prepared = drags.prepared().expect("the render published");
    drags.cancel();

    assert!(
        !prepared.alternative.is_empty(),
        "Ctrl would have nothing to switch to"
    );
    // ⚠ Sibling folders, because both sets carry the SAME file names — side by
    // side the second would overwrite the first and both drags would hand over
    // the same files.
    assert_ne!(
        prepared.paths[0].parent(),
        prepared.alternative[0].parent(),
        "the two layouts were spooled into one folder"
    );
}

#[test]
fn a_render_with_only_one_meaning_spools_no_alternative() {
    let _spool = spool_guard();
    let drags = Drags::new(PRODUCT);
    if drags.prepare(false, one_file("Kick.mid")).is_err() {
        return;
    }
    assert_eq!(settle(&drags), Status::Ready);
    assert!(drags.prepared().unwrap().alternative.is_empty());
    drags.cancel();
}

#[test]
fn a_folder_an_earlier_run_left_behind_is_stepped_over_rather_than_reused() {
    // ⛔⛔ **The bug a security review found, and it is the never-delete-audio
    // rule reached from the other side.** The counter restarts at 0 in every
    // process and Windows recycles process ids, so `1234-0` can name a folder a
    // previous session left behind — holding a `.wav` an Ableton set still
    // references by path.
    let root = std::env::temp_dir().join(format!("freally-drag-claim-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    // Whatever an earlier run left at the first name this run will try.
    let stale = root.join(format!("{}-0", std::process::id()));
    std::fs::create_dir_all(&stale).unwrap();
    std::fs::write(stale.join("keep.wav"), b"RIFF").unwrap();

    let counter = AtomicU64::new(0);
    let claimed = claim_spool_dir(&root, &counter).expect("a free name must be found");

    assert_ne!(claimed, stale, "the occupied folder must not be reused");
    assert!(
        stale.join("keep.wav").is_file(),
        "an earlier run's audio must be left exactly where it was"
    );
    assert!(claimed.is_dir(), "and the claim really creates the folder");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_empty_render_is_refused_rather_than_spooling_nothing() {
    let err = spool(&root(), Rendered::default(), &Progress::detached()).unwrap_err();
    assert_eq!(err, "there is nothing here to drag");
}

#[test]
fn a_render_nobody_wants_any_more_is_never_written() {
    // ⛔ A cancelled render hands back what it had, and spilling that would put
    // a partial arrangement on disk the producer could drag as the whole thing.
    let progress = Progress::detached();
    *progress.slot.lock().unwrap() = Stage::Idle;
    let rendered = Rendered {
        files: vec![("Half.wav".to_owned(), b"RIFF".to_vec())],
        alternative: Vec::new(),
    };
    assert_eq!(
        spool(&root(), rendered, &progress).unwrap_err(),
        "that drag was cancelled"
    );
}

/// Files the caller already owns (Freally Flipcopy's saved copies).
mod prepared_files {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("freally-drag-owned-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, b"RIFF").unwrap();
        path
    }

    #[test]
    fn existing_files_are_ready_at_once_in_the_order_given() {
        let drags = Drags::new(PRODUCT);
        let b = fixture("b - C# Minor.wav");
        let a = fixture("a.wav");
        if drags
            .prepare_files(false, vec![b.clone(), a.clone()])
            .is_err()
        {
            return; // No drag source on this platform.
        }
        assert_eq!(drags.status(), Status::Ready);
        let prepared = drags.prepared().unwrap();
        assert_eq!(prepared.paths, [b.clone(), a.clone()]);
        assert_eq!(
            prepared.dir, None,
            "the caller's own files have no spool folder"
        );
        drags.cancel();
        let _ = std::fs::remove_file(b);
        let _ = std::fs::remove_file(a);
    }

    #[test]
    fn cancelling_never_deletes_the_callers_files() {
        // ⛔⛔ The whole point: these are the producer's saved copies.
        let drags = Drags::new(PRODUCT);
        let kept = fixture("keep.wav");
        if drags.prepare_files(false, vec![kept.clone()]).is_err() {
            return;
        }
        drags.cancel();
        assert!(
            kept.is_file(),
            "a cancelled drag deleted the caller's own file"
        );
        // And a second prepare replacing it deletes nothing either.
        drags.prepare_files(false, vec![kept.clone()]).unwrap();
        drags.prepare_files(false, vec![kept.clone()]).unwrap();
        assert!(kept.is_file());
        drags.cancel();
        let _ = std::fs::remove_file(kept);
    }

    #[test]
    fn a_relative_path_is_refused_because_a_drop_target_has_no_idea_what_it_is_relative_to() {
        // ⛔ `Prepared.paths` is documented absolute, and a drop target resolves
        // a relative path against ITS OWN working directory — the DAW's, not
        // ours. `Cargo.toml` is a real file in this crate's directory, which is
        // where `cargo test` runs, so only the relativity is being refused.
        let drags = Drags::new(PRODUCT);
        let relative = PathBuf::from("Cargo.toml");
        assert!(relative.is_file(), "the fixture moved");
        match drags.prepare_files(false, vec![relative]) {
            Err(why) if supported_in(false) => assert!(why.contains("Cargo.toml"), "{why}"),
            Err(_) => {}
            Ok(()) => panic!("a relative path was prepared"),
        }
        assert_eq!(drags.status(), Status::Idle);
    }

    #[test]
    fn a_missing_file_is_named_and_nothing_is_prepared() {
        let drags = Drags::new(PRODUCT);
        let missing = std::env::temp_dir().join("freally-drag-there-is-no-such-file.wav");
        match drags.prepare_files(false, vec![missing.clone()]) {
            Err(why) if supported_in(false) => {
                assert!(why.contains("freally-drag-there-is-no-such-file"), "{why}")
            }
            Err(_) => {}
            Ok(()) => panic!("a missing file was prepared"),
        }
        assert_eq!(drags.status(), Status::Idle);
        if supported_in(false) {
            assert!(
                drags.prepare_files(false, Vec::new()).is_err(),
                "nothing to drag"
            );
        }
    }
}

/// Progress-with-cancel (MIDI Master, 2026-08-06).
///
/// ⛔⛔ Mike: *"we need to do progress-with-cancel so that way we can drag the
/// entire song arrangement to the DAW all at once."*
mod progress {
    use super::*;

    #[test]
    fn a_render_reports_how_far_it_has_got() {
        let progress = Progress::detached();
        let published = || f32::from_bits(progress.published.load(Ordering::Relaxed));
        assert!(progress.step(1, 4));
        assert_eq!(published(), 0.25);
        assert!(progress.step(4, 4));
        assert_eq!(published(), 1.0);
    }

    #[test]
    fn nothing_to_do_is_reported_as_no_progress_rather_than_dividing_by_zero() {
        let progress = Progress::detached();
        assert!(progress.step(0, 0));
        assert_eq!(
            f32::from_bits(progress.published.load(Ordering::Relaxed)),
            0.0
        );
    }

    /// ⛔ **The cancel half, and it is the disown made promptly observable.**
    #[test]
    fn a_disowned_render_is_told_to_stop_rather_than_finishing_unwanted() {
        let progress = Progress::detached();
        assert!(progress.step(1, 4), "it should still be wanted");

        // Exactly what `cancel` does: move the slot out from under it.
        *progress.slot.lock().unwrap() = Stage::Idle;

        assert!(!progress.wanted());
        assert!(
            !progress.step(2, 4),
            "a render nobody is waiting for was told to carry on"
        );
    }

    #[test]
    fn a_render_superseded_by_a_newer_one_is_also_told_to_stop() {
        // ⚠ Not the same as a cancel: the slot is still `Preparing`, but for a
        // *different* gesture. The id is what tells them apart.
        let progress = Progress::detached();
        *progress.slot.lock().unwrap() = Stage::Preparing(progress.id + 1);
        assert!(!progress.wanted());
    }

    #[test]
    fn the_page_is_told_the_figure_the_render_published() {
        // ⚠ End to end through `status`, because the number crossing the bridge
        // is the one the producer reads.
        let drags = Drags::new(PRODUCT);
        drags.progress.store(0.375f32.to_bits(), Ordering::Relaxed);
        *drags.slot.lock().unwrap() = Stage::Preparing(0);

        match drags.status() {
            Status::Preparing { done } => assert!((done - 0.375).abs() < 0.001),
            other => panic!("expected a preparing status, got {other:?}"),
        }
    }
}

#[test]
fn starting_before_the_files_exist_says_so_rather_than_dragging_nothing() {
    let drags = Drags::new(PRODUCT);
    assert_eq!(
        drags.start(None, None).unwrap_err(),
        "there is nothing prepared to drag"
    );
}

#[test]
fn a_failure_is_taken_once_but_ready_survives_the_poll() {
    // ⚠ The one place this deliberately differs from an export's status poll,
    // and getting it backwards would make the poll that reports success also
    // destroy what `start` needs.
    let drags = Drags::new(PRODUCT);
    *drags.slot.lock().unwrap() = Stage::Failed("nope".to_owned());
    assert!(matches!(drags.status(), Status::Failed { .. }));
    assert_eq!(drags.status(), Status::Idle, "a failure is taken");

    // ⚠ A directory that does not exist, so `discard` has nothing to delete —
    // this test is about the slot, not the filesystem.
    *drags.slot.lock().unwrap() = Stage::Ready(Prepared {
        paths: vec![PathBuf::from("a.mid")],
        alternative: Vec::new(),
        dir: Some(root().join("does-not-exist")),
    });
    assert_eq!(drags.status(), Status::Ready);
    assert_eq!(
        drags.status(),
        Status::Ready,
        "reading must not consume what start still needs"
    );
}

#[test]
fn the_base64_decoder_agrees_with_what_a_browser_produces() {
    // ⛔ The exact strings `btoa` gives for these, checked against a browser
    // rather than against this decoder's own output.
    assert_eq!(from_base64("").unwrap(), b"");
    assert_eq!(from_base64("Zg==").unwrap(), b"f");
    assert_eq!(from_base64("Zm8=").unwrap(), b"fo");
    assert_eq!(from_base64("Zm9v").unwrap(), b"foo");
    assert_eq!(from_base64("Zm9vYmFy").unwrap(), b"foobar");
    // The two characters that separate standard base64 from the URL-safe
    // alphabet, and a byte that needs all eight bits.
    assert_eq!(from_base64("//79").unwrap(), [255, 254, 253]);
}

#[test]
fn a_drag_image_that_is_not_base64_is_refused_rather_than_skipped() {
    assert!(from_base64("Zm9v!").is_err());
    assert!(from_base64("Zm9 v").is_err());
    // Trailing bits that are not zero mean the encoder and this disagree about
    // the length.
    assert!(from_base64("Zh==").is_err());
}

#[test]
fn a_drag_image_whose_size_does_not_match_its_pixels_is_refused() {
    // ⛔⛔ **This is the invariant an `unsafe` block depends on.** `windows.rs`
    // builds a 32-bpp DIB from the width and height and then writes
    // `rgba.len()` bytes into it through a raw slice.
    assert!(Preview::new(2, 2, vec![0; 15]).is_err(), "too short");
    assert!(Preview::new(2, 2, vec![0; 17]).is_err(), "too long");
    assert!(Preview::new(0, 2, vec![]).is_err());
    assert!(Preview::new(2, 0, vec![]).is_err());
    assert!(
        Preview::new(4096, 4096, vec![0; 16]).is_err(),
        "past the cap"
    );

    let preview = Preview::new(2, 2, vec![0; 16]).expect("2x2 must be usable");
    let (width, height, rgba) = preview.parts();
    assert_eq!(rgba.len(), width as usize * height as usize * 4);
}

#[test]
fn a_folder_holding_audio_is_never_swept_however_old_it_is() {
    // ⛔⛔ The rule that must not be "tidied up": Ableton references a dropped
    // wav by path, so deleting one empties a clip in a session that opened fine
    // last week.
    let dir = std::env::temp_dir().join(format!("freally-drag-sweep-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("loop.wav"), b"RIFF").unwrap();
    assert!(holds_audio(&dir));

    std::fs::remove_file(dir.join("loop.wav")).unwrap();
    std::fs::write(dir.join("loop.mid"), b"MThd").unwrap();
    assert!(!holds_audio(&dir), "a MIDI-only folder is sweepable");

    // An unreadable folder is left alone rather than guessed at.
    assert!(holds_audio(&dir.join("does-not-exist")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder of this test's own under the temp root, emptied first.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("freally-drag-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn audio_in_a_sub_folder_keeps_the_whole_spool_folder() {
    // ⛔⛔ **The Ctrl alternative is spooled into `ctrl/`**, and the sweep only
    // looked at the top level — so a consumer whose alternative is audio lost
    // it after a week, from under a session still pointing at it.
    let dir = scratch("sweep-nested");
    std::fs::write(dir.join("Kick.mid"), b"MThd").unwrap();
    std::fs::create_dir_all(dir.join("ctrl")).unwrap();
    std::fs::write(dir.join("ctrl").join("Kick.wav"), b"RIFF").unwrap();
    assert!(holds_audio(&dir), "audio one folder down was not seen");

    // MIDI all the way down is still sweepable.
    std::fs::remove_file(dir.join("ctrl").join("Kick.wav")).unwrap();
    std::fs::write(dir.join("ctrl").join("Kick.mid"), b"MThd").unwrap();
    assert!(!holds_audio(&dir), "a MIDI-only tree is sweepable");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tree_deeper_than_any_spool_is_left_alone_rather_than_walked() {
    // ⚠ A spool is one folder deep (`ctrl/`); anything deeper is not ours to
    // judge, and walking it without a bound is walking whatever it holds.
    let dir = scratch("sweep-deep");
    let mut deep = dir.clone();
    for level in 0..16 {
        deep = deep.join(format!("d{level}"));
    }
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("x.mid"), b"MThd").unwrap();
    assert!(
        holds_audio(&dir),
        "a tree past the bound was judged sweepable"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_product_name_that_is_not_one_plain_folder_is_refused() {
    // ⛔⛔ `spool_root` joined whatever it was given onto the temp root, so an
    // absolute name *replaced* it and `..` climbed out of it — and the sweep
    // then deletes week-old folders under whatever that turned out to be.
    //
    // ⚠ The render fails on purpose, so a build that still accepts these writes
    // nothing anywhere while this test says so.
    let absolute = std::env::temp_dir().join("freally-drag-absolute-product");
    let absolute = absolute.to_string_lossy().into_owned();
    for bad in [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "C:evil",
        absolute.as_str(),
        "a\0b",
        "tab\there",
        "CON",
        "nul.txt",
        "Freally.",
        " Freally",
        "Freally?",
    ] {
        let drags = Drags::new(bad);
        let prepared = drags.prepare(false, |_: &Progress| Err("nothing".to_owned()));
        if supported_in(false) {
            assert!(prepared.is_err(), "{bad:?} was accepted as a product name");
        }
        drags.cancel();
    }
}

#[test]
fn a_file_name_that_would_land_outside_the_folder_is_refused() {
    // ⛔⛔ `spill` joined caller-supplied names unchecked: `..` climbed out of
    // the spool (or the folder a producer picked, for MIDI Master's export) and
    // an absolute name replaced it outright.
    let dir = scratch("spill-escape");
    let inner = dir.join("inner");
    let absolute = dir.join("absolute.mid").to_string_lossy().into_owned();
    for bad in [
        "../escape.mid",
        "..\\escape.mid",
        absolute.as_str(),
        "",
        ".",
        "..",
        "sub/x.mid",
        "x.wav:stream",
        "NUL.wav",
        "a\0b.mid",
    ] {
        let files = [(bad.to_owned(), b"MThd".to_vec())];
        assert!(spill(&inner, &files).is_err(), "{bad:?} was written");
    }
    assert!(
        !dir.join("escape.mid").exists(),
        "a file escaped the folder"
    );
    assert!(
        !dir.join("absolute.mid").exists(),
        "an absolute name replaced the folder"
    );
    // A plain name still lands where it should.
    let landed = spill(
        &inner,
        &[("Kick - C# Minor.wav".to_owned(), b"RIFF".to_vec())],
    )
    .unwrap();
    assert_eq!(landed, [inner.join("Kick - C# Minor.wav")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What is in `dir`, each name with its bytes, sorted — so a test can say the
/// folder holds exactly what it held before.
fn contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| {
            let bytes = std::fs::read(entry.path()).unwrap_or_else(|_| b"<folder>".to_vec());
            (entry.file_name().to_string_lossy().into_owned(), bytes)
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_spill_that_fails_part_way_leaves_the_folder_as_it_found_it() {
    // ⛔⛔ Found by the RC mark, 2026-11-12: MIDI Master's pattern-stems export
    // spills into a folder that may already hold an earlier export's files.
    // `spill` wrote each file over the old one in place, so a failure at the
    // third file left the first two already replaced: neither export whole.
    let dir = scratch("spill-undo");
    std::fs::write(dir.join("Kick.mid"), b"old kick").unwrap();
    // A folder where the third file goes, so its write fails.
    std::fs::create_dir(dir.join("Snare.mid")).unwrap();
    let before = contents(&dir);

    let files = [
        ("Hat.mid".to_owned(), b"new hat".to_vec()),
        ("Kick.mid".to_owned(), b"new kick".to_vec()),
        ("Snare.mid".to_owned(), b"new snare".to_vec()),
    ];
    assert!(
        spill(&dir, &files).is_err(),
        "a folder in the way was written"
    );
    assert_eq!(
        contents(&dir),
        before,
        "a failed spill changed the folder it was writing into"
    );

    // ⚠ And a whole spill over an earlier one writes exactly the new files,
    // leaving nothing set aside behind.
    std::fs::remove_dir(dir.join("Snare.mid")).unwrap();
    let landed = spill(&dir, &files).unwrap();
    assert_eq!(landed.len(), 3);
    assert_eq!(
        contents(&dir),
        [
            ("Hat.mid".to_owned(), b"new hat".to_vec()),
            ("Kick.mid".to_owned(), b"new kick".to_vec()),
            ("Snare.mid".to_owned(), b"new snare".to_vec()),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_spill_that_fails_takes_back_a_folder_it_made() {
    // ⚠ The folder a failed spill made for itself goes too, as the song-stems
    // export's does. A plain name too long for any file system fails the write
    // after the first file has landed.
    let dir = scratch("spill-made");
    let inner = dir.join("Song");
    let files = [
        ("Hat.mid".to_owned(), b"new hat".to_vec()),
        (format!("{}.mid", "a".repeat(300)), b"too long".to_vec()),
    ];
    assert!(
        is_plain_name(&files[1].0),
        "the name is refused before the write"
    );
    assert!(
        spill(&inner, &files).is_err(),
        "a 300-character name was written"
    );
    assert!(!inner.exists(), "a failed spill left the folder it made");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_spool_that_fails_gives_its_folder_back() {
    // ⛔ Found by the RC mark, 2026-11-12: `spool` claimed a fresh folder and
    // then `?`'d out of a failed spill, so the folder — with whatever audio it
    // had already written, which the sweep is forbidden to delete — stayed on
    // disk forever.
    let root = scratch("spool-fail");
    let rendered = Rendered {
        files: vec![("Kick.wav".to_owned(), b"RIFF".to_vec())],
        // The alternative's names are refused, after the first set is written.
        alternative: vec![("../Kick.wav".to_owned(), b"RIFF".to_vec())],
    };
    assert!(spool(&root, rendered, &Progress::detached()).is_err());
    assert_eq!(contents(&root), [], "a failed spool left its folder behind");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn each_product_spools_under_its_own_name() {
    // ⚠ Under the platform's own base (`private_base`): the user's cache on
    // Linux, the per-user temporary folder elsewhere. This asserted
    // `temp_dir()`, which is true only off Linux, so it held on Windows and
    // failed in the Linux container after the spool moved (2026-11-02).
    assert_eq!(
        spool_root("Freally Unloop"),
        Ok(private_base().join("Freally Unloop").join("drag"))
    );
    assert_ne!(
        spool_root("Freally Unloop"),
        spool_root("Freally MIDI Master")
    );
    // ⛔ And nothing else becomes a spool root at all.
    for bad in ["", "..", "a/b", "a\\b", "C:evil", "CON", "Freally."] {
        assert!(spool_root(bad).is_err(), "{bad:?}");
    }
    let absolute = std::env::temp_dir().join("elsewhere");
    assert!(spool_root(&absolute.to_string_lossy()).is_err());
}

/// The names both rules are held to — the webview's profile folder and this
/// crate's spool and files.
const NAMES: [&str; 34] = [
    // plain
    "Freally Unloop",
    "Freally MIDI Master",
    "Kick - C# Minor.wav",
    "trap - Snare - 140 BPM, F Minor.mid",
    "CONSOLE",
    "COM10",
    "LPT",
    "Nullify.wav",
    ".hidden",
    "夜.wav",
    // not
    "",
    ".",
    "..",
    "a/b",
    "a\\b",
    "C:evil",
    "x.wav:stream",
    "a*b",
    "a?b",
    "a\"b",
    "a<b",
    "a>b",
    "a|b",
    "a\0b",
    "tab\there",
    "CON",
    "nul.txt",
    "Aux",
    "com1.wav",
    "LPT9",
    "COM¹",
    "Freally.",
    "Freally ",
    " Freally",
];

#[test]
fn a_plain_name_is_one_every_desktop_can_create() {
    let plain: Vec<&str> = NAMES.into_iter().filter(|n| is_plain_name(n)).collect();
    assert_eq!(
        plain,
        [
            "Freally Unloop",
            "Freally MIDI Master",
            "Kick - C# Minor.wav",
            "trap - Snare - 140 BPM, F Minor.mid",
            "CONSOLE",
            "COM10",
            "LPT",
            "Nullify.wav",
            ".hidden",
            "夜.wav",
        ]
    );
}

#[test]
fn a_symlink_in_a_spool_folder_is_never_followed_and_never_judged_sweepable() {
    // ⚠ Best effort: creating a link needs a privilege Windows grants only in
    // developer mode, and where it cannot be made there is nothing to test.
    let dir = scratch("sweep-link");
    let target = scratch("sweep-link-target");
    std::fs::write(target.join("x.mid"), b"MThd").unwrap();
    std::fs::write(dir.join("a.mid"), b"MThd").unwrap();
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&target, dir.join("link")).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_dir(&target, dir.join("link")).is_ok();
    #[cfg(not(any(unix, windows)))]
    let linked = false;
    if linked {
        assert!(holds_audio(&dir), "a link was judged sweepable");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&target);
}

/// ⛔ Wavelyne's ask 12: on Unix a spool level somebody left open to others is
/// refused, never written into, and one this crate makes is `0700`.
#[cfg(unix)]
#[test]
fn a_spool_folder_open_to_others_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let product = format!("Freally Drag Open Test {}", std::process::id());
    let root = spool_root(&product).expect("a plain name");
    let level = root.parent().expect("the product folder").to_path_buf();
    std::fs::create_dir_all(&root).unwrap();
    std::fs::set_permissions(&level, std::fs::Permissions::from_mode(0o777)).unwrap();
    let refused = private_dir_all(&root);
    std::fs::set_permissions(&level, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(refused.is_err(), "a world-writable spool level was used");

    std::fs::remove_dir_all(&level).unwrap();
    private_dir_all(&root).expect("a fresh private spool");
    let mode = std::fs::metadata(&root).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700, "made {mode:o}");
    std::fs::remove_dir_all(&level).unwrap();
}

/// ⛔ And never the shared `/tmp`: the base is the user's own.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn the_spool_is_not_under_the_shared_tmp() {
    let root = spool_root(PRODUCT).unwrap();
    if std::env::var_os("XDG_RUNTIME_DIR").is_some() || std::env::var_os("HOME").is_some() {
        assert!(
            !root.starts_with(std::env::temp_dir()),
            "{}",
            root.display()
        );
    }
}

/// ⛔ On macOS the spool stays in `$TMPDIR`, which is the user's own (`/var/folders/…/T/`,
/// made `0700` for that user), as [`private_base`] says, and never the shared `/tmp`.
/// The test above, written for Linux, failed on GitHub's macOS runner (2026-12-07): there the
/// per-user temporary folder is the right place, not a shared one.
#[cfg(target_os = "macos")]
#[test]
fn the_spool_is_not_under_the_shared_tmp() {
    let root = spool_root(PRODUCT).unwrap();
    assert!(root.starts_with(std::env::temp_dir()), "{}", root.display());
    for shared in ["/tmp", "/private/tmp"] {
        assert!(!root.starts_with(shared), "{}", root.display());
    }
}

/// ⛔ Code review, 2026-11-02: on Linux the spool is the user's cache, never the
/// RAM-backed `$XDG_RUNTIME_DIR` a logout wipes; macOS and Windows keep their
/// per-user temporary folder.
#[test]
fn the_spool_lives_in_the_users_cache_never_the_runtime_folder() {
    use std::ffi::OsString;
    use std::path::PathBuf;
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    };
    let temp = PathBuf::from("/tmp-of-this-user");
    let runtime_and_home = env(&[("XDG_RUNTIME_DIR", "/run/user/1000"), ("HOME", "/home/a")]);
    let base = super::private_base_from(runtime_and_home, temp.clone());
    if cfg!(all(unix, not(target_os = "macos"))) {
        assert_eq!(base, PathBuf::from("/home/a/.cache"));
        let cache = env(&[("XDG_CACHE_HOME", "/home/a/cache"), ("HOME", "/home/a")]);
        assert_eq!(
            super::private_base_from(cache, temp),
            PathBuf::from("/home/a/cache")
        );
    } else {
        assert_eq!(base, temp, "this platform's temporary folder is per-user");
    }
}
