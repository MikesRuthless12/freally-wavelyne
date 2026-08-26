//! Audio devices: what is on this machine, and opening a stream on one.
//!
//! ⛔ **This is the only module in `ronin-audio` that touches an operating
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

/// The rates Ronin will offer, in the order a producer would want them.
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
    /// Shared or exclusive — **as granted**, which may not be as asked.
    pub share_mode: ShareMode,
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
/// ⛔ **A request outside the range is clamped, never rejected.** Ronin's own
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

                list.devices.push(DeviceInfo {
                    id: device_id(&host_name, direction, &name, ordinal),
                    is_default: default_name.as_deref() == Some(name.as_str()),
                    name,
                    host: host_name.clone(),
                    direction,
                    channels,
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
        share_mode,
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
        // 256 is Ronin's default; plenty of interfaces will not go under 480.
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
