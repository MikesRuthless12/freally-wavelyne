//! Audio devices: what is on this machine, and opening a stream on one.
//!
//! ⛔ **This is the only module in `wavelyne-audio` that touches an operating
//! system**, and keeping it that way is the point of it being a module. The
//! graph, the transport, the mixer and the meters are all pure and all testable
//! without a sound card; the moment one of them reaches for `cpal` directly,
//! the whole engine becomes untestable on a CI runner with no audio hardware —
//! which is all three of them.
//!
//! ⛔ **Nothing here panics, and nothing here returns a partial list quietly.**
//! An audio API is the single most likely thing in a desktop application to be
//! missing, broken or in a bad mood: a Linux container with no ALSA, a Windows
//! machine mid-driver-update, a Mac with the microphone permission refused.
//! [`enumerate`] answers with what it found and says what it could not reach,
//! because "no devices" and "the host would not load" are different problems
//! and only one of them is the user's to fix.
//!
//! ⚠ **`cpal`'s own types deliberately do not escape this module.** A
//! [`DeviceInfo`] is a plain description that crosses the Tauri seam and can be
//! built in a test; a `cpal::Device` cannot do either.

use std::fmt;

use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::latency::{self, Latency};

/// How a stream asks the operating system for the hardware.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum ShareMode {
    /// Through the system mixer, alongside every other application.
    ///
    /// ⚠ The default, and it is the right default: exclusive mode silences
    /// everything else on the machine, including the browser tutorial the user
    /// is following.
    #[default]
    Shared,
    /// The device to itself, at the cost of every other sound on the machine.
    ///
    /// ⚠ WASAPI exclusive on Windows. On CoreAudio and ALSA the concept exists
    /// in a different shape, so this is a *request* rather than a guarantee and
    /// [`OpenStream::share_mode`] reports what was actually granted.
    Exclusive,
    /// ⛔⛔ **LOW-LATENCY SHARED — `IAudioClient3`, AND IT IS THE ONE ASIO
    /// CANNOT DO.**
    ///
    /// ▶ TASK-097B. Windows 10 1607+ offers `GetSharedModeEnginePeriod` and
    /// `InitializeSharedAudioStream`, which reach periods down to about
    /// **2.7 ms while other applications can still make sound**.
    ///
    /// ⚠ **That last clause is the whole point.** Exclusive mode gets similar
    /// latency by silencing everything else on the machine — including the
    /// tutorial video the producer is following — and ASIO takes the device
    /// exclusively too. This is the only rung of the ladder that is both fast
    /// and polite.
    LowLatencyShared,
}

impl ShareMode {
    /// ⛔⛔ **THE LADDER, IN THE ORDER TASK-097B ASKS FOR IT.**
    ///
    /// ▶ *"Prefer `IAudioClient3` when the driver offers a small enough period,
    /// fall back to exclusive, fall back to ordinary shared."*
    ///
    /// ⚠ **Fast-and-polite, then fast, then certain.** Exclusive sits in the
    /// middle rather than at the top because its cost is borne by everything
    /// else the producer is running, and ordinary shared is last because it
    /// always works.
    pub const LADDER: &'static [Self] = &[Self::LowLatencyShared, Self::Exclusive, Self::Shared];

    /// ⚠ The token that reaches a settings document and a test id.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Exclusive => "exclusive",
            Self::LowLatencyShared => "lowLatencyShared",
        }
    }

    /// ⚠ **Whether other applications can still make sound.** The trade this
    /// whole ladder is about, asked as a question rather than inferred from the
    /// variant's name at each call site.
    #[must_use]
    pub const fn shares_the_device(self) -> bool {
        matches!(self, Self::Shared | Self::LowLatencyShared)
    }
}

/// Which direction a device can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// Capture — a microphone, a line in, an interface's inputs.
    Input,
    /// Playback — speakers, headphones, an interface's outputs.
    Output,
}

/// One audio device, as the rest of the application sees it.
///
/// ⚠ **`id` is not `name`.** Two interfaces of the same model on one machine
/// have the same name, and a user who chose "the second one" must get the second
/// one back after a relaunch. The id carries the host as well, because the same
/// hardware appears under more than one host — and, on Windows, under more than
/// one *mode* of the same host — with the same name and very different
/// behaviour. ⚠ WASAPI shared, WASAPI exclusive and `IAudioClient3` are the
/// three that matter here; see TASK-097B.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Stable across relaunches: `<host>:<direction>:<name>#<ordinal>`.
    pub id: String,
    /// What to show a human.
    pub name: String,
    /// `WASAPI`, `CoreAudio`, `ALSA`, …
    pub host: String,
    /// ⛔⛔ **THE SMALLEST PERIOD THIS DEVICE WILL ACTUALLY RUN**, in frames, or
    /// `None` when nothing asked it.
    ///
    /// ▶ TASK-097B. On Windows this is `IAudioClient3`'s
    /// `GetSharedModeEnginePeriod`; elsewhere it is the low end of the driver's
    /// own buffer range.
    ///
    /// ⛔ **`None` is not zero and not "as small as you like".** A device that
    /// has not been asked, or a platform that will not say, must not be treated
    /// as offering a 2.7 ms period — the ladder would then choose a rung the
    /// hardware cannot deliver, and the failure arrives as a stream that will
    /// not open rather than as a picker that says so.
    pub min_period_frames: Option<u32>,
    /// Capture or playback.
    pub direction: Direction,
    /// Is this the one the operating system would pick?
    pub is_default: bool,
    /// How many channels it can carry at once.
    pub channels: u16,
    /// Every rate it will accept, ascending, de-duplicated.
    pub sample_rates: Vec<u32>,
    /// The smallest and largest buffer it will accept, in frames.
    ///
    /// ⚠ `None` where the host will not say — ALSA through PipeWire often will
    /// not. A `None` is rendered as "the driver decides", never as a number.
    pub buffer_frames: Option<(u32, u32)>,
}

/// A host that could not be reached, and the reason.
///
/// ⛔ Kept and reported rather than swallowed. A Linux user with no devices and
/// a Linux user whose ALSA library is missing see the same empty list, and only
/// one of them has a problem this application can describe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct HostFailure {
    /// The host that would not load or would not answer.
    pub host: String,
    /// What it said, as text — there is nothing actionable to match on.
    pub reason: String,
}

/// Everything [`enumerate`] found, and everything it could not reach.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct DeviceList {
    /// Every device on every host that answered.
    pub devices: Vec<DeviceInfo>,
    /// Every host that did not. ⚠ An empty `devices` with a non-empty `failures`
    /// is a broken machine; an empty `devices` with an empty `failures` is a
    /// machine with no sound card, which is a normal CI runner.
    pub failures: Vec<HostFailure>,
}

impl DeviceList {
    /// The device with this id, if it is still here.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&DeviceInfo> {
        self.devices.iter().find(|device| device.id == id)
    }

    /// The default device for a direction, if any host offered one.
    #[must_use]
    pub fn default_for(&self, direction: Direction) -> Option<&DeviceInfo> {
        self.devices
            .iter()
            .find(|device| device.direction == direction && device.is_default)
    }
}

/// The rates Wavelyne will offer, in the order a producer would want them.
///
/// ⚠ 44 100 first because it is what most sessions and most sample libraries
/// are; 48 000 second because it is what most interfaces default to. The rest
/// ascend. A device offering something outside this list still reports it — this
/// is the *preference order*, not a filter.
pub const PREFERRED_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

/// Why a stream could not be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The id in the settings no longer matches anything on this machine.
    ///
    /// ⚠ The ordinary cause is an interface that is unplugged, which is not an
    /// error the user needs a dialog about — it is a banner and a *Resume*.
    NoSuchDevice(String),
    /// The device is here but will not do the rate that was asked for.
    UnsupportedRate {
        /// What was asked for.
        wanted: u32,
        /// What it would accept.
        offered: Vec<u32>,
    },
    /// The host refused, and this is what it said.
    Refused(String),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchDevice(id) => write!(formatter, "no device with id {id}"),
            Self::UnsupportedRate { wanted, offered } => write!(
                formatter,
                "{wanted} Hz is not offered; this device does {offered:?}"
            ),
            Self::Refused(why) => write!(formatter, "the audio host refused: {why}"),
        }
    }
}

impl std::error::Error for OpenError {}

/// What a stream was actually opened with.
///
/// ⛔ **Every field is what the hardware granted, not what was requested.** A
/// settings panel that echoed the request back would be the readout-that-lies
/// from Build Philosophy §5: asking for 32 frames and being given 480 is
/// completely ordinary, and the producer has to be told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct OpenStream {
    /// The device this is running on.
    pub device_id: String,
    /// The rate it is really running at.
    pub sample_rate: u32,
    /// The block size it is really being called with.
    pub buffer_frames: u32,
    /// Channels it is really carrying.
    pub channels: u16,
    /// ⛔ **What the ladder landed on, and why** — TASK-097B.
    ///
    /// ⚠ **Genuinely granted now.** This used to be the requested mode echoed
    /// straight back, under a comment claiming otherwise; `negotiate` is what
    /// makes the claim true.
    pub granted: Granted,
    /// Round trip, measured if a loopback was run and labelled if not.
    pub latency: Latency,
}

/// Reduces a device's supported configurations to the shape the UI needs.
///
/// ⛔ **Pure, and separate from `cpal`, so it is testable.** This is where the
/// interesting mistakes live — a rate list that is not sorted, a duplicate from
/// two overlapping ranges, a `max` below a `min` — and none of them need a sound
/// card to find.
///
/// ⚠ Rates are collected from *ranges*, so a device advertising 44 100–192 000
/// as one continuous range contributes every preferred rate inside it rather
/// than two endpoints nobody wants.
#[must_use]
pub fn rates_within(ranges: &[(u32, u32)]) -> Vec<u32> {
    let mut rates: Vec<u32> = PREFERRED_RATES
        .iter()
        .copied()
        .filter(|rate| ranges.iter().any(|(low, high)| rate >= low && rate <= high))
        .collect();

    // Endpoints that are not preferred rates still count: a device that only
    // does 32 000 must not come back with an empty list.
    for &(low, high) in ranges {
        for rate in [low, high] {
            if !rates.contains(&rate) {
                rates.push(rate);
            }
        }
    }
    rates.sort_unstable();
    rates.dedup();
    rates
}

/// Clamps a requested block size into what the device will take.
///
/// ⛔ **A request outside the range is clamped, never rejected.** Wavelyne's own
/// default is 256 frames and plenty of interfaces will not go below 480; a
/// settings panel that errored there would make the default unopenable on
/// perfectly ordinary hardware. What must not happen is *silence* about it,
/// which is why [`OpenStream::buffer_frames`] reports the granted number.
///
/// ⚠ `None` for the range means the host would not say, so the request stands.
#[must_use]
pub fn clamp_buffer(requested: u32, range: Option<(u32, u32)>) -> u32 {
    match range {
        // ⚠ `min` before `max`, and it matters: on a device reporting an
        // inverted or degenerate range, clamping the other way round returns the
        // low bound for every request, and a 480-frame interface silently runs
        // at whatever nonsense the driver reported as its minimum.
        Some((low, high)) => requested.clamp(low.min(high), high.max(low)),
        None => requested,
    }
}

/// A stable identity for a device.
///
/// ⚠ `ordinal` disambiguates two interfaces with the same name on the same host,
/// which is what a producer with a pair of matched preamps has.
#[must_use]
pub fn device_id(host: &str, direction: Direction, name: &str, ordinal: usize) -> String {
    let side = match direction {
        Direction::Input => "in",
        Direction::Output => "out",
    };
    format!("{host}:{side}:{name}#{ordinal}")
}

/// Everything this machine has, and every host that would not answer.
///
/// ⛔ **It cannot fail.** There is no `Result` here on purpose: every failure
/// this can have is per-host and is reported in [`DeviceList::failures`], so a
/// caller always has something to draw. A `Result` would put the whole settings
/// panel behind one broken ALSA installation.
#[must_use]
pub fn enumerate() -> DeviceList {
    let mut list = DeviceList::default();

    // ⛔⛔ **ONE COM SWEEP FOR THE WHOLE ENUMERATION** — TASK-097B.
    //
    // ▶ **This was one sweep PER DEVICE.** `smallest_period(&name)` did its own
    // `CoCreateInstance` and property-store walk inside the per-device loop, so
    // reading eight numbers cost up to sixty-four property-store opens — on the
    // path Settings ▸ Audio hits every time it opens. ⚠ Found by `/simplify`.
    let periods = crate::engineperiod::output_periods();

    for host_id in cpal::available_hosts() {
        let host_name = host_id.name().to_owned();
        let host = match cpal::host_from_id(host_id) {
            Ok(host) => host,
            Err(error) => {
                list.failures.push(HostFailure {
                    host: host_name,
                    reason: error.to_string(),
                });
                continue;
            }
        };

        let default_in = host
            .default_input_device()
            .and_then(|device| device.name().ok());
        let default_out = host
            .default_output_device()
            .and_then(|device| device.name().ok());

        for (direction, default_name) in [
            (Direction::Input, default_in),
            (Direction::Output, default_out),
        ] {
            let devices = match direction {
                Direction::Input => host.input_devices().map(Iterator::collect::<Vec<_>>),
                Direction::Output => host.output_devices().map(Iterator::collect::<Vec<_>>),
            };
            let devices = match devices {
                Ok(devices) => devices,
                Err(error) => {
                    list.failures.push(HostFailure {
                        host: host_name.clone(),
                        reason: error.to_string(),
                    });
                    continue;
                }
            };

            for (ordinal, device) in devices.into_iter().enumerate() {
                // ⚠ A device whose name cannot be read is skipped rather than
                // given a placeholder. An id built from "unknown" is not stable
                // across relaunches, and a setting that points at it would
                // silently select a different device next time.
                let Ok(name) = device.name() else { continue };

                let ranges: Vec<(u32, u32)> = match direction {
                    Direction::Input => device.supported_input_configs().map(|configs| {
                        configs
                            .map(|config| (config.min_sample_rate().0, config.max_sample_rate().0))
                            .collect()
                    }),
                    Direction::Output => device.supported_output_configs().map(|configs| {
                        configs
                            .map(|config| (config.min_sample_rate().0, config.max_sample_rate().0))
                            .collect()
                    }),
                }
                .unwrap_or_default();

                let channels = match direction {
                    Direction::Input => device.default_input_config().map(|c| c.channels()),
                    Direction::Output => device.default_output_config().map(|c| c.channels()),
                }
                .unwrap_or(2);

                let buffer_frames = match direction {
                    Direction::Input => device
                        .supported_input_configs()
                        .ok()
                        .and_then(|configs| configs.into_iter().next().and_then(buffer_range)),
                    Direction::Output => device
                        .supported_output_configs()
                        .ok()
                        .and_then(|configs| configs.into_iter().next().and_then(buffer_range)),
                };

                // ⛔ Looked up rather than asked — see `engineperiod`. ⚠ Only
                // for outputs: an input has no shared-mode engine period, and
                // matching one by name would hand it an output's number.
                let engine_period = match direction {
                    Direction::Output => periods.get(&name).copied(),
                    Direction::Input => None,
                };

                list.devices.push(DeviceInfo {
                    id: device_id(&host_name, direction, &name, ordinal),
                    is_default: default_name.as_deref() == Some(name.as_str()),
                    name,
                    host: host_name.clone(),
                    direction,
                    channels,
                    // ⛔⛔ **THE REAL ENGINE PERIOD, NOT THE ADVERTISED
                    // FLOOR** — TASK-097B. `IAudioClient3` is asked first and
                    // the driver's own number is the fallback; off Windows
                    // there is nothing to ask and the fallback is all there is.
                    //
                    // ⛔⛔ **AND A ZERO IS NOT A NUMBER.** Found by asking
                    // `IAudioClient3` for the first time: this machine's Realtek
                    // advertises a buffer floor of **0**, so this field was
                    // `Some(0)` — and `negotiate` read `0 <= 128` and granted
                    // the low-latency rung on a device that had said nothing at
                    // all. ⚠ `min_period_frames`'s own doc has said *"`None` is
                    // not zero"* since it was written; the code did not agree
                    // with it.
                    min_period_frames: engine_period
                        .or_else(|| buffer_frames.map(|(low, _high)| low))
                        .filter(|frames| *frames > 0),
                    sample_rates: rates_within(&ranges),
                    buffer_frames,
                });
            }
        }
    }

    list
}

/// The buffer-size range from a `cpal` configuration, where the host gives one.
fn buffer_range(config: cpal::SupportedStreamConfigRange) -> Option<(u32, u32)> {
    match config.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => Some((*min, *max)),
        // ⛔ `Unknown` is `None`, never a made-up default. It is what ALSA
        // through PipeWire reports, and inventing "64 to 4096" here would put a
        // number in a settings panel that no part of the system believes.
        cpal::SupportedBufferSize::Unknown => None,
    }
}

/// ⛔ **How small a period has to be before `IAudioClient3` is worth taking.**
///
/// ⚠ **Measured against what the rung BUYS, not against a round number.**
/// TASK-097B's target is *"periods down to ~2.7 ms"*; at 48 kHz that is 128
/// frames. A driver whose smallest shared period is 480 frames (10 ms) is
/// offering nothing the ordinary shared path does not already give, so taking
/// the low-latency path there would be complexity for no latency.
///
/// ⛔ **In FRAMES rather than milliseconds**, because the comparison is against
/// a buffer size and converting at each call site is how two of them end up
/// converting differently.
pub const LOW_LATENCY_FRAMES_AT_48K: u32 = 128;

/// The same threshold at whatever rate is being opened.
#[must_use]
pub fn low_latency_threshold(sample_rate: u32) -> u32 {
    // ⚠ Scaled, so 96 kHz asks for 256 frames rather than being held to a
    // number that means twice as little time there.
    let scaled = u64::from(LOW_LATENCY_FRAMES_AT_48K) * u64::from(sample_rate) / 48_000;
    u32::try_from(scaled)
        .unwrap_or(LOW_LATENCY_FRAMES_AT_48K)
        .max(1)
}

/// ⛔⛔ **WHY A RUNG WAS CHOSEN, SO THE PICKER CAN SAY IT.**
///
/// ▶ TASK-097B: *"the picker names which one is in use, because the trade
/// (latency against sharing the device) is the producer's to make, not ours."*
///
/// ⚠ **A reason, not just an outcome.** *"Low latency, and other applications
/// can still make sound"* and *"exclusive: nothing else on this machine will
/// be audible"* are the two halves of a decision, and a producer shown only
/// the mode has been told the answer without the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum ModeReason {
    /// The driver offers a period small enough to be worth it.
    LowLatencyOffered,
    /// ⛔⛔ **OPENED — THOUGH WIDER THAN THE THRESHOLD WOULD HAVE PREDICTED.**
    ///
    /// ▶ **The engine does not consult `low_latency_threshold`; it opens the
    /// stream and reports what it got.** Where the driver's *advertised* minimum
    /// is above that threshold and `InitializeSharedAudioStream` succeeds
    /// anyway — which is the case on the development machine, 480 frames against
    /// a 128-frame threshold — the rung is real but
    /// [`Self::LowLatencyOffered`]'s words are not: it claims the driver offered
    /// a period *small enough*, a comparison nothing performed.
    ///
    /// ⚠ **Found by `/code-review`.** A true rung under a false explanation is
    /// still the panel telling a producer something that is not so.
    LowLatencyOpened,
    /// ⚠ Asked for, and the driver's smallest period is no better than shared.
    LowLatencyTooSlow,
    /// ⚠ Asked for, and this platform or device never said what it can do.
    LowLatencyUnknown,
    /// ⛔⛔ **THE PRODUCER ASKED AND WAVELYNE CANNOT OPEN IT YET** — TASK-097B.
    ///
    /// ▶ **The exclusive twin of [`Self::LowLatencyNotBuilt`], and it was left
    /// open by the same oversight.** `negotiate` guarded only the low-latency
    /// arm, so asking for **exclusive** was reported as *granted* — over a
    /// stream `cpal` opens with `default_output_config()`, which is ordinary
    /// shared. ⚠ Settings ▸ Audio said *"Exclusive — you asked for it, other
    /// applications go silent"* while every other application kept playing.
    ///
    /// ⛔ **Found by `/code-review`**, one arm over from the defect the whole
    /// `offered`/`negotiate` split was built to close.
    ExclusiveNotBuilt,
    /// ⛔⛔ **THE DRIVER OFFERS IT AND THIS MACHINE WOULD NOT TAKE IT.**
    ///
    /// ⚠ **This used to mean "Wavelyne cannot open one".** ✅ TASK-097C built the
    /// backend, so it now means the *machine* refused: a Windows older than 10
    /// 1607, a driver that will not take the period, or a mix format that is not
    /// 32-bit float. ▶ `Engine` falls back to `cpal` — a working stream — and
    /// **Settings ▸ Audio reports this from the RUNNING engine**, not from the
    /// ladder's decision, because the two can differ.
    ///
    /// ▶ **The honest answer, and the alternative would have been a lie the
    /// panel told.** `negotiate` can grant the low-latency rung correctly, and
    /// opening a stream at that period needs
    /// `IAudioClient3::InitializeSharedAudioStream` — which `cpal` does not
    /// make, so the stream that actually opens is ordinary shared. A `Granted`
    /// saying *"Low latency, shared"* over an ordinary shared stream is exactly
    /// this project's signature defect wearing the producer's own settings
    /// screen.
    ///
    /// ⚠ **One constant flips this off** — [`LOW_LATENCY_STREAM_IS_BUILT`].
    LowLatencyNotBuilt,
    /// Exclusive was asked for and nothing stood in the way.
    ExclusiveAsked,
    /// ⛔⛔ **AN EXCLUSIVE STREAM IS OPEN, AND THAT IS A FACT RATHER THAN A
    /// DECISION** — TASK-097B.
    ///
    /// ▶ **The exclusive twin of [`Self::LowLatencyOpened`], and it exists for
    /// the same reason.** `ExclusiveAsked` describes what the ladder chose;
    /// this describes what the endpoint did. The two can differ — a device
    /// another application already holds exclusively refuses, and Wavelyne falls
    /// back to `cpal` — so the panel reports the engine's answer and not the
    /// ladder's.
    ExclusiveOpened,
    /// Ordinary shared — the rung that always works.
    Shared,
}

/// ⛔ **What the ladder landed on, and why.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Granted {
    /// The rung.
    pub mode: ShareMode,
    /// Why that one.
    pub reason: ModeReason,
    /// ⚠ Whether everything else on the machine can still be heard — the trade
    /// this ladder is about, carried rather than re-derived.
    pub shares_the_device: bool,
}

/// ⛔⛔ **WHY THE DRIVER REFUSED, IN THE LADDER'S OWN VOCABULARY.**
///
/// ▶ **`LowLatencyError` names something a producer or a developer can act on**
/// — its own doc says so — and collapsing every variant into a bare *"not
/// built"* sends somebody to the wrong shop. A driver that will not run that
/// fast and a Windows too old for `IAudioClient3` are different problems with
/// different answers.
///
/// ⛔ **This is the ONE place the narrowing happens**, so it is reviewable.
impl From<&crate::wasapi::LowLatencyError> for ModeReason {
    fn from(error: &crate::wasapi::LowLatencyError) -> Self {
        use crate::wasapi::LowLatencyError as Why;
        match error {
            // ⚠ The machine is fast enough in principle; this driver is not.
            Why::PeriodRefused { .. } => Self::LowLatencyTooSlow,
            // ⛔ The backend is not present, or the OS predates it — which is
            // what this reason has always meant.
            Why::NotWindows | Why::NoAudioClient3 => Self::LowLatencyNotBuilt,
            // ⚠ A name that is gone, or COM refusing for a reason only its text
            // records: the honest answer is that we do not know.
            Why::NoSuchDevice(_) | Why::Refused(_) => Self::LowLatencyUnknown,
        }
    }
}

/// ⛔⛔ **CAN THIS BUILD ACTUALLY OPEN A LOW-LATENCY SHARED STREAM?**
///
/// ▶ **`false`, and it is a fact rather than a setting.** The rung is decided by
/// [`negotiate`] and opened by nothing: `IAudioClient3::InitializeSharedAudio
/// Stream` is a COM call `cpal` does not make, so the stream that opens is
/// ordinary shared however the ladder decided.
///
/// ⚠ **`engineperiod::smallest_period` is the READ half and it is built** — the
/// ladder now decides on the truth. What is missing is the WRITE half, which is
/// a second audio backend: its own stream, its own event handle, its own render
/// thread, integrated with `Engine` and `render_block`.
///
/// ✅ **BUILT 2026-09-03 — TASK-097C.** `crate::wasapi` opens it, `Engine::start`
/// takes that path when the ladder grants the rung, and every failure falls back
/// to `cpal` rather than to silence.
///
/// ⛔ **`ModeReason::LowLatencyNotBuilt` still exists and still fires** — for a
/// build where `wasapi::acquire` answers `None`, which is a Windows older than
/// 10 1607, a driver that refuses the period, or a mix format that is not float.
/// ⚠ It is no longer a statement about Wavelyne; it is a statement about the
/// machine.
pub const LOW_LATENCY_STREAM_IS_BUILT: bool = cfg!(target_os = "windows");

/// ⛔⛔ **CAN THIS BUILD ACTUALLY OPEN AN EXCLUSIVE STREAM?**
///
/// ▶ **`false`, and for the same reason as [`LOW_LATENCY_STREAM_IS_BUILT`].**
/// `Engine::start` opens with `cpal`'s `default_output_config()`, which is
/// shared mode; nothing in the engine references `ShareMode` at all. ⚠ The
/// producer's choice reaches the *ladder* and the *panel*, and not the stream.
///
/// ✅ **BUILT 2026-09-04 — TASK-097B.** `crate::wasapi::acquire_exclusive`
/// opens it: `IAudioClient::Initialize` with `AUDCLNT_SHAREMODE_EXCLUSIVE`,
/// event-driven, with the re-alignment retry a driver that refuses an unaligned
/// buffer requires. `Engine::start` takes that path when the ladder grants the
/// rung, and every failure falls back to `cpal` rather than to silence.
///
/// ⛔ **`ModeReason::ExclusiveNotBuilt` still exists and still fires** — for a
/// device another application already holds, an endpoint that will not take the
/// mix format exclusively, or a format that is not 32-bit float. ⚠ Like its
/// low-latency twin, it is no longer a statement about Wavelyne; it is a statement
/// about the machine.
pub const EXCLUSIVE_STREAM_IS_BUILT: bool = cfg!(target_os = "windows");

/// ⛔⛔ **WALK THE LADDER — TASK-097B.** What the HARDWARE offers.
///
/// ▶ *"Prefer `IAudioClient3` when the driver offers a small enough period,
/// fall back to exclusive, fall back to ordinary shared."*
///
/// ⚠ **Not what a producer will get.** [`negotiate`] is that, and the two differ
/// by one unbuilt COM call — see [`LOW_LATENCY_STREAM_IS_BUILT`]. Keeping the
/// decision in a function of its own is what lets it stay under test while the
/// stream that honours it does not exist.
///
/// ⛔⛔ **THIS EXISTS BECAUSE `resolve` USED TO LIE.** It took a `ShareMode` and
/// echoed it straight back into `OpenStream::share_mode`, whose own comment
/// said *"as granted, which may not be as asked"* — so a caller asking for
/// exclusive was told exclusive was granted **without anything having asked the
/// hardware**. ⚠ Nothing outside `device.rs` ever set it, so the lie was never
/// told to anybody; the fix is here before it could be.
///
/// ⚠ **`wanted` is a CEILING, not a floor.** Asking for shared gets shared;
/// asking for low latency gets the best rung the device will actually give.
#[must_use]
pub fn offered(device: &DeviceInfo, wanted: ShareMode, sample_rate: u32) -> Granted {
    let granted = |mode: ShareMode, reason: ModeReason| Granted {
        mode,
        reason,
        shares_the_device: mode.shares_the_device(),
    };

    match wanted {
        ShareMode::Shared => granted(ShareMode::Shared, ModeReason::Shared),
        ShareMode::Exclusive => granted(ShareMode::Exclusive, ModeReason::ExclusiveAsked),
        ShareMode::LowLatencyShared => match device.min_period_frames {
            // ⛔ **`None` falls all the way back to ordinary shared, not to
            // exclusive.** A device that has not said what it can do has not
            // said it wants the machine to itself either, and silencing every
            // other application on a guess is the worst possible failure here.
            // ⛔⛔ **AND `Some(0)` IS THE SAME ANSWER AS `None`.** A period of
            // zero frames is not a fast device, it is a driver that did not
            // answer — and read as a number it passes every threshold there is.
            // ⚠ `enumerate` filters zeroes out at the source now, but
            // `DeviceInfo` is a public struct and a settings document is
            // untrusted input; the ladder must not depend on somebody else
            // having been careful.
            None | Some(0) => granted(ShareMode::Shared, ModeReason::LowLatencyUnknown),
            Some(period) if period <= low_latency_threshold(sample_rate) => {
                granted(ShareMode::LowLatencyShared, ModeReason::LowLatencyOffered)
            }
            // ⚠ **Too slow to be worth it falls back to SHARED, not
            // exclusive.** A producer who asked for low latency asked for the
            // polite rung; answering with the one that silences their machine
            // is not a fallback, it is a different decision made for them.
            Some(_) => granted(ShareMode::Shared, ModeReason::LowLatencyTooSlow),
        },
    }
}

/// ⛔⛔ **WHAT AN OPENED STREAM IS CALLED** — TASK-097B.
///
/// ▶ **A fact, not a decision.** `Engine` calls this once a stream is really
/// running, and it is a function rather than an expression at the call site
/// because the call site got it wrong: the reason was hardcoded to
/// [`ModeReason::LowLatencyOpened`] while the same path opened exclusive
/// streams too, so a producer whose device had gone to Wavelyne alone was told
/// *"low latency, shared"*.
///
/// ⚠ **`Shared` is answered honestly rather than refused.** `cpal` opens that
/// rung and never comes through here — but a function that answered a lie for
/// an argument it *thinks* cannot arrive is a lie waiting for a refactor.
#[must_use]
pub const fn opened_reason(mode: ShareMode) -> ModeReason {
    match mode {
        ShareMode::Exclusive => ModeReason::ExclusiveOpened,
        ShareMode::LowLatencyShared => ModeReason::LowLatencyOpened,
        ShareMode::Shared => ModeReason::Shared,
    }
}

/// ⛔⛔ **WHAT WAVELYNE WILL ACTUALLY OPEN**, which is not always what the driver
/// offers — TASK-097B.
///
/// ▶ **The difference between this and [`offered`] is one unbuilt COM call**,
/// and putting it in a function of its own is what stops the settings screen
/// telling a lie. `offered` says what the hardware is capable of; this says what
/// the producer will get. ⚠ When they differ, the reason says so out loud —
/// [`ModeReason::LowLatencyNotBuilt`].
///
/// ⛔ **This is the one every caller wants.** `offered` is the decision under
/// test; this is the decision that happens.
#[must_use]
pub fn negotiate(device: &DeviceInfo, wanted: ShareMode, sample_rate: u32) -> Granted {
    let decided = offered(device, wanted, sample_rate);
    // ⛔ **A rung nothing can open is not granted**, whichever rung it is. ⚠ The
    // exclusive arm was missing and reported "other applications go silent" over
    // a shared stream — see `ModeReason::ExclusiveNotBuilt`.
    let unbuilt = match decided.mode {
        ShareMode::LowLatencyShared if !LOW_LATENCY_STREAM_IS_BUILT => {
            Some(ModeReason::LowLatencyNotBuilt)
        }
        ShareMode::Exclusive if !EXCLUSIVE_STREAM_IS_BUILT => Some(ModeReason::ExclusiveNotBuilt),
        _ => None,
    };
    match unbuilt {
        Some(reason) => Granted {
            mode: ShareMode::Shared,
            reason,
            shares_the_device: ShareMode::Shared.shares_the_device(),
        },
        None => decided,
    }
}

/// Works out what a stream on this device would actually run at.
///
/// ⛔ **Pure, and it is where the settings panel's numbers come from.** Opening
/// a real stream needs hardware; deciding what to open needs none, and the
/// decisions are the part that can be wrong. `measured` is a loopback result if
/// one has been run — see [`crate::latency`] — and its absence is why the
/// reported latency is labelled rather than assumed.
///
/// # Errors
/// [`OpenError::UnsupportedRate`] when the device will not do the rate.
pub fn resolve(
    device: &DeviceInfo,
    wanted_rate: u32,
    wanted_buffer: u32,
    share_mode: ShareMode,
    measured: Option<Latency>,
) -> Result<OpenStream, OpenError> {
    if !device.sample_rates.contains(&wanted_rate) {
        return Err(OpenError::UnsupportedRate {
            wanted: wanted_rate,
            offered: device.sample_rates.clone(),
        });
    }

    let buffer_frames = clamp_buffer(wanted_buffer, device.buffer_frames);

    Ok(OpenStream {
        device_id: device.id.clone(),
        sample_rate: wanted_rate,
        buffer_frames,
        channels: device.channels,
        // ⛔ **Negotiated, not echoed.** See `negotiate`.
        granted: negotiate(device, share_mode, wanted_rate),
        // ⛔ Through `latency::report`, which is the only thing that decides
        // between a measurement and an estimate. Building the `Latency` here
        // would be a second place that decision could be made differently.
        latency: latency::report(
            measured,
            latency::estimate(buffer_frames, buffer_frames, wanted_rate),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_device(rates: Vec<u32>, buffer: Option<(u32, u32)>) -> DeviceInfo {
        DeviceInfo {
            id: "WASAPI:out:Focusrite#0".into(),
            name: "Focusrite".into(),
            host: "WASAPI".into(),
            direction: Direction::Output,
            is_default: true,
            channels: 2,
            sample_rates: rates,
            buffer_frames: buffer,
            // ⚠ The driver-reported floor, which is what the real
            // constructor fills it from — see `min_period_frames`.
            min_period_frames: buffer.map(|(low, _high)| low),
        }
    }

    #[test]
    fn enumerating_never_panics_and_never_hides_a_broken_host() {
        // ⛔ The only test in this module that touches the real machine, and it
        // asserts almost nothing about it on purpose — a CI runner has no sound
        // card and a developer's laptop has several. What it does assert is that
        // asking cannot bring the process down, which is the failure that would
        // take the whole settings panel with it.
        let list = enumerate();
        for device in &list.devices {
            assert!(!device.id.is_empty(), "a device with no id is unselectable");
            assert!(!device.name.is_empty());
            // ⛔ An empty rate list means the settings panel has nothing to
            // offer for a device it is showing.
            assert!(
                !device.sample_rates.is_empty(),
                "{} offered no sample rate at all",
                device.name
            );
        }
        for failure in &list.failures {
            assert!(!failure.reason.is_empty(), "a failure with no reason");
        }
    }

    #[test]
    fn a_continuous_range_offers_every_preferred_rate_inside_it() {
        let rates = rates_within(&[(44_100, 192_000)]);
        for preferred in PREFERRED_RATES {
            assert!(rates.contains(&preferred), "{preferred} is missing");
        }
    }

    #[test]
    fn overlapping_ranges_do_not_produce_duplicates() {
        let rates = rates_within(&[(44_100, 96_000), (48_000, 192_000)]);
        let mut sorted = rates.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(rates, sorted, "the list is unsorted or has duplicates");
    }

    #[test]
    fn an_odd_device_still_offers_the_rate_it_has() {
        // A telephony interface that only does 8 kHz. It must not come back
        // with nothing to choose from.
        let rates = rates_within(&[(8_000, 8_000)]);
        assert_eq!(rates, vec![8_000]);
    }

    #[test]
    fn a_buffer_request_is_clamped_into_range_rather_than_refused() {
        // 256 is Wavelyne's default; plenty of interfaces will not go under 480.
        assert_eq!(clamp_buffer(256, Some((480, 4096))), 480);
        assert_eq!(clamp_buffer(8192, Some((480, 4096))), 4096);
        assert_eq!(clamp_buffer(512, Some((480, 4096))), 512);
    }

    #[test]
    fn a_host_that_will_not_say_gets_the_request_it_was_given() {
        assert_eq!(clamp_buffer(256, None), 256);
    }

    #[test]
    fn an_inverted_range_does_not_pin_every_request_to_one_number() {
        // ⛔ Watched failing: with the `min`/`max` normalisation removed,
        // `clamp` panics on an inverted range in debug and returns the low bound
        // in release — so a device reporting (4096, 480) would run every session
        // at 4096 frames and nothing would say why.
        assert_eq!(clamp_buffer(512, Some((4096, 480))), 512);
        assert_eq!(clamp_buffer(64, Some((4096, 480))), 480);
    }

    #[test]
    fn two_identical_interfaces_get_different_ids() {
        let first = device_id("WASAPI", Direction::Input, "Scarlett 2i2", 0);
        let second = device_id("WASAPI", Direction::Input, "Scarlett 2i2", 1);
        assert_ne!(first, second);
    }

    #[test]
    fn the_same_hardware_on_two_hosts_gets_different_ids() {
        assert_ne!(
            device_id("WASAPI", Direction::Output, "Scarlett 2i2", 0),
            device_id("WASAPI-Exclusive", Direction::Output, "Scarlett 2i2", 0)
        );
    }

    #[test]
    fn input_and_output_of_one_interface_are_not_the_same_device() {
        assert_ne!(
            device_id("WASAPI", Direction::Input, "Scarlett 2i2", 0),
            device_id("WASAPI", Direction::Output, "Scarlett 2i2", 0)
        );
    }

    #[test]
    fn resolving_reports_the_granted_buffer_not_the_requested_one() {
        let device = a_device(vec![44_100, 48_000], Some((480, 4096)));
        let stream = resolve(&device, 48_000, 128, ShareMode::Shared, None).expect("opens");
        // ⛔ 128 was asked for and 480 was granted. Echoing the request back is
        // the readout-that-lies, and the latency computed from it would be
        // wrong by a factor of nearly four.
        assert_eq!(stream.buffer_frames, 480);
    }

    #[test]
    fn resolving_refuses_a_rate_the_device_does_not_have_and_says_what_it_does() {
        let device = a_device(vec![44_100, 48_000], None);
        let error = resolve(&device, 96_000, 256, ShareMode::Shared, None).unwrap_err();
        match error {
            OpenError::UnsupportedRate { wanted, offered } => {
                assert_eq!(wanted, 96_000);
                // ⚠ The message carries what it *would* accept. "96 kHz is not
                // supported" leaves the user guessing; naming the alternatives
                // is the difference between an error and a dead end.
                assert_eq!(offered, vec![44_100, 48_000]);
            }
            other => panic!("wrong error: {other:?}"),
        }
    }

    #[test]
    fn an_unmeasured_stream_reports_an_estimate_and_says_so() {
        let device = a_device(vec![48_000], Some((256, 256)));
        let stream = resolve(&device, 48_000, 256, ShareMode::Shared, None).expect("opens");
        assert!(!stream.latency.is_measured());
        assert_eq!(stream.latency.round_trip_frames, 512);
    }

    #[test]
    fn a_measured_stream_reports_the_measurement_over_the_estimate() {
        let device = a_device(vec![48_000], Some((256, 256)));
        let measured = latency::Latency {
            round_trip_frames: 1024,
            sample_rate: 48_000,
            source: latency::LatencySource::Measured,
        };
        let stream =
            resolve(&device, 48_000, 256, ShareMode::Shared, Some(measured)).expect("opens");
        assert!(stream.latency.is_measured());
        assert_eq!(stream.latency.round_trip_frames, 1024);
    }

    // -- TASK-097B: the ladder ------------------------------------------

    /// THE LADDER IS IN THE ORDER THE TASK ASKS FOR.
    ///
    /// "Prefer IAudioClient3 when the driver offers a small enough period, fall
    /// back to exclusive, fall back to ordinary shared." Fast-and-polite, then
    /// fast, then certain.
    #[test]
    fn the_ladder_prefers_low_latency_then_exclusive_then_shared() {
        assert_eq!(
            ShareMode::LADDER,
            &[
                ShareMode::LowLatencyShared,
                ShareMode::Exclusive,
                ShareMode::Shared
            ]
        );
    }

    #[test]
    fn a_driver_that_offers_a_small_period_gets_the_low_latency_rung() {
        // 64 frames at 48 kHz is 1.3 ms - comfortably inside the ~2.7 ms
        // TASK-097B names.
        let device = a_device(vec![48_000], Some((64, 2_048)));

        // ⚠ `offered`, not `negotiate`: this gate is about the DECISION, and
        // `negotiate` also answers for what this build can open — see
        // `a_rung_wavelyne_cannot_open_is_not_granted`.
        let granted = offered(&device, ShareMode::LowLatencyShared, 48_000);

        assert_eq!(granted.mode, ShareMode::LowLatencyShared);
        assert_eq!(granted.reason, ModeReason::LowLatencyOffered);
        // THE POINT OF THE WHOLE RUNG: everything else can still be heard.
        assert!(granted.shares_the_device);
    }

    /// A DRIVER TOO SLOW TO BE WORTH IT FALLS BACK TO SHARED, NOT EXCLUSIVE.
    ///
    /// A producer who asked for low latency asked for the POLITE rung.
    /// Answering with the one that silences their whole machine is not a
    /// fallback, it is a different decision made on their behalf.
    #[test]
    fn a_slow_driver_falls_back_to_shared_and_not_to_exclusive() {
        // 480 frames at 48 kHz is 10 ms - nothing the ordinary shared path
        // does not already give.
        let device = a_device(vec![48_000], Some((480, 2_048)));

        let granted = negotiate(&device, ShareMode::LowLatencyShared, 48_000);

        assert_eq!(granted.mode, ShareMode::Shared);
        assert_eq!(granted.reason, ModeReason::LowLatencyTooSlow);
        assert!(
            granted.shares_the_device,
            "a fallback silenced the machine without being asked to"
        );
    }

    /// A DEVICE THAT NEVER SAID WHAT IT CAN DO IS NOT ASSUMED TO BE FAST.
    ///
    /// `None` is not zero and not "as small as you like". Treating it as fast
    /// would choose a rung the hardware cannot deliver, and the failure arrives
    /// as a stream that will not open rather than as a picker that says so.
    #[test]
    fn a_device_that_said_nothing_falls_all_the_way_back() {
        let device = a_device(vec![48_000], None);

        let granted = negotiate(&device, ShareMode::LowLatencyShared, 48_000);

        assert_eq!(granted.mode, ShareMode::Shared);
        assert_eq!(granted.reason, ModeReason::LowLatencyUnknown);
        assert!(granted.shares_the_device);
    }

    /// ⛔⛔ **A PERIOD OF ZERO IS THE SAME ANSWER AS NO PERIOD AT ALL.**
    ///
    /// ▶ **A REAL DEFECT, found the first time `IAudioClient3` was asked.**
    /// This machine's Realtek advertises a buffer floor of **0**, so `enumerate`
    /// wrote `Some(0)` into `min_period_frames` — and `negotiate` read
    /// `0 <= 128`, granted the low-latency rung, and reported
    /// `LowLatencyOffered` about a driver that had said nothing whatsoever.
    ///
    /// ⚠ **The doc comment on `min_period_frames` has said *"`None` is not
    /// zero"* since the day it was written.** The code did not agree with it,
    /// and no gate asked. This is that gate.
    #[test]
    fn a_period_of_zero_is_not_a_fast_device() {
        let mut device = a_device(vec![48_000], Some((0, 2048)));
        device.min_period_frames = Some(0);

        let granted = negotiate(&device, ShareMode::LowLatencyShared, 48_000);

        assert_eq!(
            granted.mode,
            ShareMode::Shared,
            "a driver that reported a zero period was treated as fast"
        );
        assert_eq!(granted.reason, ModeReason::LowLatencyUnknown);
    }

    /// ⛔ **AND `enumerate` NEVER PRODUCES ONE.**
    ///
    /// ⚠ Two defences rather than one, deliberately: the source filters it and
    /// the ladder handles it. `DeviceInfo` is a public struct and a settings
    /// document is untrusted input, so the ladder must not depend on somebody
    /// else having been careful.
    ///
    /// ⛔ **Not a claim that this machine HAS a device** — CI has none, and a
    /// gate that needed one would be a gate that only runs here.
    #[test]
    fn no_enumerated_device_reports_a_zero_period() {
        for device in enumerate().devices {
            assert_ne!(
                device.min_period_frames,
                Some(0),
                "{} reported a zero period, which reads as infinitely fast",
                device.name
            );
        }
    }

    #[test]
    fn the_threshold_scales_with_the_rate() {
        // 128 frames is ~2.7 ms at 48 kHz. Holding 96 kHz to the same FRAME
        // count would be holding it to half the time, which is a different and
        // much harder ask than the one the task makes.
        assert_eq!(low_latency_threshold(48_000), 128);
        assert_eq!(low_latency_threshold(96_000), 256);
        assert_eq!(low_latency_threshold(44_100), 117);
        // And it never answers zero, whatever it is handed.
        assert!(low_latency_threshold(1) >= 1);
    }

    /// ⛔⛔ **A REFUSAL KEEPS ITS REASON — "not built" IS NOT A CATCH-ALL.**
    ///
    /// ▶ **`Engine::start` used to `.ok()` the acquire**, which collapsed a
    /// driver that will not run that fast, a Windows too old for
    /// `IAudioClient3`, and a device that vanished into one blank `None` — and
    /// the panel then labelled all three *"this machine would not open a
    /// low-latency stream"*.
    #[test]
    fn a_refused_rung_keeps_the_reason_the_driver_gave() {
        use crate::wasapi::LowLatencyError as Why;

        // ⚠ **The machine is capable; this driver is not.** That is NOT
        // `LowLatencyNotBuilt`, which would send somebody to update Windows over
        // a driver setting.
        assert_eq!(
            ModeReason::from(&Why::PeriodRefused {
                wanted: 128,
                offered: 480
            }),
            ModeReason::LowLatencyTooSlow
        );
        assert_eq!(
            ModeReason::from(&Why::NoAudioClient3),
            ModeReason::LowLatencyNotBuilt
        );
        assert_eq!(
            ModeReason::from(&Why::NotWindows),
            ModeReason::LowLatencyNotBuilt
        );
        // ⚠ **We do not know**, and saying so beats picking one of the two
        // explanations above at random.
        assert_eq!(
            ModeReason::from(&Why::Refused("E_FAIL".to_owned())),
            ModeReason::LowLatencyUnknown
        );
        assert_eq!(
            ModeReason::from(&Why::NoSuchDevice("gone".to_owned())),
            ModeReason::LowLatencyUnknown
        );
    }

    /// ⛔⛔ **A RUNG WAVELYNE CANNOT OPEN IS NOT GRANTED.**
    ///
    /// ▶ **The lie this prevents would have been shown to the producer.** The
    /// ladder decides `LowLatencyShared` correctly on a fast driver — and
    /// opening a stream at that period needs
    /// `IAudioClient3::InitializeSharedAudioStream`, which `cpal` does not make,
    /// so what opens is an ordinary shared stream. Settings ▸ Audio would have
    /// read *"Low latency, shared — the driver offers a small enough period"*
    /// over a stream that was nothing of the kind.
    ///
    /// ⚠ **That is this project's signature defect, on the settings screen.**
    /// ⛔ One constant flips it — `LOW_LATENCY_STREAM_IS_BUILT`.
    /// ⛔⛔ **AND ASKING FOR EXCLUSIVE DOES NOT SILENCE THE MACHINE EITHER.**
    ///
    /// ▶ **The twin of the gate below, and it was missing.** `negotiate` guarded
    /// only the low-latency arm, so `ShareMode::Exclusive` came back granted —
    /// over a stream `cpal` opens shared. The panel told the producer every other
    /// application had gone silent while they could still hear their browser.
    #[test]
    fn an_opened_stream_is_named_after_the_rung_it_opened() {
        // ⛔⛔ **The defect this function exists for.** `Engine` hardcoded
        // `LowLatencyOpened` for both rungs, so an exclusive stream — which has
        // taken the device from every other application on the machine — was
        // reported to the producer as *"low latency, shared"*.
        assert_eq!(
            opened_reason(ShareMode::Exclusive),
            ModeReason::ExclusiveOpened
        );
        assert_eq!(
            opened_reason(ShareMode::LowLatencyShared),
            ModeReason::LowLatencyOpened
        );
        // ⚠ And the rung `cpal` opens is not claimed by this path.
        assert_eq!(opened_reason(ShareMode::Shared), ModeReason::Shared);
    }

    #[test]
    fn asking_for_exclusive_does_not_claim_the_machine_went_silent() {
        let device = a_device(vec![48_000], Some((512, 2_048)));

        // The decision is unchanged: exclusive is what was asked for.
        assert_eq!(
            offered(&device, ShareMode::Exclusive, 48_000).mode,
            ShareMode::Exclusive
        );

        let granted = negotiate(&device, ShareMode::Exclusive, 48_000);
        if EXCLUSIVE_STREAM_IS_BUILT {
            assert_eq!(granted.mode, ShareMode::Exclusive);
            assert!(!granted.shares_the_device);
        } else {
            assert_eq!(
                granted.mode,
                ShareMode::Shared,
                "the ladder granted a rung nothing can open"
            );
            assert_eq!(granted.reason, ModeReason::ExclusiveNotBuilt);
            assert!(
                granted.shares_the_device,
                "the panel would have said the machine went silent when it did not"
            );
        }
    }

    #[test]
    fn a_rung_wavelyne_cannot_open_is_not_granted() {
        let fast = a_device(vec![48_000], Some((64, 2_048)));

        // The decision is unchanged: the hardware really does offer it.
        assert_eq!(
            offered(&fast, ShareMode::LowLatencyShared, 48_000).mode,
            ShareMode::LowLatencyShared
        );

        let granted = negotiate(&fast, ShareMode::LowLatencyShared, 48_000);
        if LOW_LATENCY_STREAM_IS_BUILT {
            assert_eq!(granted.mode, ShareMode::LowLatencyShared);
            assert_eq!(granted.reason, ModeReason::LowLatencyOffered);
        } else {
            assert_eq!(
                granted.mode,
                ShareMode::Shared,
                "the ladder granted a rung nothing can open"
            );
            assert_eq!(granted.reason, ModeReason::LowLatencyNotBuilt);
            assert!(granted.shares_the_device);
        }
    }

    #[test]
    fn a_period_that_is_only_just_small_enough_is_taken() {
        // The boundary, in both directions - an off-by-one here is a rung
        // silently never chosen on hardware that offers it exactly.
        // ⚠ `offered`, because this gate is about the BOUNDARY — see
        // `a_driver_that_offers_a_small_period_gets_the_low_latency_rung`.
        let at = a_device(vec![48_000], Some((128, 2_048)));
        assert_eq!(
            offered(&at, ShareMode::LowLatencyShared, 48_000).mode,
            ShareMode::LowLatencyShared
        );

        let just_over = a_device(vec![48_000], Some((129, 2_048)));
        assert_eq!(
            offered(&just_over, ShareMode::LowLatencyShared, 48_000).mode,
            ShareMode::Shared
        );
    }

    #[test]
    fn asking_for_shared_or_exclusive_gets_exactly_that() {
        // `wanted` is a CEILING. Asking for shared must not be quietly
        // upgraded to a rung the producer did not choose.
        //
        // ⚠ `offered`, not `negotiate`: this gate is about the DECISION, and
        // `negotiate` also answers for what this build can OPEN — see
        // `asking_for_exclusive_does_not_claim_the_machine_went_silent`.
        let device = a_device(vec![48_000], Some((64, 2_048)));

        let shared = offered(&device, ShareMode::Shared, 48_000);
        assert_eq!(shared.mode, ShareMode::Shared);
        assert!(shared.shares_the_device);

        let exclusive = offered(&device, ShareMode::Exclusive, 48_000);
        assert_eq!(exclusive.mode, ShareMode::Exclusive);
        assert_eq!(exclusive.reason, ModeReason::ExclusiveAsked);
        // The trade, stated: exclusive silences everything else.
        assert!(!exclusive.shares_the_device);
    }

    /// `resolve` REPORTS WHAT WAS NEGOTIATED, NOT WHAT WAS ASKED.
    ///
    /// It used to echo the requested mode straight into `OpenStream`, under a
    /// comment that claimed it reported "as granted, which may not be as
    /// asked". Nothing outside this module ever set it, so the lie was never
    /// told to anybody - this is the gate that keeps it that way.
    #[test]
    fn resolve_reports_the_negotiated_mode_rather_than_the_asked_one() {
        let slow = a_device(vec![48_000], Some((480, 2_048)));

        let stream =
            resolve(&slow, 48_000, 256, ShareMode::LowLatencyShared, None).expect("resolves");

        assert_ne!(
            stream.granted.mode,
            ShareMode::LowLatencyShared,
            "resolve echoed the requested mode back as granted"
        );
        assert_eq!(stream.granted.mode, ShareMode::Shared);
        assert_eq!(stream.granted.reason, ModeReason::LowLatencyTooSlow);
    }

    #[test]
    fn every_mode_has_its_own_token_and_says_whether_it_shares() {
        // TRAP 11 again: a mode token crossing the seam is a string
        // vocabulary, and two that collide make one of them unreachable.
        let tokens: Vec<&str> = ShareMode::LADDER.iter().map(|m| m.token()).collect();
        assert_eq!(tokens.len(), 3);
        assert_eq!(
            tokens
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            3
        );
        assert!(ShareMode::Shared.shares_the_device());
        assert!(ShareMode::LowLatencyShared.shares_the_device());
        assert!(!ShareMode::Exclusive.shares_the_device());
    }

    #[test]
    fn shared_is_the_default_share_mode() {
        // ⚠ Exclusive silences every other application on the machine. It is a
        // choice a producer makes, never one they arrive at by omission.
        assert_eq!(ShareMode::default(), ShareMode::Shared);
    }

    #[test]
    fn a_list_can_find_a_device_by_id_and_report_when_it_is_gone() {
        let list = DeviceList {
            devices: vec![a_device(vec![48_000], None)],
            failures: vec![],
        };
        assert!(list.find("WASAPI:out:Focusrite#0").is_some());
        // ⚠ The unplugged case. It is a banner and a *Resume*, not a crash.
        assert!(list.find("WASAPI:out:Something Else#0").is_none());
        assert!(list.default_for(Direction::Output).is_some());
        assert!(list.default_for(Direction::Input).is_none());
    }
}
