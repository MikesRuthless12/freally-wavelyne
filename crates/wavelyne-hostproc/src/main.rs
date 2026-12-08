//! ⛔ **`wavelyne-hostproc` — one process per hosted plugin instance.** TASK-067.
//!
//! ⛔ **This binary is the only place in the product that can load somebody
//! else's shared library**, and that is a property of the build rather than a
//! rule: everything that can `dlopen` a plugin sits behind `wavelyne-host`'s
//! `hosting` feature, and this is the only crate that turns it on. The
//! application a producer runs is built from `src-tauri`, which does not.
//!
//! ## What it does
//!
//! It reads frames from **standard input** and writes them to **standard
//! output** ([`wavelyne_host::proto`]), and it does nothing else. There is no
//! window of its own, no file it opens, no socket. One plugin lives here for as
//! long as the device does.
//!
//! ⛔ **The pipe closing is the exit signal**, and that is deliberate on both
//! sides: if Wavelyne dies, this process's `stdin` reaches end-of-file and it goes
//! away. There is no orphaned sandbox holding an audio device open after the
//! DAW has gone.
//!
//! ## ⛔ What a crash here costs
//!
//! FR-042: *"a crash in a sandbox is a greyed-out device with a Reload button.
//! It never takes the transport, the project or the session down."* Nothing in
//! this file is what keeps that promise — the promise is kept by this being a
//! **separate process at all**. What this file must do is not make the crash
//! *worse*: it never blocks forever, it never grows a buffer from a number
//! somebody else chose, and it answers every request with something.
//!
//! ⚠ **`stderr` is inherited**, so a plugin's own noise reaches the terminal a
//! developer is watching and is not silently swallowed. It is never parsed.

use std::io::{Read, Write};
use std::path::PathBuf;

use wavelyne_host::clap::ClapDevice;
use wavelyne_host::device::{
    copy_padded, Activation, BusLayout, Device, DeviceError, EventList, PluginFormat, ProcessBlock,
    TransportInfo,
};
use wavelyne_host::proto::{
    self, AudioMessage, ControlRequest, ControlResponse, FrameKind, ProtoError, MAX_WIRE_CHANNELS,
};
use wavelyne_host::scan::Description;
use wavelyne_host::vst3::Vst3Device;

/// ⛔ **The loaded plugin, by format.**
///
/// ⚠ **An enum rather than `Box<dyn Device>`, and the reason is the editor.**
/// Only a *hosted* device has a native window to parent: a stock device's
/// editor is drawn by the front end and has no handle at all. Putting
/// `open_editor(parent: u64)` on [`Device`] would put a native window handle in
/// the signature of every stock effect Phase 7 writes. Keeping the concrete
/// type here means the sandbox can call the real thing, and downcasting — which
/// would need `Any` on the trait, a reflection hole in the one interface the
/// whole product shares — is not needed.
enum Hosted {
    /// A CLAP, over `clack-host`.
    Clap(ClapDevice),
    /// A VST 3, over the `vst3` bindings.
    Vst3(Vst3Device),
    /// ⚠ **A stand-in, for the tests alone** — no plugin is on a CI runner, and
    /// the protocol still has to be driven with a state of whatever size a gate
    /// needs (H1, item 2).
    #[cfg(test)]
    Fake(Box<dyn Device>),
}

impl Hosted {
    /// The plugin as the one interface.
    fn device(&mut self) -> &mut dyn Device {
        match self {
            Self::Clap(device) => device,
            Self::Vst3(device) => device,
            #[cfg(test)]
            Self::Fake(device) => device.as_mut(),
        }
    }

    /// The plugin as the one interface, borrowed shared.
    fn device_ref(&self) -> &dyn Device {
        match self {
            Self::Clap(device) => device,
            Self::Vst3(device) => device,
            #[cfg(test)]
            Self::Fake(device) => device.as_ref(),
        }
    }

    /// Show the plugin's own window, and answer with the size it asked to be.
    fn open_editor(&mut self, parent: u64) -> Result<(i32, i32), DeviceError> {
        match self {
            Self::Clap(device) => device.open_editor(parent),
            Self::Vst3(device) => device.open_editor(parent),
            #[cfg(test)]
            Self::Fake(_) => Err(DeviceError::NoEditor("a stand-in has no window".to_owned())),
        }
    }

    /// Hide it.
    fn close_editor(&mut self) {
        match self {
            Self::Clap(device) => device.close_editor(),
            Self::Vst3(device) => device.close_editor(),
            #[cfg(test)]
            Self::Fake(_) => {}
        }
    }

    /// ⛔⛔ **WHETHER IT RENDERS OFFLINE — AN EXPORT** (TASK-368): a VST 3
    /// reads it at its next activation, a CLAP is told at once.
    ///
    /// ⛔ **A CLAP is told through its `render` extension** — TASK-368B. ▶ This
    /// arm refused every CLAP (*"not told it renders offline in this build"*)
    /// because `wavelyne-host` built `clack-extensions` without `render`. ⚠ A
    /// CLAP that DECLINES is refused by name, and the supervisor's export then
    /// renders it in its real-time mode — exactly as it sounds live.
    fn set_offline(&mut self, offline: bool) -> Result<(), String> {
        match self {
            Self::Vst3(device) => {
                device.set_offline(offline);
                Ok(())
            }
            Self::Clap(device) => {
                if device.set_offline(offline) {
                    Ok(())
                } else {
                    Err(format!(
                        "{} declined to change its render mode",
                        device.descriptor().identity.name
                    ))
                }
            }
            #[cfg(test)]
            Self::Fake(_) => Ok(()),
        }
    }
}

/// Everything one sandbox is holding.
struct Sandboxed {
    device: Option<Hosted>,
    /// The plugin's input channels for this block, planar.
    inputs: Vec<Vec<f32>>,
    /// ⛔ **The plugin's side-chain channels for this block** — TASK-361H.
    /// Empty for a plugin with no side-chain input.
    key: Vec<Vec<f32>>,
    /// The plugin's output channels for this block, planar.
    outputs: Vec<Vec<f32>>,
    /// What the device produced, encoded on the way back.
    events_out: EventList,
    /// Reused between blocks so the steady state allocates nothing.
    request: AudioMessage,
    response: AudioMessage,
    /// The native window the editor was parented to, if it is open.
    editor_parent: Option<u64>,
    /// ⛔⛔ **THE WINDOW THE PLUGIN DRAWS INTO, AND THIS PROCESS OWNS IT** —
    /// TASK-100.
    ///
    /// ▶ **Wavelyne used to hand over its OWN window handle.** The view attached to
    /// it perfectly and never painted, because nothing pumped it — and because
    /// that window belongs to another process, Windows attached the two input
    /// queues and the DAW froze. ⚠ Made on first open and kept, so closing and
    /// reopening an editor does not churn a window class.
    ///
    /// ⚠ **`#[cfg(windows)]` alone, here and at every use of this field.**
    /// `hosting` is `wavelyne-host`'s feature, not this crate's, so
    /// `feature = "hosting"` here is always FALSE — which is why the sandbox's
    /// own window was never substituted and the plugin was still handed `0x0`.
    /// This binary is the only one that turns `hosting` on, so being on Windows
    /// is the whole condition.
    #[cfg(windows)]
    window: Option<wavelyne_host::hostwindow::PluginWindow>,
}

impl Sandboxed {
    fn new() -> Self {
        Self {
            device: None,
            inputs: Vec::new(),
            key: Vec::new(),
            outputs: Vec::new(),
            events_out: EventList::new(),
            request: AudioMessage::default(),
            response: AudioMessage::default(),
            editor_parent: None,
            // ⚠ `windows` alone — see the note on `Sandboxed::window`.
            #[cfg(windows)]
            window: None,
        }
    }

    /// Open a plugin of either format.
    fn load(&mut self, format: PluginFormat, path: &str, uid: &str) -> ControlResponse {
        let path = PathBuf::from(path);
        let opened: Result<Hosted, DeviceError> = match format {
            PluginFormat::Clap => ClapDevice::open(&path, uid).map(Hosted::Clap),
            PluginFormat::Vst3 => Vst3Device::open(&path, uid).map(Hosted::Vst3),
            // ⛔ A stock device is Wavelyne's own code and runs in Wavelyne's own
            // process — Phase 7. Asking a sandbox for one is a bug in the
            // caller, and saying so is better than loading nothing quietly.
            PluginFormat::Stock => Err(DeviceError::NotLoadable {
                path: path.display().to_string(),
                reason: "a stock device does not run in a sandbox".to_owned(),
            }),
        };
        match opened {
            Ok(device) => {
                let response = describe(device.device_ref());
                self.device = Some(device);
                response
            }
            Err(error) => ControlResponse::Failed {
                message: error.to_string(),
            },
        }
    }

    /// Make the block buffers an activation needs.
    fn allocate(&mut self, activation: Activation) {
        let frames = activation.max_block_frames as usize;
        let layout = self
            .device
            .as_ref()
            .map_or_else(BusLayout::default, |hosted| {
                hosted.device_ref().bus_layout().clone()
            });
        let inputs = usize::from(layout.main_input_channels()).min(MAX_WIRE_CHANNELS as usize);
        let outputs = usize::from(layout.main_output_channels()).min(MAX_WIRE_CHANNELS as usize);
        // ⛔ TASK-361H: the side chain the plugin takes, beside its signal —
        // bounded so the two together still fit the stack array `process`
        // builds them into.
        let key = usize::from(layout.key_input_channels()).min(MAX_WIRE_CHANNELS as usize - inputs);
        self.inputs = vec![vec![0.0; frames]; inputs];
        self.key = vec![vec![0.0; frames]; key];
        self.outputs = vec![vec![0.0; frames]; outputs];
    }

    /// Carry out one control request.
    fn control(&mut self, request: ControlRequest) -> Option<ControlResponse> {
        match request {
            ControlRequest::Load { format, path, uid } => Some(self.load(format, &path, &uid)),
            ControlRequest::Activate { activation } => {
                let Some(hosted) = self.device.as_mut() else {
                    return Some(failed("no plugin is loaded"));
                };
                match hosted.device().activate(activation) {
                    Ok(()) => {
                        self.allocate(activation);
                        Some(ControlResponse::Ok)
                    }
                    Err(error) => Some(ControlResponse::Failed {
                        message: error.to_string(),
                    }),
                }
            }
            ControlRequest::SetOffline { offline } => {
                let Some(hosted) = self.device.as_mut() else {
                    return Some(failed("no plugin is loaded"));
                };
                Some(match hosted.set_offline(offline) {
                    Ok(()) => ControlResponse::Ok,
                    Err(message) => ControlResponse::Failed { message },
                })
            }
            ControlRequest::Deactivate => {
                if let Some(hosted) = self.device.as_mut() {
                    hosted.device().deactivate();
                }
                Some(ControlResponse::Ok)
            }
            ControlRequest::SetParam { id, normalized } => {
                let Some(hosted) = self.device.as_mut() else {
                    return Some(failed("no plugin is loaded"));
                };
                Some(match hosted.device().set_param(id, normalized) {
                    Ok(()) => ControlResponse::Ok,
                    Err(error) => ControlResponse::Failed {
                        message: error.to_string(),
                    },
                })
            }
            ControlRequest::FormatParam { id, normalized } => {
                let text = self
                    .device
                    .as_mut()
                    .and_then(|hosted| hosted.device().format_param(id, normalized));
                Some(ControlResponse::ParamText { text })
            }
            ControlRequest::SaveState => {
                let Some(hosted) = self.device.as_mut() else {
                    return Some(failed("no plugin is loaded"));
                };
                Some(match hosted.device().save_state() {
                    // ⛔ H1, review item 2: a state past the limit is REFUSED BY
                    // NAME, and the sandbox carries on — `proto::encode_response`
                    // makes the same refusal if one ever gets this far.
                    Ok(state) if state.len() > wavelyne_host::device::MAX_STATE_BYTES => {
                        ControlResponse::StateTooLarge {
                            got: state.len() as u64,
                        }
                    }
                    Ok(state) => ControlResponse::State { state },
                    Err(DeviceError::StateTooLarge { got }) => {
                        ControlResponse::StateTooLarge { got: got as u64 }
                    }
                    Err(error) => ControlResponse::Failed {
                        message: error.to_string(),
                    },
                })
            }
            ControlRequest::LoadState { state } => {
                let Some(hosted) = self.device.as_mut() else {
                    return Some(failed("no plugin is loaded"));
                };
                Some(match hosted.device().load_state(&state) {
                    Ok(()) => ControlResponse::Ok,
                    Err(error) => ControlResponse::Failed {
                        message: error.to_string(),
                    },
                })
            }
            ControlRequest::SetBusLayout { layout } => {
                let Some(hosted) = self.device.as_mut() else {
                    return Some(failed("no plugin is loaded"));
                };
                Some(match hosted.device().set_bus_layout(&layout) {
                    Ok(()) => ControlResponse::Ok,
                    Err(error) => ControlResponse::Failed {
                        message: error.to_string(),
                    },
                })
            }
            ControlRequest::OpenEditor { parent } => {
                // ⚠ **`parent` is ignored on Windows and that is the fix.** The
                // host no longer chooses where a plugin draws; the sandbox owns
                // the window, so a plugin can never take the DAW's input queue.
                self.editor_parent = Some(parent);
                Some(self.open_editor(parent))
            }
            ControlRequest::CloseEditor => {
                self.close_editor();
                self.editor_parent = None;
                // ⚠ **Hidden, not destroyed.** The plugin may still hold the
                // view; taking its window away underneath it is how a host
                // crashes a plugin on close.
                // ⚠ `windows` alone — see the note on `Sandboxed::window`.
                #[cfg(windows)]
                if let Some(window) = self.window.as_ref() {
                    window.hide();
                }
                Some(ControlResponse::Ok)
            }
            ControlRequest::Ping => Some(ControlResponse::Pong),
            // ⛔ `None` ends the loop, which closes the pipes, which is what the
            // supervisor is waiting on.
            ControlRequest::Shutdown => None,
        }
    }

    /// Show the plugin's own window — TASK-071's other half, TASK-100's whole.
    #[allow(unused_variables)]
    fn open_editor(&mut self, parent: u64) -> ControlResponse {
        // ⛔⛔ **INTO A WINDOW THIS PROCESS OWNS AND PUMPS.**
        // ⚠ `windows` alone — see the note on `Sandboxed::window`.
        // ⚠ The window's title, read once for both `show`s below.
        #[cfg(windows)]
        let name = self.device.as_ref().map_or_else(
            || "Plugin".to_owned(),
            |d| d.device_ref().descriptor().identity.name.clone(),
        );
        #[cfg(windows)]
        let parent = {
            if self.window.is_none() {
                self.window = wavelyne_host::hostwindow::PluginWindow::new(&name);
            }
            match self.window.as_ref() {
                Some(window) => {
                    // ⛔⛔ **SHOWN BEFORE THE PLUGIN IS HANDED IT.**
                    //
                    // ▶ **A CLAP's `gui.show()` fails against a hidden parent.**
                    // Freally MIDI Master answered *"Failed to show plugin
                    // window"* every time while the VST 3 path was perfectly
                    // happy — VST 3 attaches to a window whatever its state, and
                    // CLAP asks the window to be real first.
                    //
                    // ⚠ At a placeholder size: the plugin has not been asked how
                    // big it wants to be yet, and `show` below corrects it the
                    // moment it says.
                    // ⚠ **`0, 0` means "whatever you already are".** On a first
                    // open the window falls back to a sane default; on a REopen
                    // it keeps the size the plugin last asked for, instead of
                    // being shrunk to a placeholder every single time.
                    window.show(0, 0, &name);
                    window.handle()
                }
                None => return failed("the sandbox could not make a window for the editor"),
            }
        };
        let Some(hosted) = self.device.as_mut() else {
            return failed("no plugin is loaded");
        };
        match hosted.open_editor(parent) {
            Ok((width, height)) => {
                // ⚠ **Sized and shown only once the view is inside it**, so a
                // producer never sees an empty frame appear first.
                // ⚠ `windows` alone — see the note on `Sandboxed::window`.
                #[cfg(windows)]
                if let Some(window) = self.window.as_ref() {
                    window.show(width, height, &name);
                }
                ControlResponse::EditorOpened { width, height }
            }
            // ⛔ B-25: no editor is an answer, never a failure (which the host reads as a crash).
            Err(DeviceError::NoEditor(message)) => ControlResponse::NoEditor { message },
            Err(error) => ControlResponse::Failed {
                message: error.to_string(),
            },
        }
    }

    /// Hide the plugin's own window.
    fn close_editor(&mut self) {
        if let Some(hosted) = self.device.as_mut() {
            hosted.close_editor();
        }
    }

    /// ⛔ **What the plugin has latched, if it has died** — `Device::fault`,
    /// which is this loop's to check between blocks.
    fn fault(&self) -> Option<DeviceError> {
        self.device
            .as_ref()
            .and_then(|hosted| hosted.device_ref().fault())
    }

    /// Render one block and produce the answer.
    fn process(&mut self, payload: &[u8]) -> Result<&AudioMessage, ProtoError> {
        self.request.decode_into(payload)?;
        let frames = self.request.frames as usize;

        // ⛔ Grow only when the host asks for a longer block than the buffers
        // were made for. That is an activation the sandbox did not hear about,
        // and a `resize` here is better than reading past the end.
        for channel in self
            .inputs
            .iter_mut()
            .chain(self.key.iter_mut())
            .chain(self.outputs.iter_mut())
        {
            if channel.len() < frames {
                channel.resize(frames, 0.0);
            }
        }
        // ⛔⛔ TASK-361H: **the signal's lanes, then the key's, split where the
        // request says** — never where this plugin's main bus happens to end.
        // A plugin with a mono main input is handed the signal's first lane and
        // its side chain from the key's own lanes; a lane the request did not
        // carry is silence, which is what an unrouted side chain is.
        let main = self.request.main_channels();
        let carried = self.request.channels as usize;
        for (index, channel) in self.inputs.iter_mut().enumerate() {
            let lane = (index < main)
                .then(|| self.request.channel(index))
                .flatten();
            copy_padded(channel, lane.unwrap_or_default(), frames);
        }
        for (index, channel) in self.key.iter_mut().enumerate() {
            let at = main + index;
            let lane = (at < carried).then(|| self.request.channel(at)).flatten();
            copy_padded(channel, lane.unwrap_or_default(), frames);
        }

        self.events_out.clear();
        let mut latency = 0;
        {
            // ⛔ **On the stack, not collected per block.** `allocate` caps both
            // lists at `MAX_WIRE_CHANNELS`, so an array of that many slices
            // holds every channel there can be, and a block costs no `Vec`.
            let mut input_slots: [&[f32]; MAX_WIRE_CHANNELS as usize] =
                [&[]; MAX_WIRE_CHANNELS as usize];
            let mut inputs_used = 0;
            for (slot, channel) in input_slots.iter_mut().zip(&self.inputs) {
                *slot = &channel[..frames.min(channel.len())];
                inputs_used += 1;
            }
            // ⚠ The side chain in the same array, after the signal — `allocate`
            // bounds the two together by its length.
            let mut keys_used = 0;
            for (slot, channel) in input_slots[inputs_used..].iter_mut().zip(&self.key) {
                *slot = &channel[..frames.min(channel.len())];
                keys_used += 1;
            }
            let (signal_slots, key_slots) = input_slots.split_at(inputs_used);
            // ⛔⛔ B-6 of the M2 closeout review: **a request that carried no
            // key hands the plugin no key** — never its side chain's lanes
            // full of silence. ▶ The two looked alike to a host, so a VST 3's
            // side-chain bus was switched on for every block of every plugin
            // that has one, keyed or not; empty is how `ProcessBlock::key`
            // says nothing is routed.
            let keys_used = if self.request.key_channels > 0 {
                keys_used
            } else {
                0
            };
            let mut output_slots: [&mut [f32]; MAX_WIRE_CHANNELS as usize] =
                std::array::from_fn(|_| <&mut [f32]>::default());
            let mut outputs_used = 0;
            for (slot, channel) in output_slots.iter_mut().zip(self.outputs.iter_mut()) {
                let end = frames.min(channel.len());
                *slot = &mut channel[..end];
                outputs_used += 1;
            }
            let mut block = ProcessBlock {
                frames,
                inputs: signal_slots,
                key: &key_slots[..keys_used],
                outputs: &mut output_slots[..outputs_used],
                events_in: &self.request.events,
                events_out: &mut self.events_out,
                transport: self.request.transport,
            };
            match self.device.as_mut() {
                Some(hosted) => {
                    let device = hosted.device();
                    device.process(&mut block);
                    latency = device.latency_samples();
                }
                // ⚠ No plugin loaded is silence, not an error. A block that
                // arrives between a crash and a reload has to answer with
                // *something*, and silence is the answer that does not click.
                None => block.silence_outputs(),
            }
        }

        self.response.frames = self.request.frames;
        self.response.channels = u32::try_from(self.outputs.len()).unwrap_or(0);
        self.response.latency_samples = latency;
        self.response.transport = TransportInfo::default();
        self.response.samples.clear();
        self.response.samples.reserve(self.response.sample_count());
        for channel in &self.outputs {
            let end = frames.min(channel.len());
            self.response.samples.extend_from_slice(&channel[..end]);
            self.response
                .samples
                .resize(self.response.samples.len() + (frames - end), 0.0);
        }
        self.response.events.clear();
        self.response
            .events
            .extend_from_slice(self.events_out.as_slice());
        Ok(&self.response)
    }
}

fn failed(message: &str) -> ControlResponse {
    ControlResponse::Failed {
        message: message.to_owned(),
    }
}

/// Everything the supervisor needs to draw a card.
fn describe(device: &dyn Device) -> ControlResponse {
    ControlResponse::Loaded {
        descriptor: Box::new(device.descriptor().clone()),
        params: device.params().to_vec(),
        layout: Box::new(device.bus_layout().clone()),
        latency_samples: device.latency_samples(),
    }
}

/// ⛔⛔ **THE LOOP — PROTOCOL FRAMES *AND* WINDOWS MESSAGES** — TASK-100.
///
/// ⚠ **This used to be the protocol alone**, and its doc comment already called
/// itself "the message loop" — which was true of one kind of message and false
/// of the other. A plugin's editor is a window, and a window that nobody pumps
/// is attached, correct and blank: no `WM_PAINT`, no clicks, no redraw.
///
/// ▶ **`pump()` is called on every turn**, on the same thread that owns the
/// window, which is what Windows requires. It drains what is pending and
/// returns, so a plugin's interface never delays an audio block.
#[cfg(test)]
fn run(source: &mut (impl Read + Send), sink: &mut impl Write) {
    serve(Sandboxed::new(), source, sink);
}

/// A frame from the supervisor, or `None` once the pipe has closed.
type Frame = Option<(FrameKind, Vec<u8>)>;

/// ⛔ **How often an open plugin window is pumped while no frame arrives** (Gemini's
/// review, B-2): about sixty times a second, and only while a window is open.
#[cfg(windows)] // only Windows pumps a plugin window (`idle_wait`)
const IDLE_PUMP: std::time::Duration = std::time::Duration::from_millis(16);

/// ⛔⛔ **FRAMES ARE READ ON A THREAD OF THEIR OWN** (Gemini's review, B-2).
///
/// ▶ The loop blocked on the pipe between frames, so a plugin's open window was pumped
/// only when a frame came: with the transport stopped it froze, "Not Responding". The
/// pipe is read here instead, into buffers the loop hands back, so nothing allocates per
/// frame, and the loop waits on the frames with a timeout while a window is open.
/// ⚠ Ends when the pipe closes, or when the loop has gone (its ends of the channels
/// dropped).
fn read_frames(
    source: &mut impl Read,
    frames: &std::sync::mpsc::SyncSender<Frame>,
    spares: &std::sync::mpsc::Receiver<Vec<u8>>,
) {
    loop {
        let Ok(mut buffer) = spares.recv() else {
            return;
        };
        match proto::read_frame(source, &mut buffer) {
            Ok(kind) => {
                if frames.send(Some((kind, buffer))).is_err() {
                    return;
                }
            }
            Err(_) => {
                let _ = frames.send(None);
                return;
            }
        }
    }
}

/// The two ends of the frames, then the two ends of the spare buffers.
type Channels = (
    std::sync::mpsc::SyncSender<Frame>,
    std::sync::mpsc::Receiver<Frame>,
    std::sync::mpsc::Sender<Vec<u8>>,
    std::sync::mpsc::Receiver<Vec<u8>>,
);

/// The channels between [`read_frames`] and the loop, with two buffers to start.
fn channels() -> Channels {
    let (frames_tx, frames_rx) = std::sync::mpsc::sync_channel(1);
    let (spares_tx, spares_rx) = std::sync::mpsc::channel();
    for _ in 0..2 {
        let _ = spares_tx.send(Vec::new());
    }
    (frames_tx, frames_rx, spares_tx, spares_rx)
}

/// Pumps the plugin's window (Windows alone — see the note on `Sandboxed::window`).
fn platform_pump() {
    #[cfg(windows)]
    wavelyne_host::hostwindow::pump();
}

/// How long the loop may wait for a frame before pumping again: [`IDLE_PUMP`] while a
/// plugin window is open, for ever (`None`) otherwise, so a sandbox with no window
/// sleeps until it is spoken to.
fn idle_wait(sandbox: &Sandboxed) -> Option<std::time::Duration> {
    #[cfg(windows)]
    if sandbox.window.is_some() {
        return Some(IDLE_PUMP);
    }
    let _ = sandbox;
    None
}

/// The process's own loop: the pipe on a detached reader over standard input, so the
/// process ends when the loop does whatever the reader is waiting on.
fn run_stdio(sink: &mut impl Write) {
    let (frames_tx, frames_rx, spares_tx, spares_rx) = channels();
    std::thread::spawn(move || read_frames(&mut std::io::stdin(), &frames_tx, &spares_rx));
    serve_frames(
        Sandboxed::new(),
        &frames_rx,
        &spares_tx,
        sink,
        platform_pump,
        idle_wait,
    );
}

/// [`run`], over a sandbox the caller made — the seam the tests drive with a
/// stand-in plugin loaded.
#[cfg(test)]
fn serve(sandbox: Sandboxed, source: &mut (impl Read + Send), sink: &mut impl Write) {
    serve_pumping(sandbox, source, sink, platform_pump, idle_wait);
}

/// The loop, its window pump and idle wait given (the seam B-2's test drives). ⚠ The
/// reader is scoped: when the loop ends its channels are dropped, which ends it.
#[cfg(test)]
fn serve_pumping(
    sandbox: Sandboxed,
    source: &mut (impl Read + Send),
    sink: &mut impl Write,
    pump: impl FnMut(),
    idle: impl Fn(&Sandboxed) -> Option<std::time::Duration>,
) {
    let (frames_tx, frames_rx, spares_tx, spares_rx) = channels();
    std::thread::scope(|scope| {
        scope.spawn(move || read_frames(source, &frames_tx, &spares_rx));
        serve_frames(sandbox, &frames_rx, &spares_tx, sink, pump, idle);
        drop(frames_rx);
        drop(spares_tx);
    });
}

/// The loop over the frames: the window pumped each turn, each frame answered, its
/// buffer handed back to the reader.
fn serve_frames(
    mut sandbox: Sandboxed,
    frames: &std::sync::mpsc::Receiver<Frame>,
    spares: &std::sync::mpsc::Sender<Vec<u8>>,
    sink: &mut impl Write,
    mut pump: impl FnMut(),
    idle: impl Fn(&Sandboxed) -> Option<std::time::Duration>,
) {
    let mut outgoing = Vec::new();
    loop {
        // ⚠ Before waiting: anything the plugin's window has been sent while we were
        // busy gets drawn now rather than on the next frame.
        pump();
        let next = match idle(&sandbox) {
            Some(wait) => match frames.recv_timeout(wait) {
                Ok(next) => next,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            },
            None => match frames.recv() {
                Ok(next) => next,
                Err(_) => return,
            },
        };
        // ⛔ The supervisor went away. Exit, taking the plugin with us.
        let Some((kind, mut buffer)) = next else {
            return;
        };
        let carry_on = answer(&mut sandbox, kind, &mut buffer, &mut outgoing, sink);
        let _ = spares.send(buffer);
        if !carry_on {
            return;
        }
    }
}

/// One frame answered. `false` ends the loop.
fn answer(
    sandbox: &mut Sandboxed,
    kind: FrameKind,
    buffer: &mut Vec<u8>,
    outgoing: &mut Vec<u8>,
    sink: &mut impl Write,
) -> bool {
    match kind {
        // ⛔ H1, review item 2: a state arrives as its own frame of raw
        // bytes, and is answered like any other request.
        FrameKind::ControlRequest | FrameKind::StateRequest => {
            let request: ControlRequest = match proto::decode_request(kind, buffer) {
                Ok(request) => request,
                Err(error) => {
                    let response = ControlResponse::Failed {
                        message: error.to_string(),
                    };
                    if !send_control(sink, response) {
                        return false;
                    }
                    return true;
                }
            };
            match sandbox.control(request) {
                Some(response) => {
                    if !send_control(sink, response) {
                        return false;
                    }
                }
                None => return false,
            }
        }
        FrameKind::ProcessRequest => {
            let answered = match sandbox.process(buffer) {
                Ok(response) => {
                    response.encode_into(outgoing);
                    true
                }
                Err(error) => {
                    // ⚠ A malformed block is reported on the control
                    // channel and the loop continues. Exiting would turn a
                    // protocol bug into a dead device.
                    let response = ControlResponse::Failed {
                        message: error.to_string(),
                    };
                    if !send_control(sink, response) {
                        return false;
                    }
                    false
                }
            };
            // ⛔⛔ **A PLUGIN THAT HAS DIED IS REPORTED, AND THIS SANDBOX
            // ENDS** — the review of B-6. ▶ A device that latched a fault
            // (a VST 3 that would not start again after its side chain was
            // switched, a CLAP that refused to process) answered silence
            // for good, and nothing read `Device::fault` — so the host's
            // voice was never faulted and the producer was never told: the
            // plugin just went quiet. ⚠ The fault is named on the control
            // channel and on stderr, which the host inherits, and the loop
            // ends: the host's voice reads a sandbox that has gone exactly
            // as it reads a crash, and reports it.
            if let Some(fault) = sandbox.fault() {
                eprintln!("[sandbox] the plugin stopped: {fault}");
                let _ = send_control(
                    sink,
                    ControlResponse::Failed {
                        message: format!("the plugin stopped: {fault}"),
                    },
                );
                return false;
            }
            if answered && proto::write_frame(sink, FrameKind::ProcessResponse, outgoing).is_err() {
                return false;
            }
        }
        // ⚠ A supervisor sending a *response* is speaking the wrong half of
        // the protocol. Say so once and stop.
        FrameKind::ControlResponse | FrameKind::ProcessResponse | FrameKind::StateResponse => {
            return false;
        }
    }
    true
}

/// Write one control response. `false` means the pipe is gone.
///
/// ⛔⛔ **AND ONLY THEN** — H1, review item 2. ▶ An answer that could not be
/// ENCODED or FRAMED also answered `false`, and the loop took that as a closed
/// pipe and exited: a state past ~19 MB (a JSON array of numbers, 3.6
/// characters a byte) killed the producer's plugin on every Save. ⚠ A state
/// now crosses as its own bytes and a state past the limit is refused by name
/// (`proto::encode_response`); anything else that cannot be written is
/// answered with a `Failed` naming why, and the sandbox carries on.
fn send_control(sink: &mut impl Write, response: ControlResponse) -> bool {
    let (kind, payload) = match proto::encode_response(response) {
        Ok(framed) => framed,
        Err(error) => {
            let Ok(payload) = proto::encode_control(&ControlResponse::Failed {
                message: error.to_string(),
            }) else {
                return false;
            };
            (FrameKind::ControlResponse, payload)
        }
    };
    match proto::write_frame(sink, kind, &payload) {
        Ok(()) => true,
        // ⚠ Refused before a byte was written, so the pipe is still whole and
        // the supervisor is still waiting for an answer.
        Err(ProtoError::FrameTooLarge { got, limit }) => {
            let Ok(payload) = proto::encode_control(&ControlResponse::Failed {
                message: format!("the answer was {got} bytes, and a frame holds at most {limit}"),
            }) else {
                return false;
            };
            proto::write_frame(sink, FrameKind::ControlResponse, &payload).is_ok()
        }
        Err(_) => false,
    }
}

/// ⛔ **`--describe <format> <path>` — the SCANNER's throwaway process.**
///
/// TASK-070. It opens the file, prints what is inside it as one line of JSON,
/// and exits. ⚠ **It never activates and never processes**: describing a plugin
/// must not start its audio engine, take its licence seat, or open its window.
///
/// ⛔ A crash here is one scanned file, not a scan. That is the whole reason it
/// is a separate process rather than a call.
fn describe_only(format: &str, path: &str) -> i32 {
    let path = PathBuf::from(path);
    let found = match format {
        "clap" => ClapDevice::describe_all(&path),
        "vst3" => Vst3Device::describe_all(&path),
        other => Err(DeviceError::NotLoadable {
            path: path.display().to_string(),
            reason: format!("unknown plugin format {other}"),
        }),
    };
    let description = match found {
        Ok(plugins) => Description::Found { plugins },
        Err(error) => Description::Failed {
            reason: error.to_string(),
        },
    };
    // ⚠ One line, and `println!` so it is flushed on exit. A truncated line is
    // what the scanner reads as a crash, which is exactly right — but it must
    // not happen because this process forgot to flush.
    match description.encode() {
        Ok(text) => {
            println!("{text}");
            i32::from(description.is_failure())
        }
        // ⚠ Nothing printed. The scanner reads that as a crash and counts it,
        // which is the honest outcome: this process could not answer.
        Err(_) => 1,
    }
}

fn main() {
    // ⛔ Gemini's review, S-13: before any plugin is opened, a plugin's DLLs are never looked
    // for in the working directory (`%TEMP%`, where the sandbox starts this process).
    if !wavelyne_host::vst3::no_dll_from_the_working_directory() {
        eprintln!(
            "wavelyne-hostproc: the working directory could not be taken out of the DLL search"
        );
        std::process::exit(2);
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some("--describe") {
        let (Some(format), Some(path)) = (arguments.get(1), arguments.get(2)) else {
            eprintln!("usage: wavelyne-hostproc --describe <clap|vst3> <path>");
            std::process::exit(2);
        };
        std::process::exit(describe_only(format, path));
    }

    let stdout = std::io::stdout();
    let mut sink = stdout.lock();
    run_stdio(&mut sink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_host::device::Event;

    /// ⛔⛔ Gemini's review (2026-12-01), B-2: the loop blocked on the pipe between frames, so
    /// a plugin's open window was pumped only when a frame came: with the transport stopped
    /// it froze, "Not Responding". While a window is open, it is pumped though nothing
    /// arrives.
    ///
    /// ⚠ Counted until five turns have come, with nothing ever written, or ten
    /// seconds have passed — never in a fixed 150 ms: on GitHub's shared
    /// four-core Windows runner the loop's thread was once given one turn in
    /// 150 ms (run 47968528047). The bug this pins pumped NOTHING until a frame
    /// came, so a loop that never turns still fails, at ten seconds.
    #[test]
    fn a_window_is_pumped_while_nothing_arrives() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let (mut reader, writer) = std::io::pipe().expect("a pipe");
        let pumped = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&pumped);
        let looping = std::thread::spawn(move || {
            serve_pumping(
                Sandboxed::new(),
                &mut reader,
                &mut Vec::new(),
                move || {
                    counted.fetch_add(1, Ordering::Relaxed);
                },
                |_| Some(std::time::Duration::from_millis(5)),
            );
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while pumped.load(Ordering::Relaxed) < 5 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let turns = pumped.load(Ordering::Relaxed);
        drop(writer);
        looping.join().expect("the loop ended when the pipe closed");
        assert!(
            turns >= 5,
            "⛔ the window was pumped {turns} times in 10 s of quiet"
        );
    }

    /// ⛔ Gemini's review, S-13: the DLL search is narrowed before anything else this process
    /// does — before `--describe` opens a plugin, and before `run` serves one.
    #[test]
    fn the_dll_search_is_narrowed_first() {
        let source = include_str!("main.rs");
        let main = &source[source.find("fn main() {").expect("a main")..];
        let narrowed = main
            .find("no_dll_from_the_working_directory()")
            .expect("main narrows the DLL search");
        let main = &main[..main
            .find(
                "
}
",
            )
            .expect("main's end")];
        for later in ["describe_only(", "run_stdio("] {
            let at = main.find(later).expect(later);
            assert!(
                narrowed < at,
                "{later} comes before the DLL search is narrowed"
            );
        }
    }

    fn framed(request: &ControlRequest) -> Vec<u8> {
        let mut wire = Vec::new();
        let payload = proto::encode_control(request).expect("encodes");
        proto::write_frame(&mut wire, FrameKind::ControlRequest, &payload).expect("writes");
        wire
    }

    fn responses(wire: &[u8]) -> Vec<ControlResponse> {
        let mut source = wire;
        let mut buffer = Vec::new();
        let mut out = Vec::new();
        while let Ok(kind) = proto::read_frame(&mut source, &mut buffer) {
            if kind == FrameKind::ControlResponse {
                if let Ok(response) = proto::decode_control::<ControlResponse>(&buffer) {
                    out.push(response);
                }
            }
        }
        out
    }

    #[test]
    fn a_ping_is_answered_and_a_shutdown_ends_the_loop() {
        let mut wire = framed(&ControlRequest::Ping);
        wire.extend(framed(&ControlRequest::Shutdown));
        // ⚠ Anything after the shutdown must NOT be answered.
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        run(&mut source, &mut sink);

        let answers = responses(&sink);
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert_eq!(answers[0], ControlResponse::Pong);
    }

    #[test]
    fn a_plugin_that_is_not_there_is_reported_by_name_and_the_loop_survives() {
        let missing = std::env::temp_dir().join("wavelyne-hostproc-no-such.clap");
        let _ = std::fs::remove_file(&missing);
        let mut wire = framed(&ControlRequest::Load {
            format: PluginFormat::Clap,
            path: missing.display().to_string(),
            uid: String::new(),
        });
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        run(&mut source, &mut sink);

        let answers = responses(&sink);
        assert_eq!(answers.len(), 2, "{answers:?}");
        match &answers[0] {
            ControlResponse::Failed { message } => {
                assert!(message.contains("wavelyne-hostproc-no-such"), "{message}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            answers[1],
            ControlResponse::Pong,
            "a plugin that would not load must not take the sandbox down"
        );
    }

    #[test]
    fn a_stock_device_is_refused_rather_than_loaded_into_a_sandbox() {
        let wire = framed(&ControlRequest::Load {
            format: PluginFormat::Stock,
            path: "reverb".to_owned(),
            uid: "wavelyne.reverb".to_owned(),
        });
        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        run(&mut source, &mut sink);
        match &responses(&sink)[0] {
            ControlResponse::Failed { message } => {
                assert!(message.contains("stock device"), "{message}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_block_with_no_plugin_loaded_answers_with_silence_rather_than_an_error() {
        let mut sandbox = Sandboxed::new();
        let request = AudioMessage {
            frames: 8,
            channels: 1,
            samples: vec![1.0; 8],
            events: Vec::new(),
            transport: TransportInfo::default(),
            latency_samples: 0,
            key_channels: 0,
        };
        let mut payload = Vec::new();
        request.encode_into(&mut payload);
        let response = sandbox.process(&payload).expect("well formed");
        assert_eq!(response.frames, 8);
        assert_eq!(response.channels, 0, "no plugin means no output channels");
        assert!(response.samples.is_empty());
    }

    #[test]
    fn a_hostile_block_is_refused_on_the_control_channel_and_the_loop_survives() {
        let mut wire = Vec::new();
        // A block claiming four billion frames.
        let mut payload = Vec::new();
        payload.extend_from_slice(&u32::MAX.to_le_bytes());
        payload.extend_from_slice(&2_u32.to_le_bytes());
        payload.extend_from_slice(&0_u32.to_le_bytes());
        payload.extend_from_slice(&0_u32.to_le_bytes());
        payload.resize(64, 0);
        proto::write_frame(&mut wire, FrameKind::ProcessRequest, &payload).expect("writes");
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        run(&mut source, &mut sink);

        let answers = responses(&sink);
        assert!(
            matches!(answers.first(), Some(ControlResponse::Failed { .. })),
            "{answers:?}"
        );
        assert_eq!(answers.last(), Some(&ControlResponse::Pong));
    }

    #[test]
    fn a_supervisor_speaking_the_wrong_half_of_the_protocol_ends_the_loop() {
        let mut wire = Vec::new();
        let payload = proto::encode_control(&ControlResponse::Pong).expect("encodes");
        proto::write_frame(&mut wire, FrameKind::ControlResponse, &payload).expect("writes");
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        run(&mut source, &mut sink);
        assert!(
            responses(&sink).is_empty(),
            "nothing after a wrong-half frame is answered"
        );
    }

    /// ⚠ **A plugin whose state is whatever the gate needs** — see
    /// [`Hosted::Fake`]. It records the size of every state it is handed.
    struct Blob {
        descriptor: wavelyne_host::device::DeviceDescriptor,
        state: Vec<u8>,
        loaded: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Blob {
        fn holding(state: Vec<u8>) -> (Self, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
            let loaded = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let blob = Self {
                descriptor: wavelyne_host::device::DeviceDescriptor {
                    identity: wavelyne_project::track::PluginIdentity {
                        uid: "com.example.blob".into(),
                        name: "Blob".into(),
                        vendor: "Example".into(),
                        version: "1".into(),
                    },
                    format: PluginFormat::Clap,
                    path: String::new(),
                    domain: wavelyne_project::track::Domain::Audio,
                    has_editor: false,
                    what_it_is: String::new(),
                },
                state,
                loaded: std::sync::Arc::clone(&loaded),
            };
            (blob, loaded)
        }
    }

    impl Device for Blob {
        fn descriptor(&self) -> &wavelyne_host::device::DeviceDescriptor {
            &self.descriptor
        }
        fn activate(&mut self, _: Activation) -> Result<(), DeviceError> {
            Ok(())
        }
        fn deactivate(&mut self) {}
        fn is_active(&self) -> bool {
            false
        }
        fn params(&self) -> &[wavelyne_host::device::ParamInfo] {
            &[]
        }
        fn param_value(&self, id: wavelyne_host::device::ParamId) -> Result<f64, DeviceError> {
            Err(DeviceError::NoSuchParam(id))
        }
        fn set_param(
            &mut self,
            id: wavelyne_host::device::ParamId,
            _: f64,
        ) -> Result<(), DeviceError> {
            Err(DeviceError::NoSuchParam(id))
        }
        fn format_param(&mut self, _: wavelyne_host::device::ParamId, _: f64) -> Option<String> {
            None
        }
        fn latency_samples(&self) -> u32 {
            0
        }
        fn bus_layout(&self) -> &BusLayout {
            static EMPTY: std::sync::OnceLock<BusLayout> = std::sync::OnceLock::new();
            EMPTY.get_or_init(BusLayout::default)
        }
        fn set_bus_layout(&mut self, _: &BusLayout) -> Result<(), DeviceError> {
            Err(DeviceError::BusLayoutRefused)
        }
        fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
            Ok(self.state.clone())
        }
        fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError> {
            self.loaded
                .store(state.len(), std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
        fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
            block.silence_outputs();
        }
        fn fault(&self) -> Option<DeviceError> {
            None
        }
    }

    /// A sandbox with a stand-in loaded, answering `state` when asked.
    fn holding(state: Vec<u8>) -> (Sandboxed, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let (blob, loaded) = Blob::holding(state);
        let mut sandbox = Sandboxed::new();
        sandbox.device = Some(Hosted::Fake(Box::new(blob)));
        (sandbox, loaded)
    }

    /// ⛔ Gemini's review (2026-12-01), B-25: a plugin with no editor of its own crossed as
    /// `Failed`, which the host reads as a crash: the producer was told a healthy plugin had died
    /// because it draws no window.
    #[test]
    fn a_plugin_with_no_editor_says_so_rather_than_failing() {
        let (mut sandbox, _) = holding(Vec::new());
        let said = sandbox.control(ControlRequest::OpenEditor { parent: 0 });
        assert!(
            matches!(said, Some(ControlResponse::NoEditor { .. })),
            "a plugin with no editor answered {said:?}"
        );
    }

    /// Every answer on the wire, whichever frame kind carried it.
    fn every_answer(wire: &[u8]) -> Vec<ControlResponse> {
        let mut source = wire;
        let mut buffer = Vec::new();
        let mut out = Vec::new();
        while let Ok(kind) = proto::read_frame(&mut source, &mut buffer) {
            if let Ok(response) = proto::decode_response(kind, &mut buffer) {
                out.push(response);
            }
        }
        out
    }

    /// ⛔⛔ **TASK-368B — A CLAP IS TOLD IT RENDERS OFFLINE, NOT REFUSED.**
    ///
    /// ▶ The CLAP arm answered *"a CLAP is not told it renders offline in this
    /// build"*, so every CLAP in an export rendered in its real-time mode while
    /// a VST 3 beside it was set up `kOffline`. ⚠ Against the source, because
    /// no CLAP is on a CI runner: the arm must hand the request to the
    /// plugin's own `ClapDevice::set_offline` — `wavelyne-host`'s gate holds
    /// that to CLAP's render extension.
    #[test]
    fn a_clap_is_handed_the_offline_request_rather_than_refused() {
        let source = std::fs::read_to_string("src/main.rs").expect("main.rs is beside this test");
        let production = source
            .find("\n#[cfg(test)]\nmod tests")
            .map(|at| &source[..at])
            .expect("the test module is where it was, so the production half is known");
        let start = production
            .find("    fn set_offline(")
            .expect("`Hosted::set_offline` is where it was");
        let body = &production[start..];
        let body = &body[..body
            .find("\n    }\n")
            .expect("and it ends where a method ends")];
        let clap = &body[body.find("Self::Clap(").expect("it has a CLAP arm")..];
        let clap = &clap[..clap["Self::Clap(".len()..]
            .find("Self::")
            .map_or(clap.len(), |at| at + "Self::Clap(".len())];
        assert!(
            clap.contains(".set_offline(offline)"),
            "⛔ a CLAP in an export is not told it renders offline: {clap}"
        );
    }

    /// ⛔⛔ **AN EXPORT'S "YOU RENDER OFFLINE" IS ANSWERED, AND REFUSED BY NAME
    /// WITH NOTHING LOADED** — TASK-368. ⚠ Before activation is where the
    /// supervisor sends it; a sandbox that does not know the request would
    /// answer `Failed` and the plugin would still render, in real-time mode.
    #[test]
    fn being_told_it_renders_offline_is_answered_and_the_loop_lives() {
        let (sandbox, _) = holding(Vec::new());
        let mut wire = framed(&ControlRequest::SetOffline { offline: true });
        wire.extend(framed(&ControlRequest::Ping));
        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        serve(sandbox, &mut source, &mut sink);
        assert_eq!(
            every_answer(&sink),
            vec![ControlResponse::Ok, ControlResponse::Pong],
            "a plugin was not told it renders offline"
        );

        let mut wire = framed(&ControlRequest::SetOffline { offline: true });
        wire.extend(framed(&ControlRequest::Ping));
        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        run(&mut source, &mut sink);
        let answers = every_answer(&sink);
        assert!(
            matches!(&answers[..], [ControlResponse::Failed { message }, ControlResponse::Pong] if message.contains("no plugin")),
            "{answers:?}"
        );
    }

    /// ⛔⛔ **A STATE NEAR THE LIMIT IS ANSWERED, AND THE SANDBOX LIVES** — H1,
    /// review item 2.
    ///
    /// ▶ The state crossed as a JSON array of numbers, about 3.6 characters a
    /// byte, so anything past ~19 MB overflowed `MAX_FRAME_BYTES`; the write
    /// failed, `send_control` answered `false`, and the loop RETURNED — Save
    /// killed the producer's plugin.
    #[test]
    fn a_state_near_the_limit_is_answered_and_the_sandbox_lives() {
        let near = wavelyne_host::device::MAX_STATE_BYTES - 7;
        let (sandbox, _) = holding(vec![0x5A; near]);
        let mut wire = framed(&ControlRequest::SaveState);
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        serve(sandbox, &mut source, &mut sink);

        let answers = every_answer(&sink);
        assert_eq!(
            answers.len(),
            2,
            "the sandbox exited instead of answering a state of {near} bytes: {} answers",
            answers.len()
        );
        match &answers[0] {
            ControlResponse::State { state } => assert_eq!(state.len(), near),
            other => panic!("{other:?}"),
        }
        assert_eq!(answers[1], ControlResponse::Pong);
    }

    /// ⛔⛔ **A STATE PAST THE LIMIT IS REFUSED BY NAME, AND THE SANDBOX
    /// LIVES** — H1, review item 2: `Failed{StateTooLarge}`, never an exit.
    #[test]
    fn a_state_past_the_limit_is_refused_by_name_and_the_sandbox_lives() {
        let past = wavelyne_host::device::MAX_STATE_BYTES + 1;
        let (sandbox, _) = holding(vec![0; past]);
        let mut wire = framed(&ControlRequest::SaveState);
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        serve(sandbox, &mut source, &mut sink);

        assert_eq!(
            every_answer(&sink),
            vec![
                ControlResponse::StateTooLarge { got: past as u64 },
                ControlResponse::Pong
            ],
            "a plugin whose state is past the limit took its sandbox down"
        );
    }

    /// ⛔ **AND A STATE AT THE LIMIT GOES IN WHOLE** — the other direction,
    /// with a plugin there to take it.
    #[test]
    fn a_state_at_the_limit_reaches_the_plugin_whole() {
        let (sandbox, loaded) = holding(Vec::new());
        let size = wavelyne_host::device::MAX_STATE_BYTES;
        let (kind, payload) = proto::encode_request(ControlRequest::LoadState {
            state: vec![0x33; size],
        })
        .expect("a state at the limit is sendable");
        let mut wire = Vec::new();
        proto::write_frame(&mut wire, kind, &payload).expect("writes");
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        serve(sandbox, &mut source, &mut sink);

        assert_eq!(
            every_answer(&sink),
            vec![ControlResponse::Ok, ControlResponse::Pong]
        );
        assert_eq!(
            loaded.load(std::sync::atomic::Ordering::SeqCst),
            size,
            "the plugin was handed something other than the state"
        );
    }

    #[test]
    fn events_the_device_produced_come_back_in_the_response() {
        let mut sandbox = Sandboxed::new();
        sandbox.events_out.push(Event::NoteOn {
            sample_offset: 3,
            channel: 1,
            key: 64,
            velocity: 0.5,
        });
        // ⚠ `process` clears the list first, so this proves the *response*
        // carries whatever the list held at the end of the block rather than
        // whatever it held before.
        let request = AudioMessage {
            frames: 4,
            channels: 0,
            samples: Vec::new(),
            events: Vec::new(),
            transport: TransportInfo::default(),
            latency_samples: 0,
            key_channels: 0,
        };
        let mut payload = Vec::new();
        request.encode_into(&mut payload);
        let response = sandbox.process(&payload).expect("well formed");
        assert!(response.events.is_empty());
    }

    // ── TASK-361H: the side chain ─────────────────────────────────────────

    /// What [`Ears`] heard: on its first frame each signal lane and each key
    /// lane, and every event it was handed, block by block (TASK-381).
    type Heard = std::sync::Arc<std::sync::Mutex<(Vec<f32>, Vec<f32>, Vec<Event>)>>;

    /// ⚠ **A plugin that writes down what reached each of its buses, and the
    /// events it was handed**, laid out as `layout` says.
    struct Ears {
        descriptor: wavelyne_host::device::DeviceDescriptor,
        layout: BusLayout,
        heard: Heard,
    }

    impl Device for Ears {
        fn descriptor(&self) -> &wavelyne_host::device::DeviceDescriptor {
            &self.descriptor
        }
        fn activate(&mut self, _: Activation) -> Result<(), DeviceError> {
            Ok(())
        }
        fn deactivate(&mut self) {}
        fn is_active(&self) -> bool {
            true
        }
        fn params(&self) -> &[wavelyne_host::device::ParamInfo] {
            &[]
        }
        fn param_value(&self, id: wavelyne_host::device::ParamId) -> Result<f64, DeviceError> {
            Err(DeviceError::NoSuchParam(id))
        }
        fn set_param(
            &mut self,
            id: wavelyne_host::device::ParamId,
            _: f64,
        ) -> Result<(), DeviceError> {
            Err(DeviceError::NoSuchParam(id))
        }
        fn format_param(&mut self, _: wavelyne_host::device::ParamId, _: f64) -> Option<String> {
            None
        }
        fn latency_samples(&self) -> u32 {
            0
        }
        fn bus_layout(&self) -> &BusLayout {
            &self.layout
        }
        fn set_bus_layout(&mut self, _: &BusLayout) -> Result<(), DeviceError> {
            Err(DeviceError::BusLayoutRefused)
        }
        fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
            Ok(Vec::new())
        }
        fn load_state(&mut self, _: &[u8]) -> Result<(), DeviceError> {
            Ok(())
        }
        fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
            if let Ok(mut heard) = self.heard.lock() {
                heard.0 = block.inputs.iter().map(|lane| lane[0]).collect();
                heard.1 = block.key.iter().map(|lane| lane[0]).collect();
                heard.2.extend_from_slice(block.events_in);
            }
            block.silence_outputs();
        }
        fn fault(&self) -> Option<DeviceError> {
            None
        }
    }

    /// One bus of `channels`.
    fn bus(kind: wavelyne_host::device::BusKind, channels: u16) -> wavelyne_host::device::BusInfo {
        wavelyne_host::device::BusInfo {
            name: String::new(),
            channels,
            kind,
            active: true,
        }
    }

    /// A sandbox holding [`Ears`] with a `main`-channel signal input and a
    /// `key`-channel side chain, activated, answering one block whose lanes
    /// are `1.0, 2.0, …` — `key_lanes` of them the key's.
    fn ears_hearing(main: u16, key: u16, key_lanes: u32) -> (Vec<f32>, Vec<f32>) {
        use wavelyne_host::device::BusKind;
        let heard: Heard = std::sync::Arc::default();
        let (blob, _) = Blob::holding(Vec::new());
        let ears = Ears {
            descriptor: blob.descriptor,
            layout: BusLayout {
                inputs: vec![bus(BusKind::Main, main), bus(BusKind::Aux, key)],
                outputs: vec![bus(BusKind::Main, 2)],
                note_inputs: 0,
                note_outputs: 0,
            },
            heard: std::sync::Arc::clone(&heard),
        };
        let mut sandbox = Sandboxed::new();
        sandbox.device = Some(Hosted::Fake(Box::new(ears)));
        sandbox.allocate(Activation {
            sample_rate: 48_000.0,
            max_block_frames: 64,
        });
        let frames = 4_u32;
        let lanes = 2 + key_lanes;
        let request = AudioMessage {
            frames,
            channels: lanes,
            #[allow(clippy::cast_precision_loss)]
            samples: (0..lanes)
                .flat_map(|lane| std::iter::repeat_n(lane as f32 + 1.0, frames as usize))
                .collect(),
            key_channels: key_lanes,
            ..AudioMessage::default()
        };
        let mut payload = Vec::new();
        request.encode_into(&mut payload);
        sandbox.process(&payload).expect("well formed");
        let (signal, key, _) = heard.lock().expect("not poisoned").clone();
        (signal, key)
    }

    /// ⛔⛔ **THE KEY REACHES THE SIDE-CHAIN BUS, THE SIGNAL THE MAIN ONE.**
    #[test]
    fn a_side_chain_reaches_its_own_bus() {
        assert_eq!(
            ears_hearing(2, 2, 2),
            (vec![1.0, 2.0], vec![3.0, 4.0]),
            "⛔ the key's lanes did not reach the plugin's side-chain bus"
        );
    }

    /// ⛔ **A mono signal input does not swallow the key's first lane**: the
    /// split is where the request says, never where the plugin's main bus ends.
    #[test]
    fn a_mono_signal_input_takes_the_signal_not_the_key() {
        assert_eq!(
            ears_hearing(1, 2, 2),
            (vec![1.0], vec![3.0, 4.0]),
            "⛔ a mono plugin read the request's lanes in a row, so its key started on the \
             signal's right channel"
        );
    }

    /// ⚠ **A plugin that dies in its first block** — what `Vst3Device` does
    /// when it will not start again after its side chain was switched: it
    /// silences, goes inactive, and latches a fault (B-6 of the M2 review).
    struct Dies {
        descriptor: wavelyne_host::device::DeviceDescriptor,
        layout: BusLayout,
        fault: Option<DeviceError>,
    }

    impl Device for Dies {
        fn descriptor(&self) -> &wavelyne_host::device::DeviceDescriptor {
            &self.descriptor
        }
        fn activate(&mut self, _: Activation) -> Result<(), DeviceError> {
            Ok(())
        }
        fn deactivate(&mut self) {}
        fn is_active(&self) -> bool {
            self.fault.is_none()
        }
        fn params(&self) -> &[wavelyne_host::device::ParamInfo] {
            &[]
        }
        fn param_value(&self, id: wavelyne_host::device::ParamId) -> Result<f64, DeviceError> {
            Err(DeviceError::NoSuchParam(id))
        }
        fn set_param(
            &mut self,
            id: wavelyne_host::device::ParamId,
            _: f64,
        ) -> Result<(), DeviceError> {
            Err(DeviceError::NoSuchParam(id))
        }
        fn format_param(&mut self, _: wavelyne_host::device::ParamId, _: f64) -> Option<String> {
            None
        }
        fn latency_samples(&self) -> u32 {
            0
        }
        fn bus_layout(&self) -> &BusLayout {
            &self.layout
        }
        fn set_bus_layout(&mut self, _: &BusLayout) -> Result<(), DeviceError> {
            Err(DeviceError::BusLayoutRefused)
        }
        fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
            Ok(Vec::new())
        }
        fn load_state(&mut self, _: &[u8]) -> Result<(), DeviceError> {
            Ok(())
        }
        fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
            block.silence_outputs();
            self.fault = Some(DeviceError::Crashed(
                "Keyed would not start again after its side chain was switched".to_owned(),
            ));
        }
        fn fault(&self) -> Option<DeviceError> {
            self.fault.clone()
        }
    }

    /// ⛔⛔ **A PLUGIN THAT HAS DIED IS REPORTED, AND ITS SANDBOX ENDS** — the
    /// review of B-6.
    ///
    /// ▶ A device that latched a fault answered silence for good, and nothing
    /// read `Device::fault` — so the host's voice was never faulted and the
    /// producer was never told: the plugin just went quiet. ⚠ `Device::fault`
    /// is the supervisor's to check between blocks, and this loop is the
    /// supervisor: it names the fault and ends, which the host's voice reads
    /// as a plugin that has gone and reports, as it does a crash.
    #[test]
    fn a_plugin_that_has_died_is_reported_and_its_sandbox_ends() {
        let (blob, _) = Blob::holding(Vec::new());
        let mut sandbox = Sandboxed::new();
        sandbox.device = Some(Hosted::Fake(Box::new(Dies {
            descriptor: blob.descriptor,
            layout: BusLayout::default(),
            fault: None,
        })));
        sandbox.allocate(Activation {
            sample_rate: 48_000.0,
            max_block_frames: 64,
        });
        let request = AudioMessage {
            frames: 4,
            channels: 2,
            samples: vec![0.0; 8],
            ..AudioMessage::default()
        };
        let mut payload = Vec::new();
        request.encode_into(&mut payload);
        let mut wire = Vec::new();
        proto::write_frame(&mut wire, FrameKind::ProcessRequest, &payload).expect("frames");
        wire.extend(framed(&ControlRequest::Ping));

        let mut source = wire.as_slice();
        let mut sink = Vec::new();
        serve(sandbox, &mut source, &mut sink);

        let answers = every_answer(&sink);
        assert!(
            matches!(
                &answers[..],
                [ControlResponse::Failed { message }] if message.contains("would not start again")
            ),
            "⛔ a plugin that died in its block was not reported, and its sandbox carried on \
             answering silence: {answers:?}"
        );
    }

    /// ⚠ **No key sent is no key** — never the signal again, and never a
    /// silent key either (B-6): the plugin's host leaves a VST 3's side-chain
    /// bus off and feeds a CLAP's port silence, which it can only do if it can
    /// tell that nothing is routed.
    #[test]
    fn a_side_chain_nobody_feeds_is_handed_no_key() {
        assert_eq!(ears_hearing(2, 2, 0), (vec![1.0, 2.0], Vec::new()));
    }

    // ── TASK-381: the track's wheels ──────────────────────────────────────

    /// ⛔⛔ **A HOSTED PLUGIN IS HANDED THE TRACK'S WHEELS** — TASK-381: the
    /// pitch wheel, the mod wheel and channel pressure cross the pipe in a
    /// block's request and reach the plugin's `process`, in order and at
    /// their frames, beside the note they bend. ▶ Channel pressure had no
    /// event to travel as before it, and the other two had nothing on the
    /// engine's side that ever sent them.
    #[test]
    fn a_hosted_plugin_is_handed_the_tracks_wheels() {
        let heard: Heard = std::sync::Arc::default();
        let (blob, _) = Blob::holding(Vec::new());
        let mut sandbox = Sandboxed::new();
        // ⚠ The stand-in for an instrument a keyboard plays: a note input and
        // a stereo output.
        sandbox.device = Some(Hosted::Fake(Box::new(Ears {
            descriptor: blob.descriptor,
            layout: BusLayout {
                inputs: Vec::new(),
                outputs: vec![bus(wavelyne_host::device::BusKind::Main, 2)],
                note_inputs: 1,
                note_outputs: 0,
            },
            heard: std::sync::Arc::clone(&heard),
        })));
        sandbox.allocate(Activation {
            sample_rate: 48_000.0,
            max_block_frames: 64,
        });
        let sent = vec![
            Event::PitchBend {
                sample_offset: 0,
                channel: 0,
                value: -0.5,
            },
            Event::NoteOn {
                sample_offset: 1,
                channel: 0,
                key: 60,
                velocity: 0.8,
            },
            Event::Controller {
                sample_offset: 2,
                channel: 0,
                controller: 1,
                value: 1.0,
            },
            Event::ChannelPressure {
                sample_offset: 3,
                channel: 0,
                value: 0.25,
            },
            // ⛔ TASK-618: and a note's own expression, for its key alone.
            Event::NoteExpression {
                sample_offset: 3,
                channel: 0,
                key: 60,
                kind: wavelyne_host::device::NoteExpressionKind::Tuning,
                value: 0.5,
            },
        ];
        let request = AudioMessage {
            frames: 4,
            events: sent.clone(),
            ..AudioMessage::default()
        };
        let mut payload = Vec::new();
        request.encode_into(&mut payload);
        sandbox.process(&payload).expect("well formed");
        let (_, _, told) = heard.lock().expect("not poisoned").clone();
        assert_eq!(
            told, sent,
            "⛔ the plugin was not handed the bend, the mod wheel, the pressure and the note's own tuning as sent"
        );
    }
}
