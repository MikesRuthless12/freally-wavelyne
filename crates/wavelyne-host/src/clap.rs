//! ⛔ **CLAP hosting** — TASK-068.
//!
//! ⛔ **Written before VST 3, and the roadmap says why**: *"this is the easier
//! of the two and it is written first so the `Device` abstraction is exercised
//! before the C++ bridge lands."* It did its job — [`crate::device`]'s
//! normalised parameter values, its single ordered event stream and its derived
//! [`crate::device::BusLayout::domain`] are all shapes this module argued for
//! against a real format rather than against Wavelyne's own effects.
//!
//! ## What this module is, and what it is not
//!
//! **It is:** `clack-host` (MIT / Apache-2.0, pure Rust) wrapped so a `.clap`
//! file becomes a [`Device`]. Entry, factory, instance, activation, audio ports,
//! note ports, parameters, state, latency and the GUI.
//!
//! ⛔ **It is not linked into the application.** It sits behind the `hosting`
//! feature, which only `wavelyne-hostproc` turns on. The binary a producer runs
//! cannot load a plugin at all; the process that can, does nothing else. That is
//! a property of the build, not a rule somebody follows.
//!
//! ## ⚠ The one `unsafe` in this file, and the site it replaces
//!
//! `PluginEntry::load` is `unsafe` because loading a shared library runs
//! somebody else's initialiser, and no wrapper can make that sound. The
//! workspace manifest lists the permitted sites and named *"the VST3 C++
//! bridge in Phase 6"* as the second. ⛔ **The bridge does not exist** — the SDK
//! went MIT and the binding is pure Rust — so the site did not appear beside the
//! one that was allowed for; **it moved into it**. This module and
//! [`crate::vst3`] are that one site, in Rust rather than C++, and it is a
//! smaller surface than the bridge would have been: two `dlopen`-shaped calls
//! and no hand-written C++ at all.
//!
//! ## ⚠ Threading
//!
//! CLAP has a strict thread model and `clack-host` encodes it in the type
//! system: [`PluginInstance`] is `!Send` and belongs to the main thread. That is
//! exactly why [`Device`] does **not** require `Send` — see its declaration.
//! Inside a sandbox this device never leaves the process's main thread, and
//! [`crate::sandbox::Sandbox`] is the `Send` half that faces the audio graph.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::CString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, PluginGui, Window};
use clack_extensions::latency::{HostLatency, HostLatencyImpl, PluginLatency};
use clack_extensions::note_ports::{NoteDialects, NotePortInfoBuffer, PluginNotePorts};
use clack_extensions::params::{ParamInfoBuffer, ParamInfoFlags, PluginParams};
use clack_extensions::render::{PluginRender, RenderMode};
use clack_extensions::state::PluginState;
use clack_host::events::event_types::{
    MidiEvent, NoteChokeEvent, NoteExpressionEvent, NoteExpressionType, NoteOffEvent, NoteOnEvent,
    ParamValueEvent, TransportEvent, TransportFlags,
};
use clack_host::events::Match;
use clack_host::plugin::PluginDescriptor;
use clack_host::prelude::*;
use clack_host::utils::{BeatTime, Cookie, SecondsTime};

use crate::device::{
    copy_lanes, copy_padded, Activation, BusInfo, BusKind, BusLayout, Device, DeviceDescriptor,
    DeviceError, Event, ParamFlags, ParamId, ParamInfo, PendingParams, PluginFormat, ProcessBlock,
    MAX_BUS_CHANNELS, MAX_STATE_BYTES,
};

/// ⛔ **The most parameters this host will read from one plugin.**
///
/// ⚠ The same bound `crate::vst3::MAX_PARAMS` carries, for the same reason, and
/// deliberately not shared: the two arrive as different integer types out of
/// two different C APIs, and a conversion in the middle would be one more place
/// to get a clamp wrong.
const MAX_PARAMS: u32 = 65_536;

/// ⛔⛔ **WHAT A PLUGIN ASKED OF THE HOST, WAITING FOR THE NEXT BLOCK** —
/// TASK-361H.
///
/// ▶ **These three requests were answered with nothing**, on the grounds that
/// a host honouring a restart mid-block would deactivate a plugin while the
/// transport rolls. ⚠ True of mid-block — and a request NOBODY honours is a
/// plugin that cannot tell its host anything. A `nih-plug` CLAP (Freally
/// Takelight, Wavelyne's stock vocal chain) reports a new latency by queueing
/// a task for its main thread and asking for a callback: the callback never
/// came, so its latency never reached Wavelyne and PDC compensated the
/// chain it was loaded with, whatever chain it then ran.
///
/// ⚠ **Flags, set from any thread, acted on BETWEEN blocks** — at the top of
/// `process`, on the sandbox's one thread, which is the plugin's main thread
/// too ([`ClapDevice::honour_requests`]). Nothing mid-block, as before.
#[derive(Default)]
struct WavelyneShared {
    /// The plugin asked to be deactivated and activated again.
    restart: AtomicBool,
    /// The plugin asked for its main-thread callback.
    callback: AtomicBool,
}

impl SharedHandler<'_> for WavelyneShared {
    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }
    fn request_process(&self) {}
    fn request_callback(&self) {
        self.callback.store(true, Ordering::Release);
    }
}

/// ⛔ **The host's main-thread half** — what `clap_host_latency.changed`
/// reaches. ⚠ A flag the next block reads, like [`WavelyneShared`]'s.
#[derive(Default)]
struct WavelyneMain {
    /// The plugin said its latency has changed.
    latency_changed: bool,
}

impl MainThreadHandler<'_> for WavelyneMain {}

impl HostLatencyImpl for WavelyneMain {
    fn changed(&mut self) {
        self.latency_changed = true;
    }
}

/// The host, as CLAP sees it.
struct WavelyneHost;

impl HostHandlers for WavelyneHost {
    type Shared<'a> = WavelyneShared;
    type MainThread<'a> = WavelyneMain;
    type AudioProcessor<'a> = ();

    /// ⛔ **`latency`**, so a plugin has somewhere to say its delay moved.
    fn declare_extensions(builder: &mut HostExtensions<Self>, _shared: &Self::Shared<'_>) {
        builder.register::<HostLatency>();
    }
}

/// ⛔⛔ **A `Write` THAT STOPS AT A BOUND INSTEAD OF GROWING PAST IT.**
///
/// ⚠ **For a buffer somebody else's code fills.** A plugin's `save` is handed a
/// writer and decides how much to put in it; a plain `Vec` says yes to all of
/// it, and a check afterwards is a check on an allocation that already happened.
/// ▶ See `ClapDevice::save_state`, and `vst3.rs`'s incremental bound, which is
/// the same rule applied to the other backend.
struct Bounded {
    held: Vec<u8>,
    max: usize,
    /// ⚠ Sticky: once past the bound every later write is refused too, so a
    /// plugin that ignores one failure cannot fill the buffer with the next.
    over: bool,
}

impl Bounded {
    const fn new(max: usize) -> Self {
        Self {
            held: Vec::new(),
            max,
            over: false,
        }
    }

    /// The bytes, or the refusal. ⚠ Named `finish` rather than `into_inner`
    /// because it can say no.
    fn finish(self) -> Result<Vec<u8>, DeviceError> {
        if self.over {
            return Err(DeviceError::StateTooLarge {
                got: self.max.saturating_add(1),
            });
        }
        Ok(self.held)
    }
}

/// What a plugin's `save` into a [`Bounded`] comes to.
///
/// ⛔ Gemini's review, B-26: **the bound is asked first.** A state past it makes the writer
/// refuse, the plugin's `save` then fails, and reading that failure first called a state too
/// large a crash.
fn kept(saved: Result<(), String>, buffer: Bounded) -> Result<Vec<u8>, DeviceError> {
    if buffer.over {
        return buffer.finish();
    }
    saved.map_err(DeviceError::Crashed)?;
    buffer.finish()
}

impl std::io::Write for Bounded {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.over || self.held.len().saturating_add(buf.len()) > self.max {
            self.over = true;
            // ⚠ **An error, not a short write.** A short write invites a caller
            // to loop, and the whole point is that it must not keep going.
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "the plugin's state is larger than Wavelyne will hold",
            ));
        }
        self.held.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// One CLAP plugin, loaded, as a [`Device`].
pub struct ClapDevice {
    // ⛔ Declaration order IS drop order. The processor holds the instance's
    // internals, the instance holds symbols from the entry, and the entry
    // unloads the shared library. Reversing these frees a library while its
    // code is still on the stack.
    processor: Option<PluginAudioProcessor<WavelyneHost>>,
    instance: PluginInstance<WavelyneHost>,
    /// ⛔ **Held to keep the shared library loaded, and read by nothing.**
    ///
    /// ⚠ The compiler is right that nothing reads it and wrong that it does
    /// nothing: dropping it unloads the `.clap`, and the field's *position*
    /// below `instance` is what makes that happen last. `#[expect]` rather than
    /// `#[allow]` so the day something does read it, this line has to go.
    #[expect(dead_code)]
    entry: PluginEntry,

    descriptor: DeviceDescriptor,
    params: Vec<ParamInfo>,
    values: HashMap<ParamId, f64>,
    layout: BusLayout,
    latency: u32,
    activation: Option<Activation>,
    fault: Option<DeviceError>,
    editor_open: bool,

    input_ports: AudioPorts,
    output_ports: AudioPorts,
    input_channels: Vec<Vec<f32>>,
    output_channels: Vec<Vec<f32>>,
    /// ⛔ **The side chain's channels** — TASK-361H: the plugin's second
    /// input port, when it is an auxiliary one after its main. Empty otherwise.
    key_channels: Vec<Vec<f32>>,
    events_in: EventBuffer,
    events_out: EventBuffer,
    /// ⛔ **Values the host set, waiting for the next block** — IT4. CLAP has
    /// no "set this now" outside the event stream, so `set_param` queues here
    /// and `process` sends each as a `ParamValue` event at the top of the next
    /// block. ⚠ Coalescing and preallocated — see [`PendingParams`].
    pending: PendingParams,
    steady_time: u64,
    /// ⛔⛔ **The input note port that hears MIDI**, read at every activation
    /// — R3-8, the M3 review of 2026-10-31. `None`: no port declares it, and
    /// the track's wheels reach nothing — see [`midi_port`].
    midi_port: Option<u16>,
    /// ⛔⛔ **Whether the note port the notes go to speaks CLAP's own dialect** — TASK-618,
    /// read at every activation with [`Self::midi_port`]. Only then is a note's own
    /// expression a CLAP note expression; see [`takes_expressions`].
    expressions: bool,
    /// ⛔ **The id each key was last struck with** — TASK-618, one per strike, for a plugin that
    /// takes note expression: see `crate::noteids::NoteIds`.
    note_ids: crate::noteids::NoteIds,
}

impl ClapDevice {
    /// ⛔ **Open a `.clap` and instantiate one plugin from it.**
    ///
    /// ⚠ A `.clap` file is an *entry*, not a plugin: one file may hold a
    /// hundred. `uid` picks which, and an empty `uid` takes the first — which is
    /// what a scan wants and what a project never relies on.
    ///
    /// # Errors
    /// [`DeviceError::NotLoadable`] when the file will not open,
    /// [`DeviceError::NoSuchPlugin`] when it opens and does not hold `uid`.
    pub fn open(path: &Path, uid: &str) -> Result<Self, DeviceError> {
        let display = path.display().to_string();
        // SAFETY: loading a shared library runs its initialiser, and nothing can
        // make that sound — which is the whole reason a plugin runs in a
        // sandbox process. See the module header.
        let entry =
            unsafe { PluginEntry::load(path) }.map_err(|error| DeviceError::NotLoadable {
                path: display.clone(),
                reason: error.to_string(),
            })?;

        let (plugin_id, name, vendor, version) = {
            let factory = entry
                .get_plugin_factory()
                .ok_or_else(|| DeviceError::NotLoadable {
                    path: display.clone(),
                    reason: "the file has no CLAP plugin factory".to_owned(),
                })?;
            let chosen = factory
                .plugin_descriptors()
                .find(|descriptor| match descriptor.id() {
                    Some(id) => uid.is_empty() || id.to_bytes() == uid.as_bytes(),
                    None => false,
                })
                .ok_or_else(|| DeviceError::NoSuchPlugin {
                    bundle: display.clone(),
                    uid: uid.to_owned(),
                })?;
            (
                chosen.id().map(std::ffi::CStr::to_owned).ok_or_else(|| {
                    DeviceError::NoSuchPlugin {
                        bundle: display.clone(),
                        uid: uid.to_owned(),
                    }
                })?,
                text(chosen.name()),
                text(chosen.vendor()),
                text(chosen.version()),
            )
        };

        let host_info = HostInfo::new(
            "Freally Wavelyne",
            "Freally",
            // ⚠ The public face a plugin may show: the product's site, never the
            // private source repository.
            "https://freallyproducts.com/freally-wavelyne/",
            env!("CARGO_PKG_VERSION"),
        )
        .map_err(|error| DeviceError::NotLoadable {
            path: display.clone(),
            reason: error.to_string(),
        })?;

        let mut instance = PluginInstance::<WavelyneHost>::new(
            |_| WavelyneShared::default(),
            |_| WavelyneMain::default(),
            &entry,
            &plugin_id,
            &host_info,
        )
        .map_err(|error| DeviceError::NotLoadable {
            path: display.clone(),
            reason: error.to_string(),
        })?;

        let params = read_params(&mut instance);
        let layout = read_layout(&mut instance);
        let latency = read_latency(&mut instance).unwrap_or(0);
        let has_editor = instance
            .plugin_handle()
            .get_extension::<PluginGui>()
            .is_some();

        let values = params
            .iter()
            .map(|info| (info.id, info.default_normalized))
            .collect();

        let descriptor = DeviceDescriptor {
            identity: wavelyne_project::track::PluginIdentity {
                uid: plugin_id.to_string_lossy().into_owned(),
                name,
                vendor,
                version,
            },
            format: PluginFormat::Clap,
            path: display,
            domain: layout.domain(),
            has_editor,
            what_it_is: String::new(),
        };

        Ok(Self {
            processor: None,
            instance,
            entry,
            descriptor,
            params,
            values,
            layout,
            latency,
            activation: None,
            fault: None,
            editor_open: false,
            input_ports: AudioPorts::with_capacity(0, 0),
            output_ports: AudioPorts::with_capacity(0, 0),
            input_channels: Vec::new(),
            output_channels: Vec::new(),
            key_channels: Vec::new(),
            events_in: EventBuffer::with_capacity(EVENTS_IN),
            events_out: EventBuffer::with_capacity(crate::device::MAX_BLOCK_EVENTS),
            pending: PendingParams::with_capacity(crate::device::MAX_BLOCK_EVENTS),
            steady_time: 0,
            midi_port: None,
            expressions: false,
            note_ids: crate::noteids::NoteIds::new(),
        })
    }

    /// ⛔ **Every plugin inside one `.clap` file**, for the scanner.
    ///
    /// ⚠ This is what makes a scan honest about a bundle: Surge XT ships one
    /// file with several plugins in it, and a scanner that reported the file
    /// would offer a producer one entry where there are four.
    ///
    /// # Errors
    /// [`DeviceError::NotLoadable`] when the file will not open.
    pub fn describe_all(path: &Path) -> Result<Vec<DeviceDescriptor>, DeviceError> {
        let display = path.display().to_string();
        // SAFETY: as in `open` — and this is exactly why a scan runs in a
        // throwaway process (TASK-070).
        let entry =
            unsafe { PluginEntry::load(path) }.map_err(|error| DeviceError::NotLoadable {
                path: display.clone(),
                reason: error.to_string(),
            })?;
        let factory = entry
            .get_plugin_factory()
            .ok_or_else(|| DeviceError::NotLoadable {
                path: display.clone(),
                reason: "the file has no CLAP plugin factory".to_owned(),
            })?;
        Ok(factory
            .plugin_descriptors()
            .filter_map(|descriptor| {
                let id = descriptor.id()?;
                Some(DeviceDescriptor {
                    identity: wavelyne_project::track::PluginIdentity {
                        uid: id.to_string_lossy().into_owned(),
                        name: text(descriptor.name()),
                        vendor: text(descriptor.vendor()),
                        version: text(descriptor.version()),
                    },
                    format: PluginFormat::Clap,
                    path: display.clone(),
                    // ⚠ Guessed from the plugin's own feature list rather than
                    // from its ports, because instantiating every plugin on the
                    // machine to ask is what makes a scan take an hour. The
                    // ports are read for real when the device is loaded.
                    domain: domain_from_features(descriptor),
                    // ⛔⛔ **AN OFFER, NOT A CLAIM.** A CLAP's `gui` extension can
                    // only be read from an INSTANTIATED plugin, and instantiating
                    // every plugin on the machine is what makes a scan take an
                    // hour — the same reason `domain` above is a guess. ⚠ This was
                    // `false`, which disabled `Open` on **every CLAP ever
                    // scanned**, including Freally MIDI Master. The plugin is
                    // asked when it is loaded, and refuses honestly if it has
                    // none — see `DeviceError::NoEditor`.
                    has_editor: true,
                    what_it_is: String::new(),
                })
            })
            .collect())
    }

    /// ⛔⛔ **WHETHER THIS INSTANCE RENDERS OFFLINE — AN EXPORT** (TASK-368B),
    /// through CLAP's `render` extension: the twin of VST 3's `kOffline`.
    ///
    /// ▶ TASK-368 told a VST 3 and refused every CLAP, because
    /// `clack-extensions` was built without `render` — so a CLAP that renders
    /// better offline (a finer oversampler, a sampler streaming its whole
    /// library) exported in its real-time mode.
    ///
    /// ⚠ **Answers `false` only when the plugin DECLINES** — a plugin with a
    /// hard real-time requirement, a proxy for hardware, may. ⚠ A plugin
    /// without the extension answers `true`: CLAP's `render.h` says such a
    /// plugin *"does not care"* and renders the same either way, so there is
    /// nothing to tell it and nothing it renders differently. ⚠ A main-thread
    /// call, legal whether or not the plugin is active — the sandbox sends it
    /// before the export's activation.
    pub fn set_offline(&mut self, offline: bool) -> bool {
        let Some(render) = self
            .instance
            .plugin_handle()
            .get_extension::<PluginRender>()
        else {
            return true;
        };
        let mode = if offline {
            RenderMode::Offline
        } else {
            RenderMode::Realtime
        };
        render.set(&mut self.instance.plugin_handle(), mode).is_ok()
    }

    /// Make the buffers this activation needs.
    fn allocate(&mut self, activation: Activation) {
        let frames = activation.max_block_frames as usize;
        let inputs = self.layout.main_input_channels() as usize;
        let outputs = self.layout.main_output_channels() as usize;
        // ⛔ TASK-361H: the side chain, as its own port after the main one.
        let key = self.layout.key_input_channels() as usize;
        self.input_channels = vec![vec![0.0; frames]; inputs];
        self.output_channels = vec![vec![0.0; frames]; outputs];
        self.key_channels = vec![vec![0.0; frames]; key];
        self.input_ports =
            AudioPorts::with_capacity((inputs + key).max(1), if key > 0 { 2 } else { 1 });
        self.output_ports = AudioPorts::with_capacity(outputs.max(1), 1);
    }
}

impl std::fmt::Debug for ClapDevice {
    /// ⚠ Hand-written because `clack-host`'s types are not `Debug` and a device
    /// still has to be printable — a test asserting on `Result<Device, _>`
    /// needs it, and so does a log line naming the plugin that just died.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClapDevice")
            .field("name", &self.descriptor.identity.name)
            .field("uid", &self.descriptor.identity.uid)
            .field("path", &self.descriptor.path)
            .field("params", &self.params.len())
            .field("latency", &self.latency)
            .field("active", &self.processor.is_some())
            .finish()
    }
}

/// ⚠ **One port's channels, `frames` long, as CLAP input channels.** One
/// function for both of `process`'s input ports, so the signal's and the side
/// chain's are one type and fit one array (TASK-361H).
fn input_lanes(
    channels: &mut [Vec<f32>],
    frames: usize,
) -> impl Iterator<Item = InputChannel<'_, f32>> {
    channels
        .iter_mut()
        .map(move |channel| InputChannel::variable(&mut channel[..frames]))
}

/// A `CStr` from a plugin, or an empty string.
fn text(value: Option<&std::ffi::CStr>) -> String {
    value.map_or_else(String::new, |text| text.to_string_lossy().into_owned())
}

/// What kind of device a plugin's own feature list says it is.
///
/// ⚠ CLAP's features are advisory strings. `instrument` and `note-effect` are
/// the two that matter; everything else is an audio effect, which is also the
/// right answer when a plugin declares nothing at all.
fn domain_from_features(descriptor: &PluginDescriptor) -> wavelyne_project::track::Domain {
    use wavelyne_project::track::Domain;
    let mut domain = Domain::Audio;
    for feature in descriptor.features() {
        match feature.to_bytes() {
            b"instrument" => return Domain::Instrument,
            b"note-effect" => domain = Domain::Note,
            _ => {}
        }
    }
    domain
}

/// ⚠ **The delay the plugin reports now**, or `None` for one without CLAP's
/// `latency` extension. Read at load, after an activation, after a state, and
/// when the plugin says it moved (TASK-361H) — one read, four moments.
fn read_latency(instance: &mut PluginInstance<WavelyneHost>) -> Option<u32> {
    let extension = instance.plugin_handle().get_extension::<PluginLatency>()?;
    Some(extension.get(&mut instance.plugin_handle()))
}

/// Read every parameter the plugin has.
fn read_params(instance: &mut PluginInstance<WavelyneHost>) -> Vec<ParamInfo> {
    let Some(extension) = instance.plugin_handle().get_extension::<PluginParams>() else {
        return Vec::new();
    };
    // ⛔ **Bounded before it is reserved for**, exactly as the VST 3 side is:
    // the count is somebody else's number and a garbage one is a multi-gigabyte
    // reservation that aborts rather than failing by name.
    let count = extension
        .count(&mut instance.plugin_handle())
        .min(MAX_PARAMS);
    let mut buffer = ParamInfoBuffer::new();
    let mut params = Vec::with_capacity(count as usize);
    for index in 0..count {
        let Some(info) = extension.get_info(&mut instance.plugin_handle(), index, &mut buffer)
        else {
            continue;
        };
        let step_count = if info.flags.contains(ParamInfoFlags::IS_STEPPED) {
            // ⚠ CLAP has no step *count*; a stepped parameter's range is in
            // whole numbers. The count is therefore the range itself, and a
            // range that is not a whole number of steps reads as continuous
            // rather than as a lie.
            let span = info.max_value - info.min_value;
            u32::try_from(span.round() as i64).unwrap_or(0)
        } else {
            0
        };
        let span = info.max_value - info.min_value;
        let default_normalized = if span == 0.0 || !span.is_finite() {
            0.0
        } else {
            ((info.default_value - info.min_value) / span).clamp(0.0, 1.0)
        };
        params.push(ParamInfo {
            id: ParamId(info.id.get()),
            name: String::from_utf8_lossy(info.name).into_owned(),
            module: String::from_utf8_lossy(info.module).into_owned(),
            // ⚠ CLAP does not carry a unit separately — the plugin formats the
            // whole string itself. `format_param` is the honest answer, and
            // this stays empty rather than being guessed at from the name.
            unit: String::new(),
            min_plain: info.min_value,
            max_plain: info.max_value,
            default_normalized,
            step_count,
            flags: ParamFlags {
                automatable: info.flags.contains(ParamInfoFlags::IS_AUTOMATABLE),
                read_only: info.flags.contains(ParamInfoFlags::IS_READONLY),
                is_bypass: info.flags.contains(ParamInfoFlags::IS_BYPASS),
                stepped: info.flags.contains(ParamInfoFlags::IS_STEPPED),
            },
        });
    }
    params
}

/// Read every audio and note port.
fn read_layout(instance: &mut PluginInstance<WavelyneHost>) -> BusLayout {
    let mut layout = BusLayout::default();
    if let Some(extension) = instance.plugin_handle().get_extension::<PluginAudioPorts>() {
        let mut buffer = AudioPortInfoBuffer::new();
        for is_input in [true, false] {
            let count = extension.count(&mut instance.plugin_handle(), is_input);
            for index in 0..count {
                let Some(info) =
                    extension.get(&mut instance.plugin_handle(), index, is_input, &mut buffer)
                else {
                    continue;
                };
                let bus = BusInfo {
                    name: String::from_utf8_lossy(info.name).into_owned(),
                    // ⛔ Bounded before anything is allocated for it. A plugin
                    // reporting four billion channels is a plugin, not a
                    // hypothesis.
                    channels: u16::try_from(info.channel_count)
                        .unwrap_or(MAX_BUS_CHANNELS)
                        .min(MAX_BUS_CHANNELS),
                    kind: if info.flags.contains(AudioPortFlags::IS_MAIN) {
                        BusKind::Main
                    } else {
                        BusKind::Aux
                    },
                    active: true,
                };
                if is_input {
                    layout.inputs.push(bus);
                } else {
                    layout.outputs.push(bus);
                }
            }
        }
    }
    if let Some(extension) = instance.plugin_handle().get_extension::<PluginNotePorts>() {
        let mut buffer = NotePortInfoBuffer::new();
        for is_input in [true, false] {
            let count = extension.count(&mut instance.plugin_handle(), is_input);
            let mut kept = 0_u16;
            for index in 0..count {
                if extension
                    .get(&mut instance.plugin_handle(), index, is_input, &mut buffer)
                    .is_some()
                {
                    kept = kept.saturating_add(1);
                }
            }
            if is_input {
                layout.note_inputs = kept;
            } else {
                layout.note_outputs = kept;
            }
        }
    }
    // ⚠ A plugin with no audio-ports extension at all is still a stereo effect
    // in practice — the extension is optional and older plugins omit it. An
    // empty layout would make it a note device by `domain()`, which it is not.
    if layout.inputs.is_empty() && layout.outputs.is_empty() && layout.note_inputs == 0 {
        layout.inputs.push(BusInfo {
            name: "In".to_owned(),
            channels: 2,
            kind: BusKind::Main,
            active: true,
        });
        layout.outputs.push(BusInfo {
            name: "Out".to_owned(),
            channels: 2,
            kind: BusKind::Main,
            active: true,
        });
    }
    layout
}

/// ⚠ The dialects every INPUT note port declares, in port order — read off
/// the audio thread, at activation.
fn input_note_dialects(instance: &mut PluginInstance<WavelyneHost>) -> Vec<NoteDialects> {
    let Some(extension) = instance.plugin_handle().get_extension::<PluginNotePorts>() else {
        return Vec::new();
    };
    let mut buffer = NotePortInfoBuffer::new();
    let count = extension.count(&mut instance.plugin_handle(), true);
    (0..count)
        .map(|index| {
            extension
                .get(&mut instance.plugin_handle(), index, true, &mut buffer)
                .map_or(NoteDialects::empty(), |info| info.supported_dialects)
        })
        .collect()
}

/// ⛔⛔ **WHICH INPUT NOTE PORT HEARS MIDI** — R3-8, the M3 review of
/// 2026-10-31: the first whose dialects include MIDI (MPE's is MIDI too), or
/// `None`.
///
/// ▶ TASK-381 sent the track's wheels as MIDI on port 0 whatever port 0
/// declared: a plugin whose only note port speaks CLAP's own dialect was
/// handed events its port says it does not take, and one whose MIDI port is
/// its second heard nothing. ⚠ The notes are not moved: they are CLAP's own
/// events on port 0, as they were. The wheels, which only MIDI can carry for
/// the whole channel, go where MIDI is spoken or nowhere.
fn midi_port(dialects: &[NoteDialects]) -> Option<u16> {
    dialects
        .iter()
        .position(|port| port.intersects(NoteDialects::MIDI | NoteDialects::MIDI_MPE))
        .and_then(|at| u16::try_from(at).ok())
}

/// ⛔⛔ **ONE OF THE TRACK'S WHEELS, AS MIDI ON THE PORT THAT HEARS IT** —
/// TASK-381's bytes, R3-8's port.
fn push_wheel(events: &mut EventBuffer, event: &Event, time: u32, port: Option<u16>) {
    if let (Some(port), Some(data)) = (port, event.midi_bytes()) {
        events.push(&MidiEvent::new(time, port, data));
    }
}

/// ⛔⛔ **WHETHER THE NOTES' PORT TAKES CLAP'S NOTE EXPRESSIONS** — TASK-618. Every note goes
/// to input port 0 (`process`), so its expressions can only reach a voice there, and only
/// through CLAP's own dialect: the MIDI dialects carry no note expression.
fn takes_expressions(dialects: &[NoteDialects]) -> bool {
    dialects
        .first()
        .is_some_and(|port| port.contains(NoteDialects::CLAP))
}

/// ⛔ **Wavelyne's kind of note expression as CLAP's** — TASK-618. The values are already in
/// CLAP's units ([`crate::device::NoteExpressionKind`]).
const fn clap_expression(kind: crate::device::NoteExpressionKind) -> NoteExpressionType {
    match kind {
        crate::device::NoteExpressionKind::Pressure => NoteExpressionType::Pressure,
        crate::device::NoteExpressionKind::Brightness => NoteExpressionType::Brightness,
        crate::device::NoteExpressionKind::Tuning => NoteExpressionType::Tuning,
        crate::device::NoteExpressionKind::Pan => NoteExpressionType::Pan,
    }
}

/// ⛔⛔ **A NOTE'S OWN EXPRESSION, AS THIS PLUGIN CAN HEAR IT** — TASK-618: a CLAP note
/// expression on the notes' port when it speaks CLAP's dialect; else a note's pressure as
/// MIDI's poly aftertouch on the port that hears MIDI (lossless per key); else nothing — the
/// fallback every plugin had, and never the whole channel's wheel.
fn push_expression(
    events: &mut EventBuffer,
    event: &Event,
    time: u32,
    expressions: bool,
    midi_port: Option<u16>,
    id: i32,
) {
    let Event::NoteExpression {
        channel,
        key,
        kind,
        value,
        ..
    } = *event
    else {
        return;
    };
    if expressions {
        events.push(&NoteExpressionEvent::new(
            time,
            note_target(channel, key, id),
            clap_expression(kind),
            kind.clamp(value),
        ));
    } else if let (Some(port), Some(data)) = (midi_port, event.poly_pressure_bytes()) {
        events.push(&MidiEvent::new(time, port, data));
    }
}

/// ⛔ **The note a CLAP event is for**: port 0 (where every note goes), its channel and key,
/// and the strike's own id (see `crate::noteids::NoteIds`).
/// ⚠ `-1` (no id: a plugin without note expression, or a key never struck) is the wildcard, as
/// every note went out before.
fn note_target(channel: u8, key: u8, id: i32) -> Pckn {
    let note = u32::try_from(id).map_or(Match::All, Match::Specific);
    Pckn::new(0_u16, u16::from(channel), u16::from(key), note)
}

/// Turn Wavelyne's transport into the one CLAP event that carries it.
fn transport_event(transport: &crate::device::TransportInfo) -> TransportEvent {
    let mut flags = TransportFlags::HAS_TEMPO
        | TransportFlags::HAS_BEATS_TIMELINE
        | TransportFlags::HAS_SECONDS_TIMELINE
        | TransportFlags::HAS_TIME_SIGNATURE;
    if transport.playing {
        flags |= TransportFlags::IS_PLAYING;
    }
    if transport.recording {
        flags |= TransportFlags::IS_RECORDING;
    }
    if transport.looping {
        flags |= TransportFlags::IS_LOOP_ACTIVE;
    }
    TransportEvent {
        header: EventHeader::new_core(0, clack_host::events::EventFlags::empty()),
        flags,
        song_pos_beats: BeatTime::from_float(transport.position_beats),
        song_pos_seconds: SecondsTime::from_float(transport.position_seconds),
        tempo: transport.tempo,
        tempo_inc: 0.0,
        loop_start_beats: BeatTime::from_float(transport.loop_start_beats),
        loop_end_beats: BeatTime::from_float(transport.loop_end_beats),
        // ⛔⛔ **THESE FOUR WERE ZERO WHILE THE FLAGS SAID THEY WERE VALID.**
        //
        // ⚠ `HAS_SECONDS_TIMELINE` is declared above, so a plugin reading the
        // loop in seconds was handed `0 .. 0` and told to trust it; and every
        // bar claimed to start at the top of the song. ⚠ The bar maths is
        // `TransportInfo`'s, not this file's — VST 3 asks the same question and
        // the two answers must not be able to differ.
        // ⚠ **Off the tempo map, like `song_pos_seconds` beside them.** They
        // were `beats * seconds_per_beat`, which is a second clock: with a map of
        // two points the loop in seconds and the position in seconds disagreed
        // inside one event, both flagged valid by `HAS_SECONDS_TIMELINE`.
        loop_start_seconds: SecondsTime::from_float(transport.loop_start_seconds),
        loop_end_seconds: SecondsTime::from_float(transport.loop_end_seconds),
        bar_start: BeatTime::from_float(transport.bar_start_beats()),
        bar_number: transport.bar_number(),
        time_signature_numerator: transport.time_sig_numerator,
        time_signature_denominator: transport.time_sig_denominator,
    }
}

impl Device for ClapDevice {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    fn activate(&mut self, activation: Activation) -> Result<(), DeviceError> {
        if !activation.is_plausible() {
            return Err(DeviceError::ImplausibleActivation(activation));
        }
        self.deactivate();
        self.allocate(activation);
        let configuration = PluginAudioConfiguration {
            sample_rate: activation.sample_rate,
            min_frames_count: 1,
            max_frames_count: activation.max_block_frames,
        };
        let processor = self
            .instance
            .activate(|_, _| (), configuration)
            .map_err(|_| DeviceError::ActivationRefused {
                sample_rate: activation.sample_rate,
                frames: activation.max_block_frames,
            })?;
        self.processor = Some(processor.into());
        self.activation = Some(activation);
        // ⛔ Re-read after activation, not only at load. A plugin in linear
        // phase reports a different latency from the same plugin in minimum
        // phase, and both are the same plugin.
        self.latency = read_latency(&mut self.instance).unwrap_or(0);
        // ⛔⛔ R3-8: and which note port hears MIDI — read here, where the
        // ports a plugin rescanned since it loaded are the ones it processes
        // with. See `midi_port`.
        let dialects = input_note_dialects(&mut self.instance);
        self.midi_port = midi_port(&dialects);
        // ⛔ TASK-618: and whether the notes' port takes CLAP's note expressions.
        self.expressions = takes_expressions(&dialects);
        Ok(())
    }

    fn deactivate(&mut self) {
        if let Some(processor) = self.processor.take() {
            // ⛔ Stop first, then drop, then deactivate — in that order.
            // `into_stopped` is infallible and takes the already-stopped case,
            // and dropping the handle is what lets `try_deactivate` succeed.
            drop(processor.into_stopped());
            // ⚠ The result is deliberately ignored: a plugin that was never
            // activated answers `Err`, and "it is already deactivated" is the
            // outcome this method exists to reach.
            let _ = self.instance.try_deactivate();
        }
        self.activation = None;
    }

    fn is_active(&self) -> bool {
        self.processor.is_some()
    }

    fn params(&self) -> &[ParamInfo] {
        &self.params
    }

    fn param_value(&self, id: ParamId) -> Result<f64, DeviceError> {
        self.values
            .get(&id)
            .copied()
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
        self.values.insert(id, clamped);
        // ⛔⛔ **IT4 — AND QUEUED FOR THE PLUGIN.** This used to record the value
        // for `param_value` and nothing else, while `process` built the plugin's
        // input events from the block alone — so a CLAP parameter the host moved
        // changed the number on the card and never the sound. ⚠ Queued rather
        // than pushed through `flush`: CLAP has no "set this now" outside the
        // event stream, and the next block is the moment an automation curve
        // writing the same parameter would land too.
        self.pending.set(id, clamped);
        Ok(())
    }

    fn format_param(&mut self, id: ParamId, normalized: f64) -> Option<String> {
        let info = self.params.iter().find(|info| info.id == id)?.clone();
        let extension = self
            .instance
            .plugin_handle()
            .get_extension::<PluginParams>()?;
        let clap_id = ClapId::from_raw(id.0)?;
        let mut buffer = [0_u8; 256];
        let text = extension
            .value_to_text(
                &mut self.instance.plugin_handle(),
                clap_id,
                info.to_plain(normalized),
                &mut buffer,
            )
            .ok()?;
        Some(String::from_utf8_lossy(text).into_owned())
    }

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn bus_layout(&self) -> &BusLayout {
        &self.layout
    }

    fn set_bus_layout(&mut self, _layout: &BusLayout) -> Result<(), DeviceError> {
        // ⛔ CLAP has no host-driven bus negotiation in its base extension: the
        // plugin declares its ports and the host uses them. Refusing is the
        // truthful answer, and it is what the device rack shows.
        Err(DeviceError::BusLayoutRefused)
    }

    fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
        let Some(extension) = self.instance.plugin_handle().get_extension::<PluginState>() else {
            // ⚠ A plugin with no state extension has no state, and an empty
            // blob is the honest record of that. It reloads to its defaults,
            // which is what it would have done anyway.
            return Ok(Vec::new());
        };
        // ⛔⛔ **BOUNDED WHILE IT IS BEING WRITTEN, NOT AFTERWARDS.**
        //
        // ▶ Found by the TASK-141 parser audit. This was a bare `Vec::new()`
        // handed to a plugin's own `save`, with the cap consulted only once that
        // call had returned — so a plugin that wrote a hundred gigabytes did so
        // before anything looked. ⚠ `vst3.rs`'s writer gets the same operation
        // right: it checks `cursor.saturating_add(wanted)` on every write, before
        // the `resize`. Two backends, one rule, and one of them was not following
        // it.
        //
        // ⚠ **The sandbox is a mitigation, not the fix.** This runs inside
        // `wavelyne-hostproc`, so an abort here is the sandbox's and `Sandbox`
        // reports it as a crash — which is what the sandbox is for. But
        // `proto.rs` states the rule plainly: a sandbox is *"somebody else's code
        // in a process Wavelyne started; its output is exactly as untrusted as a
        // project file"*.
        let mut buffer = Bounded::new(MAX_STATE_BYTES);
        let saved = extension
            .save(&mut self.instance.plugin_handle(), &mut buffer)
            .map_err(|error| error.to_string());
        kept(saved, buffer)
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError> {
        if state.len() > MAX_STATE_BYTES {
            return Err(DeviceError::StateTooLarge { got: state.len() });
        }
        if state.is_empty() {
            return Ok(());
        }
        let Some(extension) = self.instance.plugin_handle().get_extension::<PluginState>() else {
            return Err(DeviceError::StateRefused);
        };
        extension
            .load(&mut self.instance.plugin_handle(), &mut &state[..])
            .map_err(|_| DeviceError::StateRefused)?;
        // ⛔ Both of these can change when a state is loaded, and a host that
        // did not re-read them would draw the previous preset's knobs and
        // compensate the previous preset's delay.
        self.params = read_params(&mut self.instance);
        self.latency = read_latency(&mut self.instance).unwrap_or(self.latency);
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
        // ⛔ TASK-361H — what the plugin asked for since the last block,
        // BETWEEN blocks, before anything below borrows the processor.
        self.honour_requests();
        let Some(processor) = self.processor.as_mut() else {
            block.silence_outputs();
            return;
        };
        let frames = block.frames.min(
            self.activation
                .map_or(0, |activation| activation.max_block_frames as usize),
        );
        if frames == 0 {
            block.silence_outputs();
            return;
        }

        // Inputs into the plugin's own buffers.
        copy_lanes(&mut self.input_channels, block.inputs, frames);
        // ⛔ TASK-361H: the side chain, or silence where nothing keys it.
        copy_lanes(&mut self.key_channels, block.key, frames);

        // Events in.
        self.events_in.clear();
        self.events_out.clear();
        // ⛔⛔ IT4 — what the host set since the last block, first and at time
        // zero, so the block's own automation below can still move the same
        // parameter later in the block. ⚠ Drained without allocating: the
        // queue keeps its capacity.
        {
            let params = &self.params;
            let events_in = &mut self.events_in;
            self.pending.drain(|id, normalized| {
                let Some(clap_id) = ClapId::from_raw(id.0) else {
                    return;
                };
                let Some(info) = params.iter().find(|info| info.id == id) else {
                    return;
                };
                events_in.push(&ParamValueEvent::new(
                    0,
                    clap_id,
                    Pckn::match_all(),
                    info.to_plain(normalized),
                    Cookie::empty(),
                ));
            });
        }
        for event in block.events_in {
            let time = event.sample_offset().min(frames.saturating_sub(1) as u32);
            match *event {
                // ⛔ TASK-618: each strike its own id, for a plugin that takes note
                // expression — its off, its choke and its expressions name that one.
                Event::NoteOn {
                    channel,
                    key,
                    velocity,
                    ..
                } => {
                    let id = self.note_ids.strike(self.expressions, channel, key);
                    self.events_in.push(&NoteOnEvent::new(
                        time,
                        note_target(channel, key, id),
                        velocity,
                    ));
                }
                Event::NoteOff {
                    channel,
                    key,
                    velocity,
                    ..
                } => self.events_in.push(&NoteOffEvent::new(
                    time,
                    note_target(
                        channel,
                        key,
                        self.note_ids.of(self.expressions, channel, key),
                    ),
                    velocity,
                )),
                Event::NoteChoke { channel, key, .. } => self.events_in.push(&NoteChokeEvent::new(
                    time,
                    note_target(
                        channel,
                        key,
                        self.note_ids.of(self.expressions, channel, key),
                    ),
                )),
                Event::ParamValue { id, normalized, .. } => {
                    let Some(clap_id) = ClapId::from_raw(id.0) else {
                        continue;
                    };
                    let Some(info) = self.params.iter().find(|info| info.id == id) else {
                        continue;
                    };
                    self.events_in.push(&ParamValueEvent::new(
                        time,
                        clap_id,
                        Pckn::match_all(),
                        info.to_plain(normalized),
                        Cookie::empty(),
                    ));
                }
                // ⛔⛔ **The track's wheels — a controller, the pitch wheel and
                // channel pressure — as MIDI on the note port** (TASK-381),
                // which is how every CLAP that reads a keyboard reads them.
                // ⚠ A note port that speaks only CLAP's own dialect hears
                // none of the three; CLAP's note expressions are per note,
                // and the wheels are the whole channel's.
                Event::Controller { .. }
                | Event::PitchBend { .. }
                | Event::ChannelPressure { .. } => {
                    push_wheel(&mut self.events_in, event, time, self.midi_port);
                }
                // ⛔⛔ TASK-618: a note's own expression, per note — see `push_expression`.
                Event::NoteExpression { channel, key, .. } => push_expression(
                    &mut self.events_in,
                    event,
                    time,
                    self.expressions,
                    self.midi_port,
                    self.note_ids.of(self.expressions, channel, key),
                ),
            }
        }

        let transport = transport_event(&block.transport);
        let started = match processor.ensure_processing_started() {
            Ok(started) => started,
            Err(error) => {
                self.fault = Some(DeviceError::Crashed(error.to_string()));
                block.silence_outputs();
                return;
            }
        };

        let status = {
            let main = AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only(input_lanes(
                    &mut self.input_channels,
                    frames,
                )),
            };
            // ⛔⛔ **The side chain as the second input port** — TASK-361H.
            // CLAP hands a plugin its ports by index, and the key is the
            // auxiliary port right after the main one
            // (`BusLayout::key_input_channels`).
            let inputs = if self.key_channels.is_empty() {
                self.input_ports.with_input_buffers([main])
            } else {
                let key = AudioPortBuffer {
                    latency: 0,
                    channels: AudioPortBufferType::f32_input_only(input_lanes(
                        &mut self.key_channels,
                        frames,
                    )),
                };
                self.input_ports.with_input_buffers([main, key])
            };
            let mut outputs = self.output_ports.with_output_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only(
                    self.output_channels
                        .iter_mut()
                        .map(|channel| &mut channel[..frames]),
                ),
            }]);
            let input_events = InputEvents::from_buffer(&self.events_in);
            let mut output_events = OutputEvents::from_buffer(&mut self.events_out);
            started.process(
                &inputs,
                &mut outputs,
                &input_events,
                &mut output_events,
                Some(self.steady_time),
                Some(&transport),
            )
        };

        match status {
            Ok(_) => {}
            Err(error) => {
                self.fault = Some(DeviceError::Crashed(error.to_string()));
                block.silence_outputs();
                return;
            }
        }
        self.steady_time = self.steady_time.saturating_add(frames as u64);

        // Outputs back.
        for (index, target) in block.outputs.iter_mut().enumerate() {
            copy_padded(
                target,
                self.output_channels
                    .get(index)
                    .map_or(&[][..], Vec::as_slice),
                frames,
            );
        }
        for event in self.events_out.iter() {
            if let Some(note_on) = event.as_event::<NoteOnEvent>() {
                let raw = note_on.as_raw();
                block.events_out.push(Event::NoteOn {
                    sample_offset: raw.header.time,
                    channel: raw.channel.max(0) as u8,
                    key: raw.key.max(0) as u8,
                    velocity: raw.velocity,
                });
            } else if let Some(note_off) = event.as_event::<NoteOffEvent>() {
                let raw = note_off.as_raw();
                block.events_out.push(Event::NoteOff {
                    sample_offset: raw.header.time,
                    channel: raw.channel.max(0) as u8,
                    key: raw.key.max(0) as u8,
                    velocity: raw.velocity,
                });
            }
        }
    }

    fn fault(&self) -> Option<DeviceError> {
        self.fault.clone()
    }
}

impl ClapDevice {
    /// ⛔⛔ **WHAT THE PLUGIN ASKED OF THE HOST, DONE BETWEEN BLOCKS** —
    /// TASK-361H. See [`WavelyneShared`].
    ///
    /// ⚠ In this order, because each can lead to the next: the main-thread
    /// callback runs the plugin's queued tasks — a `nih-plug` plugin tells the
    /// host its latency changed from there — then a changed latency is read,
    /// then a restart (CLAP's way to apply a new latency while active) is the
    /// deactivate and activate [`Device::activate`] already is, which reads
    /// the latency again. ⚠ The sandbox runs one thread, the plugin's main one,
    /// so every call here is made where CLAP says it must be.
    fn honour_requests(&mut self) {
        if self
            .instance
            .access_shared_handler(|shared| shared.callback.swap(false, Ordering::AcqRel))
        {
            self.instance.call_on_main_thread_callback();
        }
        let latency_changed = self
            .instance
            .access_handler_mut(|main| std::mem::take(&mut main.latency_changed));
        if latency_changed && self.processor.is_some() {
            self.latency = read_latency(&mut self.instance).unwrap_or(self.latency);
        }
        let restart = self
            .instance
            .access_shared_handler(|shared| shared.restart.swap(false, Ordering::AcqRel));
        if restart {
            if let Some(activation) = self.activation {
                if let Err(error) = self.activate(activation) {
                    self.fault = Some(error);
                }
            }
        }
    }

    /// ⛔ **Show the plugin's own window, parented to a native handle** —
    /// TASK-071.
    ///
    /// # Errors
    /// [`DeviceError::Crashed`] carrying the plugin's own refusal.
    pub fn open_editor(&mut self, parent: u64) -> Result<(i32, i32), DeviceError> {
        crate::trace_editor!("clap open_editor: parent = {parent:#x}");
        // ⛔ Gemini's review, B-25: **one GUI at a time.** CLAP allows `create` only while no GUI
        // exists, and a second open (the window hidden and asked for again) created another over
        // the first. The VST 3 side closes first too.
        self.close_editor();
        let Some(gui) = self.instance.plugin_handle().get_extension::<PluginGui>() else {
            crate::trace_editor!("clap: the plugin declares no `gui` extension");
            return Err(DeviceError::NoEditor(
                "this plugin has no editor of its own".to_owned(),
            ));
        };
        crate::trace_editor!("clap: gui extension present, api = {:?}", native_gui_api());
        let api = native_gui_api();
        let configuration = GuiConfiguration {
            api_type: api,
            is_floating: false,
        };
        gui.create(&mut self.instance.plugin_handle(), configuration)
            .map_err(|error| DeviceError::Crashed(error.to_string()))?;
        // SAFETY: `parent` is a native window handle the host created and keeps
        // alive until `close_editor` destroys the plugin's GUI. That ordering is
        // the caller's contract and `crate::editor` is where it is kept.
        let parented = unsafe {
            gui.set_parent(
                &mut self.instance.plugin_handle(),
                Window::from_generic_ptr(api, parent as usize as *mut std::ffi::c_void),
            )
        };
        if let Err(error) = parented {
            // ⚠ B-25: the GUI it created is destroyed, never left with no window to live in.
            gui.destroy(&mut self.instance.plugin_handle());
            return Err(DeviceError::Crashed(error.to_string()));
        }
        // ⛔⛔ **`show()` FAILING IS NOT THE EDITOR FAILING.**
        //
        // ▶ **The GUI is created and inside our window by this point** — Freally
        // MIDI Master draws perfectly, and then answers `false` to `show`. For an
        // **embedded** GUI there is nothing for the plugin to show: the host owns
        // the window and has already put it on screen. Plenty of CLAPs treat
        // `show` as floating-only and refuse it.
        //
        // ⚠ **Returning early here cost the SIZE**, not just the message: the
        // caller never reached `get_size` below, so the window stayed at the
        // placeholder it was created with and the plugin was drawn clipped inside
        // it. Owner, 2026-09-04: *"it opens, but it's not the right size"*.
        //
        // ⛔ **So it is attempted and its refusal is recorded, not propagated.**
        // A GUI that never got created or parented has already returned above;
        // those are the failures that mean something.
        match gui.show(&mut self.instance.plugin_handle()) {
            Ok(()) => crate::trace_editor!("clap: created, parented and shown"),
            Err(error) => crate::trace_editor!(
                "clap: created and parented; `show` refused ({error}) — harmless for \
                 an embedded GUI, the host's window is already on screen"
            ),
        }
        self.editor_open = true;
        // ⚠ Asked AFTER it is attached: a view that has not been given a parent
        // is entitled to answer with nothing.
        let size = gui
            .get_size(&mut self.instance.plugin_handle())
            .map_or((0, 0), |size| {
                (
                    i32::try_from(size.width).unwrap_or(0),
                    i32::try_from(size.height).unwrap_or(0),
                )
            });
        Ok(size)
    }

    /// Hide and destroy the plugin's window.
    pub fn close_editor(&mut self) {
        if !self.editor_open {
            return;
        }
        if let Some(gui) = self.instance.plugin_handle().get_extension::<PluginGui>() {
            let _ = gui.hide(&mut self.instance.plugin_handle());
            gui.destroy(&mut self.instance.plugin_handle());
        }
        self.editor_open = false;
    }
}

/// ⛔ Gemini's review, B-25: **a plugin's window goes before the plugin does.** CLAP asks the host
/// to destroy a GUI it created before the plugin is destroyed.
impl Drop for ClapDevice {
    fn drop(&mut self) {
        self.close_editor();
    }
}

/// The windowing API this platform embeds with.
fn native_gui_api() -> GuiApiType<'static> {
    if cfg!(target_os = "windows") {
        GuiApiType::WIN32
    } else if cfg!(target_os = "macos") {
        GuiApiType::COCOA
    } else {
        GuiApiType::X11
    }
}

/// A `CString` for a plugin id, so a caller need not build one.
///
/// ⚠ Public because the scanner turns a `uid` from a project into one, and
/// doing it in two places is how the interior-nul case gets handled twice and
/// differently.
///
/// # Errors
/// The id contained a nul byte, which no CLAP id does.
pub fn plugin_id(uid: &str) -> Result<CString, DeviceError> {
    CString::new(uid).map_err(|_| DeviceError::NoSuchPlugin {
        bundle: String::new(),
        uid: uid.to_owned(),
    })
}

/// ⛔ **Room for everything one block can put in front of a CLAP**: every
/// value the host queued ([`PendingParams`], `MAX_BLOCK_EVENTS`) AND the block's
/// own events (`MAX_BLOCK_EVENTS` more) — H1, review item 10.
///
/// ▶ It was `MAX_BLOCK_EVENTS` alone, so a block carrying both filled it
/// halfway through and the buffer GREW — an allocation on the thread that
/// renders the plugin, every time a preset load met a dense bar.
const EVENTS_IN: usize = 2 * crate::device::MAX_BLOCK_EVENTS;

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), B-26: a state past the bound makes the writer refuse, the
    /// plugin's `save` then fails, and that failure was read first: a state too large reported as
    /// a crash, so the producer was told the plugin had died.
    #[test]
    fn a_state_past_the_bound_is_too_large_never_a_crash() {
        use std::io::Write as _;
        let mut buffer = Bounded::new(4);
        assert!(buffer.write(b"abcdef").is_err());
        let said = kept(Err("the stream refused a write".to_owned()), buffer);
        assert!(
            matches!(said, Err(DeviceError::StateTooLarge { .. })),
            "a state past the bound came back as {said:?}"
        );
        // ⚠ A plugin that failed with room to spare did fail.
        let room = Bounded::new(64);
        assert!(matches!(
            kept(Err("no".to_owned()), room),
            Err(DeviceError::Crashed(_))
        ));
    }

    /// ⛔ **A BLOCK'S EVENTS AND THE HOST'S QUEUED VALUES FIT TOGETHER** — H1,
    /// review item 10: the buffer is never grown on the render path.
    #[test]
    fn the_events_in_buffer_holds_a_full_queue_and_a_full_block() {
        let queued = PendingParams::with_capacity(crate::device::MAX_BLOCK_EVENTS).capacity();
        assert!(
            EVENTS_IN >= queued + crate::device::MAX_BLOCK_EVENTS,
            "{EVENTS_IN} events in cannot hold {queued} queued values and a full block"
        );
    }

    #[test]
    fn a_file_that_is_not_a_plugin_is_refused_by_name_rather_than_crashing() {
        let path = std::env::temp_dir().join("wavelyne-not-a-plugin.clap");
        std::fs::write(&path, b"this is not a shared library").expect("writes");
        let error = ClapDevice::open(&path, "").expect_err("refused");
        assert!(matches!(error, DeviceError::NotLoadable { .. }), "{error}");
        assert!(
            error.to_string().contains("wavelyne-not-a-plugin"),
            "{error}"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_missing_file_is_refused_and_says_where_it_looked() {
        let path = std::env::temp_dir().join("wavelyne-no-such-plugin.clap");
        let _ = std::fs::remove_file(&path);
        let error = ClapDevice::open(&path, "").expect_err("refused");
        assert!(
            error.to_string().contains("wavelyne-no-such-plugin"),
            "{error}"
        );
    }

    #[test]
    fn a_uid_with_a_nul_in_it_is_refused_rather_than_truncated() {
        assert!(plugin_id("com.example\0.evil").is_err());
        assert!(plugin_id("com.example.fine").is_ok());
    }

    #[test]
    fn the_gui_api_is_the_one_this_platform_embeds_with() {
        let api = native_gui_api();
        assert!(api.supports_embedding());
        if cfg!(target_os = "windows") {
            assert_eq!(api, GuiApiType::WIN32);
        }
    }

    /// One method of `impl Device for ClapDevice`, from the source, comments
    /// stripped.
    fn method(name: &str) -> String {
        let source = match std::fs::read_to_string("src/clap.rs") {
            Ok(text) => text,
            Err(error) => panic!("clap.rs is beside this test: {error}"),
        };
        // ⚠ Strict about both cuts: a slice that silently fell back to the
        // whole file would find these needles in this test's own messages.
        let production = source
            .find("\n#[cfg(test)]\nmod tests")
            .map(|at| &source[..at])
            .expect("the test module is where it was, so the production half is known");
        // ⚠ A method of the `Device` impl, or one of `ClapDevice`'s own.
        let start = production
            .find(&format!("    fn {name}("))
            .or_else(|| production.find(&format!("    pub fn {name}(")))
            .unwrap_or_else(|| panic!("`{name}` is not where it was"));
        let end = production[start..]
            .find("\n    }\n")
            .map(|at| start + at)
            .unwrap_or_else(|| panic!("`{name}` does not end where a method ends"));
        production[start..end]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// ⛔⛔ **IT4 — A VALUE THE HOST SETS REACHES `process`.**
    ///
    /// ▶ `set_param` wrote `values` and nothing else, and `process` built the
    /// plugin's input events from the block alone — so a CLAP's parameter moved
    /// by the host changed the number the card showed and never the sound.
    /// ⚠ Against the source, because `process` needs a live plugin to run.
    #[test]
    fn a_value_the_host_sets_is_queued_for_the_next_block() {
        assert!(
            method("set_param").contains("self.pending.set("),
            "`set_param` does not queue the value for the processor"
        );
        assert!(
            method("process").contains("self.pending"),
            "`process` never delivers the queued values as parameter events"
        );
    }

    /// ⛔⛔ **TASK-368B — A CLAP IN AN EXPORT IS TOLD IT RENDERS OFFLINE.**
    ///
    /// ▶ TASK-368 told a VST 3 (`kOffline`) and answered `Failed` for every
    /// CLAP, because `clack-extensions` was built without its `render`
    /// feature — so a CLAP that renders better offline (a higher-quality
    /// oversampler, a sampler that streams its whole library) exported in its
    /// real-time mode. ⚠ Against the source, because telling one needs a live
    /// plugin; `wavelyne-hostproc`'s gate holds the sandbox to calling this.
    #[test]
    fn a_clap_is_told_it_renders_offline_through_its_render_extension() {
        let told = method("set_offline");
        assert!(
            told.contains("get_extension::<PluginRender>()"),
            "`set_offline` does not ask the plugin for CLAP's render extension"
        );
        assert!(
            told.contains("RenderMode::Offline") && told.contains(".set("),
            "`set_offline` never sets the offline render mode"
        );
    }

    /// ⛔⛔ **TASK-361H — A PLUGIN'S REQUESTS ARE KEPT FOR THE NEXT BLOCK.**
    ///
    /// ▶ All three were answered with nothing, so a `nih-plug` CLAP — Freally
    /// Takelight among them — whose latency moved with its chain could not tell
    /// Wavelyne: its main-thread task that says so never ran.
    #[test]
    fn a_plugins_requests_are_kept_until_the_next_block() {
        let shared = WavelyneShared::default();
        shared.request_callback();
        shared.request_restart();
        shared.request_process();
        assert!(
            shared.callback.load(Ordering::Acquire),
            "a request for the main-thread callback was dropped"
        );
        assert!(
            shared.restart.load(Ordering::Acquire),
            "a request to restart was dropped"
        );
        let mut main = WavelyneMain::default();
        main.changed();
        assert!(
            main.latency_changed,
            "a latency change the plugin reported was dropped"
        );
    }

    /// ⛔⛔ **THE WHEELS GO TO A NOTE PORT THAT SPEAKS MIDI, AND ONLY THERE** —
    /// R3-8, the M3 review of 2026-10-31.
    ///
    /// ▶ TASK-381 pushed the track's controllers, pitch wheel and channel
    /// pressure as MIDI on port 0 whatever port 0 declared — so a plugin whose
    /// only note port speaks CLAP's own dialect was handed events its port says
    /// it does not take, and one with its MIDI port second heard nothing. ⛔
    /// The dialects are read at activation and the wheels go to the first input
    /// port that declares MIDI (MPE's included); none, and they go nowhere.
    /// Notes stay as they are: CLAP's own events, on port 0.
    #[test]
    fn the_wheels_reach_only_a_note_port_that_speaks_midi() {
        let bend = Event::PitchBend {
            sample_offset: 0,
            channel: 0,
            value: 0.5,
        };
        let mut events = EventBuffer::with_capacity(4);
        push_wheel(&mut events, &bend, 0, midi_port(&[NoteDialects::CLAP]));
        assert!(
            events.is_empty(),
            "⛔ a note port that declares no MIDI was handed a MIDI event"
        );
        push_wheel(&mut events, &bend, 0, midi_port(&[]));
        assert!(
            events.is_empty(),
            "⛔ a plugin with no note port at all was handed MIDI"
        );
        assert_eq!(
            midi_port(&[NoteDialects::CLAP, NoteDialects::CLAP | NoteDialects::MIDI]),
            Some(1),
            "⛔ the port that speaks MIDI is not the one the wheels go to"
        );
        assert_eq!(midi_port(&[NoteDialects::MIDI_MPE]), Some(0));
        push_wheel(
            &mut events,
            &bend,
            3,
            midi_port(&[NoteDialects::CLAP, NoteDialects::MIDI]),
        );
        let landed = events.get(0).and_then(|event| {
            event
                .as_event::<MidiEvent>()
                .map(|midi| (event.header().time(), midi.port_index(), midi.data()))
        });
        assert_eq!(
            landed,
            Some((3, 1, bend.midi_bytes().unwrap_or_default())),
            "⛔ the bend did not land on the MIDI port, at its time"
        );
        // ⚠ And the device does it: the ports read at activation, the wheels
        // sent through them.
        assert!(
            method("activate").contains("self.midi_port = midi_port("),
            "`activate` does not read which note port hears MIDI"
        );
        let process = method("process");
        assert!(
            process.contains("push_wheel(") && process.contains("self.midi_port"),
            "`process` does not send the wheels to the port that hears MIDI"
        );
    }

    /// ⛔⛔ **A NOTE'S OWN EXPRESSION REACHES ITS OWN VOICE, OR NOTHING** — TASK-618: a CLAP
    /// note expression on port 0 when it speaks CLAP's dialect, a note's pressure as MIDI's
    /// poly aftertouch on a MIDI-only port, and the other three left out there — never the
    /// whole channel's wheel.
    #[test]
    fn a_notes_own_expression_reaches_its_voice_or_nothing() {
        use crate::device::NoteExpressionKind;
        let expression = |kind, value| Event::NoteExpression {
            sample_offset: 0,
            channel: 0,
            key: 61,
            kind,
            value,
        };
        // ⛔ CLAP's own dialect: each kind as its own note expression, at its key.
        assert!(takes_expressions(
            &[NoteDialects::CLAP | NoteDialects::MIDI]
        ));
        let mut events = EventBuffer::with_capacity(8);
        for (kind, value) in [
            (NoteExpressionKind::Pressure, 0.75),
            (NoteExpressionKind::Brightness, 0.25),
            (NoteExpressionKind::Tuning, -1.5),
            (NoteExpressionKind::Pan, 0.9),
        ] {
            push_expression(&mut events, &expression(kind, value), 5, true, Some(0), -1);
        }
        let landed: Vec<_> = (0..events.len())
            .filter_map(|at| {
                let event = events.get(at)?;
                let note = event.as_event::<NoteExpressionEvent>()?;
                Some((event.header().time(), note.expression_type(), note.value()))
            })
            .collect();
        assert_eq!(
            landed,
            vec![
                (5, Some(NoteExpressionType::Pressure), 0.75),
                (5, Some(NoteExpressionType::Brightness), 0.25),
                (5, Some(NoteExpressionType::Tuning), -1.5),
                (5, Some(NoteExpressionType::Pan), 0.9),
            ]
        );
        // ⚠ A value out of its range is held to it, and a NaN is at rest.
        let mut events = EventBuffer::with_capacity(2);
        push_expression(
            &mut events,
            &expression(NoteExpressionKind::Pressure, f64::NAN),
            0,
            true,
            None,
            -1,
        );
        let rest = events.get(0).and_then(|event| {
            event
                .as_event::<NoteExpressionEvent>()
                .map(NoteExpressionEvent::value)
        });
        assert_eq!(rest, Some(0.0));

        // ⛔ A port that speaks only MIDI: the pressure as poly aftertouch, the rest left out.
        assert!(!takes_expressions(&[
            NoteDialects::MIDI,
            NoteDialects::CLAP
        ]));
        let mut events = EventBuffer::with_capacity(4);
        for kind in NoteExpressionKind::ALL {
            push_expression(&mut events, &expression(kind, 1.0), 2, false, Some(0), -1);
        }
        assert_eq!(
            events.len(),
            1,
            "⛔ a MIDI-only port was handed what MIDI cannot say per key"
        );
        let midi = events
            .get(0)
            .and_then(|event| event.as_event::<MidiEvent>().map(MidiEvent::data));
        assert_eq!(midi, Some([0xA0, 61, 127]));
        // ⚠ And no port at all: nothing.
        let mut events = EventBuffer::with_capacity(2);
        push_expression(
            &mut events,
            &expression(NoteExpressionKind::Pressure, 1.0),
            0,
            false,
            None,
            -1,
        );
        assert!(events.is_empty());
        assert!(!takes_expressions(&[]));
        // ⚠ And the device does it: read at activation, sent from `process`.
        assert!(method("activate").contains("self.expressions = takes_expressions("));
        assert!(method("process").contains("push_expression("));
    }

    /// ⛔⛔ **A KEY STRUCK AGAIN IN ITS RELEASE IS A NEW NOTE TO A CLAP** — TASK-618, found by
    /// M11's review beside the VST 3 one: every note and every expression went out with the
    /// wildcard id, matched by key alone, so a key struck again while its last note still rang
    /// in its release tail had its expression land on the releasing voice too. ⛔ Each strike
    /// takes its own id (`NoteIds`, the table the VST 3 host uses), and its off, its choke and
    /// its expressions name that one.
    #[test]
    fn a_key_struck_again_in_its_release_is_a_new_note_to_a_clap() {
        use crate::device::NoteExpressionKind;
        use crate::noteids::NoteIds;
        let mut ids = NoteIds::new();
        let first = ids.strike(true, 0, 60);
        let again = ids.strike(true, 0, 60);
        assert_ne!(first, again);
        let mut events = EventBuffer::with_capacity(2);
        let tuning = Event::NoteExpression {
            sample_offset: 0,
            channel: 0,
            key: 60,
            kind: NoteExpressionKind::Tuning,
            value: 2.0,
        };
        push_expression(&mut events, &tuning, 0, true, None, ids.of(true, 0, 60));
        let target = events.get(0).and_then(|event| {
            event
                .as_event::<NoteExpressionEvent>()
                .map(|note| note.pckn())
        });
        let again = u32::try_from(again).expect("an id is never negative");
        assert_eq!(
            target.map(|pckn| pckn.note_id),
            Some(Match::Specific(again)),
            "⛔ the expression went to every C4 sounding, the releasing one too"
        );
        // ⚠ And a plugin without note expression is told no id, as it always was.
        assert_eq!(note_target(0, 60, -1).note_id, Match::All);
        // ⚠ The device numbers its strikes: note-ons take one, offs and expressions read it.
        let process = method("process");
        assert!(process.contains("self.note_ids.strike("), "{process}");
        assert!(process.contains("self.note_ids.of("), "{process}");
    }

    /// ⛔ **And acted on between blocks**: the callback run, a changed latency
    /// read, a restart made — before `process` borrows the processor. ⚠
    /// Against the source, because acting on one needs a live plugin.
    #[test]
    fn a_plugins_requests_are_honoured_at_the_top_of_a_block() {
        let process = method("process");
        let first = process
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("fn "))
            .unwrap_or_default();
        assert_eq!(
            first, "self.honour_requests();",
            "⛔ `process` does not honour the plugin's requests first"
        );
        let honour = method("honour_requests");
        assert!(
            honour.contains("call_on_main_thread_callback()"),
            "the main-thread callback a plugin asked for is never run"
        );
        // ⚠ Through `read_latency`, the one read of CLAP's `latency` extension.
        assert!(
            honour.contains("read_latency(&mut self.instance)"),
            "a latency the plugin says changed is never read"
        );
        assert!(
            honour.contains("self.activate(activation)"),
            "a restart the plugin asked for is never made"
        );
    }

    #[test]
    fn a_transport_carries_every_flag_wavelyne_knows_about() {
        let event = transport_event(&crate::device::TransportInfo {
            playing: true,
            recording: true,
            looping: true,
            position_beats: 8.0,
            position_seconds: 4.0,
            tempo: 120.0,
            time_sig_numerator: 3,
            time_sig_denominator: 4,
            loop_start_beats: 0.0,
            loop_end_beats: 16.0,
            loop_start_seconds: 0.0,
            loop_end_seconds: 0.0,
        });
        assert!(event.flags.contains(TransportFlags::IS_PLAYING));
        assert!(event.flags.contains(TransportFlags::IS_RECORDING));
        assert!(event.flags.contains(TransportFlags::IS_LOOP_ACTIVE));
        assert!(event.flags.contains(TransportFlags::HAS_TEMPO));
        assert_eq!(event.time_signature_numerator, 3);
        assert!((event.tempo - 120.0).abs() < f64::EPSILON);
    }
}
