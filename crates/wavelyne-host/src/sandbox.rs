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
//! 3. ⛔ **`process` neither blocks nor allocates in the steady state.** It
//!    reads the *previous* block's answer from a bounded channel with
//!    `try_recv`, writes this block's request to a bounded channel with
//!    `try_send`, and takes its scratch from a pool the writer thread refills.
//!    Every one of those three is non-blocking by construction, so a sandbox
//!    that has stopped answering costs one device's silence and nothing else.
//!
//! ## ⛔ One block behind, and why the number is told the truth
//!
//! A hosted plugin is a *transform*: its input does not exist until the block
//! before it has been rendered, so it cannot be run ahead the way
//! `wavelyne_audio::player` runs clips ahead. Every out-of-process host resolves
//! that the same way and so does this one — the plugin runs **one block
//! behind**.
//!
//! ⛔ **That block is added to the latency this device reports.**
//! [`Sandbox::latency_samples`] answers *the plugin's own latency plus the block
//! size*, because that is what the signal actually experiences. A host that
//! reported only the plugin's number would compensate for a delay smaller than
//! the one it created, and TASK-072's null test — the same signal through the
//! plugin and around it, cancelling to silence — is what would catch it.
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
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::device::{
    Activation, BusLayout, Device, DeviceDescriptor, DeviceError, ParamId, ParamInfo, ProcessBlock,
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
    /// ⛔ **The block being sent, reused.**
    ///
    /// ⚠ It was a fresh `AudioMessage` per block, which allocated its `events`
    /// and its `samples` ninety-four times a second on the thread that feeds
    /// the audio thread — while this module's own header claimed `process`
    /// "neither blocks nor allocates in the steady state". Reusing it is what
    /// makes that sentence true.
    /// ⛔⛔ **THE AUDIO HALF, UNTIL SOMEBODY TAKES IT.**
    ///
    /// ⚠ **`Some` means this sandbox is still processing its own blocks**, which
    /// is what every existing caller and every existing test expects. `None`
    /// means [`Self::take_voice`] handed it to the audio thread, and `process`
    /// here answers silence — because the plugin is running somewhere else.
    voice: Option<SandboxVoice>,
    /// ⚠ Shared with the voice. See [`SandboxState`].
    state: Arc<SandboxState>,
    /// ⚠ The control half's own fault. The voice keeps its own; `state.faulted`
    /// is the union of the two.
    fault: Option<DeviceError>,
    watchdog: Duration,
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
    faulted: AtomicBool,
    /// ⛔ **The block this design runs behind**, republished on activation.
    ///
    /// ⚠ **Shared rather than held by the control half alone**, because both
    /// halves now have to answer the same latency question: the control half for
    /// the project write-back, and the VOICE for the render plan that runs it.
    /// Two copies of one number is two answers that drift, and the drift here is
    /// a null test that does not cancel.
    block: AtomicU32,
}

impl Default for SandboxState {
    fn default() -> Self {
        Self {
            active: AtomicBool::new(false),
            latency: AtomicU32::new(0),
            faulted: AtomicBool::new(false),
            block: AtomicU32::new(0),
        }
    }
}

impl SandboxState {
    /// Whether the plugin has been activated.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    /// ⛔ **What the signal really experiences**: the plugin's own delay PLUS
    /// the block this design runs behind.
    ///
    /// ⚠ Reporting only the first number is a null test that does not cancel —
    /// see the module header.
    #[must_use]
    pub fn total_latency(&self) -> u32 {
        self.latency()
            .saturating_add(self.block.load(Ordering::Relaxed))
    }

    /// The latency the plugin last reported, in samples.
    #[must_use]
    pub fn latency(&self) -> u32 {
        self.latency.load(Ordering::Relaxed)
    }

    /// ⚠ **Whether either half has faulted.** The *message* stays with the half
    /// that produced it — carrying a `String` across would mean allocating on
    /// the audio thread to report that something went wrong on it.
    #[must_use]
    pub fn is_faulted(&self) -> bool {
        self.faulted.load(Ordering::Relaxed)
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
    /// The block being sent, reused — see [`Sandbox::request`]'s note.
    request: AudioMessage,
    outstanding: bool,
    dropped_blocks: u64,
    late_blocks: u64,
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
        }
    }

    /// ⛔ **Put a voice in.** Off the audio thread. Answers whatever was there.
    pub fn install(&self, voice: SandboxVoice) -> Option<SandboxVoice> {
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
        match self.voice.lock() {
            Ok(held) => held.as_ref().map(SandboxVoice::latency_samples),
            Err(poisoned) => poisoned
                .into_inner()
                .as_ref()
                .map(SandboxVoice::latency_samples),
        }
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
    /// ⛔ **Neither blocks nor allocates in the steady state.** The request
    /// message and the payload buffer are both reused — the buffer comes back
    /// from the writer thread through `returned` — and a full pipe is a counted
    /// dropped block rather than a wait.
    pub fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
        if self.fault.is_some() || !self.state.is_active() {
            block.silence_outputs();
            return;
        }

        // 1. The previous block's answer, if it has arrived.
        if self.outstanding {
            match self.audio.try_recv() {
                Ok(response) => {
                    // ⚠ Published for the control half, which is what reports
                    // latency to the project and to PDC.
                    self.state
                        .latency
                        .store(response.latency_samples, Ordering::Relaxed);
                    write_response(&response, block);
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

        // 2. This block's request. ⛔ Into the message this device already owns
        // and into a payload buffer the writer thread handed back, so a steady
        // state costs no allocation at all.
        let mut payload = self.returned.try_recv().unwrap_or_default();
        let message = &mut self.request;
        message.frames = u32::try_from(block.frames).unwrap_or(0);
        message.channels = u32::try_from(block.inputs.len())
            .unwrap_or(0)
            .min(MAX_WIRE_CHANNELS);
        message.transport = block.transport;
        message.latency_samples = 0;
        message.events.clear();
        message.events.extend_from_slice(block.events_in);
        message.samples.clear();
        let frames = message.frames as usize;
        for channel in block.inputs.iter().take(message.channels as usize) {
            let end = frames.min(channel.len());
            message.samples.extend_from_slice(&channel[..end]);
            message
                .samples
                .resize(message.samples.len() + (frames - end), 0.0);
        }
        message.encode_into(&mut payload);

        let Some(writer) = self.writer.as_ref() else {
            return;
        };
        match writer.try_send(Outbound {
            kind: FrameKind::ProcessRequest,
            payload,
        }) {
            Ok(()) => self.outstanding = true,
            Err(TrySendError::Full(_)) => {
                self.dropped_blocks = self.dropped_blocks.saturating_add(1);
            }
            Err(TrySendError::Disconnected(_)) => {
                self.faulted(DeviceError::Crashed("the sandbox went away".to_owned()));
            }
        }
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

    /// ⛔ **What the signal really experiences through this plugin**, in frames
    /// — the same number [`Sandbox::latency_samples`] reports, from the same
    /// atomics.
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
        self.state.faulted.store(true, Ordering::Relaxed);
        self.fault = Some(error);
    }
}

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
        let mut command = Command::new(&binary);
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

        let mut sandbox = Self::connect(stdout, stdin, Some(child), watchdog);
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

        let reader = thread::Builder::new()
            .name("wavelyne-sandbox-read".to_owned())
            .spawn(move || read_loop(from_child, &control_tx, &audio_tx))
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
                request: AudioMessage::default(),
                outstanding: false,
                dropped_blocks: 0,
                late_blocks: 0,
                fault: None,
                state: Arc::clone(&state),
            }),
            state,
            fault: None,
            watchdog,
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

    /// Ask the child to open a plugin, and take everything it answers with.
    fn load(
        &mut self,
        format: crate::device::PluginFormat,
        path: &Path,
        uid: &str,
    ) -> Result<(), DeviceError> {
        let response = self.control(&ControlRequest::Load {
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
    fn control(&mut self, request: &ControlRequest) -> Result<ControlResponse, DeviceError> {
        if let Some(fault) = self.fault.clone() {
            return Err(fault);
        }
        let payload = proto::encode_control(request)
            .map_err(|error| DeviceError::Crashed(error.to_string()))?;
        self.send(FrameKind::ControlRequest, payload)?;

        // ⛔ **Anything already waiting is drained first.**
        //
        // ⛔ The sandbox answers a malformed *block* on the CONTROL channel —
        // it has no other way to say so — and this is a strict send-then-receive
        // pair. An unsolicited frame therefore offset every later exchange by
        // one: the next `save_state` received the stale `Failed`, latched
        // `Crashed`, and the plugin's state was dropped from the saved project.
        // ⚠ Draining is right rather than lossy: what is drained is by
        // definition an answer to a request nobody is waiting for.
        while let Ok(stale) = self.control.try_recv() {
            if let Ok(ControlResponse::Failed { message }) = stale {
                // ⚠ Not silent. It is a real failure about a real block, and
                // the counter is what a producer sees.
                if let Some(voice) = self.voice.as_mut() {
                    voice.late_blocks = voice.late_blocks.saturating_add(1);
                }
                let _ = message;
            }
        }

        match self.control.recv_timeout(self.watchdog) {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(error)) => Err(self.record(DeviceError::Crashed(error.to_string()))),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(self.record(DeviceError::TimedOut {
                millis: self.watchdog.as_millis().min(u128::from(u64::MAX)) as u64,
            })),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(self.record(DeviceError::Crashed(
                "the sandbox closed the connection".to_owned(),
            ))),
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
    /// that happened to work would be a card that flickers.
    fn record(&mut self, error: DeviceError) -> DeviceError {
        if self.fault.is_none() {
            self.fault = Some(error.clone());
        }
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
        match self.control(&ControlRequest::OpenEditor { parent })? {
            ControlResponse::EditorOpened { width, height } => Ok((width, height)),
            ControlResponse::Failed { message } => Err(DeviceError::Crashed(message)),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    /// Hide the plugin's own window.
    ///
    /// # Errors
    /// Whatever the sandbox reports.
    pub fn close_editor(&mut self) -> Result<(), DeviceError> {
        self.control(&ControlRequest::CloseEditor).map(|_| ())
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
        match self.control(&ControlRequest::Ping)? {
            ControlResponse::Pong => Ok(()),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    /// The rate the device was last activated at, or 48 kHz if it never was.
    fn last_sample_rate(&self) -> f64 {
        self.sample_rate.unwrap_or(48_000.0)
    }

    /// Close the pipes and wait for the child.
    ///
    /// ⚠ Idempotent, and it is called from [`Drop`] as well as by hand: a
    /// sandbox left running after its device is removed is a plugin's window
    /// still on the screen and a core still busy.
    pub fn shutdown(&mut self) {
        if self.writer.is_some() && self.fault.is_none() {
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

        // ⛔ **The threads are joined BEFORE the child is waited on.** The
        // writer thread owns the child's stdin, so until it has ended the pipe
        // is still open — and a `try_wait` before that always answered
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
            for handle in self.threads.drain(..) {
                let _ = handle.join();
            }
        }

        if let Some(mut child) = self.child.take() {
            // ⚠ Now the pipe really is closed, so give it a moment to go on its
            // own before insisting. ⛔ A plugin's message loop that ignores a
            // closed stdin still has to be killed — a process nobody can see is
            // worse than an ungraceful exit — but it is the last resort rather
            // than the only one.
            let deadline = std::time::Instant::now() + SHUTDOWN_GRACE;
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
        match self.control(&ControlRequest::Activate { activation })? {
            ControlResponse::Ok => {
                self.block_frames = activation.max_block_frames;
                // ⛔ Published where the VOICE can read it too — see
                // `SandboxState::block`.
                self.state
                    .block
                    .store(activation.max_block_frames, Ordering::Relaxed);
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
            let _ = self.control(&ControlRequest::Deactivate);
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
        self.control(&ControlRequest::SetParam {
            id,
            normalized: clamped,
        })?;
        self.values.insert(id, clamped);
        Ok(())
    }

    fn format_param(&mut self, id: ParamId, normalized: f64) -> Option<String> {
        match self.control(&ControlRequest::FormatParam { id, normalized }) {
            Ok(ControlResponse::ParamText { text }) => text,
            // ⚠ A failure here is not worth a card going grey — the caller
            // formats the plain value with its unit and the producer sees a
            // number rather than a blank. The fault, if there was one, is
            // already recorded by `control`.
            _ => None,
        }
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ The plugin's own delay PLUS the block this design runs behind. See
        // the module header: reporting only the first number is a null test
        // that does not cancel.
        // ⚠ Read from the shared state, which the VOICE republishes every
        // block — a plugin may change its latency at any time, and the number
        // that matters is the one it last reported while running.
        self.state.total_latency()
    }

    fn bus_layout(&self) -> &BusLayout {
        &self.layout
    }

    fn set_bus_layout(&mut self, layout: &BusLayout) -> Result<(), DeviceError> {
        match self.control(&ControlRequest::SetBusLayout {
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
        match self.control(&ControlRequest::SaveState)? {
            ControlResponse::State { state } => {
                // ⛔ Bounded on the way IN as well as on the way out. The blob
                // came from somebody else's code.
                if state.len() > crate::device::MAX_STATE_BYTES {
                    return Err(DeviceError::StateTooLarge { got: state.len() });
                }
                Ok(state)
            }
            ControlResponse::Failed { message } => Err(DeviceError::Crashed(message)),
            other => Err(DeviceError::Crashed(format!("{other:?}"))),
        }
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError> {
        if state.len() > crate::device::MAX_STATE_BYTES {
            return Err(DeviceError::StateTooLarge { got: state.len() });
        }
        match self.control(&ControlRequest::LoadState {
            state: state.to_vec(),
        })? {
            ControlResponse::Ok => Ok(()),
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
        let end = frames.min(channel.len());
        match response.channel(index) {
            Some(source) => {
                let copied = end.min(source.len());
                channel[..copied].copy_from_slice(&source[..copied]);
                channel[copied..end].fill(0.0);
            }
            None => channel[..end].fill(0.0),
        }
    }
    for event in &response.events {
        block.events_out.push(*event);
    }
}

/// The reader thread: one frame at a time, routed by kind.
fn read_loop(
    mut source: impl Read,
    control: &mpsc::Sender<Result<ControlResponse, ProtoError>>,
    audio: &SyncSender<AudioMessage>,
) {
    let mut buffer = Vec::new();
    let mut message = AudioMessage::default();
    loop {
        match proto::read_frame(&mut source, &mut buffer) {
            Ok(FrameKind::ControlResponse) => {
                let decoded = proto::decode_control::<ControlResponse>(&buffer);
                if control.send(decoded).is_err() {
                    return;
                }
            }
            Ok(FrameKind::ProcessResponse) => {
                if message.decode_into(&buffer).is_ok() {
                    // ⚠ `try_send`, not `send`. A reader thread that blocks on a
                    // full queue is a reader thread that stops noticing the pipe
                    // has closed, which is the one thing it is for.
                    let _ = audio.try_send(message.clone());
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

/// ⛔ **The name of the sandbox binary on this platform.**
const HOSTPROC_NAME: &str = if cfg!(windows) {
    "wavelyne-hostproc.exe"
} else {
    "wavelyne-hostproc"
};

/// Where `wavelyne-hostproc` could be, given a directory to start from.
///
/// ⚠ **Two places, and the second is not a fallback for a broken install.**
/// Beside the application is where the bundler puts it. One level *up* is where
/// `cargo` puts it relative to a test or example binary, which live in
/// `target/<profile>/deps/` — so the seam test in `wavelyne-hostproc/tests/` finds
/// the real binary without an environment variable, and a test that needs an
/// environment variable to find the thing it is testing is a test that quietly
/// stops testing it.
#[must_use]
pub fn hostproc_candidates(directory: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![directory.join(HOSTPROC_NAME)];
    if let Some(parent) = directory.parent() {
        candidates.push(parent.join(HOSTPROC_NAME));
    }
    candidates
}

/// ⛔ **Where `wavelyne-hostproc` is.**
///
/// ⚠ [`HOSTPROC_ENV`] wins outright when it is set — that is what a
/// conformance run and a packaged layout that moved the binary both need.
///
/// # Errors
/// [`DeviceError::NotFound`] when this process cannot say where it is, which is
/// a broken installation rather than a broken plugin.
pub fn hostproc_binary() -> Result<PathBuf, DeviceError> {
    if let Some(override_path) = std::env::var_os(HOSTPROC_ENV) {
        return Ok(PathBuf::from(override_path));
    }
    let exe = std::env::current_exe()
        .map_err(|error| DeviceError::NotFound(format!("current executable: {error}")))?;
    let directory = exe
        .parent()
        .ok_or_else(|| DeviceError::NotFound("the executable has no directory".to_owned()))?;
    let candidates = hostproc_candidates(directory);
    Ok(candidates
        .iter()
        .find(|candidate| candidate.exists())
        .cloned()
        // ⚠ The first candidate, so the error names where a shipped
        // application would have looked rather than where a test would.
        .unwrap_or_else(|| candidates[0].clone()))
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
                // And `latency_samples` adds the block this design runs behind.
                assert!(sandbox.latency_samples() >= 512);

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
        assert!(candidates[0].ends_with(HOSTPROC_NAME));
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
        if cfg!(windows) {
            assert!(HOSTPROC_NAME.ends_with(".exe"));
        } else {
            assert!(!HOSTPROC_NAME.contains('.'));
        }
    }
}
