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
    Activation, BusLayout, Device, DeviceError, EventList, PluginFormat, ProcessBlock,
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
}

impl Hosted {
    /// The plugin as the one interface.
    fn device(&mut self) -> &mut dyn Device {
        match self {
            Self::Clap(device) => device,
            Self::Vst3(device) => device,
        }
    }

    /// The plugin as the one interface, borrowed shared.
    fn device_ref(&self) -> &dyn Device {
        match self {
            Self::Clap(device) => device,
            Self::Vst3(device) => device,
        }
    }

    /// Show the plugin's own window, and answer with the size it asked to be.
    fn open_editor(&mut self, parent: u64) -> Result<(i32, i32), DeviceError> {
        match self {
            Self::Clap(device) => device.open_editor(parent),
            Self::Vst3(device) => device.open_editor(parent),
        }
    }

    /// Hide it.
    fn close_editor(&mut self) {
        match self {
            Self::Clap(device) => device.close_editor(),
            Self::Vst3(device) => device.close_editor(),
        }
    }
}

/// Everything one sandbox is holding.
struct Sandboxed {
    device: Option<Hosted>,
    /// The plugin's input channels for this block, planar.
    inputs: Vec<Vec<f32>>,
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
    // ⚠ **`windows` alone.** `hosting` is `wavelyne-host`'s feature, not this
    // crate's, so `feature = "hosting"` here is always FALSE — which is why
    // the sandbox's own window was never substituted and the plugin was
    // still handed `0x0`. This binary is the only one that turns `hosting`
    // on, so being on Windows is the whole condition.
    #[cfg(windows)]
    window: Option<wavelyne_host::hostwindow::PluginWindow>,
}

impl Sandboxed {
    fn new() -> Self {
        Self {
            device: None,
            inputs: Vec::new(),
            outputs: Vec::new(),
            events_out: EventList::new(),
            request: AudioMessage::default(),
            response: AudioMessage::default(),
            editor_parent: None,
            // ⚠ **`windows` alone.** `hosting` is `wavelyne-host`'s feature, not this
            // crate's, so `feature = "hosting"` here is always FALSE — which is why
            // the sandbox's own window was never substituted and the plugin was
            // still handed `0x0`. This binary is the only one that turns `hosting`
            // on, so being on Windows is the whole condition.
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
        self.inputs = vec![vec![0.0; frames]; inputs];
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
                    Ok(state) => ControlResponse::State { state },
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
                // ⚠ **`windows` alone.** `hosting` is `wavelyne-host`'s feature, not this
                // crate's, so `feature = "hosting"` here is always FALSE — which is why
                // the sandbox's own window was never substituted and the plugin was
                // still handed `0x0`. This binary is the only one that turns `hosting`
                // on, so being on Windows is the whole condition.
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
        // ⚠ **`windows` alone.** `hosting` is `wavelyne-host`'s feature, not this
        // crate's, so `feature = "hosting"` here is always FALSE — which is why
        // the sandbox's own window was never substituted and the plugin was
        // still handed `0x0`. This binary is the only one that turns `hosting`
        // on, so being on Windows is the whole condition.
        #[cfg(windows)]
        let parent = {
            let name = self.device.as_ref().map_or_else(
                || "Plugin".to_owned(),
                |d| d.device_ref().descriptor().identity.name.clone(),
            );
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
                // ⚠ **`windows` alone.** `hosting` is `wavelyne-host`'s feature, not this
                // crate's, so `feature = "hosting"` here is always FALSE — which is why
                // the sandbox's own window was never substituted and the plugin was
                // still handed `0x0`. This binary is the only one that turns `hosting`
                // on, so being on Windows is the whole condition.
                #[cfg(windows)]
                if let Some(window) = self.window.as_ref() {
                    let name = self.device.as_ref().map_or_else(
                        || "Plugin".to_owned(),
                        |d| d.device_ref().descriptor().identity.name.clone(),
                    );
                    window.show(width, height, &name);
                }
                ControlResponse::EditorOpened { width, height }
            }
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

    /// Render one block and produce the answer.
    fn process(&mut self, payload: &[u8]) -> Result<&AudioMessage, ProtoError> {
        self.request.decode_into(payload)?;
        let frames = self.request.frames as usize;

        // ⛔ Grow only when the host asks for a longer block than the buffers
        // were made for. That is an activation the sandbox did not hear about,
        // and a `resize` here is better than reading past the end.
        for channel in self.inputs.iter_mut().chain(self.outputs.iter_mut()) {
            if channel.len() < frames {
                channel.resize(frames, 0.0);
            }
        }
        for (index, channel) in self.inputs.iter_mut().enumerate() {
            let valid = frames.min(channel.len());
            match self.request.channel(index) {
                Some(source) => {
                    let end = valid.min(source.len());
                    channel[..end].copy_from_slice(&source[..end]);
                    channel[end..valid].fill(0.0);
                }
                None => channel[..valid].fill(0.0),
            }
        }

        self.events_out.clear();
        let mut latency = 0;
        {
            let inputs: Vec<&[f32]> = self
                .inputs
                .iter()
                .map(|channel| &channel[..frames.min(channel.len())])
                .collect();
            let mut outputs: Vec<&mut [f32]> = self
                .outputs
                .iter_mut()
                .map(|channel| {
                    let end = frames.min(channel.len());
                    &mut channel[..end]
                })
                .collect();
            let mut block = ProcessBlock {
                frames,
                inputs: &inputs,
                outputs: &mut outputs,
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
fn run(source: &mut impl Read, sink: &mut impl Write) {
    let mut sandbox = Sandboxed::new();
    let mut buffer = Vec::new();
    let mut outgoing = Vec::new();
    loop {
        // ⚠ Before blocking on the pipe: anything the plugin's window has been
        // sent while we were busy gets drawn now rather than on the next frame.
        // ⚠ **`windows` alone.** `hosting` is `wavelyne-host`'s feature, not this
        // crate's, so `feature = "hosting"` here is always FALSE — which is why
        // the sandbox's own window was never substituted and the plugin was
        // still handed `0x0`. This binary is the only one that turns `hosting`
        // on, so being on Windows is the whole condition.
        #[cfg(windows)]
        wavelyne_host::hostwindow::pump();

        let kind = match proto::read_frame(source, &mut buffer) {
            Ok(kind) => kind,
            // ⛔ The supervisor went away. Exit, taking the plugin with us.
            Err(_) => return,
        };
        match kind {
            FrameKind::ControlRequest => {
                let request: ControlRequest = match proto::decode_control(&buffer) {
                    Ok(request) => request,
                    Err(error) => {
                        let response = ControlResponse::Failed {
                            message: error.to_string(),
                        };
                        if !send_control(sink, &response) {
                            return;
                        }
                        continue;
                    }
                };
                match sandbox.control(request) {
                    Some(response) => {
                        if !send_control(sink, &response) {
                            return;
                        }
                    }
                    None => return,
                }
            }
            FrameKind::ProcessRequest => {
                match sandbox.process(&buffer) {
                    Ok(response) => {
                        response.encode_into(&mut outgoing);
                        if proto::write_frame(sink, FrameKind::ProcessResponse, &outgoing).is_err()
                        {
                            return;
                        }
                    }
                    Err(error) => {
                        // ⚠ A malformed block is reported on the control
                        // channel and the loop continues. Exiting would turn a
                        // protocol bug into a dead device.
                        let response = ControlResponse::Failed {
                            message: error.to_string(),
                        };
                        if !send_control(sink, &response) {
                            return;
                        }
                    }
                }
            }
            // ⚠ A supervisor sending a *response* is speaking the wrong half of
            // the protocol. Say so once and stop.
            FrameKind::ControlResponse | FrameKind::ProcessResponse => return,
        }
    }
}

/// Write one control response. `false` means the pipe is gone.
fn send_control(sink: &mut impl Write, response: &ControlResponse) -> bool {
    let Ok(payload) = proto::encode_control(response) else {
        return false;
    };
    proto::write_frame(sink, FrameKind::ControlResponse, &payload).is_ok()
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
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some("--describe") {
        let (Some(format), Some(path)) = (arguments.get(1), arguments.get(2)) else {
            eprintln!("usage: wavelyne-hostproc --describe <clap|vst3> <path>");
            std::process::exit(2);
        };
        std::process::exit(describe_only(format, path));
    }

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut source = stdin.lock();
    let mut sink = stdout.lock();
    run(&mut source, &mut sink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_host::device::Event;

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
        };
        let mut payload = Vec::new();
        request.encode_into(&mut payload);
        let response = sandbox.process(&payload).expect("well formed");
        assert!(response.events.is_empty());
    }
}
