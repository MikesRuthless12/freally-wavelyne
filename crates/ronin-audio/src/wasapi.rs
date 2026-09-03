//! ⛔⛔ **THE LOW-LATENCY SHARED STREAM `cpal` CANNOT OPEN — TASK-097C.**
//!
//! ▶ **`IAudioClient3::InitializeSharedAudioStream`, and this is the WRITE half
//! of TASK-097B.** [`crate::engineperiod`] is the read half: it asks the engine
//! what period it will run, so the ladder decides on the truth. This one opens a
//! stream at that period — which is what makes the rung real rather than
//! decided-and-declined.
//!
//! ⛔ **The one thing ASIO cannot do at all.** ASIO takes the device
//! exclusively; `IAudioClient3` gives periods down to ~2.7 ms **while other
//! applications can still make sound**. That is the whole argument for choosing
//! WASAPI, and until now it was an argument about a code path that did not
//! exist.
//!
//! # Why this is a second backend and not a `cpal` feature
//!
//! ⚠ `cpal` opens with `IAudioClient` and `Initialize`; the shared low-latency
//! path is `IAudioClient3` and `InitializeSharedAudioStream`, which cpal does
//! not expose and cannot be asked to. So this module owns a stream, an event
//! handle and a render thread of its own. ⛔ **It does not replace `cpal`** —
//! `Engine` opens this one only when the ladder grants the rung, and falls back
//! to `cpal` for everything else, which is every machine whose driver is not
//! fast enough.
//!
//! # The shape, and the three things that go wrong
//!
//! 1. ⛔ **Event-driven, not polled.** `AUDCLNT_STREAMFLAGS_EVENTCALLBACK` plus
//!    `SetEventHandle`: the render thread sleeps until the engine wants a block.
//!    A polling loop would burn a core and still be late.
//! 2. ⛔ **The period is asked for, not assumed.** `GetSharedModeEnginePeriod`
//!    answers a *minimum* and a *fundamental*, and the period passed to
//!    `InitializeSharedAudioStream` must be a multiple of the fundamental. ⚠ A
//!    period the driver will not take fails the open rather than degrading.
//! 3. ⛔ **The buffer is not the period.** `GetBufferSize` can exceed the period,
//!    and each wake-up must render `buffer - padding` frames, not `period`.

#![allow(unsafe_code)]

#[cfg(target_os = "windows")]
pub use windows_impl::{acquire, Acquired, LowLatencyStream};

/// ⛔ **What a render thread hands back**: interleaved `f32`, `frames ×
/// channels`.
///
/// ⚠ **`FnMut` and `Send`, not a closure over the audio thread's data.** The
/// thread this runs on is created here and lives as long as the stream, so
/// whatever it captures must outlive the stream too.
pub type Render = Box<dyn FnMut(&mut [f32], usize) + Send>;

/// ⛔ **Why a low-latency stream could not be opened.**
///
/// ⚠ Every variant names something a producer or a developer can act on. A
/// bare "it failed" would send somebody to the wrong shop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowLatencyError {
    /// Not Windows. ⚠ There is no equivalent call elsewhere.
    NotWindows,
    /// The device is not there under that name.
    NoSuchDevice(String),
    /// ⛔ **Windows older than 10 1607**, which has `IAudioClient` and not
    /// `IAudioClient3`.
    NoAudioClient3,
    /// ⛔ **The driver will not run that fast.** ⚠ Carries what it offered, so a
    /// caller can say so rather than guessing.
    PeriodRefused {
        /// What was asked for, in frames.
        wanted: u32,
        /// The smallest the driver will take.
        offered: u32,
    },
    /// COM said no. ⚠ The text is the only actionable thing there is.
    Refused(String),
}

impl core::fmt::Display for LowLatencyError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotWindows => write!(formatter, "low-latency shared mode is Windows only"),
            Self::NoSuchDevice(name) => write!(formatter, "{name} is not there"),
            Self::NoAudioClient3 => write!(
                formatter,
                "this Windows is older than 10 1607, which is where IAudioClient3 arrived"
            ),
            Self::PeriodRefused { wanted, offered } => write!(
                formatter,
                "the driver will not run at {wanted} frames; the smallest it offers is {offered}"
            ),
            Self::Refused(why) => write!(formatter, "{why}"),
        }
    }
}

impl std::error::Error for LowLatencyError {}

/// ⛔ **Nothing to acquire, off Windows.** See the module header.
///
/// # Errors
/// Always [`LowLatencyError::NotWindows`].
#[cfg(not(target_os = "windows"))]
pub fn acquire(_device_name: &str, _channels: u16) -> Result<Acquired, LowLatencyError> {
    Err(LowLatencyError::NotWindows)
}

/// ⛔ **A device held open and not yet rendering** — unreachable off Windows.
#[cfg(not(target_os = "windows"))]
#[derive(Debug)]
pub struct Acquired {
    /// ⚠ Uninhabited in practice: `acquire` never answers `Ok` here.
    _private: (),
}

#[cfg(not(target_os = "windows"))]
impl Acquired {
    /// The period it would run at.
    #[must_use]
    pub const fn period_frames(&self) -> u32 {
        0
    }

    /// Start rendering. ⚠ Unreachable off Windows.
    #[must_use]
    pub fn start(self, _render: Render) -> LowLatencyStream {
        LowLatencyStream { _private: () }
    }
}

/// ⛔ **A stream that cannot exist off Windows**, so the type still does and
/// `Engine` needs no `cfg` of its own.
#[cfg(not(target_os = "windows"))]
#[derive(Debug)]
pub struct LowLatencyStream {
    /// ⚠ Uninhabited in practice: `open` never answers `Ok` here.
    _private: (),
}

#[cfg(not(target_os = "windows"))]
impl LowLatencyStream {
    /// The period it runs at, in frames.
    #[must_use]
    pub const fn period_frames(&self) -> u32 {
        0
    }

    /// The rate it opened at.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        0
    }

    /// How many channels it carries.
    #[must_use]
    pub const fn channels(&self) -> u16 {
        0
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use windows::core::w;
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Media::Audio::{
        eRender, IAudioClient3, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator,
        AUDCLNT_STREAMFLAGS_EVENTCALLBACK, DEVICE_STATE_ACTIVE, WAVEFORMATEX,
    };
    use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use windows::Win32::System::Threading::{
        AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, SetEvent,
        WaitForSingleObject, INFINITE,
    };

    use super::{LowLatencyError, Render};

    /// ⛔ **A running low-latency shared stream.**
    ///
    /// ⚠ **Dropping it stops the device**, exactly as dropping a `cpal::Stream`
    /// does — so `Engine` can hold one and hold the other and the lifetimes read
    /// the same way.
    pub struct LowLatencyStream {
        /// ⛔ Set to stop the render thread. It checks between blocks.
        stop: Arc<AtomicBool>,
        /// ⚠ Woken so the thread notices `stop` without waiting a whole timeout.
        waker: SendHandle,
        /// Joined on drop, so the device is released before we return.
        thread: Option<std::thread::JoinHandle<()>>,
        /// What it actually runs at.
        period: u32,
        /// What rate it opened at.
        rate: u32,
        /// How many channels it carries.
        channels: u16,
    }

    /// ⛔ **A `HANDLE` that may cross a thread boundary.**
    ///
    /// ⚠ A Windows event handle is thread-safe to signal and to wait on; the
    /// type is not `Send` only because `HANDLE` is a bare pointer. Wrapping it
    /// is the narrowest way to say "this one is fine", rather than making the
    /// whole struct `unsafe impl Send`.
    #[derive(Clone, Copy)]
    struct SendHandle(HANDLE);

    // ⛔ **Safety**: the handle is an event created by `CreateEventW`. Signalling
    // and waiting are both documented as safe from any thread; nothing here
    // duplicates or closes it from two places — `LowLatencyStream::drop` is the
    // only closer, and it joins the thread first.
    unsafe impl Send for SendHandle {}
    unsafe impl Sync for SendHandle {}

    /// ⛔ **The COM objects the render thread owns**, so they are created on the
    /// caller's thread and moved once.
    struct Owned {
        client: IAudioClient3,
        render: IAudioRenderClient,
        event: SendHandle,
        buffer_frames: u32,
        channels: u16,
    }

    // ⛔ **Safety**: these interfaces are created here and used only by the
    // render thread. `CoInitializeEx(COINIT_MULTITHREADED)` on both threads puts
    // them in the same apartment, where an interface pointer may be used from
    // any thread.
    unsafe impl Send for Owned {}

    /// ⛔⛔ **A DEVICE HELD OPEN, NOT YET RENDERING.**
    ///
    /// ▶ **Two phases, and the reason is a real one.** `Engine` builds its render
    /// body — which owns the plan, the transport, the meters and the metronome —
    /// and can only build it once. A single `open(name, channels, render)` would
    /// **consume that body and then fail**, leaving nothing to hand `cpal` on
    /// the fallback path. ⚠ So everything that can fail happens here, before the
    /// body exists, and [`Acquired::start`] cannot fail.
    pub struct Acquired {
        /// The COM objects, ready to render.
        owned: Owned,
        /// What the driver granted, in frames.
        period: u32,
        /// What rate it opened at.
        rate: u32,
    }

    impl Acquired {
        /// ⛔ **The period the driver granted**, in frames. ⚠ Available before
        /// anything renders, so a caller can decline it.
        #[must_use]
        pub const fn period_frames(&self) -> u32 {
            self.period
        }

        /// The rate it opened at.
        #[must_use]
        pub const fn sample_rate(&self) -> u32 {
            self.rate
        }
    }

    /// ⛔⛔ **HOLD A LOW-LATENCY SHARED STREAM OPEN.**
    ///
    /// Everything that can fail happens here — see [`Acquired`].
    ///
    /// # Errors
    /// See [`LowLatencyError`]. ⚠ **Every one of them is a reason to fall back to
    /// `cpal`**, not a reason to fail to make a sound.
    pub fn acquire(device_name: &str, channels: u16) -> Result<Acquired, LowLatencyError> {
        // ⚠ **`unsafe` because COM is.** Each pointer comes from the call above
        // it and is checked before use — the same argument `engineperiod` makes.
        let owned = unsafe { activate(device_name, channels)? };
        let period = unsafe { engine_period(&owned.client)? };
        let rate = unsafe { rate_of(&owned.client)? };
        Ok(Acquired {
            owned,
            period,
            rate,
        })
    }

    /// ⛔ **Start rendering.** Consumes the body; cannot fail.
    #[must_use]
    pub fn start(acquired: Acquired, mut render: Render) -> LowLatencyStream {
        let Acquired {
            owned,
            period,
            rate,
        } = acquired;
        let channels = owned.channels;

        let stop = Arc::new(AtomicBool::new(false));
        let waker = owned.event;
        let for_thread = Arc::clone(&stop);

        let thread = std::thread::Builder::new()
            .name("ronin-wasapi-render".to_owned())
            .spawn(move || {
                // ⛔ **Its own apartment.** A thread that never initialised COM
                // cannot use an interface pointer, however it arrived.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                // ⛔⛔ **MMCSS, OR THE SMALL PERIOD IS A LIE.**
                //
                // ▸ **Asking the driver for 480 frames buys nothing if the
                // thread that fills them is scheduled like a text editor.** At
                // 10 ms a block, one ordinary preemption — the producer drags a
                // window, a list scrolls, a plugin editor repaints — is a
                // dropout. `AvSetMmThreadCharacteristicsW` puts this thread in
                // the *Pro Audio* MMCSS task, which is the scheduler class
                // Windows keeps for exactly this.
                //
                // ⚠ **Failure is survivable and deliberately unhandled.** The
                // stream still runs at normal priority; it will glitch under
                // load rather than go silent, which is the better of the two.
                let mut task = 0_u32;
                let mmcss = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) };

                let owned = owned;
                // ⚠ Interleaved, sized for the whole buffer rather than the
                // period: `GetBufferSize` can exceed the period and each
                // wake-up renders what is free.
                let mut block =
                    vec![0.0_f32; owned.buffer_frames as usize * owned.channels as usize];

                unsafe {
                    if owned.client.Start().is_err() {
                        return;
                    }
                }

                while !for_thread.load(Ordering::Acquire) {
                    // ⛔ **Sleep until the engine wants a block.** A poll would
                    // burn a core and still be late.
                    let woken = unsafe { WaitForSingleObject(owned.event.0, INFINITE) };
                    if woken != WAIT_OBJECT_0 || for_thread.load(Ordering::Acquire) {
                        break;
                    }

                    // ⛔ **`buffer - padding`, not `period`.** The buffer can be
                    // larger than the period, and rendering a period's worth
                    // into a buffer with more room leaves a gap that plays as
                    // whatever was there before.
                    let Ok(padding) = (unsafe { owned.client.GetCurrentPadding() }) else {
                        break;
                    };
                    let wanted = owned.buffer_frames.saturating_sub(padding);
                    if wanted == 0 {
                        continue;
                    }

                    let lanes = owned.channels as usize;
                    let frames = wanted as usize;
                    render(&mut block[..frames * lanes], frames);

                    let Ok(into) = (unsafe { owned.render.GetBuffer(wanted) }) else {
                        break;
                    };
                    // ⛔ **Safety**: `GetBuffer` answered a pointer to exactly
                    // `wanted × channels` floats, and `block` holds at least
                    // that many — `buffer_frames >= wanted` by construction.
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            block.as_ptr(),
                            into.cast::<f32>(),
                            frames * lanes,
                        );
                        if owned.render.ReleaseBuffer(wanted, 0).is_err() {
                            break;
                        }
                    }
                }

                unsafe {
                    let _ = owned.client.Stop();
                    // ⚠ **Handed back before the thread ends.** MMCSS
                    // registrations are per-thread and the OS reclaims them on
                    // exit anyway — reverting is the documented order, and it
                    // costs nothing to be correct about a scarce resource.
                    if let Ok(handle) = mmcss {
                        let _ = AvRevertMmThreadCharacteristics(handle);
                    }
                }
            })
            .ok();

        LowLatencyStream {
            stop,
            waker,
            thread,
            period,
            rate,
            channels,
        }
    }

    impl Acquired {
        /// ⛔ **Start rendering.** See [`start`]. ⚠ Cannot fail, which is the
        /// whole reason the acquire is separate.
        #[must_use]
        pub fn start(self, render: Render) -> LowLatencyStream {
            start(self, render)
        }
    }

    /// ⛔ Find the endpoint by friendly name and activate `IAudioClient3` on it.
    unsafe fn activate(device_name: &str, channels: u16) -> Result<Owned, LowLatencyError> {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|error| LowLatencyError::Refused(error.to_string()))?;
        let endpoints = enumerator
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;
        let count = endpoints
            .GetCount()
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;

        for index in 0..count {
            let Ok(endpoint) = endpoints.Item(index) else {
                continue;
            };
            let Ok(store) = endpoint.OpenPropertyStore(STGM_READ) else {
                continue;
            };
            let Ok(value) = store.GetValue(&PKEY_Device_FriendlyName) else {
                continue;
            };
            if value.to_string() != device_name {
                continue;
            }

            // ⛔ Windows 10 1607 and later. An older one has `IAudioClient`.
            let client: IAudioClient3 = endpoint
                .Activate(CLSCTX_ALL, None)
                .map_err(|_| LowLatencyError::NoAudioClient3)?;

            let format = client
                .GetMixFormat()
                .map_err(|error| LowLatencyError::Refused(error.to_string()))?;

            // ⛔⛔ **THE MIX FORMAT'S CHANNEL COUNT IS THE TRUTH, NOT THE
            // CALLER'S.** ▶ `Engine` builds its render body against `cpal`'s
            // `default_output_config`, which on WASAPI *is* the mix format — so
            // they agree, and if they ever did not, interleaving by the wrong
            // stride would put the left channel in both ears at half speed. ⚠
            // Refused rather than adapted: a fallback to `cpal` is a working
            // stream, and a guess is not.
            let real_channels = (*format).nChannels;
            if real_channels != channels {
                CoTaskMemFree(Some(format.cast()));
                return Err(LowLatencyError::Refused(format!(
                    "the mix format carries {real_channels} channels and the engine was built                      for {channels}"
                )));
            }

            let (period, buffer_frames, event) = start_at_the_smallest_period(&client, format)?;
            // ⚠ Freed once the format has been used — `GetMixFormat` allocates
            // with `CoTaskMemAlloc` and the caller frees.
            CoTaskMemFree(Some(format.cast()));
            let _ = period;

            let render: IAudioRenderClient = client
                .GetService()
                .map_err(|error| LowLatencyError::Refused(error.to_string()))?;

            return Ok(Owned {
                client,
                render,
                event,
                buffer_frames,
                channels,
            });
        }

        Err(LowLatencyError::NoSuchDevice(device_name.to_owned()))
    }

    /// ⛔ **Initialise at the smallest period the driver will take**, and give it
    /// an event to wake us with.
    unsafe fn start_at_the_smallest_period(
        client: &IAudioClient3,
        format: *mut WAVEFORMATEX,
    ) -> Result<(u32, u32, SendHandle), LowLatencyError> {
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
            .map_err(|_| LowLatencyError::NoAudioClient3)?;

        if minimum == 0 {
            return Err(LowLatencyError::PeriodRefused {
                wanted: 0,
                offered: 0,
            });
        }

        // ⛔ **A multiple of the fundamental**, which is the granularity the
        // engine will accept. ⚠ `minimum` already is one, but rounding here
        // makes the rule visible rather than assumed.
        let period = if fundamental == 0 {
            minimum
        } else {
            minimum.div_ceil(fundamental) * fundamental
        };

        // ⛔ **IEEE float only.** Every rate in this engine is `f32`, and asking
        // for a format the mixer would have to convert is asking for latency
        // back. ⚠ The mix format is already float on every machine Windows 10
        // ships on; refusing rather than converting keeps that true out loud.
        if (*format).wFormatTag != WAVE_FORMAT_IEEE_FLOAT as u16 && (*format).wBitsPerSample != 32 {
            return Err(LowLatencyError::Refused(
                "the engine's mix format is not 32-bit float".to_owned(),
            ));
        }

        client
            .InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, period, format, None)
            .map_err(|_| LowLatencyError::PeriodRefused {
                wanted: period,
                offered: minimum,
            })?;

        // ⛔ **Auto-reset, unsignalled**, which is what an event-driven stream
        // wants: the engine sets it, we wake once, it clears.
        let event = CreateEventW(None, false, false, None)
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;
        client
            .SetEventHandle(event)
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;

        let buffer_frames = client
            .GetBufferSize()
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;

        Ok((period, buffer_frames, SendHandle(event)))
    }

    /// ⛔ What the engine period really is, after the stream is initialised.
    unsafe fn engine_period(client: &IAudioClient3) -> Result<u32, LowLatencyError> {
        let mut default_period = 0_u32;
        let mut fundamental = 0_u32;
        let mut minimum = 0_u32;
        let mut maximum = 0_u32;
        let format = client
            .GetMixFormat()
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;
        let asked = client.GetSharedModeEnginePeriod(
            format,
            &mut default_period,
            &mut fundamental,
            &mut minimum,
            &mut maximum,
        );
        CoTaskMemFree(Some(format.cast()));
        asked.map_err(|_| LowLatencyError::NoAudioClient3)?;
        Ok(minimum)
    }

    /// ⛔ The rate the stream opened at.
    unsafe fn rate_of(client: &IAudioClient3) -> Result<u32, LowLatencyError> {
        let format = client
            .GetMixFormat()
            .map_err(|error| LowLatencyError::Refused(error.to_string()))?;
        let rate = (*format).nSamplesPerSec;
        CoTaskMemFree(Some(format.cast()));
        Ok(rate)
    }

    impl LowLatencyStream {
        /// ⛔ **The period it runs at**, in frames. ⚠ What was granted, not what
        /// was asked for.
        #[must_use]
        pub const fn period_frames(&self) -> u32 {
            self.period
        }

        /// The rate it opened at.
        #[must_use]
        pub const fn sample_rate(&self) -> u32 {
            self.rate
        }

        /// How many channels it carries.
        #[must_use]
        pub const fn channels(&self) -> u16 {
            self.channels
        }
    }

    impl core::fmt::Debug for LowLatencyStream {
        fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            formatter
                .debug_struct("LowLatencyStream")
                .field("period_frames", &self.period)
                .field("sample_rate", &self.rate)
                .field("channels", &self.channels)
                .finish()
        }
    }

    impl Drop for LowLatencyStream {
        /// ⛔ **Stops the device before returning**, exactly as dropping a
        /// `cpal::Stream` does — so a caller that replaces one stream with
        /// another cannot briefly hold two.
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            // ⚠ Wake it, so it notices rather than waiting for the engine's next
            // period — which never comes once `Stop` has run.
            unsafe {
                let _ = SetEvent(self.waker.0);
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            unsafe {
                let _ = CloseHandle(self.waker.0);
            }
        }
    }
}
