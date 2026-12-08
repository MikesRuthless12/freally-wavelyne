//! ⛔ **The supervisor: one process per plugin instance** — TASK-067, FR-042.
//!
//! ⛔ **What this module is for, in one sentence:** somebody else's code runs in
//! somebody else's process, and when it dies the transport keeps rolling and the
//! card greys out with its name on it.
//!
//! ## The three rules, and how each is kept
//!
//! 1. ⛔ **A crash is never a lost project and never a stopped transport.** The
//!    only thing a dead sandbox can do to Wavelyne is close a pipe, and a closed
//!    pipe is [`crate::proto::ProtoError::Closed`] — an ordinary `Err`, on a
//!    worker thread, that sets [`Sandbox::fault`] and silences one device's
//!    outputs. Nothing on the audio path is even aware.
//!
//! 2. ⛔ **A hang is not a crash and is caught separately** — `prd.md` § 12's
//!    watchdog. Control calls wait [`Sandbox::watchdog`] and then fail with
//!    [`DeviceError::TimedOut`]; the audio path never waits at all, because it
//!    never reads synchronously.
//!
//! 3. ⛔ **`process` neither blocks, allocates nor frees in the steady state.**
//!    It reads the *previous* block's answer from a bounded channel with
//!    `try_recv`, writes this block's request to a bounded channel with
//!    `try_send`, takes its scratch from a pool the writer thread refills, and
//!    hands the answer it played back to a pool the reader thread decodes into.
//!    Every one of those is non-blocking by construction, so a sandbox that has
//!    stopped answering costs one device's silence and nothing else.
//!
//! ## ⛔ One block behind, and why the number is told the truth
//!
//! A hosted plugin is a *transform*: its input does not exist until the block
//! before it has been rendered, so it cannot be run ahead the way
//! `wavelyne_audio::player` runs clips ahead. Every out-of-process host resolves
//! that the same way and so does this one — the plugin runs **one block
//! behind**.
//!
//! ⛔ **That block is added to the latency the VOICE declares** —
//! [`SandboxVoice::latency_samples`] answers *the plugin's own latency plus the
//! one callback it runs behind*, because that is what the signal through it
//! actually experiences. A plan that compensated only the plugin's number would
//! level for a delay smaller than the one it created, and a null test — the
//! same signal through the plugin and around it, cancelling to silence — is
//! what catches it (`the_live_voice_declares_the_delay_its_signal_really_has`).
//!
//! ⛔⛔ **Counted ONCE, by the half that runs behind — TASK-368B.** Two numbers
//! were wrong here, and both reached a producer:
//!
//! - **The block was the ACTIVATION's**, `MAX_BLOCK_FRAMES` — the most a
//!   callback may ever carry, 8,192 frames — while the answer a callback plays
//!   is the one to the request sent one callback earlier: 480 frames at an
//!   ordinary 10 ms period. Every track levelled against the plugin was held
//!   back by the difference, ~170 ms. ▶ The voice now MEASURES the callback it
//!   runs behind ([`Period`]); until it has, it declares the plugin's own.
//! - **The control half answered the same sum**, and the control half is what
//!   `load_device` and a Save write into the PROJECT. A file is played on
//!   machines without the plugin, where its placeholder is delayed by exactly
//!   what the file says, so [`Sandbox::latency_samples`] answers the plugin's
//!   own delay and nothing of this host's.
//!
//! ⚠ **A project saved with the old figure** (own + 8,192) is not rewritten by
//! guesswork: a plugin's own delay can be 8,192 frames or more (a linear-phase
//! EQ at its longest), so subtracting the block from anything that large would
//! shorten a figure that was right. A machine WITH the plugin re-reads it at
//! load — `load_device` keeps the figure the plugin reports when it differs
//! from the file's — and the next Save carries the plugin's own. A machine
//! WITHOUT it delays the placeholder's own track by the old figure as well as
//! levelling the rest to it (`wavelyne_audio::graph::GraphBuilder::
//! add_standin`), so the inflated number costs that session latency, never
//! alignment, until a machine with the plugin saves it again.
//!
//! ## ⚠ What "sandbox" does and does not mean here
//!
//! **It means a separate process with a separate address space, started with a
//! working directory of its own and no elevation requested.** A plugin that
//! corrupts its heap corrupts its own; a plugin that calls `exit` exits itself.
//!
//! ⚠ **It does not mean a security boundary**, and saying so plainly is better
//! than implying one. The child inherits the user's token, as every plugin host
//! on every desktop platform does — a producer's plugins run as the producer.
//! What is bought is *robustness*, which is what FR-042 asks for. A real
//! privilege drop (a job object, an AppContainer, a seccomp filter) is a
//! separate piece of work with a separate set of things it breaks, and it is not
//! claimed here.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::device::{
    copy_padded, Activation, BusLayout, Device, DeviceDescriptor, DeviceError, ParamId, ParamInfo,
    ProcessBlock,
};
use crate::proto::{
    self, AudioMessage, ControlRequest, ControlResponse, FrameKind, ProtoError, MAX_WIRE_CHANNELS,
};

/// How long a control call waits before it calls the plugin hung.
///
/// ⚠ **Generous on purpose.** Loading a large sampler's state really can take
/// seconds, and a watchdog that fires on a slow-but-working plugin is worse than
/// no watchdog: it turns a pause into a broken device. § 12 asks for a hang to
/// be *caught*, not for it to be caught quickly.
pub const DEFAULT_WATCHDOG: Duration = Duration::from_secs(10);

/// ⛔ **How long a plugin gets to exit on its own before it is killed.**
///
/// ⚠ Short, because it is paid on every device removal and on closing a
/// project — but not zero: a plugin writes its preferences and releases its
/// licence seat on the way out, and a `TerminateProcess` skips both.
const SHUTDOWN_GRACE: Duration = Duration::from_millis(500);

/// ⛔ **How long `shutdown` waits for its own threads once the child is gone**
/// — CRT1.
///
/// ⚠ Normally they have already ended: the child's stdout closing ends the
/// reader. This bound is for the case where something else holds that pipe
/// open — a grandchild that inherited it — and a thread still running then is
/// detached rather than waited on for ever.
const THREAD_JOIN_BOUND: Duration = Duration::from_millis(200);

/// Sleep until every thread has finished or `deadline` passes, whichever is
/// first. ⚠ Never blocks past the deadline — see [`Sandbox::shutdown`].
fn wait_for_threads(threads: &[JoinHandle<()>], deadline: std::time::Instant) {
    while !threads.iter().all(JoinHandle::is_finished) && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// How many blocks may be in flight towards the sandbox at once.
///
/// ⚠ Two, not one: one being written and one queued. More would let a slow
/// plugin build a backlog whose only effect is to make its output older.
const IN_FLIGHT_BLOCKS: usize = 2;

/// The environment variable that overrides where `wavelyne-hostproc` is found.
///
/// ⚠ For the test harness and for a developer running out of `target/debug`,
/// where the sandbox binary is beside the test rather than beside the
/// application. ⛔ Read once, at spawn, and never written by Wavelyne.
pub const HOSTPROC_ENV: &str = "WAVELYNE_HOSTPROC";

/// A plugin instance, in a process of its own.
pub struct Sandbox {
    child: Option<Child>,
    writer: Option<SyncSender<Outbound>>,
    control: Receiver<Result<ControlResponse, ProtoError>>,
    threads: Vec<JoinHandle<()>>,

    descriptor: DeviceDescriptor,
    params: Vec<ParamInfo>,
    layout: BusLayout,
    block_frames: u32,
    sample_rate: Option<f64>,
    /// ⛔ **The host's own copy of every parameter's value.**
    ///
    /// ⚠ Not a cache of the plugin's — the host is what wrote them. A read that
    /// crossed the pipe would be a round trip per frame of a knob drag, and a
    /// `&self` reader cannot use the control channel anyway.
    values: HashMap<ParamId, f64>,
    /// ⛔⛔ **THE AUDIO HALF, UNTIL SOMEBODY TAKES IT.**
    ///
    /// ⚠ **`Some` means this sandbox is still processing its own blocks**, which
    /// is what every existing caller and every existing test expects. `None`
    /// means [`Self::take_voice`] handed it to the audio thread, and `process`
    /// here answers silence — because the plugin is running somewhere else.
    voice: Option<SandboxVoice>,
    /// ⚠ Shared with the voice. See [`SandboxState`].
    state: Arc<SandboxState>,
    /// ⚠ The control half's own fault, remembered by `record`. The voice keeps
    /// its own. **Both set a flag in `state`**, so [`SandboxState::is_faulted`]
    /// is the union of the two halves.
    ///
    /// ⛔⛔ **IT2 — `record` used to keep a control-half fault to itself.** A
    /// watchdog timeout or a pipe `control` found closed was visible here and
    /// through `Device::fault`, and NOT through `is_faulted` — the one flag
    /// `load_device` asks before it reuses a sandbox. So a plugin that hung on
    /// *Open* was reused for ever, and every later *Open* and *Reload* answered
    /// the stored error instead of starting it again.
    fault: Option<DeviceError>,
    watchdog: Duration,
    /// ⛔ **How many answers the child still owes** — one per control request
    /// the watchdog gave up on (H1, review item 7).
    ///
    /// ⚠ The child answers every request, in order, however late. Counting what
    /// it still owes is what lets [`Self::recover`] tell the late answers from
    /// the answer to its own ping, and what stops a late answer being taken for
    /// the answer to the NEXT request — which is how a `save_state` once got
    /// somebody else's `Failed`.
    owed: usize,
    /// ⚠ Set when a recovery was tried and the child still did not answer: the
    /// plugin is hung rather than slow, and every later call fails at once
    /// rather than waiting out the watchdog again. A fresh sandbox is the fix.
    hopeless: bool,
    /// ⛔ **The test seam between a request going out and the wait for its
    /// answer** — final review B, item 6. A test holds the control thread here
    /// until the child's answer is already waiting, which is the race a fast
    /// plugin wins in the field and a test could otherwise only hope for.
    #[cfg(test)]
    on_sent: Option<Box<dyn FnMut() + Send>>,
}

/// ⛔⛔ **WHAT BOTH HALVES HAVE TO SEE, AND IT IS ATOMICS BECAUSE ONE OF THEM
/// IS THE AUDIO THREAD.**
///
/// ▶ Three facts cross between the control half and the voice: whether the
/// plugin is **active**, the **latency** it last reported, and whether it has
/// **faulted**. Two of them are written by the control thread and read by the
/// audio thread; the latency goes the other way.
///
/// ⛔⛔ **A `Mutex` HERE WOULD BE THE ONE THING A DAW MUST NOT DO.** A lock on
/// the audio thread is a priority inversion waiting for the moment a producer
/// opens a plugin window mid-take. These are lock-free loads and stores of
/// machine words, which is the only shape that belongs on that thread.
///
/// ⚠ **`Relaxed` throughout, deliberately.** Nothing here guards a data
/// structure — each value is independently meaningful, and a block that reads
/// `active` one callback late silences one block. The ordering that *would*
/// matter is around the pipe, and that is the channel's job.
#[derive(Debug)]
pub struct SandboxState {
    active: AtomicBool,
    latency: AtomicU32,
    /// ⛔ **The control half's fault** — a watchdog timeout or a closed pipe.
    ///
    /// ⚠ H1, review item 7: **its own flag, so it can be CLEARED** when a plugin
    /// that was merely slow answers again (`Sandbox::recover`). ⛔ The voice's
    /// fault is a separate flag that nothing clears: a pipe the audio half found
    /// closed is a dead child, and no ping brings that back.
    faulted: AtomicBool,
    /// ⛔ **The voice's fault** — the pipe closed under the audio thread. Never
    /// cleared: a fresh sandbox is a fresh state.
    voice_faulted: AtomicBool,
    /// ⛔ **The callback the live voice runs behind**, as the voice measured it
    /// ([`Period`]) — `0` until it has run three blocks of one size, or
    /// eight of a stream that jitters.
    ///
    /// ⛔⛔ **Measured, not the activation's** — TASK-368B. It was
    /// `Activation::max_block_frames`, republished on every activation: 8,192
    /// frames a callback MAY carry, declared as the one callback it is late by.
    ///
    /// ⚠ **Shared**, because the voice writes it on the audio thread and the
    /// application's poll reads it ([`Self::total_latency`]) to rebuild the plan
    /// when it settles — IT4's own door. ⚠ **Never written into a project**:
    /// the file carries the plugin's delay, [`Self::latency`].
    block: AtomicU32,
    /// ⛔⛔ **How wide a side chain the plugin takes**, `0` for none —
    /// TASK-361H, from its layout when it loads
    /// ([`BusLayout::key_input_channels`]). ⚠ Shared so the application can
    /// ask while it builds a plan, without the control half's lock.
    key_channels: AtomicU32,
    /// ⛔⛔ **Whether the plugin has a note output** — B-1 of the M2 closeout
    /// review, from its layout when it loads ([`BusLayout::note_outputs`]).
    /// See [`Self::emits_notes`].
    emits_notes: AtomicBool,
    /// ⛔⛔ **Whether the plugin has a note input** — a VST 3 event input bus, a CLAP note
    /// port — from its layout when it loads ([`BusLayout::note_inputs`]). See
    /// [`Self::takes_notes`].
    takes_notes: AtomicBool,
}

impl Default for SandboxState {
    fn default() -> Self {
        Self {
            active: AtomicBool::new(false),
            latency: AtomicU32::new(0),
            faulted: AtomicBool::new(false),
            voice_faulted: AtomicBool::new(false),
            block: AtomicU32::new(0),
            key_channels: AtomicU32::new(0),
            emits_notes: AtomicBool::new(false),
            takes_notes: AtomicBool::new(false),
        }
    }
}

impl SandboxState {
    /// ⛔ **How many channels of side chain the plugin takes** — TASK-361H.
    /// `0` is a plugin with no side-chain input, which the graph feeds no key.
    #[must_use]
    pub fn key_channels(&self) -> u32 {
        self.key_channels.load(Ordering::Relaxed)
    }

    /// ⛔ **Whether what the plugin emits can reach another track** — B-1: a
    /// plugin with a note output (an arpeggiator, Freally MIDI Master), whose
    /// notes another track may play. ⚠ Asked while a plan is built: the track
    /// that plays them is as late as the plugin answers.
    #[must_use]
    pub fn emits_notes(&self) -> bool {
        self.emits_notes.load(Ordering::Relaxed)
    }

    /// ⛔ **Whether the plugin takes notes in** — an effect with a note input (a vocoder, a
    /// harmoniser played from the keys), which the graph hands its track's notes beside its
    /// block. ⚠ Asked while a plan is built, as [`Self::key_channels`] is. An instrument has one
    /// too, and is handed its notes whatever this says.
    #[must_use]
    pub fn takes_notes(&self) -> bool {
        self.takes_notes.load(Ordering::Relaxed)
    }

    /// Whether the plugin has been activated.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    /// ⛔ **What the signal through the LIVE voice really experiences**: the
    /// plugin's own delay PLUS the one callback the voice runs behind.
    ///
    /// ⚠ Compensating only the first number is a null test that does not
    /// cancel — see the module header. ⛔ An export's instance runs in step and
    /// is compensated by [`Self::latency`] alone; a project records only that.
    #[must_use]
    pub fn total_latency(&self) -> u32 {
        self.latency()
            .saturating_add(self.block.load(Ordering::Relaxed))
    }

    /// ⛔ **The callback the live voice runs behind**, as it measured it
    /// ([`Period`]) — `0` until it has. ⚠ What the notes the plugin emits are
    /// late by, live: the review of B-1 — never its own delay, which is its
    /// sound's.
    #[must_use]
    pub fn runs_behind(&self) -> u32 {
        self.block.load(Ordering::Relaxed)
    }

    /// The latency the plugin last reported, in samples.
    #[must_use]
    pub fn latency(&self) -> u32 {
        self.latency.load(Ordering::Relaxed)
    }

    /// ⚠ **Whether either half has faulted** — the voice on the audio thread,
    /// or the control half on a watchdog timeout or a closed pipe (IT2: the
    /// second used to be missing). The *message* stays with the half that
    /// produced it — carrying a `String` across would mean allocating on the
    /// audio thread to report that something went wrong on it.
    #[must_use]
    pub fn is_faulted(&self) -> bool {
        self.faulted.load(Ordering::Relaxed) || self.voice_faulted.load(Ordering::Relaxed)
    }

    /// ⛔ **Whether the AUDIO half found the child gone** — the one fault no
    /// recovery can clear. See [`Sandbox::recover`].
    #[must_use]
    pub fn voice_is_faulted(&self) -> bool {
        self.voice_faulted.load(Ordering::Relaxed)
    }
}

/// ⛔⛔ **THE AUDIO HALF OF A SANDBOX — the part the audio thread owns.**
///
/// ▶ **Why this exists.** `Sandbox::process` needs `&mut self`, and so does
/// `open_editor` and `set_param`. One struct therefore cannot be both in the
/// audio plan and in the application's map at the same time — which is why, for
/// all of Phase 6 and 7, **a hosted plugin was loaded, activated, latency-
/// compensated, and never asked to process a single block.**
///
/// ⚠ **Taking the voice is what puts a plugin in the signal path.** The control
/// half keeps the child, the control channel and every parameter; this half
/// keeps the pipe's audio end and nothing that needs a lock.
///
/// ⛔ **It is `Send` and deliberately not `Sync`.** It moves to the audio
/// thread once and is owned there; two threads processing one plugin is two
/// blocks racing for the same pipe.
pub struct SandboxVoice {
    /// ⚠ A clone. `SyncSender` is `Clone`, so both halves can send without
    /// sharing anything mutable.
    writer: Option<SyncSender<Outbound>>,
    returned: Receiver<Vec<u8>>,
    audio: Receiver<AudioMessage>,
    /// ⛔ **Every answer, handed back to the reader thread once it is played.**
    ///
    /// ⚠ The same pool `returned` is for the payload buffers, running the other
    /// way: the reader decodes into a message it took from here instead of
    /// cloning one per block, so an answer is never allocated on the reader
    /// thread and never freed on this one.
    spent: SyncSender<AudioMessage>,
    /// ⛔ **The block being sent, reused.**
    ///
    /// ⚠ It was a fresh `AudioMessage` per block, which allocated its `events`
    /// and its `samples` ninety-four times a second on the thread that renders
    /// — while this module's own header claimed `process` "neither blocks nor
    /// allocates in the steady state". Reusing it is what makes that sentence
    /// true.
    request: AudioMessage,
    outstanding: bool,
    dropped_blocks: u64,
    late_blocks: u64,
    /// ⛔ **The callback this voice runs behind, as it measures it** —
    /// TASK-368B. See [`Period`]; published as [`SandboxState::block`].
    period: Period,
    /// ⛔ **Frames from the start of the block whose answer is still owed to
    /// the start of the next call** — TASK-361. The block's own length when it
    /// is sent, and every call that passes without its answer adds its own.
    owed_frames: u32,
    /// ⛔⛔ **How late the answer played this call is**, in frames — what its
    /// notes are owed: see [`Self::notes_late_by`].
    answered_late: u32,
    /// ⚠ Kept locally as well as flagged in [`SandboxState`], so the message
    /// survives for whoever asks this half.
    fault: Option<DeviceError>,
    state: Arc<SandboxState>,
}

/// ⛔⛔ **A VOICE THE RENDER PLAN CAN HOLD WITHOUT OWNING.**
///
/// ▶ **This cell exists because a plan is rebuilt on every fader move.** The
/// obvious design — move the [`SandboxVoice`] into the plan — works exactly
/// once: the next `Mixer::to_graph_hosting` finds the voice already taken by the
/// plan that is currently rendering, renders the plugin as a missing-plugin
/// placeholder, and the producer's reverb disappears the first time they touch a
/// fader. ⚠ Handing it back when the old plan is dropped does not fix it either:
/// the old plan is retired **after** the new one is built, so the gap is
/// structural rather than a matter of ordering.
///
/// ⛔ **So every plan holds an `Arc` of this and none of them owns the voice.**
/// Rebuilding a plan clones a pointer.
///
/// ⚠ **`try_lock`, never `lock`, on the audio thread** — see [`Self::with`].
/// This is the codebase's usual shape for shared engine state (`PlayerBank`,
/// `NoteBank`) with the one difference that a plugin needs `&mut`, which a
/// lock-free ring does not give.
#[derive(Default)]
pub struct VoiceCell {
    /// ⚠ `None` before the plugin is loaded and after it is released.
    voice: Mutex<Option<SandboxVoice>>,
    /// ⛔ Gemini's review, B-8: **the voice's shared state, in a lock the audio thread never
    /// takes**, set and cleared with the voice. What the plan rebuild reads (the latency) is atomics
    /// in here; reading them through `voice` held the lock the audio thread `try_lock`s for every
    /// block, and a block that came round meanwhile was silence.
    shared: Mutex<Option<Arc<SandboxState>>>,
}

/// ⚠ Hand-written because a `SandboxVoice` holds channel endpoints that have no
/// useful `Debug`, and a cell printed into a crash report wants to say whether
/// there is a plugin in it — which is the only thing a reader can act on.
impl std::fmt::Debug for VoiceCell {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VoiceCell")
            .field("loaded", &self.is_loaded())
            .finish()
    }
}

impl VoiceCell {
    /// An empty cell. ⛔ Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        Self {
            voice: Mutex::new(None),
            shared: Mutex::new(None),
        }
    }

    /// The shared-state lock, whatever a panic elsewhere left it.
    fn shared(&self) -> MutexGuard<'_, Option<Arc<SandboxState>>> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ⛔ **Put a voice in.** Off the audio thread. Answers whatever was there.
    pub fn install(&self, voice: SandboxVoice) -> Option<SandboxVoice> {
        *self.shared() = Some(Arc::clone(voice.state()));
        match self.voice.lock() {
            Ok(mut held) => held.replace(voice),
            // ⚠ A poisoned cell means a render panicked while holding it. The
            // voice is not recoverable, and refusing the new one would leave the
            // plugin permanently silent with no way back.
            Err(poisoned) => poisoned.into_inner().replace(voice),
        }
    }

    /// ⛔ **Take the voice out**, for a plugin being unloaded. Off the audio
    /// thread.
    pub fn remove(&self) -> Option<SandboxVoice> {
        *self.shared() = None;
        match self.voice.lock() {
            Ok(mut held) => held.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        }
    }

    /// ⛔⛔ **WHAT THIS PLUGIN'S LATENCY IS — FROM OFF THE AUDIO THREAD.**
    ///
    /// ▶ **A blocking `lock`, deliberately, and that is the whole point.**
    /// [`Self::with`] is the audio thread's primitive: it `try_lock`s and
    /// answers `None` on contention, because a callback must never wait. ⚠ A
    /// *UI* thread that used it to read a number would silently answer "no
    /// plugin" the one time the cell happened to be busy — and the caller,
    /// `HostedVoices::take`, turns `None` into a **missing-plugin
    /// placeholder**. On a path that rebuilds the plan fifty times a second
    /// while the transport rolls, that is a plugin flickering out of the mix
    /// with no fault reported anywhere.
    ///
    /// ⛔ **Blocking here is correct**: this thread may wait, and dropping the
    /// answer is what it must not do. Found by `/simplify`.
    #[must_use]
    pub fn latency_samples(&self) -> Option<u32> {
        // ⛔ B-8: through the shared state, never the voice's own lock (see `shared`).
        self.shared().as_deref().map(SandboxState::total_latency)
    }

    /// Whether there is a voice in it.
    ///
    /// ⛔ **Blocking, because the only caller is a `Debug` in a crash report.**
    /// ▶ This used to `try_lock` and answer **`true`** on contention — *"somebody
    /// holds it, which means it is loaded"* — which is false for exactly the
    /// `install`/`remove` window that comment names. A crash captured while a
    /// plugin was being unloaded printed `VoiceCell { loaded: true }` for a cell
    /// that was empty, misdirecting the one diagnostic the hand-written `Debug`
    /// exists to provide. ⚠ Found by `/code-review`.
    ///
    /// ⚠ **Not for the audio thread.** [`Self::with`] is that, and it is the one
    /// that must never wait.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        match self.voice.lock() {
            Ok(held) => held.is_some(),
            Err(poisoned) => poisoned.into_inner().is_some(),
        }
    }

    /// ⛔⛔ **RENDER THROUGH THE VOICE — THE AUDIO THREAD.**
    ///
    /// ⛔ **`try_lock`, and that is the whole real-time argument.** A `lock`
    /// here would let a UI thread loading a plugin stall the audio callback,
    /// which is a priority inversion and an audible dropout. `try_lock` cannot
    /// block; ⚠ **`None` means "somebody is loading or unloading right now"**
    /// and the caller answers with silence for that one block.
    ///
    /// ▶ **Contention is close to impossible in the steady state**: only the
    /// audio thread renders, and the other side takes the lock only when a
    /// plugin is being installed or removed. Two plans can hold this cell at
    /// once — the retiring one and the live one — but only one of them is ever
    /// rendering.
    pub fn with<R>(&self, body: impl FnOnce(&mut SandboxVoice) -> R) -> Option<R> {
        let mut held = self.voice.try_lock().ok()?;
        held.as_mut().map(body)
    }
}

impl SandboxVoice {
    /// ⛔⛔ **ONE BLOCK THROUGH THE PLUGIN — THE AUDIO THREAD.**
    ///
    /// ⚠ **This runs one block behind, by design.** The answer collected here
    /// is the request sent last callback; `latency_samples` declares that block
    /// so PDC compensates for it. ▶ See the module header.
    ///
    /// ⛔ **Neither blocks, allocates nor frees in the steady state.** The
    /// request message and the payload buffer are both reused — the buffer
    /// comes back from the writer thread through `returned` — the answer goes
    /// back to the reader thread through `spent`, and a full pipe is a counted
    /// dropped block rather than a wait.
    pub fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
        // ⚠ Nothing played this call carries notes from an earlier one until
        // an answer below says otherwise.
        self.answered_late = 0;
        if self.fault.is_some() || !self.state.is_active() {
            block.silence_outputs();
            return;
        }
        let frames = u32::try_from(block.frames).unwrap_or(u32::MAX);

        // 1. The previous block's answer, if it has arrived.
        if self.outstanding {
            match self.audio.try_recv() {
                Ok(response) => {
                    // ⛔ TASK-361: the notes in it were written against the
                    // block it answers, this many frames ago.
                    self.answered_late = self.owed_frames;
                    self.play(response, block);
                    self.outstanding = false;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    // ⛔ **The plugin is late: silence for this block, counted,
                    // and NOTHING NEW IS SENT.**
                    //
                    // ⛔ Falling through to send another request was the bug.
                    // The pipeline then sat two deep for ever: every later
                    // block returned the answer from two callbacks ago, while
                    // `latency_samples` still reported one block — so one slow
                    // block during a preset change added a block of
                    // **undeclared, uncompensated** delay for the rest of the
                    // session, and nothing said so.
                    self.late_blocks = self.late_blocks.saturating_add(1);
                    // ⚠ And the answer still owed is this call's length older.
                    self.owed_frames = self.owed_frames.saturating_add(frames);
                    block.silence_outputs();
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.faulted(DeviceError::Crashed(
                        "the sandbox closed the connection".to_owned(),
                    ));
                    block.silence_outputs();
                    return;
                }
            }
        } else {
            // The very first block, and the one after every activation: this is
            // the block of latency, and it is silence rather than noise.
            block.silence_outputs();
        }

        // 2. This block's request.
        let payload = self.encode_request(block);

        let Some(writer) = self.writer.as_ref() else {
            return;
        };
        match writer.try_send(Outbound {
            kind: FrameKind::ProcessRequest,
            payload,
        }) {
            Ok(()) => {
                self.outstanding = true;
                self.owed_frames = frames;
                // ⛔ **The block whose answer the NEXT callback plays** — what
                // this voice runs behind, measured rather than assumed; see
                // `Period`. ⚠ A relaxed store of a machine word, and only when
                // the period settles: nothing here allocates or waits.
                if let Some(period) = self.period.observe(frames) {
                    self.state.block.store(period, Ordering::Relaxed);
                }
            }
            Err(TrySendError::Full(_)) => {
                self.dropped_blocks = self.dropped_blocks.saturating_add(1);
            }
            Err(TrySendError::Disconnected(_)) => {
                self.faulted(DeviceError::Crashed("the sandbox went away".to_owned()));
            }
        }
    }

    /// ⚠ **An answer, played into `block`** — the live path's and an export's.
    /// Its delay published for the control half, which is what reports latency
    /// to the project and to PDC; its samples and events written.
    ///
    /// ⛔ **Handed back, never dropped here** — dropping it would free its two
    /// buffers on the audio thread. ⚠ The pool is sized so this cannot find it
    /// full (see `connect`); only a reader thread that has already gone, which
    /// is a dead sandbox, makes it fail.
    fn play(&self, response: AudioMessage, block: &mut ProcessBlock<'_, '_>) {
        self.state
            .latency
            .store(response.latency_samples, Ordering::Relaxed);
        write_response(&response, block);
        let _ = self.spent.try_send(response);
    }

    /// ⛔ **One block's request, encoded.** ⛔ Into the message this device
    /// already owns and into a payload buffer the writer thread handed back, so
    /// a steady state costs no allocation at all.
    ///
    /// ⛔⛔ **AND A KEY ROUTED LATER IS PART OF THAT STEADY STATE** — B-7 of
    /// the M2 closeout review. ▶ A side chain doubles a request's channels, and
    /// the request and every pooled payload had been sized by the unkeyed
    /// blocks before it — so the first keyed blocks grew them INSIDE the
    /// callback, a `realloc` each, the moment a producer pointed a ducker at
    /// the kick. ⚠ So whenever a buffer here is sized at all (the first blocks
    /// a voice sends, as always), it is sized for the side chain the plugin
    /// takes as well: a key the graph routes is planar like the signal it keys
    /// (`wavelyne_audio::rack::ForeignDevice::process_foreign_keyed`), as
    /// many lanes as the signal has. ⛔ `reserve` on a buffer already that big
    /// is a comparison, never an allocation.
    fn encode_request(&mut self, block: &ProcessBlock<'_, '_>) -> Vec<u8> {
        let mut payload = self.returned.try_recv().unwrap_or_default();
        let takes_key = self.state.key_channels() > 0;
        let message = &mut self.request;
        message.frames = u32::try_from(block.frames).unwrap_or(0);
        // ⛔ TASK-361H: the signal's lanes, then the side chain's — and the
        // header says where one ends, so the sandbox can never read a key
        // lane as signal. ⚠ Both bounded together by the wire's ceiling, the
        // key giving way first.
        let main = block.inputs.len().min(MAX_WIRE_CHANNELS as usize);
        let key = block.key.len().min(MAX_WIRE_CHANNELS as usize - main);
        // ⛔ B-7: the key lanes this request may carry, keyed yet or not.
        let room = if takes_key {
            key.max(main.min(MAX_WIRE_CHANNELS as usize - main))
        } else {
            key
        };
        message.channels = u32::try_from(main + key).unwrap_or(0);
        message.key_channels = u32::try_from(key).unwrap_or(0);
        message.transport = block.transport;
        message.latency_samples = 0;
        message.events.clear();
        message.events.extend_from_slice(block.events_in);
        message.samples.clear();
        let frames = message.frames as usize;
        message.samples.reserve((main + room) * frames);
        for channel in block.inputs[..main].iter().chain(&block.key[..key]) {
            let end = frames.min(channel.len());
            message.samples.extend_from_slice(&channel[..end]);
            message
                .samples
                .resize(message.samples.len() + (frames - end), 0.0);
        }
        // ⚠ The payload too: what this request encodes to, and the key lanes
        // it does not carry yet.
        payload.clear();
        payload.reserve(message.encoded_len() + (room - key) * frames * std::mem::size_of::<f32>());
        message.encode_into(&mut payload);
        payload
    }

    /// ⛔⛔ **ONE BLOCK THROUGH THE PLUGIN, AND THIS BLOCK'S OWN ANSWER — AN
    /// OFFLINE RENDER, NEVER THE AUDIO THREAD** (TASK-368).
    ///
    /// ▶ [`Self::process`] is the audio thread's: it never waits, so it runs one
    /// block behind and a late answer is a block of silence. ⚠ An export
    /// renders as fast as the machine allows, so the child is ALWAYS late —
    /// every other block would be silence — and its blocks are not all one
    /// size (a span ends at a tempo mark, the last block is short), so "one
    /// block behind" would not even be one fixed delay. ⛔ This sends the
    /// block and WAITS for its answer, at most `wait`: the plugin is in step
    /// with the render, and its delay is its own and nothing else — see
    /// [`SandboxState::latency`].
    ///
    /// # Errors
    /// A fault already latched, [`DeviceError::NotActivated`], a pipe that
    /// closed, or [`DeviceError::TimedOut`] — each latched like any fault of
    /// this half, so the blocks after a hang answer at once instead of waiting
    /// it out again. The outputs are silence on every one of them.
    pub fn process_offline(
        &mut self,
        block: &mut ProcessBlock<'_, '_>,
        wait: Duration,
    ) -> Result<(), DeviceError> {
        // ⚠ In step: what it answers belongs to this very block.
        self.answered_late = 0;
        if let Some(fault) = self.fault.clone() {
            block.silence_outputs();
            return Err(fault);
        }
        if !self.state.is_active() {
            block.silence_outputs();
            return Err(DeviceError::NotActivated);
        }
        // ⚠ Whatever a real-time block left in flight answers no block of THIS
        // render.
        if self.outstanding {
            self.rearm();
        }
        let payload = self.encode_request(block);
        let sent = self.writer.as_ref().is_some_and(|writer| {
            writer
                .send(Outbound {
                    kind: FrameKind::ProcessRequest,
                    payload,
                })
                .is_ok()
        });
        if !sent {
            return Err(self.offline_fault(
                block,
                DeviceError::Crashed("the sandbox went away".to_owned()),
            ));
        }
        match self.audio.recv_timeout(wait) {
            Ok(response) => {
                self.play(response, block);
                Ok(())
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                Err(self.offline_fault(block, DeviceError::timed_out(wait)))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(self.offline_fault(
                block,
                DeviceError::Crashed("the sandbox closed the connection".to_owned()),
            )),
        }
    }

    /// ⚠ An offline block that could not be rendered: latched, and silence.
    fn offline_fault(
        &mut self,
        block: &mut ProcessBlock<'_, '_>,
        error: DeviceError,
    ) -> DeviceError {
        self.faulted(error.clone());
        block.silence_outputs();
        error
    }

    /// ⛔ **Whatever went wrong on this half.**
    #[must_use]
    pub fn fault(&self) -> Option<DeviceError> {
        self.fault.clone()
    }

    /// ⛔ **How many blocks were dropped because the pipe was full.**
    #[must_use]
    pub fn dropped_blocks(&self) -> u64 {
        self.dropped_blocks
    }

    /// ⛔ **How many blocks the child had not answered in time.**
    #[must_use]
    pub fn late_blocks(&self) -> u64 {
        self.late_blocks
    }

    /// ⛔ **What the signal really experiences through this voice**, in frames
    /// — the plugin's own delay ([`Sandbox::latency_samples`], what a project
    /// records) PLUS the callback this voice runs behind, from the same
    /// atomics. ⛔ The one place that block is counted (TASK-368B).
    ///
    /// ⚠ **Asked while a plan is being BUILT**, not per block: the graph uses it
    /// to size a `Delay` node, and a plugin that changes its latency gets a
    /// fresh plan on the next republish.
    #[must_use]
    pub fn latency_samples(&self) -> u32 {
        self.state.total_latency()
    }

    /// What both halves see.
    #[must_use]
    pub fn state(&self) -> &Arc<SandboxState> {
        &self.state
    }

    /// ⛔⛔ **HOW LATE THE NOTES THIS CALL PLAYED ARE**, in frames — TASK-361.
    ///
    /// ▶ [`Self::process`] plays the answer to a block sent earlier, so a note
    /// the plugin wrote at frame 40 of THAT block arrives saying frame 40 of
    /// this one. Played, it is part of the block of latency the voice declares;
    /// **recorded**, it lands a whole block late in the clip. This is that
    /// distance: from the start of the block the answer belongs to, to the
    /// start of this call — one call's length in the steady state, more after
    /// a late answer. ⚠ Zero on a call that played no answer, and for an
    /// offline block, which is answered in step.
    #[must_use]
    pub const fn notes_late_by(&self) -> u32 {
        self.answered_late
    }

    /// ⛔ **Drop anything in flight and expect a fresh first block.**
    ///
    /// ⚠ Called on both sides of an activation change: what is in the channel
    /// answers a request made under the previous one, and playing it would be a
    /// block of the old configuration's audio.
    fn rearm(&mut self) {
        while self.audio.try_recv().is_ok() {}
        self.outstanding = false;
    }

    /// ⚠ Records a fault here **and** flags it for the control half, which
    /// cannot see this one's message.
    fn faulted(&mut self, error: DeviceError) {
        self.state.voice_faulted.store(true, Ordering::Relaxed);
        self.fault = Some(error);
    }
}

/// ⛔⛔ **THE CALLBACK A LIVE VOICE RUNS BEHIND, AS THE VOICE SEES IT** —
/// TASK-368B.
///
/// ▶ The block added to a live plugin's delay was the ACTIVATION's —
/// `MAX_BLOCK_FRAMES`, 8,192 frames, the most a callback may ever carry —
/// while the answer [`SandboxVoice::process`] plays is the one to the request
/// sent ONE CALLBACK earlier: 480 frames at an ordinary 10 ms period. Every
/// track levelled against the plugin was held back by the difference.
///
/// ⚠ **Measured, because nobody else knows it.** The stream's period is the
/// driver's, a `cpal` callback is not promised a size, and a span split at a
/// loop wrap is a short call inside one callback. So the voice counts the
/// blocks it sends: one size [`Self::STEADY`] times running is the period.
/// ⚠ **Allocation-free and lock-free** — four integers, on the audio thread.
///
/// ⛔⛔ **AND A STREAM THAT NEVER HOLDS STILL SETTLES TOO** — B-5 of the M2
/// closeout review. ▶ A driver handing 10 ms at 44.1 kHz as 440, 441, 440,
/// 441… never made three of one size, so the period was never published and
/// the plugin's track played a callback late all session. ⚠ After
/// [`Self::UNSETTLED`] blocks with no steady run, the largest size among them
/// that came [`Self::STEADY`] times or more is the period — what the voice can
/// be late by, and never a wrap's piece, which is always shorter than the
/// callback it was cut from.
///
/// ⛔⛔ **AND ONCE PUBLISHED, JITTER NEVER MOVES IT** — the review of B-5.
/// ▶ The jitter rule republished a stream that was already steady — 1024, then
/// 1023 and 1025 around it, published 1025 and 1024 again — and one 8,192-frame
/// catch-up inside jitter published 8,192. Every change rebuilds the plan and
/// empties every compensation line (`line_key` hashes the frames): a gap the
/// producer hears. ⚠ So a size within [`Self::near`] of the published period
/// never republishes a different one, a lone size never counts at all, and the
/// period moves only to a size sustained — three in a row, or three times in
/// [`Self::UNSETTLED`] blocks — and well away from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Period {
    /// The size of the last block sent.
    frames: u32,
    /// How many blocks of that size in a row.
    runs: u32,
    /// ⛔ B-5: the blocks since a run of one size was last steady.
    recent: [u32; PERIOD_WINDOW],
    /// ⛔ B-5: how many of [`Self::recent`] are filled.
    unsettled: u32,
    /// ⛔ The period last published — `0` for none yet.
    published: u32,
}

impl Period {
    /// ⛔ **Three, because a loop wrap cannot make three.** A wrap splits one
    /// callback into two pieces, and two pieces and the whole callback after
    /// them are never three of one size — so a wrap never moves the figure, and
    /// never rebuilds the plan or empties a compensation line twice a repeat.
    const STEADY: u32 = 3;

    /// ⛔ **Eight blocks with no steady run is a stream that jitters** — B-5.
    /// ⚠ Counted only while no run is steady, so one long callback in a steady
    /// stream is forgotten the moment three of the period follow it.
    #[allow(clippy::cast_possible_truncation)]
    const UNSETTLED: u32 = PERIOD_WINDOW as u32;

    /// ⚠ **Whether `size` is jitter around `period`**: within a thirty-second
    /// of it, or two frames for a tiny one — a frame either side of 1024, of
    /// 441, of 480, never a driver that moved to a new period.
    const fn near(size: u32, period: u32) -> bool {
        let slack = if period / 32 > 2 { period / 32 } else { 2 };
        size.abs_diff(period) <= slack
    }

    /// One block of `frames` sent. Answers the period when this block makes
    /// it — a steady run, or for a stream that jitters the one that ends
    /// [`Self::UNSETTLED`] blocks with none — and `None` on every other, and on
    /// one whose figure is jitter around the period already published.
    fn observe(&mut self, frames: u32) -> Option<u32> {
        if frames == self.frames {
            self.runs = self.runs.saturating_add(1);
        } else {
            self.frames = frames;
            self.runs = 1;
        }
        if self.runs >= Self::STEADY {
            self.unsettled = 0;
            if self.runs != Self::STEADY {
                return None;
            }
            return self.settle(frames);
        }
        self.recent[self.unsettled as usize] = frames;
        self.unsettled += 1;
        if self.unsettled < Self::UNSETTLED {
            return None;
        }
        self.unsettled = 0;
        // ⚠ The largest size the window held three times or more — a lone
        // catch-up callback, however long, is not one.
        let recent = self.recent;
        let sustained = recent
            .iter()
            .copied()
            .filter(|&size| {
                recent.iter().filter(|&&other| other == size).count() >= Self::STEADY as usize
            })
            .max()?;
        self.settle(sustained)
    }

    /// ⛔ **`candidate`, unless it is jitter around the period published** — a
    /// size equal to it is answered again (a relaxed store of the same word
    /// rebuilds nothing), a near one is not.
    fn settle(&mut self, candidate: u32) -> Option<u32> {
        if self.published != 0
            && candidate != self.published
            && Self::near(candidate, self.published)
        {
            return None;
        }
        self.published = candidate;
        Some(candidate)
    }
}

/// ⚠ **How many blocks [`Period`] weighs a stream that jitters over.**
const PERIOD_WINDOW: usize = 8;

/// One frame on its way to the child, with the buffer that carries it.
struct Outbound {
    kind: FrameKind,
    payload: Vec<u8>,
}

impl Sandbox {
    /// ⛔ **Start a sandbox and load a plugin into it.**
    ///
    /// # Errors
    /// [`DeviceError::NotFound`] when `wavelyne-hostproc` itself is missing —
    /// which is a broken installation, not a broken plugin, and says so —
    /// and whatever the child reports for the plugin.
    pub fn spawn(
        format: crate::device::PluginFormat,
        path: &Path,
        uid: &str,
        watchdog: Duration,
    ) -> Result<Self, DeviceError> {
        let binary = hostproc_binary()?;
        // ⚠ A working directory of its own. A plugin that writes a log or a
        // temporary file beside "the current directory" writes it here rather
        // than into the user's project folder.
        let working = std::env::temp_dir();
        let mut command = sandbox_command(&binary);
        // ⛔⛔ **NO CONSOLE WINDOW.** `wavelyne-hostproc` is a console-subsystem
        // binary that talks over pipes, so Windows gives it a console of its own
        // — and a producer opening one plugin got a black terminal window on
        // their desktop titled with the path to a file they have never heard of.
        //
        // ▶ Owner, 2026-09-04: *"i don't want it to open a terminal window"*.
        //
        // ⚠ **`stderr` still reaches us**, because it is an inherited handle and
        // this flag only suppresses the console ALLOCATION — a plugin's own noise
        // is still a thing a developer can see.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(crate::CREATE_NO_WINDOW);
        }
        let mut child = command
            .current_dir(working)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // ⚠ Inherited, not piped. A plugin's own noise on stderr is a thing
            // a developer wants to see, and a piped stderr nobody drains is a
            // deadlock the first time a plugin is chatty.
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| DeviceError::NotFound(format!("{}: {error}", binary.display())))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| DeviceError::Crashed("the sandbox has no standard input".to_owned()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DeviceError::Crashed("the sandbox has no standard output".to_owned()))?;

        Self::connect_loaded(stdout, stdin, Some(child), watchdog, format, path, uid)
    }

    /// ⛔ **Attach to an open pair of streams and load a plugin over them** —
    /// what [`Self::spawn`] is once it has a child.
    ///
    /// ⚠ Public for the same reason [`Self::connect`] is: a stand-in child
    /// over a real pipe can then answer the load itself — a plugin with a side
    /// chain (TASK-361H), say — and the sandbox under test holds exactly what a
    /// spawned one would.
    ///
    /// # Errors
    /// Whatever the child answers the load with.
    pub fn connect_loaded(
        from_child: impl Read + Send + 'static,
        to_child: impl Write + Send + 'static,
        child: Option<Child>,
        watchdog: Duration,
        format: crate::device::PluginFormat,
        path: &Path,
        uid: &str,
    ) -> Result<Self, DeviceError> {
        let mut sandbox = Self::connect(from_child, to_child, child, watchdog);
        sandbox.load(format, path, uid)?;
        Ok(sandbox)
    }

    /// Attach to an already-open pair of streams.
    ///
    /// ⛔ **The seam the tests drive.** A `Sandbox` over `std::io::pipe` is the
    /// same object with the same threads and the same channels as one over a
    /// real child, which is what makes the supervisor testable without a plugin
    /// on the machine — and what stops the tested thing from being a different
    /// thing from the shipped one.
    pub fn connect(
        from_child: impl Read + Send + 'static,
        to_child: impl Write + Send + 'static,
        child: Option<Child>,
        watchdog: Duration,
    ) -> Self {
        let (control_tx, control) = mpsc::channel();
        let (audio_tx, audio) = mpsc::sync_channel(IN_FLIGHT_BLOCKS);
        let (write_tx, write_rx) = mpsc::sync_channel::<Outbound>(IN_FLIGHT_BLOCKS);
        let (return_tx, returned) = mpsc::sync_channel::<Vec<u8>>(IN_FLIGHT_BLOCKS + 2);
        // ⛔ **The answers' pool.** ⚠ Sized to every message that can exist at
        // once — `IN_FLIGHT_BLOCKS` queued, one the reader is decoding into, one
        // the voice is playing — so the voice's hand-back never finds it full.
        // The reader makes a new message only when it holds none and the pool is
        // empty, which is the one moment that ceiling can be reached.
        let (spent_tx, spent) = mpsc::sync_channel::<AudioMessage>(IN_FLIGHT_BLOCKS + 2);

        let reader = thread::Builder::new()
            .name("wavelyne-sandbox-read".to_owned())
            .spawn(move || read_loop(from_child, &control_tx, &audio_tx, &spent))
            .ok();

        let writer = thread::Builder::new()
            .name("wavelyne-sandbox-write".to_owned())
            .spawn(move || write_loop(to_child, &write_rx, &return_tx))
            .ok();

        let state = Arc::new(SandboxState::default());
        Self {
            child,
            // ⚠ **Both halves get a sender**, which costs nothing: a
            // `SyncSender` is `Clone` and the channel is the shared thing.
            writer: Some(write_tx.clone()),
            control,
            threads: [reader, writer].into_iter().flatten().collect(),
            descriptor: placeholder_descriptor(),
            params: Vec::new(),
            layout: BusLayout::default(),
            block_frames: 0,
            sample_rate: None,
            values: HashMap::new(),
            voice: Some(SandboxVoice {
                writer: Some(write_tx),
                returned,
                audio,
                spent: spent_tx,
                request: AudioMessage::default(),
                outstanding: false,
                dropped_blocks: 0,
                late_blocks: 0,
                period: Period::default(),
                owed_frames: 0,
                answered_late: 0,
                fault: None,
                state: Arc::clone(&state),
            }),
            state,
            fault: None,
            watchdog,
            owed: 0,
            hopeless: false,
            #[cfg(test)]
            on_sent: None,
        }
    }

    /// ⛔⛔ **TAKE THE AUDIO HALF, SO A PLUGIN CAN ACTUALLY BE HEARD.**
    ///
    /// ▶ Until this existed there was no way to have a plugin in the audio plan
    /// *and* its editor open, because both need `&mut Sandbox` — which is why a
    /// hosted plugin was loaded, activated, latency-compensated and **never
    /// asked to process a block.**
    ///
    /// ⚠ **Once, and the second call answers `None`.** Two owners of the audio
    /// end would be two blocks racing for one pipe.
    ///
    /// ⛔ **The control half keeps working** — parameters, the editor, state,
    /// the watchdog — and `Device::process` on it becomes silence, because the
    /// plugin is being processed somewhere else rather than not at all.
    pub fn take_voice(&mut self) -> Option<SandboxVoice> {
        self.voice.take()
    }

    /// ⚠ Whether this sandbox still owns its own audio half.
    #[must_use]
    pub fn has_voice(&self) -> bool {
        self.voice.is_some()
    }

    /// ⛔ **What both halves see.** Handed out so a caller holding only the
    /// control half can still ask whether the plugin is active or faulted.
    #[must_use]
    pub fn state(&self) -> &Arc<SandboxState> {
        &self.state
    }

    /// ⛔ **The operating system's id for the process the plugin runs in** —
    /// TASK-638, so the performance meter can name its CPU and memory by the
    /// plugin it hosts. `None` once it has been shut down.
    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// Ask the child to open a plugin, and take everything it answers with.
    fn load(
        &mut self,
        format: crate::device::PluginFormat,
        path: &Path,
        uid: &str,
    ) -> Result<(), DeviceError> {
        let response = self.control(ControlRequest::Load {
            format,
            path: path.display().to_string(),
            uid: uid.to_owned(),
        })?;
        match response {
            ControlResponse::Loaded {
                descriptor,
                params,
                layout,
                latency_samples,
            } => {
                self.descriptor = *descriptor;
                self.params = params;
                self.layout = *layout;
                self.state.latency.store(latency_samples, Ordering::Relaxed);
                // ⛔ TASK-361H: how wide a side chain the plugin takes, for
                // the application's half to read without the control lock.
                self.state.key_channels.store(
                    u32::from(self.layout.key_input_channels()),
                    Ordering::Relaxed,
                );
                // ⛔ B-1: and whether it has a note output, likewise.
                self.state
                    .emits_notes
                    .store(self.layout.note_outputs > 0, Ordering::Relaxed);
                // ⛔ And whether it takes notes in: an effect's note input is fed its track's.
                self.state
                    .takes_notes
                    .store(self.layout.note_inputs > 0, Ordering::Relaxed);
                Ok(())
            }
            ControlResponse::Failed { message } => Err(DeviceError::NotLoadable {
                path: path.display().to_string(),
                reason: message,
            }),
            other => Err(DeviceError::Crashed(format!(
                "the sandbox answered a load with {other:?}"
            ))),
        }
    }

    /// Send one control request and wait for its answer, or the watchdog.
    ///
    /// ⚠ **By value**: a state is handed straight to its frame rather than
    /// copied — see [`proto::encode_request`].
    fn control(&mut self, request: ControlRequest) -> Result<ControlResponse, DeviceError> {
        if let Some(fault) = self.fault.clone() {
            // ⛔⛔ H1, review item 7: **a timeout is a question, not a verdict.**
            // A plugin that was slow once — an editor that took eleven seconds
            // to draw, a sampler loading its state — used to be dead for good:
            // Save skipped it and the next reconcile killed and reloaded it with
            // older state, while its voice was still sounding.
            if !self.recover() {
                return Err(fault);
            }
        }
        // ⛔ H1, review item 2: a state crosses as its own bytes, never as JSON.
        // ⚠ A refusal here is the REQUEST's, before anything is written, so it
        // is not the sandbox's fault and latches nothing.
        let (kind, payload) = proto::encode_request(request).map_err(|error| match error {
            ProtoError::FrameTooLarge { got, .. } => DeviceError::StateTooLarge { got },
            other => DeviceError::Crashed(other.to_string()),
        })?;
        // ⛔⛔ **WHAT IS ALREADY WAITING IS TAKEN BEFORE THE REQUEST GOES, NEVER
        // AFTER** — final review B, item 6. ▶ This drained AFTER `send`, and a
        // plugin that answered at once — the ordinary case — had its answer
        // taken as stale. The wait then ran out the watchdog and counted an
        // answer as owed that the child never owed; the recovery that followed
        // took its own `Pong` for that one and gave the plugin up as hung, and
        // the next reconcile killed a healthy plugin and reloaded it with older
        // state. ⚠ Nothing is owed by the time a call gets here — `recover`
        // answers `true` only with every owed answer taken — so the first answer
        // after this `send` is this request's.
        self.drain_stale();
        self.send(kind, payload)?;
        self.sent();

        match self.control.recv_timeout(self.watchdog) {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(error)) => Err(self.record(DeviceError::Crashed(error.to_string()))),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // ⚠ The child still owes this answer, and will send it.
                self.owed = self.owed.saturating_add(1);
                Err(self.record(DeviceError::timed_out(self.watchdog)))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(self.record(DeviceError::Crashed(
                "the sandbox closed the connection".to_owned(),
            ))),
        }
    }

    /// ⚠ The test seam — see [`Self::on_sent`]. Nothing in a shipped build.
    fn sent(&mut self) {
        #[cfg(test)]
        if let Some(hook) = self.on_sent.as_mut() {
            hook();
        }
    }

    /// ⛔ **Take every frame already waiting on the control channel.**
    ///
    /// ⛔ **Only ever BEFORE a request is sent** (final review B, item 6): after
    /// it, the answer to that request may already be here.
    ///
    /// ⛔ The sandbox answers a malformed *block* on the CONTROL channel — it has
    /// no other way to say so — and a control call is a strict send-then-receive
    /// pair. An unsolicited frame therefore offset every later exchange by one:
    /// the next `save_state` received the stale `Failed`, latched `Crashed`, and
    /// the plugin's state was dropped from the saved project. ⚠ Draining is right
    /// rather than lossy: what is here is by definition an answer to a request
    /// nobody is waiting for — a late one the child owed ([`Self::owed`]), or an
    /// unsolicited `Failed` about a block, which the counter reports.
    fn drain_stale(&mut self) {
        while let Ok(stale) = self.control.try_recv() {
            if self.owed > 0 {
                self.owed -= 1;
                continue;
            }
            if let Ok(ControlResponse::Failed { .. }) = stale {
                // ⚠ Not silent. It is a real failure about a real block, and the
                // counter is what a producer sees.
                if let Some(voice) = self.voice.as_mut() {
                    voice.late_blocks = voice.late_blocks.saturating_add(1);
                }
            }
        }
    }

    /// ⛔⛔ **A PLUGIN THAT TIMED OUT, ASKED AGAIN — AND FORGIVEN IF IT
    /// ANSWERS** — H1, review item 7.
    ///
    /// ▶ After IT2 every watchdog timeout latched the sandbox faulted and
    /// nothing cleared it: a slow editor open or state round trip left the
    /// voice SOUNDING while Save skipped the plugin (the file kept stale
    /// settings) and the next reconcile killed it and reloaded older state.
    ///
    /// ⛔ **Only a timeout is recoverable.** A closed pipe is a dead child, and a
    /// voice that found its pipe closed is the same verdict from the audio side.
    /// ⚠ **One attempt per timeout**: the late answers are taken, one `Ping`
    /// goes, and the child has one watchdog to answer everything it owes and
    /// then the ping. A child that still does not is hung, not slow, and every
    /// later call fails at once (the `hopeless` field) until a fresh sandbox
    /// replaces it.
    ///
    /// Answers whether the sandbox is healthy now.
    pub fn recover(&mut self) -> bool {
        if self.fault.is_none() && !self.state.is_faulted() {
            return true;
        }
        if self.hopeless
            || self.state.voice_is_faulted()
            || !matches!(self.fault, Some(DeviceError::TimedOut { .. }))
        {
            return false;
        }
        // ⛔ Before the ping goes, never after — final review B, item 6: a child
        // that pongs at once must have its `Pong` read by the loop below, not
        // drained here as one more late answer.
        self.drain_stale();
        let Ok(payload) = proto::encode_control(&ControlRequest::Ping) else {
            return false;
        };
        let sent = self.writer.as_ref().is_some_and(|writer| {
            writer
                .send(Outbound {
                    kind: FrameKind::ControlRequest,
                    payload,
                })
                .is_ok()
        });
        if !sent {
            self.hopeless = true;
            return false;
        }
        self.sent();
        let deadline = std::time::Instant::now() + self.watchdog;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match self.control.recv_timeout(left) {
                // ⚠ An answer the child owed from before — the one the watchdog
                // gave up on. Taken and dropped: nobody is waiting for it now.
                Ok(Ok(_)) if self.owed > 0 => self.owed -= 1,
                Ok(Ok(ControlResponse::Pong)) => {
                    self.fault = None;
                    self.state.faulted.store(false, Ordering::Relaxed);
                    return true;
                }
                // ⚠ An unsolicited answer about a block, between the late ones
                // and the pong. Counted, as `drain_stale` counts it.
                Ok(Ok(_)) => {
                    if let Some(voice) = self.voice.as_mut() {
                        voice.late_blocks = voice.late_blocks.saturating_add(1);
                    }
                }
                Ok(Err(_)) | Err(_) => {
                    // ⚠ The ping is owed now as well — see `owed`.
                    self.owed = self.owed.saturating_add(1);
                    self.hopeless = true;
                    return false;
                }
            }
        }
    }

    /// Put a frame on the writer thread's queue.
    ///
    /// ⚠ Blocking is acceptable here and only here: this is a control call on a
    /// gesture thread, and the queue is two deep.
    fn send(&mut self, kind: FrameKind, payload: Vec<u8>) -> Result<(), DeviceError> {
        let Some(writer) = self.writer.as_ref() else {
            return Err(self.record(DeviceError::Crashed("the sandbox is shut down".to_owned())));
        };
        writer
            .send(Outbound { kind, payload })
            .map_err(|_| self.record(DeviceError::Crashed("the sandbox went away".to_owned())))
    }

    /// ⛔ **Remember a fault, once.**
    ///
    /// ⚠ The first one wins and it never clears itself. FR-042's card greys out
    /// and stays greyed until *Reload*; a fault that cleared on the next block
    /// that happened to work would be a card that flickers. ⛔ The one way out
    /// short of a fresh sandbox is [`Self::recover`], for a TIMEOUT the child
    /// then answered (H1, review item 7) — a question it replied to, not a block
    /// that happened to work.
    fn record(&mut self, error: DeviceError) -> DeviceError {
        if self.fault.is_none() {
            self.fault = Some(error.clone());
        }
        // ⛔⛔ **IT2 — AND LATCHED WHERE BOTH HALVES LOOK.** Without this the
        // shared flag stayed false over a hung control half, `load_device`
        // reused the corpse, and the device could never be opened again short
        // of deleting it. ⚠ The voice latches its own flag from the audio
        // side, which nothing clears — a fresh sandbox is a fresh state.
        self.state.faulted.store(true, Ordering::Relaxed);
        error
    }

    /// How long the watchdog waits for a control call.
    #[must_use]
    pub fn watchdog(&self) -> Duration {
        self.watchdog
    }

    /// ⛔ **How many blocks were dropped because the queue to the child was
    /// full**, ever.
    ///
    /// ⚠ Visible rather than silent — Build Philosophy § 5, the same reason
    /// `wavelyne_audio`'s xrun counter is on the screen. A plugin that cannot keep
    /// up produces a number, not a mystery.
    ///
    /// ⚠ **Zero once the voice has been taken.** The counter belongs to
    /// whoever is processing; a control half that is not processing has not
    /// dropped anything. Ask the voice.
    #[must_use]
    pub fn dropped_blocks(&self) -> u64 {
        self.voice.as_ref().map_or(0, |voice| voice.dropped_blocks)
    }

    /// ⛔ **How many blocks the child had not answered in time**, ever.
    ///
    /// ⚠ Zero once the voice has been taken — see [`Self::dropped_blocks`].
    #[must_use]
    pub fn late_blocks(&self) -> u64 {
        self.voice.as_ref().map_or(0, |voice| voice.late_blocks)
    }

    /// ⛔ **Throw the plugin away and load it again** — FR-042's *Reload*.
    ///
    /// The device keeps its identity, its parameters and the state it is handed
    /// back; nothing about the card changes except that it stops being grey.
    ///
    /// # Errors
    /// Whatever a fresh [`Sandbox::spawn`] reports.
    pub fn reload(&mut self, state: Option<&[u8]>) -> Result<(), DeviceError> {
        let format = self.descriptor.format;
        let path = PathBuf::from(self.descriptor.path.clone());
        let uid = self.descriptor.identity.uid.clone();
        let activation = (self.state.is_active() && self.block_frames > 0).then(|| Activation {
            sample_rate: self.last_sample_rate(),
            max_block_frames: self.block_frames,
        });

        self.shutdown();
        let mut fresh = Self::spawn(format, &path, &uid, self.watchdog)?;
        if let Some(bytes) = state {
            fresh.load_state(bytes)?;
        }
        if let Some(activation) = activation {
            fresh.activate(activation)?;
        }
        // ⚠ Counters carry over. They are "since this device existed", not
        // "since the last reload" — a device that has been reloaded four times
        // is exactly the device whose history matters.
        // ⚠ Carried into the fresh sandbox's OWN voice. A reload spawns a new
        // child, so the counters move with the history rather than with the
        // pipe they were counted on.
        let (dropped, late) = self
            .voice
            .as_ref()
            .map_or((0, 0), |voice| (voice.dropped_blocks, voice.late_blocks));
        if let Some(voice) = fresh.voice.as_mut() {
            voice.dropped_blocks = dropped;
            voice.late_blocks = late;
        }
        *self = fresh;
        Ok(())
    }

    /// ⛔ **Show the plugin's own window** — TASK-071 — and answer with the size
    /// it asked to be.
    ///
    /// ⚠ In the plugin's own units. [`crate::editor::Placement::physical_size`]
    /// is the one place the scale is applied.
    ///
    /// # Errors
    /// Whatever the sandbox reports, including a plugin that has no editor.
    pub fn open_editor(&mut self, parent: u64) -> Result<(i32, i32), DeviceError> {
        match self.control(ControlRequest::OpenEditor { parent })? {
            ControlResponse::EditorOpened { width, height } => Ok((width, height)),
            ControlResponse::NoEditor { message } => Err(DeviceError::NoEditor(message)),
            ControlResponse::Failed { message } => Err(DeviceError::Crashed(message)),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    /// Hide the plugin's own window.
    ///
    /// # Errors
    /// Whatever the sandbox reports.
    pub fn close_editor(&mut self) -> Result<(), DeviceError> {
        self.control(ControlRequest::CloseEditor).map(|_| ())
    }

    /// ⛔ **Is it alive?** The watchdog's own question — `prd.md` § 12.
    ///
    /// ⚠ A hang and a crash are different problems and this is what tells them
    /// apart: a crashed sandbox fails immediately with a closed pipe, a hung one
    /// fails after [`Sandbox::watchdog`] with [`DeviceError::TimedOut`].
    ///
    /// # Errors
    /// [`DeviceError::TimedOut`] or [`DeviceError::Crashed`].
    pub fn ping(&mut self) -> Result<(), DeviceError> {
        match self.control(ControlRequest::Ping)? {
            ControlResponse::Pong => Ok(()),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    /// ⛔⛔ **TELL THE PLUGIN IT RENDERS OFFLINE** — TASK-368, before
    /// [`Device::activate`], which is where a plugin reads it.
    ///
    /// ⚠ A VST 3 is set up with `kOffline`, a CLAP is told through its
    /// `render` extension (TASK-368B): a plugin may render at its best quality,
    /// and must not drop work to keep up with a clock nobody is listening to.
    /// Answers `Ok(false)` for a plugin that declines — a CLAP with a hard
    /// real-time requirement may — which then renders in its real-time mode,
    /// exactly as it sounds live.
    ///
    /// # Errors
    /// Whatever the control channel reports — a closed pipe, the watchdog.
    pub fn set_offline(&mut self, offline: bool) -> Result<bool, DeviceError> {
        match self.control(ControlRequest::SetOffline { offline })? {
            ControlResponse::Ok => Ok(true),
            ControlResponse::Failed { .. } => Ok(false),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    /// ⛔ **One block through this sandbox's own voice, in step** — see
    /// [`SandboxVoice::process_offline`]. ⚠ Waits at most the watchdog.
    ///
    /// # Errors
    /// [`SandboxVoice::process_offline`]'s, and [`DeviceError::Crashed`] when
    /// the voice was handed to the audio thread — an export's sandbox keeps its
    /// own.
    pub fn process_offline(&mut self, block: &mut ProcessBlock<'_, '_>) -> Result<(), DeviceError> {
        let wait = self.watchdog;
        match self.voice.as_mut() {
            Some(voice) => voice.process_offline(block, wait),
            None => {
                block.silence_outputs();
                Err(DeviceError::Crashed(
                    "its voice belongs to the audio thread".to_owned(),
                ))
            }
        }
    }

    /// The rate the device was last activated at, or 48 kHz if it never was.
    fn last_sample_rate(&self) -> f64 {
        self.sample_rate.unwrap_or(48_000.0)
    }

    /// ⛔ **The rate this plugin is running at**, or `None` while it is not
    /// active — so a host whose engine changed rate can tell which plugins to
    /// activate again (H1, review item 16).
    #[must_use]
    pub fn activated_rate(&self) -> Option<f64> {
        if self.state.is_active() {
            self.sample_rate
        } else {
            None
        }
    }

    /// Close the pipes and wait for the child.
    ///
    /// ⚠ Idempotent, and it is called from [`Drop`] as well as by hand: a
    /// sandbox left running after its device is removed is a plugin's window
    /// still on the screen and a core still busy.
    pub fn shutdown(&mut self) {
        // ⛔ **Either half.** A voice that found the pipe closed and a control
        // call that hit the watchdog are the same verdict: nothing on the other
        // end is going to exit politely.
        let faulted = self.fault.is_some() || self.state.is_faulted();
        if self.writer.is_some() && !faulted {
            let _ = proto::encode_control(&ControlRequest::Shutdown)
                .map(|payload| self.send(FrameKind::ControlRequest, payload));
        }
        // ⛔⛔ **BOTH SENDERS, OR THE JOIN BELOW NEVER RETURNS.**
        //
        // ▶ Dropping the sender is what ends the writer thread, which closes
        // the child's stdin, which is what a well-behaved child exits on. ⚠ The
        // split gave the **voice a second clone** of that sender — so dropping
        // only this one leaves the channel open, the writer thread alive, and
        // `join` below blocking for ever.
        //
        // ⛔ **This was a real hang, found by `the_latency_the_voice_learns
        // _reaches_the_control_half`** — which does nothing but read an atomic,
        // and still took the whole test binary down with it, because the hang
        // is in `Drop`. It would have frozen the application on every plugin
        // unload.
        let voice_is_elsewhere = self.voice.is_none();
        self.voice = None;
        self.writer = None;

        // ⛔⛔ **CRT1 — A FAULTED CHILD IS KILLED FIRST, AND NOTHING BELOW WAITS
        // WITHOUT A BOUND.**
        //
        // ▶ This joined the reader thread before anything touched the child —
        // and the reader is blocked on a pipe only the child can close. A plugin
        // that hung in its constructor hit the 10 s watchdog inside
        // `Sandbox::spawn`, whose `?` dropped the sandbox, whose `Drop` joined
        // that reader **for ever** — while `load_device` held `plugins.hosted`,
        // so the next `device_remove` froze the application's main thread.
        //
        // ⚠ A faulted sandbox gets no grace: the watchdog has already waited
        // `DEFAULT_WATCHDOG` for it, and a closed pipe has nobody to be polite
        // to.
        let grace = if faulted {
            Duration::ZERO
        } else {
            SHUTDOWN_GRACE
        };
        let deadline = std::time::Instant::now() + grace;
        if faulted {
            if let Some(mut child) = self.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        // ⛔ **The threads are given the grace BEFORE the child is waited on.**
        // The writer thread owns the child's stdin, so until it has ended the
        // pipe is still open — and a `try_wait` before that always answered
        // `Ok(None)`, so **every unload was a `TerminateProcess`**. A plugin
        // killed that way never writes its preferences and never releases a
        // licence seat, and the `Shutdown` frame queued above was often killed
        // before it had been written.
        //
        // ⛔⛔ **UNLESS THE AUDIO THREAD HOLDS THE VOICE**, in which case this
        // half cannot close the channel and must not wait on somebody else to.
        // ⚠ **Detaching is correct, not a cop-out**: the threads end the moment
        // the last sender drops, which happens when the audio plan releases the
        // voice. Joining here would block the UI thread on the audio thread's
        // schedule, which is the deadlock this whole split exists to avoid.
        if voice_is_elsewhere {
            self.threads.clear();
        } else {
            wait_for_threads(&self.threads, deadline);
        }

        if let Some(mut child) = self.child.take() {
            // ⚠ Now the pipe really is closed, so give it a moment to go on its
            // own before insisting. ⛔ A plugin's message loop that ignores a
            // closed stdin still has to be killed — a process nobody can see is
            // worse than an ungraceful exit — but it is the last resort rather
            // than the only one.
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if std::time::Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }

        // ⛔ **With the child gone the threads end on their own** — its stdout
        // closed ends the reader, and the dropped senders end the writer. ⚠ But
        // a grandchild that inherited the pipe can hold it open, and a test's
        // stand-in pipe has no child at all, so the join is still bounded:
        // whatever has not finished by then is DETACHED, never waited on.
        wait_for_threads(&self.threads, std::time::Instant::now() + THREAD_JOIN_BOUND);
        for handle in self.threads.drain(..) {
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Device for Sandbox {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    fn activate(&mut self, activation: Activation) -> Result<(), DeviceError> {
        if !activation.is_plausible() {
            return Err(DeviceError::ImplausibleActivation(activation));
        }
        match self.control(ControlRequest::Activate { activation })? {
            ControlResponse::Ok => {
                // ⚠ Kept so a *Reload* activates the fresh process the same
                // way — and NOT published as the block the voice runs behind.
                // ⛔⛔ TASK-368B: it was, so every live plugin declared the
                // 8,192 frames a callback MAY carry instead of the one callback
                // it is late by — see `Period`, which measures that.
                self.block_frames = activation.max_block_frames;
                self.sample_rate = Some(activation.sample_rate);
                // ⚠ **Drained on the half that owns the channel.** If the voice
                // has been taken, the audio thread owns it and the drain
                // belongs there — see `SandboxVoice::rearm`.
                if let Some(voice) = self.voice.as_mut() {
                    voice.rearm();
                }
                // ⛔ **Published LAST.** The voice silences while inactive, so
                // flipping this before the drain would let one block through
                // carrying the previous activation's answer.
                self.state.active.store(true, Ordering::Relaxed);
                Ok(())
            }
            ControlResponse::Failed { .. } => Err(DeviceError::ActivationRefused {
                sample_rate: activation.sample_rate,
                frames: activation.max_block_frames,
            }),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    fn deactivate(&mut self) {
        if self.state.is_active() {
            // ⛔ **Cleared FIRST here**, which is the mirror of `activate`: the
            // voice must stop sending before the child is told to stop
            // answering, or the last request has nobody to reply to it.
            self.state.active.store(false, Ordering::Relaxed);
            let _ = self.control(ControlRequest::Deactivate);
            if let Some(voice) = self.voice.as_mut() {
                voice.rearm();
            }
        }
    }

    fn is_active(&self) -> bool {
        self.state.is_active()
    }

    fn params(&self) -> &[ParamInfo] {
        &self.params
    }

    fn param_value(&self, id: ParamId) -> Result<f64, DeviceError> {
        // ⚠ Answered from the host's own copy rather than by asking the child.
        // A parameter read on the gesture thread happens while a knob is being
        // dragged; a round trip per frame of a drag is a stutter, and the host
        // is the one that wrote the value in the first place.
        self.params
            .iter()
            .find(|info| info.id == id)
            .map(|info| {
                self.values
                    .get(&id)
                    .copied()
                    .unwrap_or(info.default_normalized)
            })
            .ok_or(DeviceError::NoSuchParam(id))
    }

    fn set_param(&mut self, id: ParamId, normalized: f64) -> Result<(), DeviceError> {
        let info = self
            .params
            .iter()
            .find(|info| info.id == id)
            .ok_or(DeviceError::NoSuchParam(id))?;
        if info.flags.read_only {
            return Err(DeviceError::ReadOnlyParam(id));
        }
        let clamped = normalized.clamp(0.0, 1.0);
        self.control(ControlRequest::SetParam {
            id,
            normalized: clamped,
        })?;
        self.values.insert(id, clamped);
        Ok(())
    }

    fn format_param(&mut self, id: ParamId, normalized: f64) -> Option<String> {
        match self.control(ControlRequest::FormatParam { id, normalized }) {
            Ok(ControlResponse::ParamText { text }) => text,
            // ⚠ A failure here is not worth a card going grey — the caller
            // formats the plain value with its unit and the producer sees a
            // number rather than a blank. The fault, if there was one, is
            // already recorded by `control`.
            _ => None,
        }
    }

    fn latency_samples(&self) -> u32 {
        // ⛔⛔ **THE PLUGIN'S OWN DELAY, AND NOTHING OF THE HOST'S** — TASK-368B.
        //
        // ▶ This answered the plugin's delay PLUS the activation block, and it
        // is what `load_device` and a Save write into the PROJECT — so a
        // 32-frame plugin went into the file as 8,224 frames, and a machine
        // without it delayed its placeholder by ~170 ms. ⛔ The block a live
        // voice runs behind is the host path's: the VOICE declares it to the
        // plan that runs it ([`SandboxVoice::latency_samples`]), counted there
        // once — see the module header.
        // ⚠ Read from the shared state, which the VOICE republishes every
        // block — a plugin may change its latency at any time, and the number
        // that matters is the one it last reported while running.
        self.state.latency()
    }

    fn bus_layout(&self) -> &BusLayout {
        &self.layout
    }

    fn set_bus_layout(&mut self, layout: &BusLayout) -> Result<(), DeviceError> {
        match self.control(ControlRequest::SetBusLayout {
            layout: layout.clone(),
        })? {
            ControlResponse::Ok => {
                self.layout = layout.clone();
                Ok(())
            }
            _ => Err(DeviceError::BusLayoutRefused),
        }
    }

    fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
        match self.control(ControlRequest::SaveState)? {
            ControlResponse::State { state } => {
                // ⛔ Bounded on the way IN as well as on the way out. The blob
                // came from somebody else's code.
                if state.len() > crate::device::MAX_STATE_BYTES {
                    return Err(DeviceError::StateTooLarge { got: state.len() });
                }
                Ok(state)
            }
            // ⛔ H1, review item 2: the sandbox said so and kept running. ⚠ Not
            // a fault — the plugin is healthy and the project keeps the state it
            // already holds.
            ControlResponse::StateTooLarge { got } => Err(DeviceError::StateTooLarge {
                got: usize::try_from(got).unwrap_or(usize::MAX),
            }),
            ControlResponse::Failed { message } => Err(DeviceError::Crashed(message)),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError> {
        if state.len() > crate::device::MAX_STATE_BYTES {
            return Err(DeviceError::StateTooLarge { got: state.len() });
        }
        match self.control(ControlRequest::LoadState {
            state: state.to_vec(),
        })? {
            ControlResponse::Ok => Ok(()),
            ControlResponse::StateTooLarge { got } => Err(DeviceError::StateTooLarge {
                got: usize::try_from(got).unwrap_or(usize::MAX),
            }),
            _ => Err(DeviceError::StateRefused),
        }
    }

    /// ⛔⛔ **DELEGATES TO THE VOICE, OR ANSWERS SILENCE.**
    ///
    /// ⚠ **`None` is not a failure.** It means [`Self::take_voice`] handed the
    /// audio half to the audio thread, so this plugin *is* being processed —
    /// just not here. Answering silence is the honest thing for a caller that
    /// no longer owns the signal path.
    fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
        match self.voice.as_mut() {
            Some(voice) => voice.process(block),
            None => block.silence_outputs(),
        }
    }

    fn fault(&self) -> Option<DeviceError> {
        self.fault.clone()
    }
}

/// Copy a sandbox's answer into the block's outputs and event list.
fn write_response(response: &AudioMessage, block: &mut ProcessBlock<'_, '_>) {
    let frames = block.frames;
    for (index, channel) in block.outputs.iter_mut().enumerate() {
        copy_padded(channel, response.channel(index).unwrap_or_default(), frames);
    }
    for event in &response.events {
        block.events_out.push(*event);
    }
}

/// The reader thread: one frame at a time, routed by kind.
///
/// ⛔ **Answers are decoded into messages the voice handed back** through
/// `spent`, never cloned: a clone per block was two fresh buffers here and two
/// frees on the audio thread when the voice dropped them.
fn read_loop(
    mut source: impl Read,
    control: &mpsc::Sender<Result<ControlResponse, ProtoError>>,
    audio: &SyncSender<AudioMessage>,
    spent: &Receiver<AudioMessage>,
) {
    let mut buffer = Vec::new();
    // ⚠ A message this thread already holds — one the queue refused, or one a
    // malformed frame did not fill — so it is used again rather than dropped.
    let mut spare: Option<AudioMessage> = None;
    loop {
        match proto::read_frame(&mut source, &mut buffer) {
            // ⛔ H1, review item 2: a state answers as its own frame of raw bytes.
            Ok(kind @ (FrameKind::ControlResponse | FrameKind::StateResponse)) => {
                let decoded = proto::decode_response(kind, &mut buffer);
                if control.send(decoded).is_err() {
                    return;
                }
            }
            Ok(FrameKind::ProcessResponse) => {
                let mut message = spare
                    .take()
                    .or_else(|| spent.try_recv().ok())
                    .unwrap_or_default();
                if message.decode_into(&buffer).is_ok() {
                    // ⚠ `try_send`, not `send`. A reader thread that blocks on a
                    // full queue is a reader thread that stops noticing the pipe
                    // has closed, which is the one thing it is for.
                    if let Err(TrySendError::Full(refused) | TrySendError::Disconnected(refused)) =
                        audio.try_send(message)
                    {
                        spare = Some(refused);
                    }
                } else {
                    spare = Some(message);
                }
            }
            Ok(other) => {
                // ⚠ A child that sends a request is a child speaking the wrong
                // half of the protocol. Report it once and stop.
                let _ = control.send(Err(ProtoError::UnknownKind(other as u8)));
                return;
            }
            Err(error) => {
                let _ = control.send(Err(error));
                return;
            }
        }
    }
}

/// The writer thread: frames out, buffers back.
fn write_loop(mut sink: impl Write, queue: &Receiver<Outbound>, returns: &SyncSender<Vec<u8>>) {
    while let Ok(outbound) = queue.recv() {
        if proto::write_frame(&mut sink, outbound.kind, &outbound.payload).is_err() {
            return;
        }
        let mut payload = outbound.payload;
        payload.clear();
        // ⛔ The pool. A full return channel means the caller already has
        // enough buffers, so this one is simply dropped.
        let _ = returns.try_send(payload);
    }
}

/// ⛔ **The sandbox binary's name, without a platform's extension.**
///
/// ⚠ Public because `scan::Index::forgive_host_failures` matches a recorded
/// failure against it — a block earned because *this application* could not
/// start its own sandbox is a record of our bug, not the plugin's, and telling
/// the two apart means naming the binary in one place rather than two.
pub const HOST_BINARY: &str = "wavelyne-hostproc";

/// Where one of this application's own sidecar binaries could be, given a
/// directory to start from. `binary` is its name without a platform's
/// extension.
///
/// ⚠ **Two places, and the second is not a fallback for a broken install.**
/// Beside the application is where the bundler puts it. One level *up* is where
/// `cargo` puts it relative to a test or example binary, which live in
/// `target/<profile>/deps/` — so the seam test in `wavelyne-hostproc/tests/` finds
/// the real binary without an environment variable, and a test that needs an
/// environment variable to find the thing it is testing is a test that quietly
/// stops testing it.
///
/// ⛔ **One lookup for every sidecar.** `wavelyne-room`'s supervisor in
/// `src-tauri` carried a line-for-line copy of this and of [`sidecar_binary`].
#[must_use]
pub fn sidecar_candidates(directory: &Path, binary: &str) -> Vec<PathBuf> {
    let name = if cfg!(windows) {
        format!("{binary}.exe")
    } else {
        binary.to_owned()
    };
    let mut candidates = vec![directory.join(&name)];
    if let Some(parent) = directory.parent() {
        candidates.push(parent.join(&name));
    }
    candidates
}

/// ⛔ **Where one of this application's own sidecar binaries is.**
///
/// ⚠ The environment variable `env` wins outright when it is set — that is
/// what a conformance run and a packaged layout that moved the binary both
/// need. ⛔ Read once, here, and never written by Wavelyne.
///
/// # Errors
/// A sentence when this process cannot say where it is, which is a broken
/// installation rather than anything a producer did.
pub fn sidecar_binary(binary: &str, env: &str) -> Result<PathBuf, String> {
    if let Some(override_path) = std::env::var_os(env) {
        return Ok(PathBuf::from(override_path));
    }
    let exe = std::env::current_exe().map_err(|error| format!("current executable: {error}"))?;
    let directory = exe
        .parent()
        .ok_or_else(|| "the executable has no directory".to_owned())?;
    let candidates = sidecar_candidates(directory, binary);
    Ok(candidates
        .iter()
        .find(|candidate| candidate.exists())
        .cloned()
        // ⚠ The first candidate, so the error names where a shipped
        // application would have looked rather than where a test would.
        .unwrap_or_else(|| candidates[0].clone()))
}

/// Where `wavelyne-hostproc` could be, given a directory to start from — see
/// [`sidecar_candidates`].
#[must_use]
pub fn hostproc_candidates(directory: &Path) -> Vec<PathBuf> {
    sidecar_candidates(directory, HOST_BINARY)
}

/// ⛔ **Where `wavelyne-hostproc` is.**
///
/// ⚠ [`HOSTPROC_ENV`] wins outright when it is set — see [`sidecar_binary`].
///
/// # Errors
/// [`DeviceError::NotFound`] when this process cannot say where it is, which is
/// a broken installation rather than a broken plugin.
pub fn hostproc_binary() -> Result<PathBuf, DeviceError> {
    sidecar_binary(HOST_BINARY, HOSTPROC_ENV).map_err(DeviceError::NotFound)
}

/// ⛔ **The host's WebView2 variables, which a plugin's own web view must not
/// inherit** (TASK-679B, 2026-11-14).
///
/// ▶ A harness that drives Wavelyne's release window sets both: the debugger
/// port, and the profile folder that keeps the run off the owner's own
/// WebView2 profile (`scripts/lib/shipped-app.mjs`' `launchPlan`; Tauri pins the
/// profile to the Windows known folder, so `LOCALAPPDATA` alone cannot move it).
/// A sandbox inherited them, and a plugin that draws in WebView2 (Freally MIDI
/// Master) then met the host's folder opened with other arguments — two
/// environments on one profile with different options, which WebView2 refuses
/// — and the host's debugger port, already taken. ⚠ Unset for every producer,
/// so this changes nothing outside a harness: a plugin's web view keeps its
/// own profile and its own arguments, as it does in any other host.
pub(crate) const HOST_ONLY_ENV: [&str; 2] = [
    "WEBVIEW2_USER_DATA_FOLDER",
    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
];

/// The sandbox's command before its pipes: the binary, with the host's own
/// WebView2 variables ([`HOST_ONLY_ENV`]) left behind.
fn sandbox_command(binary: &Path) -> Command {
    let mut command = Command::new(binary);
    for name in HOST_ONLY_ENV {
        command.env_remove(name);
    }
    command
}

/// What a sandbox describes itself as before it has loaded anything.
fn placeholder_descriptor() -> DeviceDescriptor {
    DeviceDescriptor {
        identity: wavelyne_project::track::PluginIdentity {
            uid: String::new(),
            name: String::new(),
            vendor: String::new(),
            version: String::new(),
        },
        format: crate::device::PluginFormat::Clap,
        path: String::new(),
        domain: wavelyne_project::track::Domain::Audio,
        has_editor: false,
        what_it_is: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SAY WHERE WE GOT TO, SO A HANG NAMES ITSELF.
    ///
    /// A test that hangs reports nothing at all: the harness kills the whole
    /// binary and every other test's result goes with it. These checkpoints
    /// print as they are passed, so the last line before the silence is the
    /// step that blocked.
    ///
    /// `eprintln!` rather than a log: it is unbuffered on the test harness and
    /// survives the process being killed.
    macro_rules! checkpoint {
        ($($arg:tt)*) => {
            eprintln!("[sandbox-split] {}", format!($($arg)*));
        };
    }

    // -- The sandbox's environment -----------------------------------------

    /// ⛔ A PLUGIN'S WEB VIEW NEVER INHERITS THE HOST'S WEBVIEW2 PROFILE OR PORT
    /// (TASK-679B): each variable is removed from the sandbox's environment,
    /// not merely left unset here.
    #[test]
    fn the_sandbox_leaves_the_hosts_webview2_variables_behind() {
        let command = sandbox_command(Path::new("wavelyne-hostproc"));
        let removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        for name in HOST_ONLY_ENV {
            assert!(
                removed.iter().any(|gone| gone.eq_ignore_ascii_case(name)),
                "the sandbox would inherit {name}: {removed:?}"
            );
        }
        assert_eq!(command.get_program(), "wavelyne-hostproc");
    }

    // -- The split: a control half and an audio half ------------------------

    /// THE VOICE CAN BE TAKEN, AND ONLY ONCE.
    ///
    /// Two owners of the audio end would be two blocks racing for one pipe.
    #[test]
    fn the_voice_is_taken_once_and_then_it_is_gone() {
        let mut sandbox = a_disconnected_sandbox();

        assert!(sandbox.has_voice());
        assert!(sandbox.take_voice().is_some());
        assert!(!sandbox.has_voice());
        assert!(
            sandbox.take_voice().is_none(),
            "the audio half was handed out twice"
        );
    }

    /// ⛔⛔ **THE NOTES A PLUGIN EMITTED REACH THE CALLER'S BLOCK** —
    /// TASK-088B.
    ///
    /// ▶ **This is the consumer end of a four-stage pipeline that had none.**
    /// The plugin writes its notes, the host drains them, the wire carries
    /// them — and until this was gated, nothing asserted that the last hop
    /// happened at all. ⚠ `write_response` is the only place a sandbox's answer
    /// becomes the caller's `events_out`: delete the loop and the audio still
    /// arrives, every existing test stays green, and an arpeggiator plugin's
    /// notes vanish.
    #[test]
    fn the_notes_a_sandbox_answers_with_reach_the_callers_block() {
        let mut left = vec![0.0_f32; 4];
        let mut events_out = crate::device::EventList::new();
        let mut outputs: Vec<&mut [f32]> = vec![&mut left];
        let mut block = crate::device::ProcessBlock {
            frames: 4,
            inputs: &[],
            key: &[],
            outputs: &mut outputs,
            events_in: &[],
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };

        let response = AudioMessage {
            frames: 4,
            channels: 1,
            samples: vec![0.0; 4],
            events: vec![
                crate::device::Event::NoteOn {
                    sample_offset: 3,
                    channel: 9,
                    key: 38,
                    velocity: 0.9,
                },
                crate::device::Event::NoteOff {
                    sample_offset: 100,
                    channel: 9,
                    key: 38,
                    velocity: 0.1,
                },
            ],
            transport: crate::device::TransportInfo::default(),
            latency_samples: 0,
            key_channels: 0,
        };

        write_response(&response, &mut block);

        assert_eq!(
            events_out.as_slice(),
            &[
                crate::device::Event::NoteOn {
                    sample_offset: 3,
                    channel: 9,
                    key: 38,
                    velocity: 0.9,
                },
                crate::device::Event::NoteOff {
                    sample_offset: 100,
                    channel: 9,
                    key: 38,
                    velocity: 0.1,
                },
            ],
            "the sandbox's notes were dropped on the floor"
        );
    }

    /// A CONTROL HALF WITHOUT ITS VOICE ANSWERS SILENCE, NOT NOISE.
    ///
    /// `None` is not a failure: the plugin IS being processed, on the audio
    /// thread. Silence is the honest answer for a caller that no longer owns
    /// the signal path — and it must not be the previous block left in the
    /// buffer, which is what "do nothing" would give.
    #[test]
    fn a_sandbox_whose_voice_was_taken_writes_silence_rather_than_leaving_the_buffer() {
        let mut sandbox = a_disconnected_sandbox();
        let _voice = sandbox.take_voice().expect("takes");

        let mut left = vec![0.5_f32; 8];
        let mut right = vec![0.5_f32; 8];
        let mut events_out = crate::device::EventList::new();
        let mut outputs: Vec<&mut [f32]> = vec![&mut left, &mut right];
        let mut block = crate::device::ProcessBlock {
            frames: 8,
            inputs: &[],
            key: &[],
            outputs: &mut outputs,
            events_in: &[],
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };
        sandbox.process(&mut block);

        assert!(
            left.iter().all(|s| *s == 0.0) && right.iter().all(|s| *s == 0.0),
            "the buffer kept its previous contents"
        );
    }

    /// THE SHARED STATE IS THE SAME OBJECT ON BOTH SIDES.
    ///
    /// If the halves each had their own, a plugin activated through the control
    /// half would stay silent for ever: the voice reads `active` every block
    /// and would never see it turn true.
    #[test]
    fn both_halves_see_one_state() {
        let mut sandbox = a_disconnected_sandbox();
        let voice = sandbox.take_voice().expect("takes");

        assert!(
            Arc::ptr_eq(sandbox.state(), voice.state()),
            "the halves hold two different states"
        );
    }

    /// LATENCY CROSSES FROM THE VOICE TO THE CONTROL HALF.
    ///
    /// The voice republishes it every block, because a plugin may change its
    /// latency at any time; the control half is what reports it to the project
    /// and to PDC. If it did not cross, PDC would compensate for the number the
    /// plugin had at load time for the rest of the session.
    #[test]
    fn the_latency_the_voice_learns_reaches_the_control_half() {
        // THIS TEST FOUND THE SPLIT'S ONLY REAL BUG, and not through its
        // assertions - through its `Drop`. `shutdown` dropped one of the two
        // senders and then joined a thread that could never exit, so a test
        // doing nothing but reading an atomic hung the whole binary.
        within(
            "the latency gate, including its Drop",
            std::time::Duration::from_secs(5),
            || {
                checkpoint!("building a disconnected sandbox");
                let sandbox = a_disconnected_sandbox();

                checkpoint!("publishing a latency from the voice's side");
                sandbox.state().latency.store(512, Ordering::Relaxed);

                checkpoint!("reading it back through the control half");
                assert_eq!(sandbox.state().latency(), 512);
                // ⛔ And it is what the control half reports — the plugin's
                // own, with nothing of the host's added (TASK-368B): this is
                // the figure a project records.
                assert_eq!(sandbox.latency_samples(), 512);

                checkpoint!("dropping the sandbox - this is where it hung");
                drop(sandbox);
                checkpoint!("dropped cleanly");
            },
        );
    }

    /// A SANDBOX WHOSE VOICE WAS TAKEN STILL SHUTS DOWN.
    ///
    /// The other half of the same bug. When the audio thread owns the voice,
    /// this half cannot close the channel - so it must NOT wait on somebody
    /// else to. Joining there would block the UI thread on the audio thread's
    /// schedule, which is the deadlock this whole split exists to avoid.
    #[test]
    fn shutting_down_does_not_wait_for_a_voice_somebody_else_owns() {
        within(
            "shutdown with the voice taken",
            std::time::Duration::from_secs(5),
            || {
                checkpoint!("building, then taking the voice");
                let mut sandbox = a_disconnected_sandbox();
                let voice = sandbox.take_voice().expect("takes");

                checkpoint!("shutting the control half down while the voice lives");
                sandbox.shutdown();
                checkpoint!("shutdown returned");

                // The voice outlives it, which is the whole point.
                drop(voice);
                checkpoint!("voice dropped cleanly");
            },
        );
    }

    /// A FAULT ON THE AUDIO THREAD IS VISIBLE TO THE CONTROL HALF.
    ///
    /// The MESSAGE stays with the half that produced it - carrying a `String`
    /// across would mean allocating on the audio thread to report that
    /// something went wrong on it. The FLAG crosses, which is what a card needs
    /// to turn grey.
    #[test]
    fn a_fault_on_the_voice_is_flagged_for_the_control_half() {
        let mut sandbox = a_disconnected_sandbox();
        let mut voice = sandbox.take_voice().expect("takes");

        assert!(!sandbox.state().is_faulted());
        voice.faulted(DeviceError::Crashed("gone".to_owned()));

        assert!(
            sandbox.state().is_faulted(),
            "the control half cannot see that the audio half faulted"
        );
        // The detail stays where it was produced.
        assert!(voice.fault().is_some());
    }

    // -- A control half that faulted, and a child that never answers --------

    /// ⚠ **A pipe from a child that has stopped answering.** `read` blocks until
    /// the test drops the sender — which is what a hung plugin's stdout does
    /// until the process is killed.
    struct Silent(mpsc::Receiver<()>);

    impl Read for Silent {
        fn read(&mut self, _into: &mut [u8]) -> std::io::Result<usize> {
            let _ = self.0.recv();
            Ok(0)
        }
    }

    /// A child that stopped reading its input: every write waits for ever.
    struct Stuck;

    impl Write for Stuck {
        fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
            loop {
                std::thread::park();
            }
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// ⛔ Gemini's review (2026-12-01), B-7, held: **a child that stopped reading never holds a
    /// control call past the watchdog.** Its worry: the writer thread waits on a full pipe, the
    /// two-slot queue behind it fills, and a control call then waits on the queue for ever, on the
    /// interface's thread. ⚠ Judged on 2026-12-04 and not reproduced: the voice keeps one request
    /// in flight, a control call that times out leaves one more and makes the sandbox hopeless,
    /// and an export's block faults on its own timeout, so the queue never fills past what the
    /// writer holds. This pins that, with the audio half's request queued first as a live voice's
    /// is.
    #[test]
    fn a_child_that_stopped_reading_never_holds_a_control_call_past_the_watchdog() {
        let (hold, silent) = mpsc::channel::<()>();
        let (done_tx, done) = mpsc::channel();
        std::thread::spawn(move || {
            let mut sandbox =
                Sandbox::connect(Silent(silent), Stuck, None, Duration::from_millis(100));
            // ⚠ The audio half fills the queue first, as a live voice does while its child is
            // stuck: one request taken by the writer (which then waits for ever), two queued.
            sandbox.state().active.store(true, Ordering::Relaxed);
            let mut voice = sandbox.take_voice().expect("a fresh sandbox has its voice");
            for _ in 0..4 {
                let input = [0.0_f32; 64];
                let mut output = [0.0_f32; 64];
                let mut events_out = crate::device::EventList::new();
                let inputs: [&[f32]; 1] = [&input];
                let mut outputs: [&mut [f32]; 1] = [&mut output];
                voice.process(&mut crate::device::ProcessBlock {
                    frames: 64,
                    inputs: &inputs,
                    key: &[],
                    outputs: &mut outputs,
                    events_in: &[],
                    events_out: &mut events_out,
                    transport: crate::device::TransportInfo::default(),
                });
            }
            for _ in 0..3 {
                let _ = sandbox.ping();
            }
            let _ = done_tx.send(());
            // ⚠ Not dropped here: whatever a drop waits on is not this test's question.
            std::mem::forget(voice);
            std::mem::forget(sandbox);
        });
        assert!(
            done.recv_timeout(Duration::from_secs(10)).is_ok(),
            "a control call waited past the watchdog on a child that stopped reading"
        );
        drop(hold);
    }

    /// ⛔⛔ **IT2 — A CONTROL-HALF FAULT IS A FAULT BOTH HALVES CAN SEE.**
    ///
    /// ▶ `record()` kept a watchdog timeout to itself, so `state().is_faulted()`
    /// — the one flag `load_device` asks before it reuses a sandbox — said
    /// *healthy* about a plugin that had just hung. Every later *Open* and
    /// *Reload* reused the corpse and answered the stored error for ever.
    #[test]
    fn a_control_call_that_timed_out_is_a_fault_the_shared_state_reports() {
        let (hold, silent) = mpsc::channel::<()>();
        let mut sandbox = Sandbox::connect(
            Silent(silent),
            std::io::sink(),
            None,
            Duration::from_millis(50),
        );
        let answered = sandbox.ping();
        let faulted = sandbox.state().is_faulted();
        // ⚠ The child "dies" before the sandbox is dropped, so this test cannot
        // hang on the CRT1 defect — that one has its own gate below.
        drop(hold);
        drop(sandbox);

        assert!(
            matches!(answered, Err(DeviceError::TimedOut { .. })),
            "{answered:?}"
        );
        assert!(
            faulted,
            "a watchdog timeout on the control half left `is_faulted` false, so `load_device` \
             reuses a hung sandbox and every Open answers the stored error"
        );
    }

    /// ⚠ **A child that answers everything — the first request LATE.** Driven
    /// over a real `std::io::pipe`, so the sandbox's own threads and channels
    /// carry every frame.
    fn a_slow_then_healthy_child(first_delay: Duration) -> Sandbox {
        let (from_child, mut child_out) = std::io::pipe().expect("a pipe");
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut first = true;
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                let Ok(request) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                if std::mem::take(&mut first) {
                    std::thread::sleep(first_delay);
                }
                let answer = match request {
                    ControlRequest::Ping => ControlResponse::Pong,
                    ControlRequest::SaveState => ControlResponse::State {
                        state: b"alive".to_vec(),
                    },
                    ControlRequest::OpenEditor { .. } => ControlResponse::EditorOpened {
                        width: 640,
                        height: 480,
                    },
                    ControlRequest::Shutdown => return,
                    _ => ControlResponse::Ok,
                };
                let Ok((kind, payload)) = proto::encode_response(answer) else {
                    return;
                };
                if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                    return;
                }
            }
        });
        Sandbox::connect(from_child, to_child, None, SLOW_CHILD_WATCHDOG)
    }

    /// The watchdog [`a_slow_then_healthy_child`] runs under. ⚠ 500 ms, not
    /// 100: the healthy answer after the slow one is immediate, but on GitHub's
    /// four-core Windows runner, with the whole suite running beside it, thread
    /// scheduling alone took it past 100 ms (2026-09-30) — the test measured the
    /// runner. The slow answer and the wait scale with it.
    const SLOW_CHILD_WATCHDOG: Duration = Duration::from_millis(500);

    /// ⛔⛔ **ONE SLOW ANSWER DOES NOT MARK A HEALTHY PLUGIN DEAD FOR GOOD** —
    /// H1, review item 7.
    ///
    /// ▶ After IT2 every control-call timeout latched the sandbox faulted, and
    /// nothing ever cleared it. A slow editor open or state round trip (over the
    /// watchdog) left the voice SOUNDING — while the next Save skipped the
    /// plugin (the file kept stale settings) and the next reconcile killed it
    /// and reloaded older state.
    #[test]
    fn one_slow_answer_does_not_mark_a_healthy_plugin_dead_for_good() {
        within(
            "a slow answer, then a save",
            Duration::from_secs(10),
            || {
                // three watchdogs late: well past it, whatever the machine
                let mut sandbox = a_slow_then_healthy_child(SLOW_CHILD_WATCHDOG * 3);
                let answered = sandbox.open_editor(0);
                assert!(
                    matches!(answered, Err(DeviceError::TimedOut { .. })),
                    "{answered:?}"
                );
                // The late answer lands; the plugin is fine.
                std::thread::sleep(SLOW_CHILD_WATCHDOG * 4);

                let saved = sandbox.save_state();
                assert_eq!(
                    saved,
                    Ok(b"alive".to_vec()),
                    "one answer that came after the watchdog marked a healthy plugin dead for good"
                );
                assert!(
                !sandbox.state().is_faulted(),
                "the plugin answered and is still reported faulted — the next reconcile kills it"
            );
            },
        );
    }

    // -- A child that answers at once (final review B, item 6) ---------------

    /// ⚠ **The child's stdout, one whole frame at a time — and it says when the
    /// sandbox's reader has taken the last one.** The reader asks for more bytes
    /// only once it has decoded a frame and handed it to the control channel, so
    /// that request is proof the answer is already waiting there.
    struct Frames {
        frames: mpsc::Receiver<Vec<u8>>,
        pending: Vec<u8>,
        at: usize,
        served: bool,
        taken: mpsc::Sender<()>,
    }

    impl Read for Frames {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            if self.at == self.pending.len() {
                if std::mem::take(&mut self.served) {
                    let _ = self.taken.send(());
                }
                match self.frames.recv() {
                    Ok(frame) => {
                        self.pending = frame;
                        self.at = 0;
                    }
                    Err(_) => return Ok(0),
                }
            }
            let count = into.len().min(self.pending.len() - self.at);
            into[..count].copy_from_slice(&self.pending[self.at..self.at + count]);
            self.at += count;
            self.served = true;
            Ok(count)
        }
    }

    /// ⚠ **A child that answers every request the moment it arrives** — except
    /// the first, when `hold` is given, which waits until the test lets it go.
    /// Also answers a receiver that ticks once per answer the sandbox's reader
    /// has handed to the control channel.
    fn an_instant_child(hold: Option<mpsc::Receiver<()>>) -> (Sandbox, mpsc::Receiver<()>) {
        let (answers, frames) = mpsc::channel::<Vec<u8>>();
        let (taken_tx, taken) = mpsc::channel();
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut hold = hold;
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                let Ok(request) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                if let Some(release) = hold.take() {
                    let _ = release.recv();
                }
                let answer = match request {
                    ControlRequest::Ping => ControlResponse::Pong,
                    ControlRequest::SaveState => ControlResponse::State {
                        state: b"alive".to_vec(),
                    },
                    ControlRequest::OpenEditor { .. } => ControlResponse::EditorOpened {
                        width: 640,
                        height: 480,
                    },
                    ControlRequest::Shutdown => return,
                    _ => ControlResponse::Ok,
                };
                let Ok((kind, payload)) = proto::encode_response(answer) else {
                    return;
                };
                let mut frame = Vec::new();
                if proto::write_frame(&mut frame, kind, &payload).is_err()
                    || answers.send(frame).is_err()
                {
                    return;
                }
            }
        });
        let from_child = Frames {
            frames,
            pending: Vec::new(),
            at: 0,
            served: false,
            taken: taken_tx,
        };
        let sandbox = Sandbox::connect(from_child, to_child, None, Duration::from_millis(200));
        (sandbox, taken)
    }

    /// ⛔⛔ **AN ANSWER THAT IS ALREADY WAITING IS THE ANSWER** — final review
    /// B, item 6.
    ///
    /// ▶ `control` drained the channel AFTER sending. A plugin that answered
    /// before the drain ran — the ordinary case for a fast plugin — had its
    /// answer thrown away as stale: the call waited out the watchdog, said
    /// TimedOut, and counted an answer as owed that the child never owed. ⚠ The
    /// seam holds the control thread until the answer IS waiting, so the race a
    /// fast plugin wins in the field is won here every time.
    #[test]
    fn an_answer_that_arrives_at_once_is_never_counted_owed_or_timed_out() {
        within(
            "a child that answers at once",
            Duration::from_secs(5),
            || {
                let (mut sandbox, taken) = an_instant_child(None);
                sandbox.on_sent = Some(Box::new(move || {
                    let _ = taken.recv_timeout(Duration::from_secs(2));
                }));

                let saved = sandbox.save_state();
                assert_eq!(
                    saved,
                    Ok(b"alive".to_vec()),
                    "an answer that arrived at once was drained as stale and the call timed out"
                );
                assert_eq!(
                    sandbox.owed, 0,
                    "an answer the child had already given was counted as owed"
                );
                assert!(
                sandbox.fault.is_none() && !sandbox.state().is_faulted(),
                "a plugin that answered at once was marked faulted — the next reconcile kills it"
            );
                assert_eq!(sandbox.ping(), Ok(()), "the next call is out of step");
                assert_eq!(sandbox.owed, 0);
            },
        );
    }

    /// ⛔⛔ **AND A RECOVERY THAT IS ANSWERED AT ONCE FORGIVES THE PLUGIN** —
    /// final review B, item 6, `recover`'s half.
    ///
    /// ▶ One request really does time out (the child holds it) and its answer
    /// lands late; from then on everything is answered at once. The recovery
    /// must take the late answer as the owed one and its own `Pong` as the pong
    /// — and the request that follows must get ITS answer, not lose it to a
    /// drain. ⚠ Before the fix the save that follows timed out, and the plugin
    /// was faulted again.
    #[test]
    fn a_recovery_answered_at_once_forgives_the_plugin_and_owes_nothing() {
        within(
            "a late answer, then everything answered at once",
            Duration::from_secs(5),
            || {
                let (release, hold) = mpsc::channel();
                let (mut sandbox, taken) = an_instant_child(Some(hold));
                let answered = sandbox.open_editor(0);
                assert!(
                    matches!(answered, Err(DeviceError::TimedOut { .. })),
                    "{answered:?}"
                );
                assert_eq!(sandbox.owed, 1, "the answer the watchdog gave up on");
                // The late answer lands, and is waiting before anything else goes.
                release.send(()).expect("the child is holding its answer");
                taken
                    .recv_timeout(Duration::from_secs(2))
                    .expect("the late answer reached the control channel");
                sandbox.on_sent = Some(Box::new(move || {
                    let _ = taken.recv_timeout(Duration::from_secs(2));
                }));

                let saved = sandbox.save_state();
                assert_eq!(
                    saved,
                    Ok(b"alive".to_vec()),
                    "a plugin that answered its recovery at once was faulted again"
                );
                assert_eq!(sandbox.owed, 0, "the recovery left an answer owed");
                assert!(
                    !sandbox.hopeless && sandbox.fault.is_none() && !sandbox.state().is_faulted(),
                    "a plugin that answered everything is still reported faulted"
                );
            },
        );
    }

    /// ⛔⛔ **CRT1 — A SANDBOX THAT STOPPED ANSWERING IS DROPPED WITHOUT WAITING
    /// FOR IT.**
    ///
    /// ▶ `shutdown` joined the reader thread before anything killed the child,
    /// and the reader is blocked on a pipe only the child can close. A load that
    /// hit the 10 s watchdog therefore hung for ever inside `Sandbox::spawn`'s
    /// own `?` — while `load_device` held `plugins.hosted`, so the next
    /// `device_remove` froze the application's main thread.
    #[test]
    fn a_sandbox_that_stopped_answering_is_dropped_without_waiting_for_it() {
        within(
            "dropping a sandbox whose child stopped answering",
            Duration::from_secs(5),
            || {
                let (hold, silent) = mpsc::channel::<()>();
                let mut sandbox = Sandbox::connect(
                    Silent(silent),
                    std::io::sink(),
                    None,
                    Duration::from_millis(50),
                );
                checkpoint!("asking a child that will never answer");
                assert!(sandbox.ping().is_err());
                checkpoint!("dropping it while the child is still silent");
                drop(sandbox);
                checkpoint!("dropped");
                drop(hold);
            },
        );
    }

    /// ⛔⛔ **CRT1, WITH A REAL PROCESS — A HUNG CHILD IS KILLED, NOT WAITED
    /// FOR.**
    ///
    /// ⚠ The child here writes nothing and ignores its stdin closing, which is
    /// what a plugin stuck in its own constructor looks like from outside.
    #[test]
    fn a_hung_child_is_killed_rather_than_waited_for() {
        within("shutting down a hung child", Duration::from_secs(8), || {
            let mut command = if cfg!(windows) {
                let mut command = Command::new("cmd");
                command.args(["/C", "ping -n 30 127.0.0.1 >NUL"]);
                command
            } else {
                let mut command = Command::new("sleep");
                command.arg("30");
                command
            };
            let mut child = match command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => child,
                Err(error) => panic!("a stand-in for a hung plugin could not start: {error}"),
            };
            let (Some(stdout), Some(stdin)) = (child.stdout.take(), child.stdin.take()) else {
                panic!("the stand-in has no pipes");
            };
            let mut sandbox =
                Sandbox::connect(stdout, stdin, Some(child), Duration::from_millis(100));
            checkpoint!("asking a child that is asleep");
            assert!(sandbox.ping().is_err());
            checkpoint!("dropping it — before the fix this waited out the child's thirty seconds");
            drop(sandbox);
            checkpoint!("dropped");
        });
    }

    // -- The answers' pool: nothing the voice plays is freed on its thread --

    /// ⛔ **THE READER DECODES INTO A MESSAGE THE VOICE HANDED BACK.**
    ///
    /// It used to clone one per block — two fresh buffers on the reader thread,
    /// and two frees on the audio thread when the voice dropped them. The proof
    /// is the buffer itself: the samples arrive in the allocation that was put
    /// in the pool, not in a new one.
    #[test]
    fn the_reader_decodes_into_a_message_from_the_pool() {
        let answer = AudioMessage {
            frames: 4,
            channels: 1,
            samples: vec![0.25; 4],
            ..AudioMessage::default()
        };
        let mut payload = Vec::new();
        answer.encode_into(&mut payload);
        let mut wire = Vec::new();
        proto::write_frame(&mut wire, FrameKind::ProcessResponse, &payload).expect("writes");

        let pooled = AudioMessage {
            samples: Vec::with_capacity(64),
            ..AudioMessage::default()
        };
        let pooled_at = pooled.samples.as_ptr();
        let (spent_tx, spent) = mpsc::sync_channel(IN_FLIGHT_BLOCKS + 2);
        spent_tx.send(pooled).expect("pools");
        let (control_tx, _control) = mpsc::channel();
        let (audio_tx, audio) = mpsc::sync_channel(IN_FLIGHT_BLOCKS);

        read_loop(wire.as_slice(), &control_tx, &audio_tx, &spent);

        let received = audio.try_recv().expect("the answer was queued");
        assert_eq!(received.samples, vec![0.25; 4]);
        assert_eq!(
            received.samples.as_ptr(),
            pooled_at,
            "the reader allocated a fresh message instead of reusing the pooled one"
        );
    }

    /// ⛔ **AND THE VOICE HANDS IT BACK RATHER THAN DROPPING IT** — the other
    /// half. A message dropped inside `process` is two frees on the audio
    /// thread.
    #[test]
    fn a_played_answer_goes_back_to_the_pool() {
        let (_return_tx, returned) = mpsc::sync_channel(IN_FLIGHT_BLOCKS + 2);
        let (audio_tx, audio) = mpsc::sync_channel(IN_FLIGHT_BLOCKS);
        let (spent, pool) = mpsc::sync_channel(IN_FLIGHT_BLOCKS + 2);
        let answer = AudioMessage {
            frames: 4,
            channels: 1,
            samples: vec![0.25; 4],
            ..AudioMessage::default()
        };
        let answer_at = answer.samples.as_ptr();
        audio_tx.send(answer).expect("queues");
        let state = Arc::new(SandboxState::default());
        state.active.store(true, Ordering::Relaxed);
        let mut voice = SandboxVoice {
            writer: None,
            returned,
            audio,
            spent,
            request: AudioMessage::default(),
            outstanding: true,
            dropped_blocks: 0,
            late_blocks: 0,
            period: Period::default(),
            owed_frames: 0,
            answered_late: 0,
            fault: None,
            state,
        };

        let mut left = vec![0.0_f32; 4];
        let mut events_out = crate::device::EventList::new();
        let mut outputs: Vec<&mut [f32]> = vec![&mut left];
        let mut block = crate::device::ProcessBlock {
            frames: 4,
            inputs: &[],
            key: &[],
            outputs: &mut outputs,
            events_in: &[],
            events_out: &mut events_out,
            transport: crate::device::TransportInfo::default(),
        };
        voice.process(&mut block);

        assert_eq!(left, vec![0.25; 4], "the answer was not played");
        let back = pool
            .try_recv()
            .expect("the played answer was dropped instead of handed back");
        assert_eq!(back.samples.as_ptr(), answer_at);
    }

    /// ⛔⛔ **TASK-361 — A NOTE PLAYED A BLOCK LATE SAYS HOW LATE.**
    ///
    /// ▶ The voice plays the answer to a block it sent earlier, so a note the
    /// plugin wrote at frame 10 of THAT block arrives saying frame 10 of this
    /// one — and an armed track recorded Freally MIDI Master's whole part a
    /// block late. ⚠ The distance is the length of every call since the block
    /// the answer belongs to: one call in the steady state, more after a late
    /// answer, and calls are not all one size (a loop wrap splits one).
    #[test]
    fn a_played_answer_says_how_late_its_notes_are() {
        use crate::device::Event;
        let (_return_tx, returned) = mpsc::sync_channel(IN_FLIGHT_BLOCKS + 2);
        let (audio_tx, audio) = mpsc::sync_channel(IN_FLIGHT_BLOCKS);
        let (spent, _pool) = mpsc::sync_channel(IN_FLIGHT_BLOCKS + 2);
        let (writer, _sent) = mpsc::sync_channel::<Outbound>(IN_FLIGHT_BLOCKS * 4);
        let state = Arc::new(SandboxState::default());
        state.active.store(true, Ordering::Relaxed);
        let mut voice = SandboxVoice {
            writer: Some(writer),
            returned,
            audio,
            spent,
            request: AudioMessage::default(),
            outstanding: false,
            dropped_blocks: 0,
            late_blocks: 0,
            period: Period::default(),
            owed_frames: 0,
            answered_late: 0,
            fault: None,
            state,
        };
        let run = |voice: &mut SandboxVoice, frames: usize| -> Vec<Event> {
            let mut left = vec![0.0_f32; frames];
            let mut events_out = crate::device::EventList::new();
            let mut outputs: Vec<&mut [f32]> = vec![&mut left];
            let mut block = crate::device::ProcessBlock {
                frames,
                inputs: &[],
                key: &[],
                outputs: &mut outputs,
                events_in: &[],
                events_out: &mut events_out,
                transport: crate::device::TransportInfo::default(),
            };
            voice.process(&mut block);
            events_out.as_slice().to_vec()
        };
        let note = Event::NoteOn {
            sample_offset: 10,
            channel: 0,
            key: 60,
            velocity: 1.0,
        };
        let answer = || AudioMessage {
            frames: 4,
            channels: 1,
            samples: vec![0.0; 4],
            events: vec![note],
            ..AudioMessage::default()
        };

        // A: sent, nothing to play yet.
        assert!(run(&mut voice, 64).is_empty());
        assert_eq!(voice.notes_late_by(), 0, "nothing was played");
        // B: the answer to A has not come — late, and A is now older.
        assert!(run(&mut voice, 64).is_empty());
        assert_eq!(voice.notes_late_by(), 0, "nothing was played");
        // C: A's answer, with its note.
        audio_tx.send(answer()).expect("queues");
        assert_eq!(run(&mut voice, 32), vec![note]);
        assert_eq!(
            voice.notes_late_by(),
            128,
            "⛔ A started 64 + 64 frames before this call, and the note it carries said otherwise"
        );
        // D: C's answer, one short call behind.
        audio_tx.send(answer()).expect("queues");
        assert_eq!(run(&mut voice, 64), vec![note]);
        assert_eq!(
            voice.notes_late_by(),
            32,
            "the answer belongs to the 32-frame call"
        );
    }

    // -- An export's blocks: in step, any size, never waited out twice ------

    /// ⚠ **A child that speaks the protocol and multiplies by a quarter** —
    /// `Ok` to every control request, and an answer to every block, at once,
    /// declaring `latency`. `answer_blocks: false` is a child whose plugin hangs
    /// in `process`.
    ///
    /// ⚠ **The watchdog is 300 ms only for the child that hangs** — the one
    /// test that waits it out. A child that answers at once is given two
    /// seconds: on GitHub's shared four-core Windows runner, with six test
    /// binaries at once, the stand-in's thread was once not scheduled inside
    /// 300 ms and its activation timed out (run 47968528047), which is the
    /// runner's load, never what these tests are about.
    fn a_quartering_child(latency: u32, answer_blocks: bool) -> Sandbox {
        let (from_child, mut child_out) = std::io::pipe().expect("a pipe");
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut request = AudioMessage::default();
            let mut answer = AudioMessage::default();
            let mut outgoing = Vec::new();
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                if kind == FrameKind::ProcessRequest {
                    if !answer_blocks || request.decode_into(&buffer).is_err() {
                        continue;
                    }
                    answer.frames = request.frames;
                    answer.channels = request.channels;
                    answer.samples.clear();
                    answer
                        .samples
                        .extend(request.samples.iter().map(|sample| sample * 0.25));
                    answer.latency_samples = latency;
                    answer.encode_into(&mut outgoing);
                    if proto::write_frame(&mut child_out, FrameKind::ProcessResponse, &outgoing)
                        .is_err()
                    {
                        return;
                    }
                    continue;
                }
                let Ok(control) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                if control == ControlRequest::Shutdown {
                    return;
                }
                let Ok((kind, payload)) = proto::encode_response(ControlResponse::Ok) else {
                    return;
                };
                if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                    return;
                }
            }
        });
        let watchdog = if answer_blocks {
            Duration::from_secs(2)
        } else {
            Duration::from_millis(300)
        };
        let mut sandbox = Sandbox::connect(from_child, to_child, None, watchdog);
        sandbox
            .activate(Activation {
                sample_rate: 48_000.0,
                max_block_frames: 512,
            })
            .expect("the stand-in activates");
        sandbox
    }

    /// One block of `frames` frames of `0.5` through `sandbox`, offline.
    fn offline_block(sandbox: &mut Sandbox, frames: usize) -> (Result<(), DeviceError>, Vec<f32>) {
        let input = vec![0.5_f32; frames];
        let mut output = vec![9.0_f32; frames];
        let mut events_out = crate::device::EventList::new();
        let answered = {
            let inputs: [&[f32]; 1] = [&input];
            let mut outputs: [&mut [f32]; 1] = [&mut output];
            let mut block = crate::device::ProcessBlock {
                frames,
                inputs: &inputs,
                key: &[],
                outputs: &mut outputs,
                events_in: &[],
                events_out: &mut events_out,
                transport: crate::device::TransportInfo::default(),
            };
            sandbox.process_offline(&mut block)
        };
        (answered, output)
    }

    /// ⛔⛔ **AN EXPORT'S BLOCK COMES BACK IN THE SAME CALL, AT ANY SIZE** —
    /// TASK-368.
    ///
    /// ▶ `process` runs one block behind and never waits, so an export — which
    /// renders as fast as the machine allows — got silence for its first block
    /// and for every block the child had not answered yet, and blocks of
    /// different sizes came back cut to the wrong length. ⚠ The plugin's delay is
    /// its own: no block is added for a pipeline that is not there.
    #[test]
    fn an_offline_block_comes_back_in_the_same_call_at_any_size() {
        within(
            "an offline render through a child",
            Duration::from_secs(5),
            || {
                let mut sandbox = a_quartering_child(32, true);
                for frames in [64, 37, 512, 1] {
                    let (answered, output) = offline_block(&mut sandbox, frames);
                    assert_eq!(answered, Ok(()), "a block of {frames} frames was refused");
                    assert_eq!(
                    output,
                    vec![0.125_f32; frames],
                    "⛔ a block of {frames} frames did not come back through the plugin in the \
                     same call"
                );
                }
                assert_eq!(
                    sandbox.state().latency(),
                    32,
                    "the delay the plugin reported with its answer was not kept"
                );
            },
        );
    }

    /// ⛔ **A PLUGIN THAT HANGS IN AN EXPORT IS WAITED FOR ONCE, NOT ON EVERY
    /// BLOCK** — a ten-minute song at ten seconds a block would never finish.
    #[test]
    fn a_plugin_that_hangs_in_an_export_is_waited_for_once() {
        within(
            "an offline render through a hung child",
            Duration::from_secs(5),
            || {
                let mut sandbox = a_quartering_child(0, false);
                let (answered, output) = offline_block(&mut sandbox, 64);
                assert!(
                    matches!(answered, Err(DeviceError::TimedOut { .. })),
                    "{answered:?}"
                );
                assert_eq!(
                    output,
                    vec![0.0; 64],
                    "a block nobody answered was not silence"
                );
                let started = std::time::Instant::now();
                let (again, _) = offline_block(&mut sandbox, 64);
                assert!(again.is_err(), "a hung plugin answered");
                assert!(
                    started.elapsed() < Duration::from_millis(100),
                    "⛔ the next block waited the watchdog out again"
                );
            },
        );
    }

    // -- TASK-368B: whose delay is whose ------------------------------------

    /// ⚠ **The block a live plugin is activated at** — `MAX_BLOCK_FRAMES` in
    /// `wavelyne-audio`, which this crate does not depend on. It is the most a
    /// callback may carry, not what one does.
    const LIVE_MAX_BLOCK: u32 = 8_192;

    /// ⛔⛔ **THE FIGURE A PROJECT RECORDS IS THE PLUGIN'S OWN — NEVER THE
    /// ACTIVATION BLOCK.**
    ///
    /// ▶ `load_device` activates a plugin at the largest block the engine may
    /// ever ask for and writes back `Device::latency_samples` — which answered
    /// the plugin's own delay PLUS that block: a 32-frame plugin went into the
    /// file as 8,224 frames, about 170 ms. On a machine without the plugin its
    /// placeholder is delayed by what the file says, so the figure has to be
    /// the plugin's.
    #[test]
    fn the_figure_a_project_records_is_the_plugins_own() {
        within(
            "the recorded figure, through a child",
            Duration::from_secs(5),
            || {
                let mut sandbox = a_quartering_child(32, true);
                sandbox
                    .activate(Activation {
                        sample_rate: 48_000.0,
                        max_block_frames: LIVE_MAX_BLOCK,
                    })
                    .expect("the stand-in activates as a live load does");
                // ⚠ One block, so the plugin's own figure arrives with an answer.
                let (answered, _) = offline_block(&mut sandbox, 64);
                assert_eq!(answered, Ok(()));
                assert_eq!(
                    Device::latency_samples(&sandbox),
                    32,
                    "⛔ the delay a project records for this plugin is not the plugin's own: the \
                     {LIVE_MAX_BLOCK}-frame activation block was added to it"
                );
            },
        );
    }

    /// ⚠ **A child that really DELAYS by what it declares** — a ring of
    /// `latency` frames per channel — so a null against its output measures the
    /// delay the voice's figure claims.
    fn a_delaying_child(latency: u32) -> Sandbox {
        let (from_child, mut child_out) = std::io::pipe().expect("a pipe");
        let (mut child_in, to_child) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let mut request = AudioMessage::default();
            let mut answer = AudioMessage::default();
            let mut outgoing = Vec::new();
            let mut rings: Vec<std::collections::VecDeque<f32>> = Vec::new();
            while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
                if kind == FrameKind::ProcessRequest {
                    if request.decode_into(&buffer).is_err() {
                        continue;
                    }
                    let frames = request.frames as usize;
                    let channels = request.channels as usize;
                    while rings.len() < channels {
                        rings.push(std::iter::repeat_n(0.0, latency as usize).collect());
                    }
                    answer.frames = request.frames;
                    answer.channels = request.channels;
                    answer.samples.clear();
                    for (channel, ring) in rings.iter_mut().enumerate().take(channels) {
                        for &sample in &request.samples[channel * frames..(channel + 1) * frames] {
                            ring.push_back(sample);
                            answer.samples.push(ring.pop_front().unwrap_or(0.0));
                        }
                    }
                    answer.latency_samples = latency;
                    answer.encode_into(&mut outgoing);
                    if proto::write_frame(&mut child_out, FrameKind::ProcessResponse, &outgoing)
                        .is_err()
                    {
                        return;
                    }
                    continue;
                }
                let Ok(control) = proto::decode_request(kind, &mut buffer) else {
                    return;
                };
                if control == ControlRequest::Shutdown {
                    return;
                }
                let Ok((kind, payload)) = proto::encode_response(ControlResponse::Ok) else {
                    return;
                };
                if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                    return;
                }
            }
        });
        Sandbox::connect(from_child, to_child, None, Duration::from_secs(2))
    }

    /// Input frame `n` of the live null's ramp: every frame its own value.
    ///
    /// ⚠ **Never repeating**, and exact in `f32` (a small multiple of 2⁻¹²): a
    /// ramp that wrapped every 97 frames lined up at every delay 97 apart, and
    /// "where does the signal come back" had seven answers.
    fn ramp(n: usize) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let value = (n as f32 + 1.0) / 4_096.0 - 0.25;
        value
    }

    /// ⛔⛔ **THE LIVE VOICE DECLARES THE DELAY ITS SIGNAL REALLY HAS** — the
    /// plugin's own, plus the ONE CALLBACK it runs behind, counted once.
    ///
    /// ▶ The block it ran behind was the ACTIVATION's — 8,192 frames — while the
    /// signal came back one callback late: 128 frames here, 480 at an ordinary
    /// 10 ms period. Every track levelled against the plugin was held back by
    /// the difference, so the plugin's own track arrived ~170 ms early against
    /// them. ⚠ A null: a ramp through the voice, found again in its output at
    /// exactly the delay the voice declares, and nowhere else.
    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn the_live_voice_declares_the_delay_its_signal_really_has() {
        const OWN: u32 = 32;
        const CALLBACK: usize = 128;
        const BLOCKS: usize = 12;
        within(
            "a live null through a child",
            Duration::from_secs(10),
            || {
                let mut sandbox = a_delaying_child(OWN);
                sandbox
                    .activate(Activation {
                        sample_rate: 48_000.0,
                        max_block_frames: LIVE_MAX_BLOCK,
                    })
                    .expect("the stand-in activates as a live load does");
                let mut voice = sandbox.take_voice().expect("a fresh sandbox has its voice");

                let mut heard = Vec::with_capacity(BLOCKS * CALLBACK);
                for block in 0..BLOCKS {
                    let input: Vec<f32> = (block * CALLBACK..(block + 1) * CALLBACK)
                        .map(ramp)
                        .collect();
                    let mut output = vec![9.0_f32; CALLBACK];
                    let mut events_out = crate::device::EventList::new();
                    {
                        let inputs: [&[f32]; 1] = [&input];
                        let mut outputs: [&mut [f32]; 1] = [&mut output];
                        let mut processed = crate::device::ProcessBlock {
                            frames: CALLBACK,
                            inputs: &inputs,
                            key: &[],
                            outputs: &mut outputs,
                            events_in: &[],
                            events_out: &mut events_out,
                            transport: crate::device::TransportInfo::default(),
                        };
                        voice.process(&mut processed);
                    }
                    heard.extend_from_slice(&output);
                    // ⚠ A callback's worth of time and then some, so the child's
                    // answer is waiting when the next callback asks — as it is at
                    // a real period. A late answer is checked for below.
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert_eq!(
                    voice.late_blocks(),
                    0,
                    "the child was late, so this run measured a dropout rather than the delay"
                );

                // ⛔ Where the ramp comes back, found by trying every delay.
                let lines_up = |delay: usize| {
                    (delay..heard.len()).all(|at| (heard[at] - ramp(at - delay)).abs() < 1e-6)
                };
                let measured: Vec<usize> = (0..BLOCKS * CALLBACK / 2)
                    .filter(|&delay| lines_up(delay))
                    .collect();
                assert_eq!(
                    measured,
                    vec![OWN as usize + CALLBACK],
                    "the ramp did not come back at one delay — the plugin's own plus one callback"
                );
                assert_eq!(
                    voice.latency_samples() as usize,
                    OWN as usize + CALLBACK,
                    "⛔ the live voice declares a delay its signal does not have: compensating it \
                 holds every other track back by the difference"
                );
            },
        );
    }

    /// ⛔ **The callback a voice runs behind is the one it SEES, and a loop
    /// wrap does not move it.** A wrap splits one callback into two pieces;
    /// a figure that followed each piece would rebuild the plan twice per
    /// repeat and empty its compensation lines each time.
    #[test]
    fn the_period_is_what_three_blocks_in_a_row_say_and_a_wrap_does_not_move_it() {
        let mut period = Period::default();
        let mut seen = |frames: u32| period.observe(frames);
        assert_eq!(seen(480), None, "one block is not a period");
        assert_eq!(seen(480), None, "two are not either");
        assert_eq!(seen(480), Some(480), "three in a row are");
        // ⚠ A loop wrap: the callback in two pieces — even two equal ones.
        assert_eq!(seen(240), None);
        assert_eq!(
            seen(240),
            None,
            "a wrap's two pieces made a period of their own"
        );
        assert_eq!(seen(480), None);
        assert_eq!(seen(480), None);
        assert_eq!(
            seen(480),
            Some(480),
            "the period after the wrap is the period"
        );
        // ⚠ A stream that reopened at a new size is followed.
        assert_eq!(seen(256), None);
        assert_eq!(seen(256), None);
        assert_eq!(seen(256), Some(256));
    }

    /// ⛔⛔ **A STREAM WHOSE CALLBACKS JITTER STILL SETTLES** — B-5 of the M2
    /// closeout review.
    ///
    /// ▶ A driver that hands 10 ms at 44.1 kHz as 440, 441, 440, 441… never
    /// makes three of one size in a row, so the period was never published:
    /// the plugin's track was levelled against its own delay alone and played
    /// a callback late for the whole session. ⚠ The figure it settles on is
    /// the LARGEST of the recent sizes — what the voice can be late by.
    #[test]
    fn a_jittering_stream_settles_on_its_largest_callback() {
        let mut period = Period::default();
        let published: Vec<u32> = (0..32)
            .filter_map(|block| period.observe(if block % 2 == 0 { 440 } else { 441 }))
            .collect();
        assert_eq!(
            published.first().copied(),
            Some(441),
            "⛔ a stream alternating 440 and 441 frames never published a period, so the \
             callback its plugin runs behind was never compensated"
        );
        assert!(
            published.iter().all(|&frames| frames == 441),
            "a jittering stream published {published:?}, not one figure"
        );
        // ⚠ And it settles promptly, not after a whole second of callbacks.
        let mut period = Period::default();
        let first = (1..=32).find(|&block| {
            period
                .observe(if block % 2 == 0 { 440 } else { 441 })
                .is_some()
        });
        assert!(
            first.is_some_and(|block| block <= 8),
            "the jittering stream took {first:?} blocks to settle"
        );
    }

    /// ⛔⛔ **JITTER AROUND A PUBLISHED PERIOD NEVER MOVES IT, AND NEITHER DOES
    /// ONE CATCH-UP CALLBACK INSIDE IT** — the review of B-5.
    ///
    /// ▶ The jitter rule republished a stream that was already steady: 1024 a
    /// callback, then 1023 and 1025 around it, published 1025 and then 1024
    /// again — and every change rebuilds the plan and empties every
    /// compensation line (`line_key` hashes the frames), a gap a producer
    /// hears. ⚠ And one 8,192-frame catch-up inside the jitter published 8,192.
    #[test]
    fn jitter_around_a_published_period_never_moves_it() {
        let published = |stream: &[u32]| -> Vec<u32> {
            let mut period = Period::default();
            stream
                .iter()
                .filter_map(|&frames| period.observe(frames))
                .collect()
        };
        let around = published(&[
            1024, 1024, 1024, 1023, 1025, 1024, 1024, 1023, 1025, 1024, 1024, 1024, 1024, 1024,
        ]);
        assert!(
            !around.is_empty() && around.iter().all(|&frames| frames == 1024),
            "⛔ jitter of a frame around a steady 1024 published {around:?} — each change \
             rebuilds the plan and empties every compensation line"
        );
        let caught_up = published(&[
            1024, 1024, 1024, 1023, 1025, 8_192, 1024, 1023, 1025, 1024, 1023, 1024, 1024, 1024,
        ]);
        assert!(
            caught_up.iter().all(|&frames| frames == 1024),
            "⛔ one catch-up callback inside the jitter was published: {caught_up:?}"
        );
        // ⚠ And a stream that really moved — to 2048-ish, sustained — is
        // followed, jitter and all.
        let moved = published(&[
            1024, 1024, 1024, 2048, 2049, 2048, 2049, 2048, 2049, 2048, 2049,
        ]);
        assert_eq!(
            moved.last().copied(),
            Some(2049),
            "a stream that moved to a new period, jittering, was not followed: {moved:?}"
        );
    }

    /// ⚠ **A single long callback in a steady stream is not the period** —
    /// the jitter rule must not publish one transient and rebuild the plan
    /// twice, once for it and once for the period coming back.
    #[test]
    fn a_single_long_callback_does_not_move_a_steady_period() {
        let mut period = Period::default();
        let mut published = Vec::new();
        for frames in [480, 480, 480, 480, 480, 480, 480, 1_024]
            .into_iter()
            .chain(std::iter::repeat_n(480, 24))
        {
            if let Some(settled) = period.observe(frames) {
                published.push(settled);
            }
        }
        assert!(
            published.iter().all(|&frames| frames == 480),
            "one long callback was published as the period: {published:?}"
        );
    }

    /// RUN A CLOSURE WITH A DEADLINE, AND FAIL RATHER THAN HANG.
    ///
    /// The split's own bug was a `join` that never returned, inside `Drop` -
    /// so the test that "failed" was whichever one happened to be last, and it
    /// took ten minutes to say so. This turns that into a named assertion in
    /// two seconds.
    ///
    /// The closure runs on its own thread and the result comes back over a
    /// channel; if the deadline passes, the thread is abandoned and the test
    /// fails with the message. Abandoning is acceptable HERE and nowhere else:
    /// the process is about to end anyway.
    fn within<T: Send + 'static>(
        what: &str,
        limit: std::time::Duration,
        body: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(body());
        });
        match rx.recv_timeout(limit) {
            Ok(value) => value,
            Err(_) => panic!(
                "`{what}` did not finish within {limit:?} - see the checkpoints above for where it \
                 stopped"
            ),
        }
    }

    /// A DISCONNECTED SANDBOX, FOR THE SPLIT'S OWN GATES.
    ///
    /// No child and no pipe - these assert the OWNERSHIP model, which is what
    /// the split is, and none of them needs a plugin to be true.
    /// ⛔ Gemini's review (2026-12-01), B-8: the 50 Hz plan rebuild asked a hosted plugin's
    /// latency through the voice's own lock, the one the audio thread `try_lock`s for every block:
    /// a rebuild that held it as a block came round silenced that block.
    #[test]
    fn a_plugin_latency_is_read_without_the_lock_the_audio_thread_takes() {
        let cell = Arc::new(VoiceCell::new());
        let mut sandbox = a_disconnected_sandbox();
        assert!(cell
            .install(sandbox.take_voice().expect("a voice"))
            .is_none());
        let (inside, entered) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let audio = {
            let cell = Arc::clone(&cell);
            std::thread::spawn(move || {
                cell.with(|_voice| {
                    let _ = inside.send(());
                    let _ = released.recv_timeout(Duration::from_secs(5));
                })
            })
        };
        entered
            .recv_timeout(Duration::from_secs(5))
            .expect("the audio thread holds the voice");
        let asked = std::time::Instant::now();
        let latency = cell.latency_samples();
        let waited = asked.elapsed();
        let _ = release.send(());
        let _ = audio.join();
        assert!(latency.is_some(), "a loaded plugin answered no latency");
        assert!(
            waited < Duration::from_millis(500),
            "the latency waited {waited:?} for the audio thread's lock"
        );
    }

    fn a_disconnected_sandbox() -> Sandbox {
        Sandbox::connect(
            std::io::empty(),
            std::io::sink(),
            None,
            std::time::Duration::from_millis(50),
        )
    }

    #[test]
    fn the_sandbox_binary_is_looked_for_beside_the_application_and_one_level_up() {
        let candidates = hostproc_candidates(Path::new("/app/target/debug/deps"));
        assert_eq!(candidates.len(), 2);
        assert!(candidates[0]
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(HOST_BINARY)));
        assert!(
            candidates[1].to_string_lossy().contains("debug"),
            "the second is where cargo puts the real binary: {:?}",
            candidates[1]
        );
    }

    #[test]
    fn a_directory_with_no_parent_still_yields_one_candidate() {
        let candidates = hostproc_candidates(Path::new("/"));
        assert_eq!(candidates.len(), 1, "{candidates:?}");
    }

    #[test]
    fn the_binary_name_carries_the_platforms_extension() {
        let candidates = sidecar_candidates(Path::new("/app"), HOST_BINARY);
        let name = candidates[0]
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if cfg!(windows) {
            assert_eq!(name, format!("{HOST_BINARY}.exe"));
        } else {
            assert_eq!(name, HOST_BINARY);
        }
    }
}
