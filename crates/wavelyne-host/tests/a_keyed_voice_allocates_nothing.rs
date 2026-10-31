//! ⛔⛔ **ROUTING A KEY TO A RUNNING PLUGIN ALLOCATES NOTHING ON THE AUDIO
//! THREAD** — B-7 of the M2 closeout review.
//!
//! ▶ A side chain doubles the channels a request carries (TASK-361H). The
//! voice's request and the payload buffers it reuses were sized by the blocks
//! it had already sent — unkeyed ones — so the first keyed blocks grew them
//! INSIDE the callback: `extend_from_slice` on the request's samples and
//! `encode_into` on every pooled payload, a `realloc` each, the moment a
//! producer pointed a ducker at the kick.
//!
//! ⚠ **Counted, not reviewed** — the counting allocator `wavelyne-audio`'s
//! `audio_thread.rs` gates the render graph with, armed around exactly
//! `SandboxVoice::process`. Its own binary, so its `#[global_allocator]` is
//! nobody else's.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

// ⚠ Workspace dependencies this test does not use — see `bundled_plugins.rs`.
#[cfg(feature = "hosting")]
use clack_extensions as _;
#[cfg(feature = "hosting")]
use clack_host as _;
#[cfg(feature = "hosting")]
use libloading as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;
#[cfg(feature = "hosting")]
use vst3 as _;
#[cfg(all(feature = "hosting", target_os = "windows"))]
use windows as _;

use wavelyne_host::device::{
    Activation, BusInfo, BusKind, BusLayout, Device as _, DeviceDescriptor, EventList,
    PluginFormat, ProcessBlock, TransportInfo,
};
use wavelyne_host::proto::{self, AudioMessage, ControlRequest, ControlResponse, FrameKind};
use wavelyne_host::sandbox::{Sandbox, SandboxVoice};
use wavelyne_project::track::{Domain, PluginIdentity};

// ─────────────────────────────────────────────────────────────────────────────
// The counting allocator — `wavelyne-audio/tests/audio_thread.rs`'s, armed
// per thread. See that file for why every piece of it is thread-local.
// ─────────────────────────────────────────────────────────────────────────────

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    static DEALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    let _ = counter.try_with(|cell| cell.set(cell.get() + 1));
}

fn is_armed() -> bool {
    ARMED.try_with(Cell::get).unwrap_or(false)
}

struct CountingAllocator;

// ⛔ `unsafe impl` is required by `GlobalAlloc` itself; every method here just
// forwards to `System` after bumping a counter.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if is_armed() {
            bump(&DEALLOCATIONS);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    // ⛔ Counted rather than left to the default, which a grow-in-place skips.
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Runs `body` armed, and answers what it allocated and freed.
fn armed(body: impl FnOnce()) -> (usize, usize) {
    ALLOCATIONS.with(|cell| cell.set(0));
    DEALLOCATIONS.with(|cell| cell.set(0));
    ARMED.with(|flag| flag.set(true));
    body();
    ARMED.with(|flag| flag.set(false));
    (ALLOCATIONS.with(Cell::get), DEALLOCATIONS.with(Cell::get))
}

// ─────────────────────────────────────────────────────────────────────────────
// The stand-in plugin
// ─────────────────────────────────────────────────────────────────────────────

/// ⚠ **A plugin with a side chain, over a real pipe** — it loads with a stereo
/// main input and a stereo auxiliary one after it (Freally Takelight's
/// layout), answers `Ok` to every other request, and every block with its
/// signal. `keyed` counts the requests that carried a key.
fn a_keyed_child(keyed: Arc<AtomicU32>) -> Sandbox {
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` reaches `#[test]`
    // bodies, and this helper is not one.
    let (from_child, mut child_out) = match std::io::pipe() {
        Ok(pipe) => pipe,
        Err(error) => panic!("no pipe for the stand-in: {error}"),
    };
    let (mut child_in, to_child) = match std::io::pipe() {
        Ok(pipe) => pipe,
        Err(error) => panic!("no pipe for the stand-in: {error}"),
    };
    std::thread::spawn(move || {
        let bus = |kind, name: &str| BusInfo {
            name: name.to_owned(),
            channels: 2,
            kind,
            active: true,
        };
        let mut buffer = Vec::new();
        let mut request = AudioMessage::default();
        let mut answer = AudioMessage::default();
        let mut outgoing = Vec::new();
        while let Ok(kind) = proto::read_frame(&mut child_in, &mut buffer) {
            if kind == FrameKind::ProcessRequest {
                if request.decode_into(&buffer).is_err() {
                    return;
                }
                if request.key_channels > 0 {
                    keyed.fetch_add(1, Ordering::Relaxed);
                }
                let frames = request.frames as usize;
                answer.frames = request.frames;
                answer.channels = 2;
                answer.samples.clear();
                answer
                    .samples
                    .extend_from_slice(&request.samples[..(frames * 2).min(request.samples.len())]);
                answer.encode_into(&mut outgoing);
                if proto::write_frame(&mut child_out, FrameKind::ProcessResponse, &outgoing)
                    .is_err()
                {
                    return;
                }
                continue;
            }
            let Ok(control) = proto::decode_request(kind, &mut buffer) else {
                return;
            };
            if control == ControlRequest::Shutdown {
                return;
            }
            let response = match control {
                ControlRequest::Load { path, uid, .. } => ControlResponse::Loaded {
                    descriptor: Box::new(DeviceDescriptor {
                        identity: PluginIdentity {
                            uid,
                            name: "Keyed".to_owned(),
                            vendor: "Example".to_owned(),
                            version: "1".to_owned(),
                        },
                        format: PluginFormat::Clap,
                        path,
                        domain: Domain::Audio,
                        has_editor: false,
                        what_it_is: String::new(),
                    }),
                    params: Vec::new(),
                    layout: Box::new(BusLayout {
                        inputs: vec![bus(BusKind::Main, "Input"), bus(BusKind::Aux, "Sidechain")],
                        outputs: vec![bus(BusKind::Main, "Output")],
                        note_inputs: 0,
                        note_outputs: 0,
                    }),
                    latency_samples: 0,
                },
                _ => ControlResponse::Ok,
            };
            let Ok((kind, payload)) = proto::encode_response(response) else {
                return;
            };
            if proto::write_frame(&mut child_out, kind, &payload).is_err() {
                return;
            }
        }
    });
    match Sandbox::connect_loaded(
        from_child,
        to_child,
        None,
        Duration::from_secs(5),
        PluginFormat::Clap,
        Path::new("Keyed.clap"),
        "com.example.keyed",
    ) {
        Ok(sandbox) => sandbox,
        Err(error) => panic!("the stand-in did not load: {error}"),
    }
}

/// The frames of one callback here.
const FRAMES: usize = 480;

/// ⚠ **One callback through `voice`**, keyed or not, measured — and then a
/// callback's worth of time, so the child's answer is waiting when the next
/// one asks, as it is at a real period.
fn one_callback(voice: &mut SandboxVoice, keyed: bool) -> (usize, usize) {
    let signal = vec![0.25_f32; FRAMES];
    let key = vec![0.5_f32; FRAMES];
    let mut left = vec![0.0_f32; FRAMES];
    let mut right = vec![0.0_f32; FRAMES];
    let mut events_out = EventList::new();
    let inputs: [&[f32]; 2] = [&signal, &signal];
    let keys: [&[f32]; 2] = [&key, &key];
    let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
    let mut block = ProcessBlock {
        frames: FRAMES,
        inputs: &inputs,
        key: if keyed { &keys } else { &[] },
        outputs: &mut outputs,
        events_in: &[],
        events_out: &mut events_out,
        transport: TransportInfo::default(),
    };
    let counted = armed(|| voice.process(&mut block));
    std::thread::sleep(Duration::from_millis(10));
    counted
}

/// ⚠ **The counter counts** — the gate below is a gate of nothing if the
/// allocator hook is not in this binary.
#[test]
fn an_allocation_in_the_window_is_counted() {
    let (allocated, freed) = armed(|| drop(std::hint::black_box(vec![1_u8; 64])));
    assert!(
        allocated > 0 && freed > 0,
        "the counting allocator is not counting"
    );
}

/// ⛔⛔ **THE GATE: A KEY ROUTED TO A VOICE THAT RAN UNKEYED ALLOCATES NOTHING.**
///
/// ▶ Red before B-7: the first keyed blocks regrew the request and the pooled
/// payloads on the audio thread.
#[test]
fn routing_a_key_to_a_running_voice_allocates_nothing() {
    let keyed = Arc::new(AtomicU32::new(0));
    let mut sandbox = a_keyed_child(Arc::clone(&keyed));
    assert_eq!(
        sandbox.state().key_channels(),
        2,
        "the stand-in has no side chain"
    );
    if let Err(error) = sandbox.activate(Activation {
        sample_rate: 48_000.0,
        max_block_frames: 2_048,
    }) {
        panic!("the stand-in did not activate: {error}");
    }
    let Some(mut voice) = sandbox.take_voice() else {
        panic!("a fresh sandbox has its voice");
    };

    // ⚠ The steady state before the key: the buffers sized by what it sent.
    for _ in 0..16 {
        one_callback(&mut voice, false);
    }
    let late_before = voice.late_blocks();

    // ⛔ Now the key, and every block of it counted.
    let mut allocated = 0;
    let mut freed = 0;
    for _ in 0..8 {
        let (one, other) = one_callback(&mut voice, true);
        allocated += one;
        freed += other;
    }
    assert!(
        keyed.load(Ordering::Relaxed) >= 7,
        "only {} keyed requests reached the child — the window measured blocks that sent \
         nothing",
        keyed.load(Ordering::Relaxed)
    );
    assert_eq!(
        voice.late_blocks(),
        late_before,
        "the child was late, so the window measured silence rather than requests"
    );
    assert_eq!(
        (allocated, freed),
        (0, 0),
        "⛔ routing a key to a voice that ran unkeyed allocated {allocated} times and freed \
         {freed} on the audio thread — the request and the pooled payloads grew to carry the \
         side chain inside the callback"
    );
    drop(voice);
    drop(sandbox);
}
