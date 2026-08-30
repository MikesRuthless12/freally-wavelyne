//! ⛔ **The supervisor: one process per plugin instance** — TASK-067, FR-042.
//!
//! ⛔ **What this module is for, in one sentence:** somebody else's code runs in
//! somebody else's process, and when it dies the transport keeps rolling and the
//! card greys out with its name on it.
//!
//! ## The three rules, and how each is kept
//!
//! 1. ⛔ **A crash is never a lost project and never a stopped transport.** The
//!    only thing a dead sandbox can do to Ronin is close a pipe, and a closed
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
//! `ronin_audio::player` runs clips ahead. Every out-of-process host resolves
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
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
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

/// The environment variable that overrides where `ronin-hostproc` is found.
///
/// ⚠ For the test harness and for a developer running out of `target/debug`,
/// where the sandbox binary is beside the test rather than beside the
/// application. ⛔ Read once, at spawn, and never written by Ronin.
pub const HOSTPROC_ENV: &str = "RONIN_HOSTPROC";

/// A plugin instance, in a process of its own.
pub struct Sandbox {
    child: Option<Child>,
    writer: Option<SyncSender<Outbound>>,
    returned: Receiver<Vec<u8>>,
    control: Receiver<Result<ControlResponse, ProtoError>>,
    audio: Receiver<AudioMessage>,
    threads: Vec<JoinHandle<()>>,

    descriptor: DeviceDescriptor,
    params: Vec<ParamInfo>,
    layout: BusLayout,
    plugin_latency: u32,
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
    request: AudioMessage,
    active: bool,
    fault: Option<DeviceError>,
    outstanding: bool,
    watchdog: Duration,
    dropped_blocks: u64,
    late_blocks: u64,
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
    /// [`DeviceError::NotFound`] when `ronin-hostproc` itself is missing —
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
        let mut child = Command::new(&binary)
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
            .name("ronin-sandbox-read".to_owned())
            .spawn(move || read_loop(from_child, &control_tx, &audio_tx))
            .ok();

        let writer = thread::Builder::new()
            .name("ronin-sandbox-write".to_owned())
            .spawn(move || write_loop(to_child, &write_rx, &return_tx))
            .ok();

        Self {
            child,
            writer: Some(write_tx),
            returned,
            control,
            audio,
            threads: [reader, writer].into_iter().flatten().collect(),
            descriptor: placeholder_descriptor(),
            params: Vec::new(),
            layout: BusLayout::default(),
            plugin_latency: 0,
            block_frames: 0,
            sample_rate: None,
            values: HashMap::new(),
            request: AudioMessage::default(),
            active: false,
            fault: None,
            outstanding: false,
            watchdog,
            dropped_blocks: 0,
            late_blocks: 0,
        }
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
                self.plugin_latency = latency_samples;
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
                self.late_blocks = self.late_blocks.saturating_add(1);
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
    /// `ronin_audio`'s xrun counter is on the screen. A plugin that cannot keep
    /// up produces a number, not a mystery.
    #[must_use]
    pub fn dropped_blocks(&self) -> u64 {
        self.dropped_blocks
    }

    /// ⛔ **How many blocks the child had not answered in time**, ever.
    #[must_use]
    pub fn late_blocks(&self) -> u64 {
        self.late_blocks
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
        let activation = (self.active && self.block_frames > 0).then(|| Activation {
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
        fresh.dropped_blocks = self.dropped_blocks;
        fresh.late_blocks = self.late_blocks;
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
        // ⛔ Dropping the sender is what ends the writer thread, which closes
        // the child's stdin, which is what a well-behaved child exits on.
        self.writer = None;

        // ⛔ **The threads are joined BEFORE the child is waited on.** The
        // writer thread owns the child's stdin, so until it has ended the pipe
        // is still open — and a `try_wait` before that always answered
        // `Ok(None)`, so **every unload was a `TerminateProcess`**. A plugin
        // killed that way never writes its preferences and never releases a
        // licence seat, and the `Shutdown` frame queued above was often killed
        // before it had been written.
        for handle in self.threads.drain(..) {
            let _ = handle.join();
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
                self.active = true;
                self.block_frames = activation.max_block_frames;
                self.sample_rate = Some(activation.sample_rate);
                // ⚠ Drain anything the previous activation left in flight.
                while self.audio.try_recv().is_ok() {}
                self.outstanding = false;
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
        if self.active {
            let _ = self.control(&ControlRequest::Deactivate);
            self.active = false;
            self.outstanding = false;
        }
    }

    fn is_active(&self) -> bool {
        self.active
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
        self.plugin_latency.saturating_add(self.block_frames)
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

    fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
        if self.fault.is_some() || !self.active {
            block.silence_outputs();
            return;
        }

        // 1. The previous block's answer, if it has arrived.
        if self.outstanding {
            match self.audio.try_recv() {
                Ok(response) => {
                    self.plugin_latency = response.latency_samples;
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
                    self.fault = Some(DeviceError::Crashed(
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
                self.fault = Some(DeviceError::Crashed("the sandbox went away".to_owned()));
            }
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
pub const HOST_BINARY: &str = "ronin-hostproc";

/// ⛔ **The name of the sandbox binary on this platform.**
const HOSTPROC_NAME: &str = if cfg!(windows) {
    "ronin-hostproc.exe"
} else {
    "ronin-hostproc"
};

/// Where `ronin-hostproc` could be, given a directory to start from.
///
/// ⚠ **Two places, and the second is not a fallback for a broken install.**
/// Beside the application is where the bundler puts it. One level *up* is where
/// `cargo` puts it relative to a test or example binary, which live in
/// `target/<profile>/deps/` — so the seam test in `ronin-hostproc/tests/` finds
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

/// ⛔ **Where `ronin-hostproc` is.**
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
        identity: ronin_project::track::PluginIdentity {
            uid: String::new(),
            name: String::new(),
            vendor: String::new(),
            version: String::new(),
        },
        format: crate::device::PluginFormat::Clap,
        path: String::new(),
        domain: ronin_project::track::Domain::Audio,
        has_editor: false,
        what_it_is: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
