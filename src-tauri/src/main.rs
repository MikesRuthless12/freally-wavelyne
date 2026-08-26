//! # Freally Ronin
//!
//! The application binary, and the Tauri seam itself: the `#[tauri::command]`
//! wrappers and the window. What the commands *answer* lives in `ronin-app`,
//! which has no `tauri` dependency and can be tested without a window.
//!
//! ⚠ **The commands are private on purpose.** `#[tauri::command]` generates a
//! macro carrying the function's name and re-exports it; a `pub fn` in a
//! library crate makes that name be defined twice in the macro namespace —
//! `error[E0255]`, with a message about "reimported here" that names the
//! function and explains nothing. Private commands in the crate that also calls
//! `generate_handler!` is the shape that works.
//!
//! ⛔ **The window controls are commands, not the `@tauri-apps/api/window`
//! module.** Minimise, maximise, close and start-dragging are *core* commands
//! and every one of them needs a capability entry to be reachable from the
//! front end; a wrapper here needs none, because a command this crate registers
//! is always callable. That keeps the permission surface at nothing, and it
//! keeps the rule in `ronin-app`'s doc comment true — the front end talks to
//! this seam and to nothing else.

// ⛔ Windows: without this, a release build opens a console window behind the
// app. `debug_assertions` keeps the console in dev builds, where `println!` from
// a Tauri command is how you find out what the front end asked for.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ronin_app::crash::{self, CrashKind, CrashReport};
use ronin_app::store;
use ronin_app::window::{DisplayBounds, WindowGeometry};
use ronin_app::BuildInfo;
use ronin_audio::engine::{Controls, Engine};
use ronin_audio::meter::Meters;
use ronin_audio::mixer::Mixer;
use ronin_audio::record::{Arm, SampleRing, TakeSession};
use ronin_audio::schedule;
use ronin_audio::transport::Transport;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// How many channels the meter bank holds.
///
/// ⛔ **The maximum, allocated once.** It was `2` — sized for a stereo device
/// buffer — which is what made every track's meter dead: `Mixer::to_graph`
/// meters each channel at its own index, so a bank of two had no slot for
/// anything past the first track and latched `overflowed` for ever.
///
/// ⚠ A slot is about 24 bytes, so the whole bank is a few tens of kilobytes.
/// Sizing it to the session instead would mean reallocating while the audio
/// thread reads it, which is the one thing it must never do.
const METER_CHANNELS: usize = ronin_audio::meter::MAX_METER_CHANNELS;

/// What the seam holds on behalf of the audio engine.
///
/// ⛔ **The `Engine` is NOT here, and that is forced rather than chosen.**
/// `cpal::Stream` is not `Send`, so it cannot live in Tauri state — which
/// requires `Send + Sync + 'static`. It is owned by a thread of its own, which
/// is where it has to be anyway: TASK-035's hot-plug means stopping and
/// reopening the device without touching anything else, and that needs a thread
/// that owns the stream and can be told to restart.
///
/// ⚠ What crosses the seam is only what is genuinely shareable: two atomics
/// bundles and a status the audio thread never touches.
struct Audio {
    controls: Arc<Controls>,
    meters: Arc<Meters>,
    /// ⛔ **TASK-035.** Set by *Resume*; the device thread takes it and reopens.
    reopen: Arc<AtomicBool>,
    /// Which channel is armed, and where it punches. ⚠ One, at Phase 2 — see
    /// `record_arm`.
    arm: Arc<Arm>,
    /// The ring the audio callback pushes captured samples into.
    ///
    /// ⚠ Allocated once and shared with every `Engine` the device thread opens,
    /// so a reopen does not lose a take in progress.
    take_ring: Arc<SampleRing>,
    /// The take being written, if one is.
    take: Mutex<Option<TakeSession>>,
    /// What the last finished take was. ⚠ So the UI can name the file.
    ///
    /// ⚠ `Arc`, because the thread that closes the file writes into it — see
    /// `record_stop`, which must not join on the UI thread.
    last_take: Arc<Mutex<ronin_app::RecordStatus>>,
    /// Is a take still being closed? ⚠ The window between *Stop* and the file
    /// being on disk, which on a stalled disk is not instant.
    finishing: Arc<AtomicBool>,
    /// ⛔ Which strip is armed, if any.
    ///
    /// ⚠ **Held here rather than on the channel** because the engine's `Arm` is
    /// one tap, so "armed" is a property of the session, not of a strip. The
    /// strip's `armed` flag is this answer projected onto it.
    armed_channel: Mutex<Option<u32>>,
    /// ⛔ Which take this is, within this run. **Monotonic — unlike a clock.**
    ///
    /// ⚠ The take name needs something that cannot repeat and cannot go
    /// backwards. A wall clock does both. See `record_start`.
    take_seq: AtomicU64,
    /// ⚠ So *Resume* wakes the thread rather than waiting for its next poll.
    device_thread: Mutex<Option<std::thread::Thread>>,
    /// ⛔ **The mixer, and the seam owns it.** A `Mutex` is correct here and
    /// only here: the UI thread reads and edits it, and the audio thread never
    /// touches it — what reaches the callback is a `RenderPlan` built from it
    /// and handed over by `schedule`, which is the whole point of that module.
    ///
    /// ⚠ `Arc`, because the device thread reads it too: every reopen rebuilds
    /// the plan from whatever the mixer currently says, which is what makes
    /// *Resume* pick up where the session left off rather than at unity.
    mixer: Arc<Mutex<Mixer>>,
    /// Publishes rebuilt plans. ⚠ On the UI thread, never the audio one.
    ///
    /// ⛔ **`Option`, and replaced on every reopen.** A `schedule` channel is
    /// bound to one `AudioSide`, and reopening the device makes a new one — so
    /// the scheduler the seam publishes into has to be swapped with it, or every
    /// fader move after a reconnect would post plans into a channel nothing
    /// reads. `None` is the window while the device is closed.
    scheduler: Arc<Mutex<Option<schedule::Scheduler>>>,
    /// ⚠ A `Mutex`, and it is fine here: only the UI thread and the engine
    /// thread's setup touch it. ⛔ The audio callback never does — that is the
    /// whole reason `Controls` is atomics instead.
    health: Arc<Mutex<Health>>,
}

/// Whether the device opened, and why not if it did not.
#[derive(Clone, Debug, Default)]
struct Health {
    running: bool,
    failure: Option<String>,
    /// What the device is called, for the banner.
    device: Option<String>,
    /// The rate it opened at.
    sample_rate: u32,
    /// ⚠ How many inputs it has, so the picker cannot offer one it lacks.
    input_channels: u16,
}

/// Opens the device on a thread of its own and leaves it running.
///
/// ⛔ **A failure here is not fatal and must never be.** A laptop with its
/// audio driver mid-update, a container with no ALSA, a Mac that has not been
/// given permission — all of them still get an application window, with a
/// banner, rather than a process that refuses to start.
fn start_audio() -> Audio {
    let meters = Arc::new(Meters::new(METER_CHANNELS));
    let controls = Arc::new(Controls::default());
    let health = Arc::new(Mutex::new(Health::default()));
    let mixer = Arc::new(Mutex::new(Mixer::new()));
    let scheduler: Arc<Mutex<Option<schedule::Scheduler>>> = Arc::new(Mutex::new(None));
    let reopen = Arc::new(AtomicBool::new(false));
    let arm = Arc::new(Arm::default());
    // ⚠ Half a second of eight channels at 48 kHz. Big enough that a disk
    // stalling for a few hundred milliseconds costs nothing; small enough that
    // the latency it can hide is bounded.
    let take_ring = Arc::new(SampleRing::new(1 << 18));

    let meters_for_thread = Arc::clone(&meters);
    let controls_for_thread = Arc::clone(&controls);
    let health_for_thread = Arc::clone(&health);
    let mixer_for_thread = Arc::clone(&mixer);
    let scheduler_for_thread = Arc::clone(&scheduler);
    let reopen_for_thread = Arc::clone(&reopen);
    let arm_for_thread = Arc::clone(&arm);
    let ring_for_thread = Arc::clone(&take_ring);

    let handle = std::thread::Builder::new()
        .name("ronin-audio-device".to_owned())
        .spawn(move || {
            // ⛔ **A loop, not a park.** TASK-035: an interface that is
            // unplugged must be reopenable without restarting the application,
            // and cpal's `Stream` is not `Send` — so the thread that owns it is
            // the only thing that can close and reopen it.
            loop {
                // A fresh channel per attempt: an `AudioSide` belongs to one
                // stream, so reopening makes a new pair.
                let (fresh, audio_side) = schedule::channel();
                if let Ok(mixer) = mixer_for_thread.lock() {
                    if let Ok(plan) = mixer.to_graph(ronin_audio::graph::MAX_BLOCK_FRAMES) {
                        fresh.publish(Box::new(plan));
                    }
                }

                // ⛔ **Cleared BEFORE the stream opens, not after.** Clearing it
                // afterwards discards an error the device raised during the open
                // — and the park loop below then never exits, so `running` stays
                // true, `AudioStatus.stopped` stays false, and the status bar
                // draws a healthy device while the application is silent, with
                // no *Resume* button offered. There is no recovery from that
                // short of a restart.
                controls_for_thread.clear_stopped();

                let engine = Engine::start(
                    audio_side,
                    Transport::new(48_000),
                    Arc::clone(&meters_for_thread),
                    Arc::clone(&controls_for_thread),
                    Arc::clone(&arm_for_thread),
                    Arc::clone(&ring_for_thread),
                );

                match engine {
                    Ok(engine) => {
                        if let Ok(mut guard) = health_for_thread.lock() {
                            guard.input_channels = engine.input_channels();
                            guard.running = true;
                            guard.failure = None;
                            guard.device = Some(engine.device_name().to_owned());
                            guard.sample_rate = engine.sample_rate();
                        }
                        // ⚠ The seam can publish again only now that a live
                        // channel exists.
                        if let Ok(mut slot) = scheduler_for_thread.lock() {
                            *slot = Some(fresh);
                        }

                        // ⛔ **Rebuilt from the mixer AFTER the device is open.**
                        // `Engine::start` blocks for as long as the driver takes
                        // — half a second to two seconds is normal — and
                        // `republish` no-ops while the scheduler slot is `None`.
                        // So a fader dragged during that window was kept by the
                        // mixer and never reached the plan: the device came back
                        // playing at the old gain while the strip showed the new
                        // one, until some other control happened to republish.
                        if let Ok(mixer) = mixer_for_thread.lock() {
                            if let Ok(slot) = scheduler_for_thread.lock() {
                                if let Some(scheduler) = slot.as_ref() {
                                    if let Ok(plan) =
                                        mixer.to_graph(ronin_audio::graph::MAX_BLOCK_FRAMES)
                                    {
                                        scheduler.publish(Box::new(plan));
                                    }
                                }
                            }
                        }

                        // ⛔ Hold the stream until it fails or *Resume* asks for
                        // a reopen. `park_timeout` rather than `park`, so a
                        // stream that dies without anyone unparking us is still
                        // noticed — a missed unpark would otherwise leave the
                        // application silent with no banner.
                        // ⛔ **Whether the exit was ASKED FOR is remembered.**
                        // Both this loop and the wait below used to consume
                        // `reopen`, and this one tests before it ever parks — so
                        // a *Resume* pressed at any point during `Engine::start`
                        // (half a second to two, and the status bar shows the
                        // banner for all of it) was eaten here. The device that
                        // had just opened was torn straight back down, and the
                        // wait below then found `reopen` already false and parked
                        // for ever. One press guaranteed a second was needed, and
                        // impatient clicking never converged.
                        let mut asked_to_reopen = false;
                        while !controls_for_thread.stopped() {
                            if reopen_for_thread.swap(false, Ordering::AcqRel) {
                                asked_to_reopen = true;
                                break;
                            }
                            std::thread::park_timeout(std::time::Duration::from_millis(250));
                        }

                        // ⚠ The scheduler goes first: publishing into a channel
                        // whose `AudioSide` is about to be dropped would leak the
                        // plan.
                        if let Ok(mut slot) = scheduler_for_thread.lock() {
                            *slot = None;
                        }
                        drop(engine);
                        if let Ok(mut guard) = health_for_thread.lock() {
                            guard.running = false;
                        }

                        // ⛔ **Wait to be asked, exactly like the failed-open
                        // branch.** Falling straight back to the top reopens a
                        // device that just failed, with no pause and no cap — a
                        // Bluetooth headset that idles out, or an interface
                        // another application holds exclusively, would be opened
                        // and closed about three times a second for the life of
                        // the session, climbing the xrun count and flickering the
                        // status bar between the device name and the banner.
                        //
                        // ⚠ It is also what TASK-035 asks for: an unplugged
                        // interface offers *Resume*, it does not silently
                        // reconnect on its own.
                        // ⚠ Skipped when the user has already asked — see
                        // `asked_to_reopen` above. Waiting here after an explicit
                        // *Resume* is what made one press cost two.
                        while !asked_to_reopen && !reopen_for_thread.swap(false, Ordering::AcqRel) {
                            std::thread::park_timeout(std::time::Duration::from_millis(500));
                        }
                    }
                    Err(error) => {
                        if let Ok(mut guard) = health_for_thread.lock() {
                            guard.running = false;
                            guard.failure = Some(error.to_string());
                            guard.device = None;
                            guard.sample_rate = 0;
                        }
                        drop(fresh);
                        // ⚠ Wait to be asked again rather than spinning on a
                        // device that is not there. A retry loop with no pause
                        // is a core at 100 % on a laptop with no sound card.
                        while !reopen_for_thread.swap(false, Ordering::AcqRel) {
                            std::thread::park_timeout(std::time::Duration::from_millis(500));
                        }
                    }
                }
            }
        })
        .ok();

    Audio {
        controls,
        meters,
        mixer,
        scheduler,
        health,
        reopen,
        arm,
        take_ring,
        take: Mutex::new(None),
        last_take: Arc::new(Mutex::new(ronin_app::RecordStatus::default())),
        finishing: Arc::new(AtomicBool::new(false)),
        take_seq: AtomicU64::new(0),
        armed_channel: Mutex::new(None),
        device_thread: Mutex::new(handle.map(|handle| handle.thread().clone())),
    }
}

/// Arms or disarms a channel for recording.
///
/// ⚠ **One armed channel at Phase 2**, and that is a scope statement rather
/// than a design. `Arm` is per-track state and the engine takes one tap; many
/// armed tracks needs the taps carried in the render plan so the callback can
/// walk a variable number without allocating. That is TASK-059's territory
/// (take lanes) and it is recorded on TASK-033.
#[tauri::command]
fn record_arm(audio: tauri::State<'_, Audio>, channel: u32, armed: bool) {
    audio.arm.set_armed(armed);
    // ⚠ **Arming a second strip disarms the first**, which is what one engine
    // tap means. Recorded here so the rack can draw it rather than every strip
    // believing it is the armed one.
    if let Ok(mut slot) = audio.armed_channel.lock() {
        *slot = if armed { Some(channel) } else { None };
    }
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        // ⚠ The arm captures whatever input the channel is patched to, so the
        // two stay in step rather than being two separate settings.
        if let Some(strip) = mixer.get_mut(ronin_audio::mixer::ChannelId(channel)) {
            audio.arm.set_input(strip.input.unwrap_or(0) as usize);
        }
    }
}

/// Turns monitoring on or off for a channel.
#[tauri::command]
fn mixer_set_monitor(audio: tauri::State<'_, Audio>, channel: u32, monitor: bool) {
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        if let Some(strip) = mixer.get_mut(ronin_audio::mixer::ChannelId(channel)) {
            strip.monitor = monitor;
        }
    }
    republish(&audio);
}

/// Chooses which device input a channel captures.
#[tauri::command]
fn mixer_set_input(audio: tauri::State<'_, Audio>, channel: u32, input: Option<u16>) {
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        if let Some(strip) = mixer.get_mut(ronin_audio::mixer::ChannelId(channel)) {
            strip.input = input;
        }
    }
    republish(&audio);
}

/// Opens a take and starts draining the ring into it.
///
/// ⛔ **It fails HERE if the folder is unwritable**, before a note is played —
/// which is the difference between "choose another folder" and "that take is
/// gone".
#[tauri::command]
fn record_start(audio: tauri::State<'_, Audio>) -> Result<String, String> {
    if !audio.arm.armed() {
        return Err("nothing is armed".to_owned());
    }
    let Ok(mut slot) = audio.take.lock() else {
        return Err("the recorder is busy".to_owned());
    };
    if slot.is_some() {
        return Err("a take is already being written".to_owned());
    }

    // ⛔ **A take still being closed blocks a new one, and that is deliberate.**
    // `record_stop` hands the session to a writer thread that is still draining
    // the ring and patching the header. Starting here would `clear()` that ring
    // out from under it — losing the tail of the previous performance — and
    // could hand the new take a name the old one is still writing.
    //
    // ⚠ The window is milliseconds on a healthy disk. Refusing with a reason a
    // producer can act on is better than a take that is quietly short.
    if audio.finishing.load(Ordering::Acquire) {
        return Err("the previous take is still being written".to_owned());
    }

    let dir = ronin_app::takes_dir().ok_or_else(|| "no writable takes folder".to_owned())?;

    // ⛔ **The ring is emptied first.** Whatever was still in it when the last
    // take stopped would otherwise be the first thing written to this one — a
    // fragment of the previous performance at the top of every take.
    audio.take_ring.clear();

    // ⛔ **A clock for the human, a COUNTER for uniqueness.** The comment here
    // used to claim a monotonic counter and the code used a millisecond clock,
    // which is not the same thing: a wall clock can go backwards over an NTP
    // step or a DST change, and two takes inside one millisecond collide.
    //
    // ⚠ That mattered more than it looks. `TakeWriter::create` used
    // `File::create`, which TRUNCATES — so a collision destroyed the take being
    // written rather than failing. Both halves are fixed: the name carries a
    // per-session sequence, and the writer now uses `create_new` so a collision
    // is an error rather than a silent loss. ⚠ Found by the Phase Gate 2
    // security review, which noticed the comment did not describe the code.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);

    let mut opened = None;
    for _ in 0..64 {
        let seq = audio.take_seq.fetch_add(1, Ordering::Relaxed);
        let candidate = dir.join(format!("take-{stamp}-{seq:04}.wav"));
        match TakeSession::start(&candidate, 1, 48_000, Arc::clone(&audio.take_ring)) {
            Ok(session) => {
                opened = Some((candidate, session));
                break;
            }
            // ⚠ The name was taken — by an earlier session, or by a take still
            // closing. Step the sequence and try the next one.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }

    let Some((path, session)) = opened else {
        return Err("could not find an unused take name".to_owned());
    };
    *slot = Some(session);
    Ok(path.to_string_lossy().into_owned())
}

/// Stops the take. ⛔ **Returns immediately; the file is closed off-thread.**
///
/// ⛔ **A Tauri sync command runs inline on the IPC thread, which is the UI
/// thread.** `TakeSession::finish` sets the stop flag and then **joins** the
/// writer, which may be inside a blocking `write` on a network share or a
/// nearly-full disk. Joining here froze the whole window for as long as that
/// took — and Ronin draws its own titlebar, so there is no OS chrome to fall
/// back on: no repaint, no drag, and the ✕ does nothing.
///
/// ⚠ `TakeSession::drop` documents this exact hazard and refuses to join for
/// it. This command used to do it anyway.
#[tauri::command]
fn record_stop(audio: tauri::State<'_, Audio>) -> Result<(), String> {
    let session = {
        let Ok(mut slot) = audio.take.lock() else {
            return Err("the recorder is busy".to_owned());
        };
        slot.take()
    };
    let Some(session) = session else {
        return Ok(());
    };

    // ⚠ Latched before the thread starts, so `record_status` reports "still
    // finishing" rather than a take that has not been written yet.
    audio.finishing.store(true, Ordering::Release);
    let armed = audio.arm.armed();
    let last = Arc::clone(&audio.last_take);
    let finishing = Arc::clone(&audio.finishing);
    let ring_for_report = Arc::clone(&audio.take_ring);

    std::thread::Builder::new()
        .name("ronin-take-finish".to_owned())
        .spawn(move || {
            let outcome = session.finish();
            // ⚠ **Sampled after the drain, not before.** Anything the audio
            // thread had nowhere to put while the writer was catching up belongs
            // in this take's report — and reading it first missed exactly the
            // drops a slow disk causes, which is when it matters most.
            let dropped = ring_for_report.dropped();
            if let Ok(mut guard) = last.lock() {
                *guard = match outcome {
                    Ok(take) => ronin_app::RecordStatus {
                        armed,
                        writing: false,
                        last_take: Some(take.path.to_string_lossy().into_owned()),
                        last_frames: take.frames,
                        truncated_by: take.truncated_by,
                        dropped,
                    },
                    // ⛔ A failure to patch the header is reported, not
                    // swallowed — and the samples are still on disk, so
                    // `wav::repair` can recover them.
                    Err(error) => ronin_app::RecordStatus {
                        armed,
                        writing: false,
                        last_take: None,
                        last_frames: 0,
                        truncated_by: Some(error.to_string()),
                        dropped,
                    },
                };
            }
            finishing.store(false, Ordering::Release);
        })
        .map_err(|error| {
            audio.finishing.store(false, Ordering::Release);
            error.to_string()
        })?;

    Ok(())
}

/// What the recorder is doing.
#[tauri::command]
fn record_status(audio: tauri::State<'_, Audio>) -> ronin_app::RecordStatus {
    let writing = audio
        .take
        .lock()
        .map(|slot| slot.is_some())
        .unwrap_or(false);
    let mut status = audio
        .last_take
        .lock()
        .map(|last| last.clone())
        .unwrap_or_default();
    status.armed = audio.arm.armed();
    status.writing = writing;
    if writing {
        // ⚠ Live, so a gap is visible while it is happening rather than only in
        // the report afterwards.
        status.dropped = audio.take_ring.dropped();
    }
    status
}

/// Rebuilds the render graph and hands it to the audio thread.
///
/// ⛔ **Every mixer change goes through here**, so there is exactly one place
/// that turns the model into a plan. A fader that wrote a gain into the running
/// plan directly would be mutating something the audio thread is reading.
///
/// ⚠ It collects first. The audio thread refuses to swap while the retirement
/// slot is full, so a scheduler that never collected would make every change
/// land one block late — see `schedule::Scheduler::collect`.
fn republish(audio: &Audio) {
    let Ok(mixer) = audio.mixer.lock() else {
        return;
    };
    let Ok(slot) = audio.scheduler.lock() else {
        return;
    };
    // ⚠ `None` while the device is closed. A fader moved with no device open
    // is not an error — the mixer keeps the change and the next reopen builds a
    // plan from it, which is what makes *Resume* pick up where you left off.
    let Some(scheduler) = slot.as_ref() else {
        return;
    };
    scheduler.collect();
    if let Ok(plan) = mixer.to_graph(ronin_audio::graph::MAX_BLOCK_FRAMES) {
        scheduler.publish(Box::new(plan));
    }
}

/// The rack, as it is right now.
#[tauri::command]
fn mixer_state(audio: tauri::State<'_, Audio>) -> ronin_app::MixerState {
    let armed = audio.armed_channel.lock().map(|slot| *slot).unwrap_or(None);
    let Ok(mixer) = audio.mixer.lock() else {
        return ronin_app::MixerState::default();
    };
    let strips = mixer
        .channels()
        .iter()
        .map(|channel| ronin_app::ChannelStrip {
            id: channel.id.0,
            name: channel.name.clone(),
            kind: match channel.kind {
                ronin_audio::mixer::ChannelKind::Track => "track",
                ronin_audio::mixer::ChannelKind::Group => "group",
                ronin_audio::mixer::ChannelKind::Master => "master",
            }
            .to_owned(),
            gain_db: channel.gain_db,
            pan: channel.pan,
            mute: channel.mute,
            solo: channel.solo,
            // ⛔ Worked out by the engine, never by the UI. The solo rule is
            // subtle enough that a second implementation would get it wrong.
            audible: mixer.audible(channel.id),
            // ⛔ **The channel's own index, which is what the plan meters.**
            // This was `if channel.id == master { Some(0) } else { None }`, so
            // every track strip was handed `null` and rendered a meter that
            // could not move — throwing away the engine-side fix that gave each
            // channel a tap. Found at Phase Gate 2, after the engine half was
            // already corrected.
            //
            // ⚠ **`None` past the end of the bank, not a slot that cannot move.**
            // The bank is `MAX_METER_CHANNELS` and the mixer is deliberately
            // unbounded (FR-013), so a session with more channels than that has
            // strips with nowhere to write. A strip that renders no meter is
            // honest; one that renders a meter frozen at −∞ is the defect this
            // field was fixed to remove, reappearing at a higher number.
            meter: mixer
                .index_of(channel.id)
                .filter(|index| *index < ronin_audio::meter::MAX_METER_CHANNELS)
                .and_then(|index| u32::try_from(index).ok()),
            input: channel.input,
            monitor: channel.monitor,
            // ⚠ Compared against the session's one armed channel — see
            // `Audio::armed_channel`.
            armed: armed == Some(channel.id.0),
        })
        .collect();
    ronin_app::MixerState { strips }
}

/// Adds a track and returns its id.
#[tauri::command]
fn mixer_add_track(audio: tauri::State<'_, Audio>, name: String) -> u32 {
    let id = {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return 0;
        };
        mixer.add(ronin_audio::mixer::ChannelKind::Track, name).0
    };
    republish(&audio);
    id
}

/// Moves a fader.
#[tauri::command]
fn mixer_set_gain(audio: tauri::State<'_, Audio>, channel: u32, gain_db: f32) {
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        if let Some(strip) = mixer.get_mut(ronin_audio::mixer::ChannelId(channel)) {
            strip.gain_db = gain_db;
        }
    }
    republish(&audio);
}

/// Moves a pan control.
#[tauri::command]
fn mixer_set_pan(audio: tauri::State<'_, Audio>, channel: u32, pan: f32) {
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        if let Some(strip) = mixer.get_mut(ronin_audio::mixer::ChannelId(channel)) {
            strip.pan = pan;
        }
    }
    republish(&audio);
}

/// Presses mute.
#[tauri::command]
fn mixer_set_mute(audio: tauri::State<'_, Audio>, channel: u32, mute: bool) {
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        if let Some(strip) = mixer.get_mut(ronin_audio::mixer::ChannelId(channel)) {
            strip.mute = mute;
        }
    }
    republish(&audio);
}

/// Presses solo. `additive` is the `Ctrl`/`Cmd` modifier.
#[tauri::command]
fn mixer_press_solo(audio: tauri::State<'_, Audio>, channel: u32, additive: bool) {
    {
        let Ok(mut mixer) = audio.mixer.lock() else {
            return;
        };
        let mode = if additive {
            ronin_audio::mixer::SoloMode::Add
        } else {
            ronin_audio::mixer::SoloMode::Exclusive
        };
        mixer.press_solo(ronin_audio::mixer::ChannelId(channel), mode);
    }
    republish(&audio);
}

/// Clears a latched clip indicator. ⚠ The only thing that does.
#[tauri::command]
fn meter_clear_clip(audio: tauri::State<'_, Audio>, channel: u32) {
    audio.meters.clear_clip(channel as usize);
}

/// Starts playback.
#[tauri::command]
fn transport_play(audio: tauri::State<'_, Audio>) {
    audio.controls.play();
}

/// Stops the transport, leaving the playhead where it is.
#[tauri::command]
fn transport_stop(audio: tauri::State<'_, Audio>) {
    audio.controls.stop();
}

/// Starts recording, through any count-in.
#[tauri::command]
fn transport_record(audio: tauri::State<'_, Audio>) {
    audio.controls.record();
}

/// Moves the playhead, in subticks.
#[tauri::command]
fn transport_locate(audio: tauri::State<'_, Audio>, subticks: u64) {
    audio.controls.locate(subticks);
}

/// What the engine is actually doing.
///
/// ⛔ Everything here is what happened, not what was asked for — § 5.
#[tauri::command]
fn audio_status(audio: tauri::State<'_, Audio>) -> ronin_app::AudioStatus {
    let health = audio
        .health
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    ronin_app::AudioStatus {
        running: health.running,
        failure: health.failure,
        device: health.device,
        sample_rate: health.sample_rate,
        position: audio.controls.position(),
        xruns: audio.controls.xruns(),
        stopped: audio.controls.stopped(),
        input_channels: health.input_channels,
        // ⚠ Named rather than numbered. A UI switching on `2` is a UI whose
        // meaning lives in two files.
        transport: match audio.controls.state() {
            ronin_audio::transport::State::Stopped => "stopped",
            ronin_audio::transport::State::Playing => "playing",
            ronin_audio::transport::State::Recording => "recording",
            ronin_audio::transport::State::CountingIn => "countingIn",
        }
        .to_owned(),
    }
}

/// Clears the xrun counter. ⚠ The only thing that does.
#[tauri::command]
fn audio_clear_xruns(audio: tauri::State<'_, Audio>) {
    audio.controls.clear_xruns();
}

/// ⛔ **TASK-035’s *Resume*.** Closes whatever is open and opens the default
/// device again.
///
/// ⚠ It does not report success: opening a device takes as long as the driver
/// takes, and a command that blocked on it would block the UI thread. The
/// outcome arrives through `audio_status`, which is where every other fact about
/// the engine already comes from.
#[tauri::command]
fn audio_reopen(audio: tauri::State<'_, Audio>) {
    audio
        .reopen
        .store(true, std::sync::atomic::Ordering::Release);
    // ⚠ Unparked so *Resume* is immediate rather than waiting out the poll.
    if let Ok(thread) = audio.device_thread.lock() {
        if let Some(thread) = thread.as_ref() {
            thread.unpark();
        }
    }
}

/// The label of the one window Ronin opens. ⚠ It matches `tauri.conf.json`'s
/// default; a second window arrives with FR-008 in a later phase.
const MAIN_WINDOW: &str = "main";

/// The transparent window the splash plays in.
const SPLASH_WINDOW: &str = "splash";

/// The preference the splash sets when it has played all the way through.
const SPLASH_SEEN: &str = "splashSeen";

/// The preference that turns it off — ⛔ honoured only once `SPLASH_SEEN` is set.
const SKIP_SPLASH: &str = "skipSplash";

/// The jump, plus its fade. ⛔ Must match `LEAP_MS + LEAVE_MS` in
/// `src/splash/entry.tsx`; `splash.window.test.ts` fails the build if they part.
const SPLASH_MS: u64 = 2520 + 420;

/// How long past the end of the animation the watchdog waits before forcing the
/// hand-off itself.
///
/// ⛔ **The application must appear even if the splash page never runs.** The
/// main window starts hidden and only `hand_over` shows it, so a JavaScript
/// error, a missing asset or a webview that failed to create the page would
/// otherwise leave a process with no window — running, in the task list, and
/// impossible to reach.
const SPLASH_GRACE_MS: u64 = 4000;

/// Returns what build the front end is running inside.
#[tauri::command]
fn build_info() -> BuildInfo {
    BuildInfo::current()
}

/// Minimises the window.
#[tauri::command]
fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|error| error.to_string())
}

/// Maximises the window, or restores it if it is already maximised.
///
/// ⚠ One command rather than two. The button is a toggle and the glyph it draws
/// (□ or ❐) follows the same state, so splitting this in two would give the
/// front end two ways to disagree with itself about which one to show.
#[tauri::command]
fn window_toggle_maximize(window: WebviewWindow) -> Result<bool, String> {
    let maximized = window.is_maximized().map_err(|error| error.to_string())?;
    if maximized {
        window.unmaximize().map_err(|error| error.to_string())?;
    } else {
        window.maximize().map_err(|error| error.to_string())?;
    }
    // ⛔ **Asked again, not assumed.** `WindowControls` relies on this being
    // the state the window *reached*: a tiling window manager or a fixed-size
    // window can refuse, and answering `!maximized` leaves the glyph and the
    // label showing the opposite of what is on screen until something else
    // happens to poll.
    window.is_maximized().map_err(|error| error.to_string())
}

/// Is the window maximised right now?
#[tauri::command]
fn window_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    window.is_maximized().map_err(|error| error.to_string())
}

/// Closes the window, which ends the application.
#[tauri::command]
fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|error| error.to_string())
}

/// Hands the window to the operating system's own move loop.
///
/// ⛔ This is what makes **aero-snap and macOS full-screen keep working** on a
/// borderless window. Moving the window ourselves from `mousemove` deltas is
/// the obvious implementation and it silently deletes snapping, the half-screen
/// drag, and the shake-to-minimise gesture — none of which are ours to
/// reimplement.
#[tauri::command]
fn window_start_drag(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|error| error.to_string())
}

/// Reads this machine's stored front-end preferences, or `None` on a first run.
///
/// ⚠ The *shape* of the document is the front end's, not this crate's. Ronin
/// stores it and guarantees the write is atomic; `src/state/preferences.ts`
/// owns what is in it and validates every field on the way back in, because a
/// file on disk that a user can edit is untrusted input like any other.
#[tauri::command]
fn preferences_read() -> Option<String> {
    store::read_document(store::PREFERENCES_FILE)
}

/// Writes this machine's front-end preferences.
///
/// ⛔ **Rust's `window` key is put back before the write.** The front end sends
/// the whole document, carrying the geometry it read at startup — and on close
/// its `pagehide` flush and this process's `CloseRequested` save fire at the
/// same instant. Without the merge, whichever landed second won the file.
#[tauri::command]
fn preferences_write(document: String) -> Result<(), String> {
    let on_disk = store::read_document(store::PREFERENCES_FILE);
    let merged = ronin_app::window::merge_preferences(&document, on_disk.as_deref())
        .ok_or_else(|| "the preferences document was not a JSON object".to_owned())?;
    store::write_document(store::PREFERENCES_FILE, &merged).map_err(|error| error.to_string())
}

/// Every crash report on this machine, newest first.
#[tauri::command]
fn crash_list() -> Vec<CrashReport> {
    crash::list()
}

/// Writes a report for a React render throw, and hands back **the report**.
///
/// ⚠ The application is still running when this is called. The audio thread
/// runs none of the code that failed, so playback keeps going and the project
/// keeps its state — the user experiences this as "the panel went blank".
///
/// ⛔ **It returns the composed, redacted text rather than the file name, and
/// that is a privacy fix rather than a convenience.** The front end has the raw
/// error; redaction lives here. When the dialog built its own copy from the raw
/// props, the version on disk was redacted and the version the user copied,
/// downloaded and pasted into a public GitHub issue was not — under a banner
/// promising it contained no file paths. One report, composed once, is the only
/// arrangement in which that promise is checkable.
#[tauri::command]
fn crash_write_page(message: String, detail: String) -> Result<String, String> {
    crash::write(CrashKind::Page, &message, &detail).map_err(|error| error.to_string())?;
    Ok(crash::compose(CrashKind::Page, &message, &detail))
}

/// The splash has finished: record it, close that window, show the application.
///
/// ⛔ **This is the only way the main window becomes visible on a run that
/// plays the splash**, which is why `main.rs` also arms a watchdog — see
/// `hand_over`. A page that threw before reaching this call would otherwise
/// leave a running application with no window at all.
#[tauri::command]
fn splash_finished(app: tauri::AppHandle) {
    hand_over(&app);
}

/// Closes the splash window if it is still open and shows the application.
///
/// ⚠ Idempotent on purpose: the page calls it when the animation ends and a
/// timer calls it if the page never does. Whichever arrives first wins and the
/// second is a no-op.
fn hand_over(app: &tauri::AppHandle) {
    if let Some(splash) = app.get_webview_window(SPLASH_WINDOW) {
        let _ = splash.close();
    }

    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    // ⚠ Already visible means this has run: do not re-show, re-focus or write
    // the flag twice.
    if window.is_visible().unwrap_or(false) {
        return;
    }

    // ⛔ Recorded here rather than in the splash page. The splash is a second
    // document in a second window; letting it write `preferences.json` would
    // make it a third writer of a file two processes already share, and it would
    // carry none of the front end's keys — so its write would drop them.
    let existing = store::read_document(store::PREFERENCES_FILE);
    if let Some(text) = ronin_app::prefs::merge_flag(existing.as_deref(), SPLASH_SEEN, true) {
        let _ = store::write_document(store::PREFERENCES_FILE, &text);
    }

    let _ = window.show();
    let _ = window.set_focus();
}

/// Opens the crash folder in the platform's file manager.
///
/// ⛔ **Ronin makes no network request here and never does.** This spawns the
/// operating system's own file manager, which is the same mechanism every
/// application uses and is what keeps the "nothing phones home" claim true.
#[tauri::command]
fn crash_open_folder() -> Result<(), String> {
    let dir = store::crash_dir().ok_or("this machine has no data directory")?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    open_path(&dir.to_string_lossy())
}

/// Opens the folder takes are written into.
///
/// ⛔ **Because "where did my recording go" is what makes Phase 2 untestable.**
/// There is no arrangement view to draw a clip in yet — that is TASK-045 to
/// TASK-047 — so a take IS a file on disk, and a file a producer cannot find is
/// indistinguishable from a recording that never happened.
///
/// ⚠ Same shape as `crash_open_folder`: the path is built HERE from the app's
/// own data directory and never accepted from the front end, so there is no
/// caller-supplied string reaching the platform opener.
#[tauri::command]
fn takes_open_folder() -> Result<(), String> {
    let dir = ronin_app::takes_dir().ok_or("this machine has no writable takes folder")?;
    open_path(&dir.to_string_lossy())
}

/// Hands a URL to the user's browser.
///
/// ⛔ **Ronin never makes the request.** F-28's "open a pre-filled GitHub
/// issue" hands the text to the browser through a URL; the browser is what
/// talks to GitHub. That is exactly what keeps the
/// no-HTTP-client-outside-`ronin-link` gate honest and the charter's third rule
/// true.
#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    // ⛔ Only ever `https:`. A `file:` or a shell-interpretable string
    // reaching the platform opener is arbitrary local execution, and the URL
    // comes from the front end.
    if !url.starts_with("https://") {
        return Err("only https URLs may be opened".to_owned());
    }
    open_path(&url)
}

/// Spawns the platform's opener. ⚠ No shell: the argument is passed as an
/// argument, never concatenated into a command line.
fn open_path(target: &str) -> Result<(), String> {
    // ⚠ `explorer` returns a non-zero exit code even on success, which is why
    // the status is never checked — only that the spawn itself worked.
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Every display's usable rectangle, as `ronin-app` wants them.
///
/// ⚠ An error from the windowing system comes back as an empty list, and
/// `WindowGeometry::is_usable_on` treats that as "do not restore". Opening
/// centred because we could not ask is the safe failure; opening onto a
/// remembered coordinate we could not check is the unsafe one.
fn displays(window: &WebviewWindow) -> Vec<DisplayBounds> {
    window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let position = monitor.position();
            let size = monitor.size();
            DisplayBounds {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect()
}

/// What the window is doing right now, ready to be stored.
fn current_geometry(window: &WebviewWindow) -> Option<WindowGeometry> {
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    Some(WindowGeometry {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        maximized: window.is_maximized().unwrap_or(false),
    })
}

/// Puts the window back where it was, if where it was still exists.
///
/// ⛔ The check is the point — see `ronin_app::window`. A geometry saved on a
/// monitor that has since been unplugged restores the application into nothing:
/// running, responding, and with no titlebar on screen to drag it back by,
/// because Ronin draws its own.
fn restore_geometry(window: &WebviewWindow, stored: Option<WindowGeometry>) {
    let displays = displays(window);
    let geometry = WindowGeometry::restore_or_default(stored, &displays);

    // ⚠ Position before size. Setting the size first on a multi-DPI desktop
    // resizes against the *old* monitor's scale factor and then moves, which
    // lands a 1440-wide window at 1080 or 1920 wide depending on which way it
    // travelled.
    let _ = window.set_position(PhysicalPosition::new(geometry.x, geometry.y));
    let _ = window.set_size(PhysicalSize::new(geometry.width, geometry.height));
    if geometry.maximized {
        let _ = window.maximize();
    }
}

/// The stored geometry from this machine's preferences, if there is one.
///
/// ⚠ Reaches into the preferences document rather than owning a file of its
/// own: the window's position is a per-machine preference like the theme and
/// the layout, and a second file is a second thing to keep in step.
fn stored_geometry() -> Option<WindowGeometry> {
    ronin_app::window::geometry_in(&store::read_document(store::PREFERENCES_FILE)?)
}

/// Saves the window's geometry into the preferences document.
///
/// ⚠ The merge rule itself lives in `ronin_app::window`, where it has tests.
/// It is the invariant of a file two processes share — not of this seam — and
/// here it could not be unit-tested without a window.
fn save_geometry(window: &WebviewWindow) {
    let Some(geometry) = current_geometry(window) else {
        return;
    };
    let existing = store::read_document(store::PREFERENCES_FILE);
    // ⚠ What to store is `window`'s rule, not this seam's — quitting maximised
    // must not throw away the rectangle to un-maximise into.
    let stored = existing.as_deref().and_then(ronin_app::window::geometry_in);
    let geometry = ronin_app::window::to_store(geometry, stored);
    let Some(text) = ronin_app::window::merge_geometry(existing.as_deref(), geometry) else {
        return;
    };
    // ⚠ A failed write is not worth taking the application down for on the way
    // out — the cost is a window that opens in the wrong place next time. It is
    // deliberately not silent in the other direction: the front end's own writes
    // go through `preferences_write`, which reports.
    let _ = store::write_document(store::PREFERENCES_FILE, &text);
}

/// Should the splash play on this launch?
///
/// ⛔ **Both halves, and the second one is the point.** The setting alone is not
/// enough: the splash is mandatory until it has run through at least once on
/// this machine, so a `preferences.json` copied from another machine — or
/// hand-edited — cannot skip a title card this one has never shown. Owner
/// decision, 2026-08-25.
fn should_play_splash() -> bool {
    let Some(document) = store::read_document(store::PREFERENCES_FILE) else {
        // No file at all is a first run, which is exactly when it must play.
        return true;
    };
    !(ronin_app::prefs::flag_in(&document, SKIP_SPLASH)
        && ronin_app::prefs::flag_in(&document, SPLASH_SEEN))
}

/// Creates the transparent splash window, sized from the monitor it opens on.
///
/// ⛔ **Sized in Rust, not in the config.** `tauri.conf.json` speaks in logical
/// pixels and knows nothing about the display; the whole complaint that produced
/// this window was that the figure was too small, and on a 2560×1600 screen at
/// 150 % scaling the application's own 1440×900 window is 960×600 logical — so
/// an overlay inside it could never be big. This takes most of the monitor's
/// height instead.
///
/// ⛔ **It covers the whole monitor**, and that is not laziness. The jump ends
/// with the figure far larger than the screen — owner's rule: it comes right at
/// you — so it *has* to be cropped at the end. A window smaller than the display
/// would crop it against the window's own edge, which is a hard straight line
/// down the middle of the user's desktop with nothing to explain it. Cropping at
/// the screen edge is the only crop that reads as intended.
fn open_splash(app: &tauri::AppHandle) -> tauri::Result<()> {
    let window = tauri::WebviewWindowBuilder::new(
        app,
        SPLASH_WINDOW,
        tauri::WebviewUrl::App("splash.html".into()),
    )
    // ⛔ The three that make it a title card rather than a window: no frame,
    // no background, and no entry in the task bar.
    .decorations(false)
    .transparent(true)
    .skip_taskbar(true)
    .always_on_top(true)
    .resizable(false)
    .shadow(false)
    // ⚠ Not focused: it takes no input and there is nothing in it to reach.
    // Stealing focus would also take it away from whatever the user was doing.
    .focused(false)
    .visible(true)
    .build()?;

    // ⚠ Physical pixels, like every other size in this file. `centered_on`'s
    // display bounds are physical, and mixing the two is what made the
    // application's own window open screen-sized at 150 % scaling.
    if let Some(monitor) = window.primary_monitor().ok().flatten() {
        let size = monitor.size();
        let position = monitor.position();
        let _ = window.set_size(PhysicalSize::new(size.width, size.height));
        let _ = window.set_position(PhysicalPosition::new(position.x, position.y));
    }
    Ok(())
}

/// Which origin may read the meter snapshot.
///
/// ⛔ **An allowlist, echoed back — not `*`.** `Access-Control-Allow-Origin`
/// carries exactly one origin, and the app's is not the same string on every
/// platform: `http://tauri.localhost` on Windows, `tauri://localhost`
/// elsewhere. So the request's own `Origin` is matched against the list and
/// echoed back when it belongs.
///
/// ⚠ **The dev server is on the list in debug builds only.** `tauri dev` serves
/// the page from `http://127.0.0.1:1420`, so a release-only origin would leave
/// every meter dead in development — the exact bug this header was added to
/// fix, moved rather than removed. `debug_assertions` keeps it out of a shipped
/// binary.
///
/// ⚠ An unrecognised or absent `Origin` is given the production origin, which
/// the browser then refuses to match. That is the safe direction to fail.
fn allowed_origin(headers: &tauri::http::HeaderMap) -> &'static str {
    #[cfg(windows)]
    const APP: &str = "http://tauri.localhost";
    #[cfg(not(windows))]
    const APP: &str = "tauri://localhost";

    const ALLOWED: &[&str] = &[
        APP,
        #[cfg(debug_assertions)]
        "http://127.0.0.1:1420",
        #[cfg(debug_assertions)]
        "http://localhost:1420",
    ];

    headers
        .get("Origin")
        .and_then(|value| value.to_str().ok())
        .and_then(|origin| ALLOWED.iter().find(|allowed| **allowed == origin).copied())
        .unwrap_or(APP)
}

fn main() {
    install_panic_hook();

    // ⚠ `expect` rather than a graceful path: if the webview cannot be created
    // there is no window to show an error in, and a process with no UI and no
    // exit is worse than a crash somebody can report.
    let audio = start_audio();
    let meters_for_protocol = Arc::clone(&audio.meters);

    // ⚠ The `#[allow]` belongs to the builder chain below, whose final
    // `.expect()` is deliberate — see the comment above it. Anything inserted
    // between an attribute and its statement silently moves the exemption onto
    // the wrong thing, which is exactly what happened here once.
    #[allow(clippy::expect_used)]
    tauri::Builder::default()
        .manage(audio)
        // ⛔ **The meters do NOT go through `invoke`.** The roadmap is explicit
        // — *"a meter through a JSON channel is a meter that lies under load"* —
        // because `invoke` is a queue: under load the replies arrive late and in
        // a batch, so the meter draws the past while claiming to draw now. This
        // hands back the raw bytes of the atomics the audio thread wrote, with
        // no serialiser anywhere in the path.
        //
        // ⚠ The layout is mirrored by hand in `src/lib/meterBridge.ts`, and both
        // sides assert the same literal buffer. See `meter.rs`.
        .register_uri_scheme_protocol("meter", move |_app, request| {
            let mut body = vec![0_u8; meters_for_protocol.snapshot_len()];
            let written = meters_for_protocol.snapshot_into(&mut body).unwrap_or(0);
            body.truncate(written);
            tauri::http::Response::builder()
                // ⛔ **`Access-Control-Allow-Origin`, or the meters never
                // arrive.** The snapshot is served from a *different origin*
                // than the page — `meter://localhost` against `tauri://localhost`,
                // and `http://meter.localhost` against `http://tauri.localhost`
                // on Windows. Tauri does not add CORS headers to a
                // user-registered scheme; its own built-in `asset:` and `tauri:`
                // protocols set this by hand for exactly this reason.
                //
                // ⚠ **The app's own origin, not `*`.** The wildcard worked and
                // was not exploitable — the scheme is a webview interception,
                // not a socket, so there is nothing off-machine to reach it —
                // but a header copied to a future protocol that *does* serve
                // something worth reading would be. See `allowed_origin`.
                //
                // ⚠ The CSP already allows the scheme — **CSP is not CORS.**
                // Without this the browser issues the GET (so the bank is still
                // drained sixty times a second), then discards the response,
                // `fetch` rejects, and every meter in the mixer sits at −∞ for
                // the whole session. Found at Phase Gate 2; no test could see it,
                // because the layout gate decodes a literal buffer and Playwright
                // short-circuits on `hasBackend()`.
                .header(
                    "Access-Control-Allow-Origin",
                    allowed_origin(request.headers()),
                )
                .header("Content-Type", "application/octet-stream")
                // ⚠ A meter must never be cached. A cached meter is a meter
                // showing the past, which is the failure this path exists to
                // avoid.
                .header("Cache-Control", "no-store")
                .body(body)
                .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
        })
        .invoke_handler(tauri::generate_handler![
            build_info,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            window_start_drag,
            preferences_read,
            preferences_write,
            crash_list,
            crash_write_page,
            crash_open_folder,
            splash_finished,
            open_external,
            transport_play,
            transport_stop,
            transport_record,
            transport_locate,
            audio_status,
            audio_clear_xruns,
            audio_reopen,
            mixer_state,
            mixer_add_track,
            mixer_set_gain,
            mixer_set_pan,
            mixer_set_mute,
            mixer_press_solo,
            mixer_set_monitor,
            mixer_set_input,
            record_arm,
            record_start,
            record_stop,
            record_status,
            takes_open_folder,
            meter_clear_clip,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                // ⛔ The minimum is set here rather than in `tauri.conf.json`
                // so it comes from `ronin_app::window`, which is also what the
                // restore guard measures against. Two copies of 1280 × 720 is
                // two numbers that can disagree about what the layout supports.
                // ⛔ **Physical, like every other use of these constants.**
                // `WindowGeometry`, `DisplayBounds`, `centered_on` and
                // `is_usable_on` all treat them as physical pixels; declaring
                // the minimum as *logical* made it 1920×1080 physical at 150 %
                // scaling, so the first window opened screen-sized and hanging
                // off the edge instead of centred at 1440×900 — and the collapse
                // breakpoints below 1280 could never fire.
                let _ = window.set_min_size(Some(PhysicalSize::new(
                    ronin_app::window::MIN_WIDTH,
                    ronin_app::window::MIN_HEIGHT,
                )));
                restore_geometry(&window, stored_geometry());
            }

            // ⛔ **The main window starts hidden** (`visible: false` in
            // `tauri.conf.json`) and is shown by `hand_over`. Everything below
            // decides who calls it.
            let handle = app.handle().clone();
            if should_play_splash() && open_splash(&handle).is_ok() {
                // The page calls `splash_finished` when the jump ends — and this
                // calls it anyway if the page never does. See `SPLASH_GRACE_MS`.
                let watchdog = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(
                        SPLASH_MS + SPLASH_GRACE_MS,
                    ));
                    // ⚠ A second handle for the closure: `run_on_main_thread`
                    // borrows the one it is called on, so the closure cannot own
                    // that same value.
                    let inner = watchdog.clone();
                    let _ = watchdog.run_on_main_thread(move || hand_over(&inner));
                });
            } else {
                // ⚠ No splash, or it could not be created. Either way the
                // application must appear, immediately.
                hand_over(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // ⛔ Saved on the way out, not on every move. A DAW window is
            // dragged continuously during a resize and writing the file on each
            // frame is hundreds of writes a second on the same four numbers.
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                if let Some(webview) = window.get_webview_window(MAIN_WINDOW) {
                    save_geometry(&webview);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Freally Ronin could not start its window");
}

/// Writes a report **before** the process goes.
///
/// ⛔ In a DAW a Rust panic closes the application, so the report has to be
/// on disk before the unwind finishes — there is no "next launch" in which to
/// write it. F-28 is explicit about this and it is the whole reason the hook
/// exists rather than a catch somewhere.
///
/// ⚠ The previous hook is kept and called afterwards, so the panic still
/// prints to stderr in a dev build. Replacing it silently would make a panic
/// during development invisible.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        // ⛔ Ignored on purpose. There is nowhere left to report a failure to
        // report, and doing anything louder here risks panicking inside the
        // panic handler — which loses the report entirely.
        let _ = crash::write(
            CrashKind::Panic,
            &message,
            &std::backtrace::Backtrace::force_capture().to_string(),
        );
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_returns_this_build() {
        // The wrapper is a wrapper. If it ever starts computing something, this
        // is where that should become visible.
        assert_eq!(build_info(), BuildInfo::current());
    }

    #[test]
    fn the_window_label_matches_the_configuration() {
        // ⛔ `get_webview_window` returns `None` for a label that does not
        // exist, and every one of setup's effects — the minimum size, the
        // geometry restore — is inside that `if let`. A renamed window in
        // `tauri.conf.json` would silently skip all of it, and the app would
        // still open.
        let config = include_str!("../tauri.conf.json");
        let value: serde_json::Value = serde_json::from_str(config).expect("tauri.conf.json");
        let windows = value["app"]["windows"]
            .as_array()
            .expect("tauri.conf.json declares no windows");
        let labels: Vec<&str> = windows
            .iter()
            .map(|window| window["label"].as_str().unwrap_or(MAIN_WINDOW))
            .collect();
        assert!(
            labels.contains(&MAIN_WINDOW),
            "no window is labelled {MAIN_WINDOW}: {labels:?}"
        );
    }

    #[test]
    fn the_window_is_borderless() {
        // ⛔ TASK-016's whole premise. If `decorations` comes back, the app
        // draws two titlebars — its own and the operating system's — and the
        // drag region sits under a real one.
        let config = include_str!("../tauri.conf.json");
        let value: serde_json::Value = serde_json::from_str(config).expect("tauri.conf.json");
        assert_eq!(value["app"]["windows"][0]["decorations"], false);
        // ⚠ And not transparent: `product-vision.md` § 5 is a near-black studio,
        // not a floating panel, and a transparent window on Windows loses the
        // drop shadow and the snap preview.
        assert_eq!(value["app"]["windows"][0]["transparent"], false);
    }

    #[test]
    fn the_meter_origin_is_never_a_wildcard() {
        // ⛔ It was `*`. That was not exploitable — the scheme is a webview
        // interception rather than a socket, so nothing off-machine can reach it
        // — but a header copied to a future protocol serving something worth
        // reading would be. This asserts the shape, so the wildcard cannot come
        // back by being pasted somewhere new.
        let empty = tauri::http::HeaderMap::new();
        let fallback = allowed_origin(&empty);
        assert_ne!(fallback, "*", "the meter scheme is answering every origin");
        assert!(
            fallback.contains("localhost"),
            "an absent Origin should fall back to the app's own: {fallback}"
        );
    }

    #[test]
    fn an_unknown_origin_is_not_echoed_back() {
        // ⚠ The failure to avoid is echoing whatever asked, which is a wildcard
        // wearing a disguise.
        let mut headers = tauri::http::HeaderMap::new();
        headers.insert(
            "Origin",
            tauri::http::HeaderValue::from_static("https://example.invalid"),
        );
        let answer = allowed_origin(&headers);
        assert_ne!(answer, "https://example.invalid", "it echoed a stranger");
    }

    #[test]
    fn the_apps_own_origin_is_allowed() {
        // ⚠ The other half: an allowlist that allows nothing would make every
        // meter dead, which is the bug the header was added to fix.
        let origin = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let mut headers = tauri::http::HeaderMap::new();
        let value = match tauri::http::HeaderValue::from_str(origin) {
            Ok(value) => value,
            Err(error) => panic!("the app origin is not a header value: {error}"),
        };
        headers.insert("Origin", value);
        assert_eq!(allowed_origin(&headers), origin);
    }
}
