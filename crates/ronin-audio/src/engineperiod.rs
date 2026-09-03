//! ⛔⛔ **WHAT PERIOD THE WINDOWS AUDIO ENGINE WILL REALLY RUN — TASK-097B.**
//!
//! ▶ **`IAudioClient3::GetSharedModeEnginePeriod`, and `cpal` does not expose
//! it.** The ladder in [`crate::device`] decides between *low-latency shared*,
//! *exclusive* and *shared* from `DeviceInfo::min_period_frames` — and until
//! this module existed that number came from the driver's **advertised buffer
//! floor**, which is a different question with a similar answer.
//!
//! ⚠ **The old number was conservative in the right direction**, which is why
//! shipping without this was safe rather than merely lucky: a device whose real
//! engine period is *smaller* than its advertised floor was reported as slower,
//! so `negotiate` declined a rung it could have taken. The opposite error is a
//! stream that will not open.
//!
//! ⛔ **Windows only, and everything else answers `None`.** `None` is not zero
//! and not "as small as you like" — see `DeviceInfo::min_period_frames`, which
//! makes the same point from the other side. macOS and Linux have no equivalent
//! call, and inventing one would be a guess the ladder would act on.
//!
//! # Why this bypasses `cpal`
//!
//! ⚠ `cpal` is the one thing in this crate that talks to an operating system,
//! and that is deliberate. This module is the documented exception: the call is
//! COM, `cpal` has no surface for it, and the alternative is not asking. ⛔ It
//! **reads** and never opens a stream — the audio path is still entirely
//! `cpal`'s, so there is no second backend to keep in step.
//!
//! ⚠ **`windows` is already in the tree**, pulled in by the toolchain below us,
//! so naming it here adds no new licence surface — it is MIT OR Apache-2.0 and
//! already on `cargo deny`'s allowlist.

// ⛔⛔ **THE SECOND PLACE IN THIS CRATE WHERE `unsafe` IS ALLOWED**, and the
// workspace lints for it deliberately — `schedule.rs` is the other, and it says
// the same thing about raw-pointer ownership transfer.
//
// ⚠ **Confined to COM calls, and to reading.** Every call in `windows_impl` is a
// C ABI call through a vtable; the safety argument is that each pointer comes
// from the call above it and is checked by `ok()?` before use, and that nothing
// here opens a stream, allocates on the audio thread or outlives this function.
//
// ⛔ **A file of its own rather than a block inside `device.rs`**, for the reason
// `schedule.rs` gives: an allowance is easier to keep honest when it is the
// whole file's subject.
#![allow(unsafe_code)]

/// ⛔ **The smallest period this output will really run**, in frames.
///
/// `None` when the platform will not say, the device is not there, or COM
/// refuses — every one of which the ladder treats as "unknown" rather than as
/// "fast".
#[cfg(target_os = "windows")]
#[must_use]
pub fn smallest_period(device_name: &str) -> Option<u32> {
    windows_impl::smallest_period(device_name)
}

/// ⛔ **Nothing to ask, off Windows.** See the module header.
#[cfg(not(target_os = "windows"))]
#[must_use]
pub fn smallest_period(_device_name: &str) -> Option<u32> {
    None
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        eRender, IAudioClient3, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
    };

    /// ⛔ **Ask Windows what the engine period really is.**
    ///
    /// ⚠ **Every failure answers `None`**, and that is the whole error policy:
    /// this is a question whose unknown answer the ladder already handles well.
    /// A `Result` here would push five COM failure modes into `device.rs`, which
    /// would do the same thing with all of them.
    pub fn smallest_period(device_name: &str) -> Option<u32> {
        // ⚠ **`unsafe` because COM is.** Every call below is a C ABI call
        // through a vtable; the safety argument is that each pointer comes from
        // the call above it and is checked by `ok()?` before use.
        unsafe {
            // ⛔ **Initialising COM here is safe to do more than once.** A
            // second call on an already-initialised thread answers
            // `RPC_E_CHANGED_MODE` or `S_FALSE`, both of which are fine — the
            // result is deliberately ignored rather than `?`-ed, because a
            // thread the host already initialised must not make this fail.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let endpoints = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .ok()?;
            let count = endpoints.GetCount().ok()?;

            for index in 0..count {
                let Ok(endpoint) = endpoints.Item(index) else {
                    continue;
                };
                // ⚠ **Matched by FRIENDLY NAME**, because that is the only
                // identity `cpal` gives us — its `Device::name()` is this same
                // property. Matching by endpoint id would be sturdier and there
                // is nothing to match it against.
                let Ok(store) = endpoint.OpenPropertyStore(STGM_READ) else {
                    continue;
                };
                let Ok(value) = store.GetValue(&PKEY_Device_FriendlyName) else {
                    continue;
                };
                let name = value.to_string();
                if name != device_name {
                    continue;
                }

                // ⛔⛔ **`IAudioClient3` — Windows 10 1607 and later.** An older
                // Windows has `IAudioClient` and not this, so `Activate` fails
                // and the answer is `None`: unknown, which the ladder handles.
                let client: IAudioClient3 = endpoint.Activate(CLSCTX_ALL, None).ok()?;
                let format = client.GetMixFormat().ok()?;

                let mut default_period = 0_u32;
                let mut fundamental = 0_u32;
                let mut minimum = 0_u32;
                let mut maximum = 0_u32;
                client
                    .GetSharedModeEnginePeriod(
                        format,
                        &mut default_period,
                        &mut fundamental,
                        &mut minimum,
                        &mut maximum,
                    )
                    .ok()?;

                // ⚠ **The MINIMUM, which is the question the ladder asks.**
                // `default_period` is what the engine runs at today and would
                // report a device as slower than it is; `fundamental` is the
                // granularity, not a period at all.
                //
                // ⛔ **Zero is not an answer.** A driver that reported zero would
                // make `low_latency_threshold` pass trivially and the ladder
                // would grant a rung nothing can deliver.
                return (minimum > 0).then_some(minimum);
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **A DEVICE THAT IS NOT THERE ANSWERS "UNKNOWN", NOT "FAST".**
    ///
    /// ▶ **The claim that matters on every platform.** `None` is what the ladder
    /// treats as *the driver did not say*, and it falls all the way back to
    /// shared. A name nobody has must never come back as a small period, because
    /// the failure then arrives as a stream that will not open.
    #[test]
    fn a_device_that_is_not_here_is_unknown() {
        assert_eq!(
            smallest_period("no such device, and nobody has one called this"),
            None
        );
    }

    /// ⚠ Asking twice must answer the same thing, and must not leave COM in a
    /// state the second call cannot use — `CoInitializeEx` is called per query.
    #[test]
    fn asking_twice_is_the_same_as_asking_once() {
        let first = smallest_period("Speakers");
        let second = smallest_period("Speakers");
        assert_eq!(first, second);
    }

    /// ⛔ **On a real Windows machine, whatever comes back is USABLE.**
    ///
    /// ⚠ **Not a fixed number** — this runs on whatever hardware the machine
    /// has, and a gate that expected 128 would fail on a perfectly good
    /// interface. The claim is the one the ladder depends on: a period that is
    /// reported is a period that could be run.
    #[test]
    fn a_period_that_is_reported_is_a_period_that_could_be_run() {
        for device in ["Speakers", "Headphones"] {
            if let Some(frames) = smallest_period(device) {
                assert!(frames > 0, "{device} reported a zero period");
                // ⚠ One second at 192 kHz. Anything past that is not a period,
                // it is a misread.
                assert!(frames < 192_000, "{device} reported {frames} frames");
            }
        }
    }
}
