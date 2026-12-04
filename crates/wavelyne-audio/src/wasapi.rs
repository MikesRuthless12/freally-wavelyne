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
pub use windows_impl::{acquire, acquire_exclusive, aligned_period, Acquired, LowLatencyStream};
// ⚠ The endpoint walk `engineperiod` shares — see `windows_impl::RenderEndpoints`.
#[cfg(target_os = "windows")]
pub(crate) use windows_impl::RenderEndpoints;

/// ⛔ **What a render thread hands back**: interleaved `f32`, `frames ×
/// channels`.
///
/// ⚠ **`FnMut` and `Send`, not a closure over the audio thread's data.** The
/// thread this runs on is created here and lives as long as the stream, so
/// whatever it captures must outlive the stream too.
pub type Render = Box<dyn FnMut(&mut [f32], usize) + Send>;

/// ⛔⛔ **CALLED WHEN THE DEVICE STOPS DRIVING THE STREAM — AND ONLY THEN.**
///
/// ▶ **`cpal` has an error callback and this backend had nothing.** A render
/// thread that lost its device just returned: no banner, no *Resume*, and
/// `Engine::granted` went on reporting a low-latency stream that was not
/// running. ⚠ Unplug the interface on this rung and the application went silent
/// and said nothing. Found by `/code-review`.
///
/// ⚠ **Not called on an ordinary `drop`.** A clean stop is not a lost device,
/// and a banner on every device change would be worse than none.
pub type DeviceLost = Box<dyn FnOnce() + Send>;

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
pub fn acquire_exclusive(_device_name: &str, _channels: u16) -> Result<Acquired, LowLatencyError> {
    Err(LowLatencyError::NotWindows)
}

/// ⛔ **Windows only** — see [`acquire_exclusive`].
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
    pub fn start(self, _render: Render, _lost: DeviceLost) -> LowLatencyStream {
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

    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Media::Audio::{
        eRender, IAudioClient3, IAudioRenderClient, IMMDevice, IMMDeviceCollection,
        IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_EXCLUSIVE,
        AUDCLNT_STREAMFLAGS_EVENTCALLBACK, DEVICE_STATE_ACTIVE, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    };
    // ⛔ **The one error code the exclusive path must recognise rather than
    // report** — see `open_exclusive`.
    use windows::Win32::Media::Audio::AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED;
    use windows::Win32::Media::Multimedia::{
        KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, SetEvent, WaitForSingleObject, INFINITE,
    };

    /// ⛔ **`WAVE_FORMAT_EXTENSIBLE`** — what the WASAPI shared mix format
    /// actually reports, measured as `0xFFFE` on this machine's endpoints.
    ///
    /// ⚠ **Spelled out rather than imported.** The `windows` crate keeps this
    /// one constant in `Win32_Media_KernelStreaming`, and enabling a whole
    /// feature for a single `u16` is a heavier dependency than the number is
    /// worth. It is fixed by the format of a `.wav` file and cannot change.
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

    use super::{DeviceLost, LowLatencyError, Render};

    /// ⛔ **COM said no, and the text is the only actionable thing there is.**
    ///
    /// ⚠ **One conversion instead of eight `map_err`s.** Every COM call in this
    /// module failed the same way and said so in the same words; spelling it out
    /// at each site was noise that pushed most of them onto a wrapped line.
    impl From<windows::core::Error> for LowLatencyError {
        fn from(error: windows::core::Error) -> Self {
            Self::Refused(error.to_string())
        }
    }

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
        /// ⛔⛔ **THE PERIOD THE STREAM WAS INITIALISED WITH.**
        ///
        /// ⚠ **Not `minimum`.** `InitializeSharedAudioStream` is called with
        /// `minimum` rounded up to a multiple of `fundamental`, and asking the
        /// driver again afterwards answers the bare `minimum` — a different
        /// number whenever the two are not already aligned. This travels out to
        /// `Health::low_latency_period` and the Settings panel, which is the one
        /// place a wrong period would be read as a fact.
        period: u32,
        /// The rate the mix format carried, read once while it was open.
        rate: u32,
        /// ⛔⛔ **WHETHER DROPPING THIS CLOSES THE EVENT HANDLE.**
        ///
        /// ▶ **`true` until the stream starts.** An `Acquired` that is dropped
        /// without ever rendering — which
        /// `the_prediction_is_not_the_same_thing_as_the_stream` does once per
        /// output on every run — used to leak a kernel handle and leave an
        /// initialised `IAudioClient3` on the endpoint. ⚠ Found by
        /// `/code-review`.
        ///
        /// ⛔ **`start` clears it**, because from that moment the render thread
        /// is waiting on the handle and `LowLatencyStream::drop` closes it after
        /// the join. Exactly one owner either way.
        closes_the_event: bool,
        /// ⛔ Gemini's review, B-5: **whether it was opened exclusively**, which decides how much
        /// a wake-up renders ([`frames_to_fill`]) and that the buffer is filled once before
        /// `Start`.
        exclusive: bool,
    }

    // ⛔⛔ **AN `Owned` THAT IS NEVER STARTED STILL CLOSES ITS HANDLE.**
    //
    // ▶ **`Acquired` is a device held open and not yet rendering, and dropping
    // one was a kernel handle leaked** — plus an initialised `IAudioClient3` left
    // on the endpoint. ⚠ `the_prediction_is_not_the_same_thing_as_the_stream`
    // does exactly that, once per output, on every run. Found by `/code-review`.
    //
    // ⛔ **`start` takes the handle out of `Owned` before the thread runs**, so
    // this and `LowLatencyStream::drop` can never both close it.
    impl Drop for Owned {
        fn drop(&mut self) {
            if self.closes_the_event && !self.event.0.is_invalid() {
                // SAFETY: created by `CreateEventW` in `start_at_the_smallest_period`
                // and never started, so nothing is waiting on it.
                unsafe {
                    let _ = CloseHandle(self.event.0);
                }
            }
        }
    }

    // ⛔ **Safety**: these interfaces are created by [`in_the_mta`], on a
    // thread of the multithreaded apartment, and used only by the render
    // thread, which joins the same apartment: there an interface pointer may be
    // used from any thread. ⚠ It was once true only when the CALLER was in the
    // multithreaded apartment (Gemini's review, S-4).
    unsafe impl Send for Owned {}

    /// ⛔⛔ **Run `work` on a thread of the multithreaded apartment.**
    ///
    /// ▶ Gemini's review (2026-12-01), S-4: the device was activated on the
    /// caller's thread, after a `CoInitializeEx(COINIT_MULTITHREADED)` whose
    /// answer was ignored. On a single-threaded apartment (a UI thread, a
    /// WebView2 thread) that answer is `RPC_E_CHANGED_MODE`, the interfaces
    /// belonged to that thread, and `Owned` carried them unmarshalled to the
    /// render thread. ⚠ A thread of its own, which has initialised nothing, so
    /// joining the multithreaded apartment cannot be refused; it never leaves
    /// it, so the apartment outlives it for the interfaces it made.
    fn in_the_mta<R: Send>(work: impl FnOnce() -> R + Send) -> R {
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    // SAFETY: the first COM call on a thread that has made none.
                    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                    work()
                })
                .join()
        })
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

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
        let owned = in_the_mta(|| unsafe { activate(device_name, channels) })?;
        // ⛔⛔ **WHAT THE STREAM TOOK, NOT WHAT THE DRIVER OFFERS.**
        //
        // ⚠ **This used to ask the driver again**, through `engine_period`, and
        // that call answers the bare `minimum` — while the stream was
        // initialised at `minimum` rounded up to a multiple of `fundamental`.
        // On a device where those differ, the panel would have reported a
        // period no stream was running at, which is the exact defect this task
        // fixed one layer up.
        let (period, rate) = (owned.period, owned.rate);
        Ok(Acquired {
            owned,
            period,
            rate,
        })
    }

    /// ⛔ **Start rendering.** Consumes the body; cannot fail.
    #[must_use]
    pub fn start(acquired: Acquired, mut render: Render, lost: DeviceLost) -> LowLatencyStream {
        let Acquired {
            owned,
            period,
            rate,
        } = acquired;
        let channels = owned.channels;

        let stop = Arc::new(AtomicBool::new(false));
        // ⛔⛔ **THE STREAM TAKES OVER CLOSING THE HANDLE.** `SendHandle` is
        // `Copy`, and the render thread must keep waiting on this one — so it
        // cannot be invalidated here. Instead `Owned` stops being responsible
        // for it, and `LowLatencyStream::drop` closes it after the join.
        let mut owned = owned;
        let waker = owned.event;
        owned.closes_the_event = false;
        let for_thread = Arc::clone(&stop);
        // ⛔ Gemini's review, B-6: **a render thread that could not start is a lost device**, said
        // as one: `lost` is shared with the thread, and whichever side ends first takes it.
        let lost = Arc::new(std::sync::Mutex::new(Some(lost)));
        let lost_if_unstarted = Arc::clone(&lost);

        let thread = std::thread::Builder::new()
            .name("wavelyne-wasapi-render".to_owned())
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
                // ⛔ TASK-679D: the one guard (`crate::priority`), which the
                // pool's workers hold too; it hands the class back when this
                // thread's work ends.
                let mmcss = crate::priority::ProAudio::join();

                let owned = owned;
                // ⚠ Interleaved, sized for the whole buffer rather than the
                // period: `GetBufferSize` can exceed the period and each
                // wake-up renders what is free.
                let mut block =
                    vec![0.0_f32; owned.buffer_frames as usize * owned.channels as usize];

                // ⛔⛔ **EVERY ABNORMAL EXIT SAYS SO.** `lost` fires unless the
                // loop ended because `stop` was set — an ordinary `drop`. ⚠ It is
                // taken by value so it can only fire once.
                let mut lost = lost
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take();
                let tell = |lost: &mut Option<DeviceLost>| {
                    if let Some(say) = lost.take() {
                        say();
                    }
                };

                unsafe {
                    // ⛔ B-5: an exclusive stream's buffer is filled once, with silence, before
                    // `Start` (the documented order; the engine plays it while the first wake-up
                    // renders the next).
                    if owned.exclusive {
                        if let Ok(into) = owned.render.GetBuffer(owned.buffer_frames) {
                            core::ptr::write_bytes(
                                into.cast::<f32>(),
                                0,
                                owned.buffer_frames as usize * owned.channels as usize,
                            );
                            let _ = owned.render.ReleaseBuffer(owned.buffer_frames, 0);
                        }
                    }
                    if owned.client.Start().is_err() {
                        tell(&mut lost);
                        return;
                    }
                }

                while !for_thread.load(Ordering::Acquire) {
                    // ⛔ **Sleep until the engine wants a block.** A poll would
                    // burn a core and still be late.
                    let woken = unsafe { WaitForSingleObject(owned.event.0, INFINITE) };
                    if for_thread.load(Ordering::Acquire) {
                        // ⚠ **A clean stop**, which is not a lost device.
                        break;
                    }
                    if woken != WAIT_OBJECT_0 {
                        tell(&mut lost);
                        break;
                    }

                    // ⛔ **`buffer - padding`, not `period`.** The buffer can be
                    // larger than the period, and rendering a period's worth
                    // into a buffer with more room leaves a gap that plays as
                    // whatever was there before.
                    // ⛔ B-5: an exclusive stream asks no padding; it fills its whole buffer.
                    let padding = if owned.exclusive {
                        0
                    } else {
                        let Ok(padding) = (unsafe { owned.client.GetCurrentPadding() }) else {
                            tell(&mut lost);
                            break;
                        };
                        padding
                    };
                    let wanted = frames_to_fill(owned.exclusive, owned.buffer_frames, padding);
                    if wanted == 0 {
                        continue;
                    }

                    let lanes = owned.channels as usize;
                    let frames = wanted as usize;
                    render(&mut block[..frames * lanes], frames);

                    let Ok(into) = (unsafe { owned.render.GetBuffer(wanted) }) else {
                        tell(&mut lost);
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
                            tell(&mut lost);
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
                    drop(mmcss);
                }
            })
            .ok();
        if thread.is_none() {
            let unstarted = lost_if_unstarted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            if let Some(say) = unstarted {
                say();
            }
        }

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
        pub fn start(self, render: Render, lost: DeviceLost) -> LowLatencyStream {
            start(self, render, lost)
        }
    }

    /// ⛔⛔ **EVERY ACTIVE RENDER ENDPOINT, WITH ITS FRIENDLY NAME**, in the
    /// order Windows lists them.
    ///
    /// ▶ **The walk three COM paths used to spell out by hand** — both acquires
    /// here and `engineperiod`'s sweep — each with its own enumerator, its own
    /// property-store read and its own `continue` per failure. ⚠ An endpoint
    /// whose name cannot be read is skipped, exactly as all three skipped it.
    ///
    /// ⚠ **Keyed by friendly name**, because that is the only identity `cpal`
    /// gives us: its `Device::name()` is this same property.
    pub(crate) struct RenderEndpoints {
        /// ⚠ Held for as long as the walk, as the hand-written loops held it.
        _enumerator: IMMDeviceEnumerator,
        endpoints: IMMDeviceCollection,
        next: u32,
        count: u32,
    }

    impl RenderEndpoints {
        /// ⛔ **Ask Windows for the list.** Initialises COM on this thread
        /// first.
        ///
        /// ⚠ **Initialising COM here is safe to do more than once.** A second
        /// call on an already-initialised thread answers `RPC_E_CHANGED_MODE` or
        /// `S_FALSE`, both of which are fine — the result is deliberately
        /// ignored rather than `?`-ed, because a thread the host already
        /// initialised must not make this fail.
        pub(crate) unsafe fn list() -> windows::core::Result<Self> {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let endpoints = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let count = endpoints.GetCount()?;
            Ok(Self {
                _enumerator: enumerator,
                endpoints,
                next: 0,
                count,
            })
        }
    }

    impl Iterator for RenderEndpoints {
        type Item = (IMMDevice, String);

        fn next(&mut self) -> Option<Self::Item> {
            while self.next < self.count {
                let index = self.next;
                self.next += 1;
                // ⚠ **`unsafe` because COM is.** Each pointer comes from the call
                // above it and is checked before use.
                unsafe {
                    let Ok(endpoint) = self.endpoints.Item(index) else {
                        continue;
                    };
                    let Ok(store) = endpoint.OpenPropertyStore(STGM_READ) else {
                        continue;
                    };
                    let Ok(value) = store.GetValue(&PKEY_Device_FriendlyName) else {
                        continue;
                    };
                    return Some((endpoint, value.to_string()));
                }
            }
            None
        }
    }

    /// ⛔ **The first active render endpoint with this friendly name.**
    unsafe fn find_render_endpoint(device_name: &str) -> Result<IMMDevice, LowLatencyError> {
        for (endpoint, name) in RenderEndpoints::list()? {
            if name == device_name {
                return Ok(endpoint);
            }
        }
        Err(LowLatencyError::NoSuchDevice(device_name.to_owned()))
    }

    /// ⛔⛔ **A `GetMixFormat` answer, freed on every exit, including the
    /// failing ones.**
    ///
    /// ▶ `GetMixFormat` allocates with `CoTaskMemAlloc` and the caller frees.
    /// ⚠ Both acquires once freed by hand before each `?` — and the shared one
    /// had a `?` that returned past the free, so all seven of
    /// `start_at_the_smallest_period`'s failure modes leaked one `WAVEFORMATEX`
    /// per refusing device per acquire. Found by `/code-review`, next to a
    /// comment congratulating itself on keeping the allocations balanced. A
    /// value that frees itself cannot be returned past.
    struct MixFormat(*mut WAVEFORMATEX);

    impl Drop for MixFormat {
        fn drop(&mut self) {
            // SAFETY: the pointer came from `GetMixFormat`, which allocates with
            // `CoTaskMemAlloc`, and this is the only place it is freed.
            unsafe {
                CoTaskMemFree(Some(self.0.cast()));
            }
        }
    }

    /// ⛔⛔ **THE MIX FORMAT'S CHANNEL COUNT IS THE TRUTH, NOT THE CALLER'S.**
    ///
    /// ▶ `Engine` builds its render body against `cpal`'s
    /// `default_output_config`, which on WASAPI *is* the mix format — so they
    /// agree, and if they ever did not, interleaving by the wrong stride would
    /// put the left channel in both ears at half speed. ⚠ Refused rather than
    /// adapted: a fallback to `cpal` is a working stream, and a guess is not.
    unsafe fn checked_mix_format(
        client: &IAudioClient3,
        channels: u16,
    ) -> Result<MixFormat, LowLatencyError> {
        let format = MixFormat(client.GetMixFormat()?);
        let real_channels = (*format.0).nChannels;
        if real_channels != channels {
            return Err(LowLatencyError::Refused(format!(
                "the mix format carries {real_channels} channels and the engine was built \
                 for {channels}"
            )));
        }
        Ok(format)
    }

    /// ⛔ Find the endpoint by friendly name and activate `IAudioClient3` on it.
    unsafe fn activate(device_name: &str, channels: u16) -> Result<Owned, LowLatencyError> {
        let endpoint = find_render_endpoint(device_name)?;

        // ⛔ Windows 10 1607 and later. An older one has `IAudioClient`.
        let client: IAudioClient3 = endpoint
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| LowLatencyError::NoAudioClient3)?;

        let format = checked_mix_format(&client, channels)?;

        // ⚠ **Read beside the channel count, while the format is open.** A
        // second `GetMixFormat` for this one field was a third COM round trip
        // and a fourth allocation to keep balanced.
        let rate = (*format.0).nSamplesPerSec;

        let opened = start_at_the_smallest_period(&client, format.0);
        // ⚠ Freed once the format has been used — see `MixFormat`.
        drop(format);
        let (period, buffer_frames, event) = opened?;

        let render: IAudioRenderClient = client.GetService()?;

        Ok(Owned {
            client,
            render,
            event,
            buffer_frames,
            channels,
            period,
            rate,
            // ⚠ Nothing is rendering yet, so this owns the handle.
            closes_the_event: true,
            exclusive: false,
        })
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

        // ⛔⛔ **IEEE FLOAT ONLY — AND THE TAG DOES NOT SAY SO.**
        //
        // ▶ **This guard establishes the invariant `copy_nonoverlapping` relies
        // on**: that a frame is `channels × 4` bytes, so the block written into
        // `GetBuffer`'s buffer fits it exactly.
        //
        // ⛔ **It was `&&`, which refused a format only when it was BOTH not
        // float AND not 32-bit** — so 32-bit *integer* PCM passed and float
        // samples were handed to the mixer to read as `i32`, which is full-scale
        // noise on a monitoring path. ⚠ Found by `/security-review` and
        // `/code-review` independently.
        //
        // ⚠ **And `||` alone would have been just as wrong, in the other
        // direction.** Measured on the development machine: both endpoints report
        // `wFormatTag = 0xFFFE` (`WAVE_FORMAT_EXTENSIBLE`), never `3`. A plain
        // `wFormatTag != WAVE_FORMAT_IEEE_FLOAT` refusal would have turned the
        // whole feature off on every ordinary Windows machine. ▶ The subtype GUID
        // is the only thing that answers the question, so it is read.
        let float = {
            let tag = core::ptr::addr_of!((*format).wFormatTag).read_unaligned();
            let extra = core::ptr::addr_of!((*format).cbSize).read_unaligned();
            if tag == WAVE_FORMAT_EXTENSIBLE {
                // ⚠ **`cbSize` is checked first.** It is the format's own
                // statement of how many bytes follow, and reading `SubFormat`
                // without it would be reading past what the driver allocated.
                extra >= 22
                    && core::ptr::addr_of!((*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat)
                        .read_unaligned()
                        == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
            } else {
                tag == WAVE_FORMAT_IEEE_FLOAT as u16
            }
        };
        let bits = core::ptr::addr_of!((*format).wBitsPerSample).read_unaligned();
        let align = core::ptr::addr_of!((*format).nBlockAlign).read_unaligned();
        let lanes = core::ptr::addr_of!((*format).nChannels).read_unaligned();
        // ⛔ **`nBlockAlign` is what WASAPI actually strides by**, so the bound
        // the copy depends on is taken from the driver's own number rather than
        // inferred from the two fields above.
        if !float || bits != 32 || usize::from(align) != usize::from(lanes) * 4 {
            return Err(LowLatencyError::Refused(format!(
                "the engine's mix format is not 32-bit float \
                 (float={float}, bits={bits}, block align={align} for {lanes} channels)"
            )));
        }

        client
            .InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, period, format, None)
            .map_err(|_| LowLatencyError::PeriodRefused {
                wanted: period,
                offered: minimum,
            })?;

        // ⛔ **Auto-reset, unsignalled**, which is what an event-driven stream
        // wants: the engine sets it, we wake once, it clears.
        let event = CreateEventW(None, false, false, None)?;
        // ⛔ Gemini's review, B-6: a client that refuses the handle or its size leaves the handle
        // to nobody; it is closed here rather than leaked once per refused open.
        let buffer_frames = match client
            .SetEventHandle(event)
            .and_then(|()| client.GetBufferSize())
        {
            Ok(frames) => frames,
            Err(error) => {
                let _ = CloseHandle(event);
                return Err(error.into());
            }
        };

        Ok((period, buffer_frames, SendHandle(event)))
    }

    /// ⛔⛔ **HOLD AN EXCLUSIVE STREAM OPEN — TASK-097B.**
    ///
    /// ▶ **The rung ASIO cannot beat and cannot share.** The application owns
    /// the endpoint, Windows' mix path is bypassed entirely, and the round trip
    /// lands in the same 3–10 ms envelope a native ASIO driver does on the same
    /// hardware. ⛔ **Every other application on the machine goes silent while
    /// it is open**, which is why the ladder puts it *below* the low-latency
    /// shared rung: fast-and-polite, then fast, then certain.
    ///
    /// ⚠ **It is the same `Owned` body the shared path builds**, so
    /// [`start`] renders it with no idea which mode opened it — one render
    /// thread, one lifetime, one `Drop`.
    ///
    /// # Errors
    /// See [`LowLatencyError`]. ⚠ **Every one of them is a reason to fall back**,
    /// never a reason to fail to make a sound.
    pub fn acquire_exclusive(
        device_name: &str,
        channels: u16,
    ) -> Result<Acquired, LowLatencyError> {
        // ⚠ **`unsafe` because COM is.** Each pointer comes from the call above
        // it and is checked before use.
        let owned = in_the_mta(|| unsafe { activate_exclusive(device_name, channels) })?;
        let (period, rate) = (owned.period, owned.rate);
        Ok(Acquired {
            owned,
            period,
            rate,
        })
    }

    /// ⛔ Find the endpoint by friendly name and open it **exclusively**.
    unsafe fn activate_exclusive(
        device_name: &str,
        channels: u16,
    ) -> Result<Owned, LowLatencyError> {
        let endpoint = find_render_endpoint(device_name)?;

        let client: IAudioClient3 = endpoint
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| LowLatencyError::NoAudioClient3)?;

        // ⛔⛔ **THE MIX FORMAT, EVEN THOUGH THIS BYPASSES THE MIXER.**
        //
        // ▶ Exclusive mode is not obliged to accept it — the whole point is
        // that the endpoint is driven directly — but the engine's render body
        // is built for `cpal`'s `default_output_config`, which on WASAPI **is**
        // the mix format. Opening at anything else would hand the mixer a
        // different rate or stride than it was built for. ⚠ So the format is
        // offered as-is and a refusal is a fallback rather than a
        // renegotiation: a stream at the wrong stride is worse than an ordinary
        // shared one.
        let format = checked_mix_format(&client, channels)?;
        let rate = (*format.0).nSamplesPerSec;

        // ⛔ **Freed on every exit, including the failing ones** — see
        // `MixFormat`.
        let opened = open_exclusive(&endpoint, client, format.0, rate);
        drop(format);
        let (client, period, buffer_frames, event) = opened?;

        let render: IAudioRenderClient = client.GetService()?;

        Ok(Owned {
            client,
            render,
            event,
            buffer_frames,
            channels,
            period,
            rate,
            closes_the_event: true,
            exclusive: true,
        })
    }

    /// ⛔ **Initialise the endpoint exclusively, at the smallest period it takes.**
    ///
    /// ⛔⛔ **AND THE RE-ALIGNMENT DANCE, WHICH IS NOT OPTIONAL.** A driver may
    /// refuse a period whose buffer is not a whole number of its own frames and
    /// answer `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED`. The documented remedy is to
    /// ask the refused client how many frames it *would* have allocated, turn
    /// that back into a duration, and try again — ⚠ **on a NEW client**, because
    /// an `IAudioClient` that has failed `Initialize` may not be initialised a
    /// second time. Skipping this is why so many hosts have an interface that
    /// "does not support exclusive mode" when it does.
    unsafe fn open_exclusive(
        endpoint: &windows::Win32::Media::Audio::IMMDevice,
        client: IAudioClient3,
        format: *mut WAVEFORMATEX,
        rate: u32,
    ) -> Result<(IAudioClient3, u32, u32, SendHandle), LowLatencyError> {
        // ⛔ **The float guard, and it is the invariant the render copy relies
        // on**: a frame is `channels × 4` bytes. ⚠ Exclusive endpoints often
        // prefer 16- or 24-bit integer, and this is where such a device falls
        // back rather than being handed float samples to read as integers.
        if !is_ieee_float_32(format) {
            return Err(LowLatencyError::Refused(
                "the endpoint's format is not 32-bit float, so exclusive mode would restride it"
                    .to_owned(),
            ));
        }

        // ⛔ **Asked before it is opened.** `IsFormatSupported` in exclusive
        // mode answers for this exact format and nothing else — there is no
        // closest match to accept, because accepting one would open a stream the
        // mixer was not built for.
        client
            .IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, format, None)
            .ok()
            .map_err(|error| {
                LowLatencyError::Refused(format!(
                    "this endpoint will not take the mix format exclusively ({error})"
                ))
            })?;

        let mut default_period = 0_i64;
        let mut minimum_period = 0_i64;
        client.GetDevicePeriod(Some(&mut default_period), Some(&mut minimum_period))?;
        if minimum_period <= 0 {
            return Err(LowLatencyError::PeriodRefused {
                wanted: 0,
                offered: 0,
            });
        }

        // ⚠ **Both durations are the period**, which is what event-driven
        // exclusive mode requires: the buffer is exactly one period long and the
        // driver wakes us once per period.
        match client.Initialize(
            AUDCLNT_SHAREMODE_EXCLUSIVE,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            minimum_period,
            minimum_period,
            format,
            None,
        ) {
            Ok(()) => finish_exclusive(client, minimum_period, rate),
            Err(error) if error.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => {
                // ⛔ **What the driver would have allocated**, from the client
                // that just refused.
                let frames = client.GetBufferSize()?;
                drop(client);

                let aligned = aligned_period(frames, rate);
                // ⛔ **A fresh client.** The refused one cannot be initialised
                // again, and reusing it is the mistake that makes this whole
                // path look unsupported.
                let second: IAudioClient3 = endpoint
                    .Activate(CLSCTX_ALL, None)
                    .map_err(|_| LowLatencyError::NoAudioClient3)?;
                second
                    .Initialize(
                        AUDCLNT_SHAREMODE_EXCLUSIVE,
                        AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                        aligned,
                        aligned,
                        format,
                        None,
                    )
                    .map_err(|error| {
                        LowLatencyError::Refused(format!(
                            "this endpoint refused an aligned exclusive buffer of {frames} frames \
                             ({error})"
                        ))
                    })?;
                finish_exclusive(second, aligned, rate)
            }
            Err(error) => Err(LowLatencyError::Refused(format!(
                "this endpoint refused an exclusive stream ({error}) — another application may \
                 already hold it"
            ))),
        }
    }

    /// The event handle and the buffer, once an exclusive `Initialize` has taken.
    unsafe fn finish_exclusive(
        client: IAudioClient3,
        period_100ns: i64,
        rate: u32,
    ) -> Result<(IAudioClient3, u32, u32, SendHandle), LowLatencyError> {
        let event = CreateEventW(None, false, false, None)?;
        // ⛔ B-6: as in the shared path, a refusal here closes the handle it would have owned.
        let buffer_frames = match client
            .SetEventHandle(event)
            .and_then(|()| client.GetBufferSize())
        {
            Ok(frames) => frames,
            Err(error) => {
                let _ = CloseHandle(event);
                return Err(error.into());
            }
        };
        let _ = period_100ns;
        // ⚠ **The period is read back as FRAMES from the buffer**, not converted
        // from the duration that was asked for: in event-driven exclusive mode
        // the buffer *is* one period, and what the driver allocated is the only
        // number that is a fact. ⛔ Reporting the requested duration would be
        // the same class of lie the shared path had — a panel naming a period no
        // stream is running at.
        let _ = rate;
        Ok((client, buffer_frames, buffer_frames, SendHandle(event)))
    }

    /// ⛔ **How many frames one wake-up renders.**
    ///
    /// ⛔ Gemini's review, B-5: **an exclusive, event-driven stream fills its whole buffer** at
    /// every wake-up (anything else is `AUDCLNT_E_BUFFER_SIZE_ERROR`); a shared one fills what
    /// the engine has free, `buffer - padding`.
    #[must_use]
    pub fn frames_to_fill(exclusive: bool, buffer_frames: u32, padding: u32) -> u32 {
        if exclusive {
            buffer_frames
        } else {
            buffer_frames.saturating_sub(padding)
        }
    }

    /// ⛔ **A refused buffer size, back as a duration** — the documented
    /// re-alignment arithmetic.
    ///
    /// ⚠ `10000 * 1000 / rate * frames`, rounded, in 100-nanosecond units. It is
    /// its own function so it can be gated without a sound card: the rounding is
    /// the part that is easy to get wrong, and a period one tick short is a
    /// second refusal rather than a stream.
    #[must_use]
    pub fn aligned_period(frames: u32, rate: u32) -> i64 {
        if rate == 0 {
            return 0;
        }
        // ⚠ Integer arithmetic in 100ns units: 10_000_000 of them a second.
        let ticks = i64::from(frames) * 10_000_000;
        let rate = i64::from(rate);
        // ⛔ **Rounded UP, never down.** A duration a tick short asks for fewer
        // frames than the driver just said it needs, which is the same refusal
        // again — and the loop is deliberately not a loop.
        //
        // ⚠ Written out rather than `div_ceil`, which is unstable on this
        // toolchain — see `rust-toolchain.toml`.
        (ticks + rate - 1) / rate
    }

    /// ⛔ **Whether a `WAVEFORMATEX` is really 32-bit IEEE float.**
    ///
    /// ⚠ Lifted out of the shared path so both rungs ask it the same way — the
    /// guard establishes the invariant `copy_nonoverlapping` relies on, that a
    /// frame is `channels × 4` bytes. ⛔ It was `&&` once, which let 32-bit
    /// *integer* PCM through to be read as float: full-scale noise on a
    /// monitoring path, found by `/security-review` and `/code-review`
    /// independently.
    unsafe fn is_ieee_float_32(format: *mut WAVEFORMATEX) -> bool {
        let float = {
            let tag = core::ptr::addr_of!((*format).wFormatTag).read_unaligned();
            let extra = core::ptr::addr_of!((*format).cbSize).read_unaligned();
            if tag == WAVE_FORMAT_EXTENSIBLE {
                extra >= 22
                    && core::ptr::addr_of!((*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat)
                        .read_unaligned()
                        == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
            } else {
                tag == WAVE_FORMAT_IEEE_FLOAT as u16
            }
        };
        let bits = core::ptr::addr_of!((*format).wBitsPerSample).read_unaligned();
        let align = core::ptr::addr_of!((*format).nBlockAlign).read_unaligned();
        let lanes = core::ptr::addr_of!((*format).nChannels).read_unaligned();
        float && bits == 32 && usize::from(align) == usize::from(lanes) * 4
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

    #[cfg(test)]
    mod apartment_tests {
        use windows::Win32::System::Com::{
            CoGetApartmentType, CoInitializeEx, APTTYPE, APTTYPEQUALIFIER, APTTYPE_MTA,
            COINIT_APARTMENTTHREADED,
        };

        /// ⛔ Gemini's review (2026-12-01), S-4: called from a single-threaded
        /// apartment, the device's interfaces must still be made in the
        /// multithreaded one, which the render thread shares.
        #[test]
        fn a_device_is_activated_in_the_mta_even_from_a_single_threaded_apartment() {
            let made_in = std::thread::spawn(|| {
                // SAFETY: a fresh thread, made single-threaded on purpose.
                let joined = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                assert!(joined.is_ok(), "the fixture could not join an STA");
                super::in_the_mta(|| {
                    let (mut kind, mut qualifier) =
                        (APTTYPE::default(), APTTYPEQUALIFIER::default());
                    // SAFETY: two out-pointers to locals.
                    unsafe { CoGetApartmentType(&mut kind, &mut qualifier) }
                        .ok()
                        .map(|()| kind)
                })
            })
            .join()
            .expect("the fixture thread");
            assert_eq!(made_in, Some(APTTYPE_MTA));
        }
    }

    #[cfg(test)]
    mod exclusive_tests {
        use super::{aligned_period, frames_to_fill};

        /// ⛔ Gemini's review (2026-12-01), B-5: an exclusive, event-driven stream is handed the
        /// whole buffer at every wake-up; asking `GetBuffer` for any other size fails
        /// (`AUDCLNT_E_BUFFER_SIZE_ERROR`), and the shared path's `buffer - padding` did.
        #[test]
        fn an_exclusive_stream_fills_its_whole_buffer_and_a_shared_one_what_is_free() {
            assert_eq!(frames_to_fill(true, 480, 240), 480);
            assert_eq!(frames_to_fill(true, 480, 0), 480);
            assert_eq!(frames_to_fill(false, 480, 240), 240);
            assert_eq!(frames_to_fill(false, 480, 600), 0);
        }

        /// ⛔⛔ **THE RE-ALIGNMENT ARITHMETIC, WHICH IS THE WHOLE RETRY.**
        ///
        /// ▶ A driver that refuses an unaligned exclusive buffer answers
        /// `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` and expects to be asked again
        /// with the duration of the frame count it *would* have allocated. ⚠ Get
        /// the rounding wrong by one tick and the second attempt is refused
        /// exactly like the first — which is why so many hosts report that an
        /// interface "does not support exclusive mode" when it does.
        #[test]
        fn a_refused_buffer_becomes_a_duration_that_covers_it() {
            // 480 frames at 48 kHz is 10 ms, which is 100 000 ticks of 100 ns.
            assert_eq!(aligned_period(480, 48_000), 100_000);
            // 1024 frames at 44.1 kHz does not divide evenly.
            let ticks = aligned_period(1_024, 44_100);
            let exact = 1_024_f64 * 10_000_000.0 / 44_100.0;
            assert!(
                (ticks as f64) >= exact,
                "{ticks} ticks is short of the {exact} the driver asked for"
            );
            assert!(
                (ticks as f64) < exact + 1.0,
                "{ticks} ticks overshoots by more than one tick"
            );
        }

        /// ⛔ **Rounded UP, never down.** A duration a tick short asks for fewer
        /// frames than the driver just said it needs.
        #[test]
        fn a_period_that_does_not_divide_evenly_rounds_up() {
            // 1 frame at 3 Hz is 3 333 333.33 ticks.
            assert_eq!(aligned_period(1, 3), 3_333_334);
        }

        /// ⚠ **A rate of zero is answered, not divided by.** It cannot happen
        /// through `open_exclusive` — the format carries the rate — and a
        /// division here would be a panic on the thread that opens the device.
        #[test]
        fn a_rate_of_zero_is_answered_rather_than_divided_by() {
            assert_eq!(aligned_period(480, 0), 0);
        }
    }
}
