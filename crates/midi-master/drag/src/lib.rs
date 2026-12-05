//! Dragging files out of a plugin window and into the DAW (MIDI Master
//! TASK-063C / FMM-S03), shared by every Freally product (Unloop TASK-059,
//! tag `shared-v2`).
//!
//! Mike, 2026-08-05: *"you need to be able to drag each generator's midi or
//! audio from the generator to the DAW and ensure it shows a preview of what
//! you are dragging"* … *"same with the song arrangement"*.
//!
//! ⛔⛔ **CARVED OUT OF Freally MIDI Master's `plugin/src/drag.rs` AS A PURE
//! MOVE.** Everything about *how* a file leaves the window is here: the native
//! drag source per platform, the prepare/status/start/cancel slot, the spool
//! folder and its sweep, the drag image and the shell's drop description. What
//! is being dragged — MIDI Master's patterns and songs, Unloop's stems — is the
//! caller's, handed to [`Drags::prepare`] as a closure that renders the files.
//! MIDI Master's `crate::drag` wraps this and reads exactly as it did.
//!
//! ## ⛔ An HTML5 drag inside a webview is not an OS file drag
//!
//! The webview hands a `dragstart` to the *page*, not to the window server, so
//! the DAW never sees a file and the drag dies at the edge of the plugin
//! window. What is needed is a **native drag source**, and there is one per
//! platform: `DoDragDrop` on Windows, `NSDraggingSession` on macOS, and GTK
//! carrying `text/uri-list` on Linux. `platform` is that seam.
//!
//! ⚠ **All three are switched on, and they are not equally proven.** Each
//! platform module owns a `SUPPORTED` flag and [`supported_in`] is what the page
//! asks before it draws a handle. Windows has been dropped into Ableton by a
//! human; Linux compiles and has never been dropped; macOS has never even been
//! compiled on the owner's machine — a CI macOS runner is the first thing that
//! type-checks it. `macos.rs` explains why it is on regardless: testers cannot
//! report on a handle they cannot see.
//!
//! ## Two calls, not one, and the split is the whole design
//!
//! ⛔ **Rendering must not happen on the frame the page is waiting on.** The
//! bridge answers over the custom protocol, and that handler runs on the thread
//! a DAW draws its editor from. Rendering eight lanes of audio is exactly the
//! kind of work that must not happen there. So:
//!
//! 1. **`prepare`** returns immediately and renders on a detached thread,
//!    dropping the outcome into a one-slot mailbox.
//! 2. The page polls **`status`** until the bytes are on disk.
//! 3. **`start`** enters the platform's modal drag loop, which is cheap to
//!    enter once the files exist.
//!
//! ⚠ **`status` does not consume `Ready`, where an export's status poll consumes
//! everything terminal.** The difference is deliberate: an export's `Done` is
//! the end of the story, but a drag's `Ready` is what `start` then needs. Only
//! `Failed` is taken.
//!
//! ## ⛔ Why the files are written to disk rather than promised
//!
//! Windows can carry a *promised* file — `CFSTR_FILEDESCRIPTOR` plus
//! `CFSTR_FILECONTENTS` — whose bytes are produced only if something accepts
//! the drop. That is the shape Explorer and Outlook use, and it is what MIDI
//! Master's own notes assumed would be needed. It is **not** what shipped, for
//! two reasons that are worth not re-litigating:
//!
//! - **DAWs accept `CF_HDROP`.** It is what a file dragged out of Explorer
//!   carries, so it is the format every drop target has had to handle for
//!   thirty years. A promised file is a narrower path with a real chance of
//!   dropping *nothing* into Ableton — the readout-that-lies failure MIDI
//!   Master has recorded five times.
//! - **The bytes have to exist on disk either way.** Ableton *references*
//!   dropped audio by path until the producer runs Collect All and Save; it
//!   does not copy it into the set. A promise would only move the question of
//!   where the file lives from us to the host.
//!
//! What the promise would have bought is not rendering on a cancelled drag, and
//! `prepare`/`start` already buys that back: nothing is rendered until the
//! producer has actually begun the gesture.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
#[path = "unsupported.rs"]
mod platform;

/// Whether this build can start an OS file drag at all.
///
/// ⛔ **The page asks before it renders a drag handle.** A handle that looks
/// draggable and drops nothing is worse than no handle: the producer blames
/// their DAW. A platform that answers no keeps the Export path.
///
/// ⚠ **All three platforms answer yes now.** macOS does so having never been
/// run — see `macos.rs` for why that exception was made deliberately.
///
/// ✅ **No platform refuses the standalone any more, as of MIDI Master's
/// TASK-063D** — and the history is worth keeping, because the refusal was
/// wrong twice over.
///
/// It began as a blanket rule for all three. That was one platform's problem
/// standing in for a rule: `own_message_queue()` is a no-op off Windows, and
/// neither a Cocoa dragging session nor a GTK drag re-enters anybody's window
/// procedure. Lifting it for macOS and Linux gave them back a feature they
/// could always have had.
///
/// Windows was genuinely blocked, and the mechanism was exact: MIDI Master's
/// standalone drained its message pump from `on_frame`, which is inside
/// baseview's window procedure with a `RefCell` borrow live, and `DoDragDrop`'s
/// modal loop dispatched a `WM_TIMER` straight back into it — panicking inside
/// an `extern "system"` frame, where it cannot unwind, and aborting the
/// process. ▶ **That was fixed at the root rather than gated around:** the pump
/// posts to a child window and `baseview`'s own `open_blocking` loop dispatches
/// it, so nothing is borrowed by the time a drag runs. `windows.rs` carries it.
///
/// The honest condition remains **"this process pumps its own message queue
/// from inside somebody's window procedure"**, and `platform::STANDALONE_SAFE`
/// is where each platform answers it. ⛔ A standalone that reintroduces a drain
/// on a borrowed stack has to answer `false` again.
pub fn supported_in(standalone: bool) -> bool {
    platform::SUPPORTED && (!standalone || platform::STANDALONE_SAFE)
}

/// What a platform with no drag source says, in one place.
///
/// ⚠ Both the refusal above the seam and the one below it said this, word for
/// word — two copies of a sentence a producer reads is two chances for them to
/// stop agreeing about what to do instead.
pub(crate) const NO_DRAG_SOURCE: &str = "this platform has no drag source yet — use Export instead";

/// How a drag is going, for the page to show.
///
/// ⚠ `PartialEq` and not `Eq` since [`Self::Preparing`] began carrying a float.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Status {
    /// No drag has been prepared since the last one finished.
    Idle,
    /// The bytes are being rendered and written.
    ///
    /// ⛔⛔ **`done` is what makes a whole-arrangement audio drag possible at
    /// all.** Rendering a three-minute record is seconds of work, not the
    /// milliseconds a four-bar loop takes — and the producer is holding the
    /// mouse button down for every one of them. Without a number on screen that
    /// is indistinguishable from the plugin having hung.
    ///
    /// ⚠ **0.0 for the short renders, and that is honest rather than lazy.** A
    /// single loop finishes inside one poll interval, so a bar that appeared
    /// and vanished would be noise; the page shows a plain "getting it ready"
    /// until this passes zero.
    Preparing {
        /// How much of the work is done, 0.0 to 1.0.
        done: f32,
    },
    /// The files are on disk and `start` can hand them to the OS.
    ///
    /// ⚠ **Carries nothing.** It used to carry the file names "for the preview
    /// to label", and nothing ever read them: the picture is drawn page-side
    /// from the row's own label before this is ever asked. A field that is
    /// plumbed across the bridge and rendered nowhere reads as a contract the
    /// page depends on.
    Ready,
    Failed {
        reason: String,
    },
}

/// What the drop target did with it.
///
/// ⚠ **None of these is a failure** — letting go over nothing is the ordinary
/// way out of a drag, and reporting it as an error would train people to ignore
/// the one message that matters. Same rule as a closed Save As dialog.
///
/// ⛔ **`Refused` and `Cancelled` are separate because one of them may have
/// taken the files and the other cannot have.** Collapsing them is what made a
/// successful drop delete the clip it had just handed over; [`Drags::start`]
/// carries the mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Dropped {
    /// A target took it and said so.
    Copied,
    /// A target had it and reported no effect. ⚠ It may still have taken the
    /// data — an asynchronous target extracts after the call returns.
    Refused,
    /// The gesture ended without a drop. Nothing ever saw the files.
    Cancelled,
}

/// The files a render produced, named, for [`Drags::prepare`] to spool.
///
/// ⚠ **Names are the caller's, and they are the names the DAW shows** — a
/// clip's name in Ableton is its file name. They are written into the spool
/// folder as given, so the caller's naming rule is the one that decides; this
/// crate adds nothing to them. ⛔ Each must be a plain file name
/// ([`is_plain_name`]) or the whole render is refused — see [`spill`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    /// The files, in the order they should be handed to the drop target.
    pub files: Vec<(String, Vec<u8>)>,
    /// The other layout of the same material, handed over **while Ctrl is
    /// held**, or empty when Ctrl has nothing to choose between. See
    /// [`Prepared::alternative`].
    pub alternative: Vec<(String, Vec<u8>)>,
}

/// One prepared drag, held **per plugin instance**.
///
/// ⛔ **Not a process global**: a DAW can load a plugin on twenty tracks in one
/// process, and a shared slot means instance B's poll reads instance A's files.
/// Here that is worse than a stolen toast — `start` would hand the OS a path
/// belonging to a pattern on another track, and the producer would get the
/// wrong loop with no indication anything went wrong.
#[derive(Debug)]
pub struct Drags {
    slot: Arc<Mutex<Stage>>,
    /// Hands out the id each prepare stamps on its `Preparing`.
    next_id: AtomicU64,
    /// How far the render in flight has got, as an `f32`'s bits.
    ///
    /// ⛔ **Beside the slot rather than inside `Stage::Preparing`, and the reason
    /// is lock traffic.** The page polls this every 40 ms while the producer
    /// holds the button, and the render publishes on every part it finishes;
    /// putting it in the slot would make both take the mutex the *drag start*
    /// also needs. An integer atomic costs neither of them anything.
    ///
    /// ⚠ **The fraction's bits**: there is no `AtomicF32`, and
    /// `to_bits`/`from_bits` is exact and needs no clamping arithmetic at the
    /// write and no divide at the read.
    progress: Arc<AtomicU32>,
    /// Where this product's drags are spooled — [`spool_root`] — or why a
    /// product name could not be one, which [`Self::prepare`] then says.
    root: Result<PathBuf, String>,
}

impl Drags {
    /// A drag slot whose files spool under `<temp>/<product>/drag`.
    ///
    /// ⚠ **The product's own folder**, so two Freally plugins in one DAW never
    /// share a spool — and a producer looking in their temp folder sees whose
    /// files these are.
    ///
    /// ⚠ **Infallible, so a consumer's constructor stays one line**; a
    /// `product` that is not a plain folder name ([`is_plain_name`]) makes every
    /// [`Self::prepare`] refuse, with the reason, instead of spooling anywhere.
    pub fn new(product: &str) -> Self {
        Drags {
            slot: Arc::default(),
            next_id: AtomicU64::new(0),
            progress: Arc::default(),
            root: spool_root(product),
        }
    }

    /// Render with `render` on a thread of its own and spool the result, ready
    /// to be dragged. Returns as soon as the thread is running.
    ///
    /// ⛔ **`standalone` is taken here rather than checked by the caller**, so
    /// the refusal cannot be skipped by forgetting it at a call site. See
    /// [`supported_in`].
    ///
    /// ⛔ **`render` must report through the [`Progress`] it is given**, and stop
    /// when [`Progress::step`] answers `false`: that is how a render the
    /// producer abandoned stops spending their DAW's CPU.
    pub fn prepare<F>(&self, standalone: bool, render: F) -> Result<(), String>
    where
        F: FnOnce(&Progress) -> Result<Rendered, String> + Send + 'static,
    {
        if !supported_in(standalone) {
            return Err(NO_DRAG_SOURCE.to_owned());
        }
        let root = self.root.clone()?;
        // ⛔ **Every prepare disowns the one before it, and that is what makes a
        // second press legal.** The first cut refused while a render was in
        // flight — but `cancel` deliberately leaves a running render alone, so
        // a producer who tapped a chip and pressed it again a moment later was
        // told "a drag is already being prepared" for the drag they were
        // currently making. Worse, the disowned render then published its files
        // into the slot and **nothing ever deleted them**: for audio the sweep
        // refuses to, at any age, so every abandoned press leaked its render.
        //
        // A generation solves both. The thread carries the number it started
        // with; if it no longer matches when it finishes, it is nobody's — so
        // it takes its own folder back and publishes nothing.
        let mine = self.next_id.fetch_add(1, Ordering::Relaxed);
        let slot = {
            let mut slot = held(&self.slot);
            // Anything already prepared is dropped here rather than reused. A
            // producer who starts a second gesture has changed their mind about
            // what they are dragging, and handing them the previous selection is
            // the wrong loop with no way to tell. ⚠ Its folder goes with it, for
            // the reason [`Self::cancel`] gives: nothing was ever dropped, so
            // nothing can be referencing it.
            discard(std::mem::replace(&mut *slot, Stage::Preparing(mine)));
            Arc::clone(&self.slot)
        };
        // ⚠ Zeroed with the claim, not when the render starts: the page can poll
        // in between, and a stale figure from the *previous* drag would show a
        // bar that starts at 70% and goes backwards.
        self.progress.store(0, Ordering::Relaxed);

        let progress = Progress {
            slot: Arc::clone(&slot),
            published: Arc::clone(&self.progress),
            id: mine,
        };

        std::thread::spawn(move || {
            // ⛔ **A render that panics still publishes** (found by the RC mark,
            // 2026-11-12): unwinding out of here skipped the publish below, and
            // the slot said `Preparing` for the rest of the session. Caught
            // where a consumer unwinds (Freally Flipcopy, Wavelyne); a build
            // that aborts on a panic, as this plugin's does, never gets here.
            let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                render(&progress).and_then(|rendered| spool(&root, rendered, &progress))
            }));
            let outcome = match rendered {
                Ok(Ok(prepared)) => Stage::Ready(prepared),
                Ok(Err(reason)) => Stage::Failed(reason),
                Err(_) => Stage::Failed("that drag could not be prepared".to_owned()),
            };
            // ⛔ **Published only into the slot that is still waiting for
            // *this* render.** The claim above and this are a pair: a return
            // that forgets to publish leaves the page polling `preparing` for
            // the rest of the session. But publishing into a slot that has moved
            // on is the other half — those files are nobody's, and nothing
            // would ever delete them.
            let mut slot = held(&slot);
            if matches!(*slot, Stage::Preparing(waiting) if waiting == mine) {
                *slot = outcome;
            } else {
                discard(outcome);
            }
        });
        Ok(())
    }

    /// Get files that already exist ready to be dragged, as they are.
    ///
    /// ⛔⛔ **Nothing is copied, moved, spooled or ever deleted.** These are the
    /// caller's own files — Freally Flipcopy's saved copies in the producer's
    /// Documents — so the prepared set carries no spool folder, and `cancel`,
    /// `start` and the sweep have nothing of theirs to remove. A DAW that
    /// references a dropped file by path keeps finding it where it was.
    ///
    /// Every path must be an absolute path to an existing file; the first that
    /// is not is named in the refusal, and nothing is prepared.
    ///
    /// ⛔ **Absolute, because [`Prepared::paths`] promises it** and a drop target
    /// resolves a relative path against *its own* working directory — the
    /// DAW's, which is nothing to do with ours.
    pub fn prepare_files(&self, standalone: bool, paths: Vec<PathBuf>) -> Result<(), String> {
        if !supported_in(standalone) {
            return Err(NO_DRAG_SOURCE.to_owned());
        }
        if paths.is_empty() {
            return Err("there is nothing here to drag".to_owned());
        }
        if let Some(relative) = paths.iter().find(|path| !path.is_absolute()) {
            return Err(format!(
                "{} is not an absolute path, so a drop target could not find it",
                relative.display()
            ));
        }
        if let Some(missing) = paths.iter().find(|path| !path.is_file()) {
            return Err(format!(
                "{} is not a file that can be dragged",
                missing.display()
            ));
        }
        // ⚠ Replacing the slot is the same disowning `prepare` does: a render
        // still running for an earlier gesture finds a stage that is not its
        // own `Preparing` and takes its folder back.
        discard(std::mem::replace(
            &mut *held(&self.slot),
            Stage::Ready(Prepared {
                paths,
                alternative: Vec::new(),
                dir: None,
            }),
        ));
        Ok(())
    }

    /// What the page polls.
    ///
    /// ⚠ **`Ready` survives being read; `Failed` does not.** `start` still needs
    /// the paths, so consuming `Ready` would make the poll that reports success
    /// also destroy it. A failure is taken, because a message left in place
    /// re-announces itself on every tick.
    pub fn status(&self) -> Status {
        let mut slot = held(&self.slot);
        match &*slot {
            Stage::Idle => Status::Idle,
            Stage::Preparing(_) => Status::Preparing {
                // ⚠ `from_bits`, matching `Progress::step`'s `to_bits`. Exact,
                // and no divide to keep in step with a multiply at the other end.
                done: f32::from_bits(self.progress.load(Ordering::Relaxed)),
            },
            Stage::Ready(_) => Status::Ready,
            Stage::Failed(reason) => {
                let taken = Status::Failed {
                    reason: reason.clone(),
                };
                *slot = Stage::Idle;
                taken
            }
        }
    }

    /// What is ready to be dragged, if anything — the paths `start` would hand
    /// the OS. For a caller that wants to show or check them; reading it changes
    /// nothing.
    pub fn prepared(&self) -> Option<Prepared> {
        match &*held(&self.slot) {
            Stage::Ready(prepared) => Some(prepared.clone()),
            _ => None,
        }
    }

    /// Hand the prepared files to the OS and block until the drag ends.
    ///
    /// ⛔ **This blocks for as long as the producer holds the mouse down**, and
    /// that is not avoidable: `DoDragDrop` owns a modal loop, and it has to run
    /// on the thread the drag started from. The page's `fetch` stays outstanding
    /// for the whole gesture, which is correct — there is nothing for it to do
    /// until the drop lands.
    ///
    /// `preview` is the picture to put under the cursor, if the page drew one.
    ///
    /// ⛔ **Given here rather than to `prepare`, and the move is worth 96 KB a
    /// click.** It used to arrive with the prepare — which runs on every press,
    /// including the presses that are ordinary clicks — so a whole RGBA image
    /// was read back from the canvas, base64'd, JSON-encoded, posted, parsed and
    /// decoded every time anybody touched a chip. The page draws it once the
    /// gesture is real instead, and the bytes ride in on the call that actually
    /// needs them.
    pub fn start(&self, preview: Option<Preview>, told: Option<Told>) -> Result<Dropped, String> {
        let prepared = {
            let mut slot = held(&self.slot);
            match std::mem::replace(&mut *slot, Stage::Idle) {
                Stage::Ready(prepared) => prepared,
                Stage::Preparing(waiting) => {
                    // Put it back, id and all: the thread is still running and
                    // is entitled to publish into this slot.
                    *slot = Stage::Preparing(waiting);
                    return Err("the files are not written yet".to_owned());
                }
                Stage::Failed(reason) => return Err(reason),
                Stage::Idle => return Err("there is nothing prepared to drag".to_owned()),
            }
        };
        let dropped = match platform::drag(
            &prepared.paths,
            &prepared.alternative,
            preview.as_ref(),
            told.as_ref(),
        ) {
            Ok(dropped) => dropped,
            Err(error) => {
                // ⛔ **The slot is already `Idle`, so nothing else will ever
                // reclaim this.** The first cut let `?` drop `prepared` here,
                // which leaked the whole render — and if the failure is
                // systematic (OLE refusing this thread, say) every attempt
                // leaked another folder of multi-megabyte WAVs that the sweep
                // is forbidden to delete.
                prepared.remove_spool();
                return Err(error);
            }
        };
        match dropped {
            // ⛔ **Deleted only when nothing can possibly hold it.**
            // `DRAGDROP_S_CANCEL` means the gesture ended without a drop at
            // all, so these files were never handed to anyone.
            Dropped::Cancelled => prepared.remove_spool(),
            // ⛔⛔ **A refusal is NOT a cancel, and treating it as one deleted
            // the producer's clip.** A target that reports `DROPEFFECT_NONE`
            // may still have taken the data — `IDataObjectAsyncCapability`
            // extracts *after* `DoDragDrop` returns, and some targets simply
            // never set an effect on a successful drop.
            //
            // ⛔⛔ **NOTHING IS DELETED HERE, AND THAT IS THE FL STUDIO MIDI
            // BUG** (MIDI Master, 2026-08-11). This used to keep audio and
            // delete MIDI, on the reasoning that *"a `.mid` is copied into the
            // project by every DAW."* FL Studio reports `DROPEFFECT_NONE` and
            // reads the file **after** `DoDragDrop` returns, so the `.mid` was
            // removed out from under it while the `.wav` beside it survived.
            //
            // ⚠ **Nothing leaks.** [`sweep`] still reclaims MIDI-only folders
            // once they are old enough — it is only forbidden to touch the ones
            // holding audio, which a live session may still be pointing at.
            Dropped::Refused => {}
            Dropped::Copied => {}
        }
        Ok(dropped)
    }

    /// Forget anything prepared, because the gesture ended without a drag.
    ///
    /// A `mousedown` that never crosses the threshold is an ordinary click, and
    /// leaving its payload in the slot would make the *next* drag start from a
    /// stale selection.
    ///
    /// ⛔ **The spooled folder goes too.** Nothing was ever handed to a drop
    /// target, so nothing can be referencing it — unlike the folders [`sweep`]
    /// finds, which it cannot tell from a loop somebody's session is pointing at.
    ///
    /// ⛔⛔ **`Preparing` is cleared too, and skipping it was a leak.** Moving out
    /// of `Preparing` **is** how a render is disowned: the thread finds an id
    /// that is no longer its own and takes its own folder back. Releasing before
    /// the bytes exist is the single most likely abandonment there is.
    pub fn cancel(&self) {
        discard(std::mem::replace(&mut *held(&self.slot), Stage::Idle));
    }
}

/// What a long render reports to, and asks whether anybody still wants it.
///
/// ⛔⛔ **The "cancel" half of progress-with-cancel, and it is not a new
/// mechanism — it is the disown made *promptly observable*.** `cancel` replaces
/// the slot so a finished render finds an id that is not its own and throws its
/// work away; what it cannot do is stop the work. For a four-bar loop that costs
/// nothing. For a whole arrangement it is seconds of CPU inside somebody's DAW,
/// burned after they let go — so a render asks between parts whether it is still
/// the one in the slot, and stops if it is not.
pub struct Progress {
    slot: Arc<Mutex<Stage>>,
    published: Arc<AtomicU32>,
    /// The id this render was stamped with, as `Stage::Preparing` holds it.
    id: u64,
}

impl std::fmt::Debug for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Progress")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Progress {
    /// Note that `done` of `total` units are finished, and say whether to go on.
    ///
    /// ⛔⛔ **Asks whether it is still wanted BEFORE it publishes, and the order
    /// is the fix rather than a preference.** The published figure is one atomic
    /// shared by every render an instance ever starts, so a render that has
    /// been disowned and reports anyway is writing into its *successor's* bar.
    /// It reads as a drag that opens at 85%, and the page's stall clock — which
    /// only re-arms on a figure it has not already seen — then watched the new
    /// render's honest 0.05, 0.10, 0.15 go by underneath it, waited ten seconds,
    /// and killed a perfectly healthy whole-arrangement render. On every retry.
    pub fn step(&self, done: usize, total: usize) -> bool {
        if !self.wanted() {
            return false;
        }
        let fraction = if total == 0 {
            0.0
        } else {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        };
        self.published.store(fraction.to_bits(), Ordering::Relaxed);
        true
    }

    /// Is this render still the one the slot is holding?
    ///
    /// ⚠ **The generation is what disowns a render, not the lock.** A poisoned
    /// mutex says nothing about whether *this* render is still wanted, and the
    /// id answers that exactly — see [`held`] for why the slot is trustworthy
    /// either way.
    pub fn wanted(&self) -> bool {
        matches!(&*held(&self.slot), Stage::Preparing(id) if *id == self.id)
    }

    /// A handle with nobody watching — for a render run outside a drag, and for
    /// tests that only care about the files.
    ///
    /// ⚠ Its slot is genuinely `Preparing`, so [`Self::wanted`] answers yes —
    /// a stub that always said no would make every such render produce nothing.
    pub fn detached() -> Self {
        Self {
            slot: Arc::new(Mutex::new(Stage::Preparing(0))),
            published: Arc::new(AtomicU32::new(0)),
            id: 0,
        }
    }
}

#[derive(Debug, Default)]
enum Stage {
    #[default]
    Idle,
    /// A render is in flight, and this is *which* one.
    ///
    /// ⛔ **The id is what lets a render be disowned.** `cancel` cannot reach
    /// into a running thread, so it moves the slot out of `Preparing` instead;
    /// the thread then finds an id that is not its own and takes its own folder
    /// back rather than publishing files nobody asked for. Without it an
    /// abandoned press left its render on disk forever — and for audio the
    /// sweep is forbidden to remove it at any age.
    Preparing(u64),
    Ready(Prepared),
    Failed(String),
}

/// What the shell says beside the drag image, in the producer's own language
/// (MIDI Master TASK-144).
///
/// ⛔⛔ **The picture cannot change mid-drag and this can.** `IDragSourceHelper`
/// takes the bitmap once, before `DoDragDrop`, so the image shows the layout
/// that was true when the gesture began. Windows lets the *source* put a
/// `DropDescription` on the data object and rewrite it while the drag runs, and
/// the shell composites that text beside the image — so the half of "true to
/// what it is" the bitmap cannot carry is carried here.
///
/// ⛔ **The strings come from the PAGE, already translated.** A sentence written
/// in English in a Rust file would be the one piece of the drag a producer reads
/// and the only one not in their language.
///
/// ⚠ **Windows only.** macOS fixes its dragging items when the session starts
/// and Linux reads the modifier at `drag-data-get`; both take this and ignore it
/// rather than each inventing a refusal.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Told {
    /// What lands with no modifier held.
    pub plain: String,
    /// What lands while Ctrl is held. The same string as `plain` where Ctrl has
    /// nothing to choose between, which reads as "the modifier does nothing
    /// here" rather than as a missing case.
    pub stacked: String,
}

/// A drag that is ready: where its files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// Absolute paths, in the order they should be handed to the drop target.
    pub paths: Vec<PathBuf>,
    /// The other layout of the same material, handed over **while Ctrl is
    /// held**. Empty when Ctrl has nothing to choose between.
    ///
    /// ⛔ **Spooled up front, alongside the other set, because the choice is
    /// made mid-drag.** `windows.rs` watches the modifier from inside
    /// `QueryContinueDrag` and swaps the payload when it changes — which it can
    /// only do if the files already exist. Rendering at the moment of the drop
    /// would put a multi-lane audio render inside the drag loop, and the whole
    /// `prepare`/`start` split exists to keep it out of there.
    pub alternative: Vec<PathBuf>,
    /// The spool folder they were written into, so an abandoned drag can take
    /// it back — or `None` when the files are the caller's own
    /// ([`Drags::prepare_files`]), which nothing here ever deletes.
    pub dir: Option<PathBuf>,
}

impl Prepared {
    /// Give back the spool folder, if this drag has one.
    fn remove_spool(&self) {
        if let Some(dir) = &self.dir {
            remove(dir);
        }
    }
}

/// Give back the folder a stage was holding, if it was holding one.
fn discard(stage: Stage) {
    if let Stage::Ready(prepared) = stage {
        prepared.remove_spool();
    }
}

/// Delete a spool folder and everything in it.
///
/// ⚠ Failure is ignored on purpose: a folder that will not delete is a week of
/// temp space, and there is nothing useful to say to the producer about it.
pub fn remove(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Write a render into a fresh spool folder under `root`, where the drop target
/// can read it.
///
/// ⛔ **Refuses an empty render, and a render nobody wants any more**, before
/// anything is written. A cancelled render returns whatever it had already
/// encoded — the caller hands it back rather than deciding — and spilling that
/// would leave a partial arrangement on disk that the producer could then drag
/// out as if it were the whole record.
pub fn spool(root: &Path, rendered: Rendered, progress: &Progress) -> Result<Prepared, String> {
    if rendered.files.is_empty() {
        return Err("there is nothing here to drag".to_owned());
    }
    if !progress.wanted() {
        return Err("that drag was cancelled".to_owned());
    }

    SWEEP.call_once(|| sweep(root));
    let dir = fresh_spool_dir(root)?;
    // ⛔ **A spool that fails gives its folder back** (found by the RC mark,
    // 2026-11-12). It is this render's alone, and a `?` out of a failed spill
    // left it on disk — holding whatever audio was already written, which the
    // sweep is forbidden to delete at any age.
    let spilled = spill(&dir, &rendered.files).and_then(|paths| {
        // ⚠ **A sub-folder, because the two sets can carry the same names.** A
        // lane stem is named for its lane in either layout, so writing them
        // side by side would have the second set overwrite the first and both
        // drags hand over the same files. The folder goes with `dir` when the
        // drag is abandoned, so nothing new has to be swept.
        let alternative = if rendered.alternative.is_empty() {
            Vec::new()
        } else {
            spill(&dir.join("ctrl"), &rendered.alternative)?
        };
        Ok((paths, alternative))
    });
    match spilled {
        Ok((paths, alternative)) => Ok(Prepared {
            paths,
            alternative,
            dir: Some(dir),
        }),
        Err(reason) => {
            remove(&dir);
            Err(reason)
        }
    }
}

/// Write every file into `dir`, and answer with where each one landed.
///
/// ⛔ **Shared with MIDI Master's folder export, which writes the same stems into
/// a folder the producer picked.** The two had the same body and the same two
/// error strings; the only difference was what they returned.
///
/// ⛔⛔ **Every name must be a plain file name ([`is_plain_name`]), checked
/// before anything is written.** Names are joined onto `dir`, and a join
/// obeys what it is given: `../x` climbs out of the folder, an absolute name
/// replaces it, `x.wav:s` is an NTFS stream and `NUL.wav` the null device.
/// Refusing the whole set rather than skipping one keeps a drag from handing
/// over half of what the producer asked for.
///
/// ⛔⛔ **All or nothing: a spill that fails leaves the folder as it found it**
/// (found by the RC mark, 2026-11-12). The folder export writes into a folder
/// that may hold an earlier export under the same names, and this wrote each
/// file over the old one in place — so a failure at the third file left the
/// first two already replaced, and the producer with neither export whole. A
/// file about to be written over is set aside first ([`Spilled`]); a failure
/// puts every one back and removes what the spill made, and a finished spill
/// drops the copies. Plugin `export.rs`'s `Placed` does the same for the song
/// stems.
pub fn spill(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<Vec<PathBuf>, String> {
    if let Some((name, _)) = files.iter().find(|(name, _)| !is_plain_name(name)) {
        return Err(format!("{name:?} is not a plain file name"));
    }
    let made_dir = !dir.is_dir();
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let mut spilled = Spilled {
        written: Vec::with_capacity(files.len()),
    };
    for (name, bytes) in files {
        if let Err(reason) = spilled.put(dir, name, bytes) {
            spilled.undo();
            if made_dir {
                // ⚠ Only if empty: `remove_dir` refuses anything else.
                let _ = std::fs::remove_dir(dir);
            }
            return Err(reason);
        }
    }
    Ok(spilled.keep())
}

/// What one [`spill`] has written, and where each file it wrote over went.
struct Spilled {
    /// Each path written, oldest first, with the earlier file it set aside.
    written: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Spilled {
    /// Write one file, setting aside whatever file already has its name.
    ///
    /// ⚠ **Aside in the same folder**, so it is a rename on one volume that
    /// cannot half-happen, and a crash mid-spill leaves the earlier file under
    /// a longer name rather than nowhere. A folder in the way is not moved: the
    /// write refuses it.
    fn put(&mut self, dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = dir.join(name);
        let aside = match std::fs::symlink_metadata(&path) {
            Ok(meta) if !meta.is_dir() => {
                let n = NEXT.fetch_add(1, Ordering::Relaxed);
                let aside = dir.join(format!("{name}.{}.{n}.replaced", std::process::id()));
                std::fs::rename(&path, &aside)
                    .map_err(|e| format!("could not set the earlier {name} aside: {e}"))?;
                Some(aside)
            }
            _ => None,
        };
        // ⚠ Kept before the write, so a write that fails halfway is taken back
        // too: its torn file removed and the earlier one returned.
        self.written.push((path.clone(), aside));
        std::fs::write(&path, bytes).map_err(|e| format!("could not write {name}: {e}"))
    }

    /// Take the spill back. ⚠ Newest first, so a name written twice ends
    /// holding what it held before rather than the spill's first copy.
    fn undo(self) {
        for (path, aside) in self.written.into_iter().rev() {
            let _ = match aside {
                Some(aside) => std::fs::rename(aside, path),
                None => std::fs::remove_file(path),
            };
        }
    }

    /// The spill finished: drop what it wrote over, and answer the paths.
    fn keep(self) -> Vec<PathBuf> {
        self.written
            .into_iter()
            .map(|(path, aside)| {
                if let Some(aside) = aside {
                    let _ = std::fs::remove_file(aside);
                }
                path
            })
            .collect()
    }
}

/// The picture the producer sees under the cursor while they drag.
///
/// Mike, 2026-08-05: *"ensure it shows a preview of what you are dragging"*.
///
/// ⛔ **Drawn by the page and carried down here, rather than drawn natively.**
/// A drag image has to be an OS-level bitmap — an HTML5 `setDragImage` lives
/// inside the webview and vanishes the moment the cursor crosses into the DAW,
/// which is precisely where the producer needs to see it. What the page is
/// better at is *drawing*, so the page renders a canvas and hands over the
/// pixels.
///
/// ⛔⛔ **The fields are private, and that is a memory-safety boundary, not
/// style.** `windows.rs` builds a 32-bpp DIB from `width`x`height` and then
/// writes `rgba.len()` bytes into it through a raw slice. Those two agree only
/// because [`Preview::new`] refuses a buffer whose length is not exactly
/// `width * height * 4` — a 32-bpp DIB's stride is always `width * 4`, so the
/// allocation is exactly that many bytes and not one more. A struct literal
/// built anywhere else, with a large `width` and a short `rgba`, would be an
/// out-of-bounds write **inside somebody's DAW**. The constructor is the only
/// way in, so the invariant cannot be sidestepped by accident.
///
/// ⚠ **The `allow` is what keeps the non-Windows legs of CI green**, and it is
/// narrow on purpose. [`Preview::parts`] is the only reader and it is called
/// from `windows.rs`, so on Linux and macOS these fields are written and never
/// read — and CI builds with `-D warnings`. The type is still constructed and
/// *validated* on every platform, deliberately: a malformed drag image must be
/// refused identically everywhere, not only where one could be drawn.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone)]
pub struct Preview {
    width: u32,
    height: u32,
    /// Straight (not premultiplied) RGBA, top row first — exactly what
    /// `CanvasRenderingContext2D.getImageData` produces.
    rgba: Vec<u8>,
}

/// The largest drag image that will be accepted.
///
/// ⛔ **A bound, because the pixels arrive as JSON from the webview.** Width and
/// height are whatever that JSON said, and they are multiplied together to size
/// an allocation. Well past any drag image worth looking at.
const MAX_PREVIEW_EDGE: u32 = 512;

impl Preview {
    /// Build one from what the page sent, or say why it is not usable.
    ///
    /// ⚠ The length check is the one that matters: a `width`/`height` that does
    /// not match the buffer is how a decode walks off the end of it.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, String> {
        if width == 0 || height == 0 || width > MAX_PREVIEW_EDGE || height > MAX_PREVIEW_EDGE {
            return Err(format!("{width}x{height} is not a usable drag image"));
        }
        let expected = width as usize * height as usize * 4;
        if rgba.len() != expected {
            return Err(format!(
                "the drag image is {} bytes and {width}x{height} needs {expected}",
                rgba.len()
            ));
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// The picture's size, and the bytes that are guaranteed to fill it exactly.
    ///
    /// ⚠ Handed out together, so a caller cannot pair one drag image's
    /// dimensions with another's pixels.
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    pub(crate) fn parts(&self) -> (u32, u32, &[u8]) {
        (self.width, self.height, &self.rgba)
    }
}

/// Decode standard base64 — the drag image, and nothing else.
///
/// ⛔ **Written here rather than pulled in, and the reason is the dependency
/// graph, not pride.** A `base64` crate would be one more crate in the shared
/// library that loads into somebody's DAW, for one call site decoding pixels
/// the page next door produced. Twenty lines with a test is the cheaper trade.
///
/// ⚠ Rejects anything outside the standard alphabet rather than skipping it.
/// The input is JSON from the webview; quietly ignoring stray bytes is how a
/// corrupted image decodes to a *shifted* one instead of an error.
pub fn from_base64(text: &str) -> Result<Vec<u8>, String> {
    fn sextet(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some(u32::from(byte - b'A')),
            b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let body = text.trim_end_matches('=');
    let mut out = Vec::with_capacity(body.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for byte in body.bytes() {
        let value = sextet(byte).ok_or("the drag image is not base64")?;
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    // ⚠ Whatever is left is the padding's own bits, and they must be zero. A
    // non-zero remainder means the encoder and this disagree about the length,
    // which is worth an error rather than a truncated image.
    if bits >= 6 || (acc & ((1 << bits) - 1)) != 0 {
        return Err("the drag image is truncated".to_owned());
    }
    Ok(out)
}

/// Where a product's drags live until the producer's DAW is done with them:
/// `<temp>/<product>/drag` — or an error when `product` is not one plain folder
/// name ([`is_plain_name`]).
///
/// ⛔⛔ **A join obeys what it is given.** An absolute `product` *replaced* the
/// temp root and `..` climbed out of it — and [`sweep`] then deletes week-old
/// folders under whatever that turned out to be.
pub fn spool_root(product: &str) -> Result<PathBuf, String> {
    if !is_plain_name(product) {
        return Err(format!(
            "{product:?} is not a plain folder name to spool drags under"
        ));
    }
    Ok(private_base().join(product).join("drag"))
}

/// Where a user's spools live.
///
/// ⛔⛔ **Never the shared `/tmp` on Unix** (Freally Wavelyne's ask 12,
/// `/security-review` 2026-10-30, Medium). `temp_dir()` there is one folder for
/// every user: another user who creates `/tmp/<product>/drag` first, theirs and
/// world-writable, could read every stem a producer drags out, swap a spool
/// folder for their own files (audio spools are never deleted, and a DAW keeps
/// a dropped `.wav` by path), or race a write with a symlink. So the spool is
/// the user's own: `$XDG_CACHE_HOME`, else `~/.cache`; every level this crate
/// makes is `0700` and is refused unless it is a real folder this user owns with
/// no group or other access ([`private_dir_all`]). Windows' `%TEMP%` and macOS'
/// `$TMPDIR` are per-user already, so they stay.
///
/// ⚠ **Not `$XDG_RUNTIME_DIR`** (code review, 2026-11-02): that is a small RAM
/// folder wiped at logout, and an audio spool is never deleted because the DAW
/// keeps a dropped `.wav` by path: big stems would fill it, and a project would
/// lose its audio at the next logout.
fn private_base() -> PathBuf {
    private_base_from(|var| std::env::var_os(var), std::env::temp_dir())
}

/// [`private_base`] from `var` (the environment) and `temp` (the system's
/// temporary folder), so a test can pin it without touching the environment.
fn private_base_from(var: impl Fn(&str) -> Option<std::ffi::OsString>, temp: PathBuf) -> PathBuf {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let absolute = |name: &str| {
            var(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        if let Some(cache) = absolute("XDG_CACHE_HOME") {
            return cache;
        }
        if let Some(home) = absolute("HOME") {
            return home.join(".cache");
        }
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let _ = var;
    temp
}

/// `dir` and every folder above it up to the spool root's base, made private.
///
/// On Unix each level is created `0700` and then checked with `lstat`: a real
/// folder (not a link), owned by this user, with nothing for group or others.
/// A level someone else made first is refused, never used. Elsewhere this is
/// `create_dir_all`.
fn private_dir_all(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        // SAFETY: `geteuid` takes nothing, cannot fail and touches no memory.
        #[allow(unsafe_code)]
        let me = unsafe { libc::geteuid() };
        let base = private_base();
        let mut at = Some(dir);
        while let Some(level) = at {
            if level == base || !level.starts_with(&base) {
                break;
            }
            let meta = std::fs::symlink_metadata(level)
                .map_err(|e| format!("could not check {}: {e}", level.display()))?;
            let mode = meta.permissions().mode();
            if !meta.file_type().is_dir() || meta.uid() != me || mode & 0o077 != 0 {
                return Err(format!(
                    "{} is not a private folder of this user's, so nothing is spooled there",
                    level.display()
                ));
            }
            at = level.parent();
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))
    }
}

/// Is `name` one plain file or folder name that every desktop can create?
///
/// Not empty; no separator (`/`, `\`), so it cannot climb out or name a path;
/// no `:`, so it cannot name a drive or an NTFS stream; none of Windows' other
/// reserved characters (`*?"<>|`) or device names (`CON`, `NUL`, `COM1`, …,
/// with or without an extension); no control characters; and no leading space
/// or trailing space or dot, which Windows strips silently — so the name
/// written would not be the name handed back. `.` and `..` fail the last rule.
///
/// ⚠ **One rule on every platform**, so a name that works on the Linux build
/// cannot fail on Windows. ⛔ The webview adapter's profile folder
/// (`nih_plug_webview::is_plain_name`) asks the same question with its own copy
/// — it cannot depend on this crate — and on Windows, the one platform where
/// this crate sees it, `the_webview_and_the_drag_agree_on_a_plain_name` holds
/// the two together.
pub fn is_plain_name(name: &str) -> bool {
    const RESERVED: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    !name.is_empty()
        && !name.starts_with(' ')
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || RESERVED.contains(&c))
        && !is_windows_device(name)
}

/// Is `name` one of the device names Windows reserves in every folder — with
/// any extension, since `NUL.wav` is the null device too?
fn is_windows_device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = stem.chars();
    let family: String = chars.by_ref().take(3).collect();
    let rest: Vec<char> = chars.collect();
    (family == "COM" || family == "LPT") && matches!(rest.as_slice(), ['0'..='9' | '¹' | '²' | '³'])
}

/// A folder no other drag has ever written into, created empty.
///
/// ⛔ **A counter, not anything about the content.** Two drags of the same
/// material can carry different bytes (an edit that did not change a name), and
/// reusing the folder would overwrite a file the producer's project is still
/// pointing at.
///
/// ⛔⛔ **And "no other drag" has to mean earlier *runs* too, which a counter
/// alone does not give.** The counter restarts at 0 in every process and Windows
/// recycles process ids, so `1234-0` can name a folder a previous session left
/// behind — and that folder may hold a `.wav` an Ableton set is still
/// referencing by path, because [`sweep`] deliberately never deletes audio.
/// Writing into it would overwrite the producer's clip, and abandoning that drag
/// would `remove_dir_all` it: the exact failure the never-delete-audio rule
/// exists to prevent, reached from the other side. So the folder is **claimed by
/// creating it**, and a name that already exists is skipped rather than reused.
fn fresh_spool_dir(root: &Path) -> Result<PathBuf, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    private_dir_all(root)?;
    claim_spool_dir(root, &NEXT)
}

/// How many taken names to step over before giving up.
///
/// Far past any real session: it only binds if a thousand folders from earlier
/// runs share this process id, which needs the id to have been recycled a
/// thousand times with the counter landing in the same place.
const SPOOL_ATTEMPTS: u64 = 1_024;

/// The claim itself, with the root and the counter passed in so it is testable.
fn claim_spool_dir(root: &Path, next: &AtomicU64) -> Result<PathBuf, String> {
    for _ in 0..SPOOL_ATTEMPTS {
        let n = next.fetch_add(1, Ordering::Relaxed);
        let dir = root.join(format!("{}-{n}", std::process::id()));
        // ⛔ `create_dir`, **not** `create_dir_all` — the whole point is that
        // this fails when the folder is already there.
        match create_private_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("could not create {}: {error}", dir.display())),
        }
    }
    Err("there is nowhere left to spool a drag".to_owned())
}

/// One folder, `0700` on Unix, failing if it already exists.
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir(dir)
    }
}

static SWEEP: Once = Once::new();

/// How long an old MIDI drag is kept before it is swept.
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Delete old spool folders — but only the ones that cannot break a project.
///
/// ⛔⛔ **A folder holding audio is never swept, at any age, and this is the
/// rule to not "tidy up".** Ableton references a dropped `.wav` by path until
/// the producer runs Collect All and Save, so deleting one silently empties a
/// clip in a session that opened fine last week. There is no age at which that
/// becomes safe.
///
/// MIDI is different in kind, not in degree: every DAW copies a dropped `.mid`
/// into the project as clip data and never looks at the file again, so a
/// week-old MIDI spool is genuinely nobody's. That asymmetry is the whole rule.
///
/// ⚠ **This is the fallback, not the main cleanup.** A drag that was abandoned
/// is deleted at the moment it is known to be nobody's — see [`Drags::cancel`]
/// and [`Drags::start`] — because there the answer is a fact rather than a guess
/// from a file extension. What reaches this sweep is a folder whose process
/// died mid-gesture.
///
/// ⚠ Runs on the render thread, once per process — never on the editor-open
/// path, where it would be disk I/O on the thread the host draws from.
fn sweep(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        // No spool root yet is the ordinary case on a first run.
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        // ⚠ The entry's own type, which a symlink does not see through: only
        // real folders are ours to judge, and a link is never followed.
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let path = entry.path();
        if !older_than(&path, now, KEEP_FOR) {
            continue;
        }
        if holds_audio(&path) {
            continue;
        }
        // A folder somebody else's process is mid-write into fails here rather
        // than being forced; the next sweep gets it.
        let _ = std::fs::remove_dir_all(&path);
    }
}

fn older_than(path: &Path, now: SystemTime, age: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        // ⚠ A clock that has moved backwards makes `duration_since` fail. That
        // reads as "not old enough", which is the safe direction.
        .and_then(|at| now.duration_since(at).ok())
        .is_some_and(|since| since > age)
}

/// How many folders deep the sweep looks inside one spool folder.
///
/// ⚠ A spool is one level deep (`ctrl/`, the Ctrl alternative), so this is
/// room to spare; a tree deeper than it is not one of ours, and is left alone
/// rather than walked.
const SWEEP_DEPTH: usize = 4;

/// Does anything in `dir`, or in the folders inside it, look like audio?
///
/// ⛔⛔ **Sub-folders count.** The Ctrl alternative is spooled into `ctrl/`, and
/// this used to look at the top level only — so a consumer whose alternative is
/// audio lost it after a week, from under a session still pointing at it.
///
/// ⚠ **Everything uncertain answers yes** — "leave it alone" — for the reason
/// [`sweep`] gives: the cost of a wrong delete is a broken project. A folder
/// that cannot be read, an entry whose type cannot be read, a symlink (never
/// followed, so never judged), or a tree deeper than [`SWEEP_DEPTH`].
fn holds_audio(dir: &Path) -> bool {
    holds_audio_within(dir, SWEEP_DEPTH)
}

fn holds_audio_within(dir: &Path, depth: usize) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return true;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            return true;
        };
        let Ok(kind) = entry.file_type() else {
            return true;
        };
        let audio = if kind.is_symlink() {
            true
        } else if kind.is_dir() {
            depth == 0 || holds_audio_within(&entry.path(), depth - 1)
        } else {
            entry
                .path()
                .extension()
                .is_some_and(|ext| !ext.eq_ignore_ascii_case("mid"))
        };
        if audio {
            return true;
        }
    }
    false
}

/// Lock a mutex whether or not a panic poisoned it.
///
/// ⚠ **A poisoned slot is still a correct slot.** Every write to these mutexes
/// replaces the whole value in one assignment, so a panic elsewhere cannot leave
/// a half-written stage behind — the poison says a thread died, not that the
/// data is wrong, and refusing to read it would wedge every drag for the rest of
/// the session over an unrelated panic. (MIDI Master's `crate::held`, the same
/// rule for its job mailboxes.)
fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests;
