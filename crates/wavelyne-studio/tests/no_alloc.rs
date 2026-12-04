//! ⛔ Every processor's `set` and `process` (and the ducker's `process_keyed`, the loudness
//! meter's `push`, the oversampler, the pitch detector's `detect`, every card's reading) never
//! allocate and never free: they run on the audio thread. Held to zero by a counting allocator,
//! across blocks of every length — none, one sample, short, as long as `max_block`, one over,
//! three times longer — at 44.1, 48 and 96 kHz.
//!
//! ## How the counting works
//!
//! Wavelyne's way, as `crates/wavelyne-audio/tests/audio_thread.rs` does it (and says why at
//! length): a global allocator wrapping the system one, with a counter **armed** around exactly
//! the calls being measured, because the harness itself allocates constantly. ⛔ The arm flag and
//! both counters are **thread-local** and `const`-initialised: the harness runs other tests on
//! other threads at the same time, and a lazily-initialised thread-local would recurse into the
//! allocator on its first touch.
//!
//! ⚠ **Imported from Freally Handscore's `studio/` in Phase M1 (TASK-317), where it had never
//! run.** Three things changed here, none of them loosening it:
//! - a free is counted apart from an allocation, `alloc_zeroed` is counted, and `unsafe` is
//!   allowed on the one `impl` that needs it rather than on the whole file;
//! - **every** `set` is called, mid-stream, so the glides, the crossfades and a reverb's resize
//!   run inside the window. The doc above always said *every processor's `set`*; the test called
//!   three of the twelve;
//! - the pitch detector runs at all three rates, and a permanent check proves the counter counts.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use wavelyne_studio::checks::{CarCabin, PhoneSpeaker};
use wavelyne_studio::doubler::{Doubler, DoublerSettings};
use wavelyne_studio::ducker::{Ducker, DuckerSettings};
use wavelyne_studio::eq::{EqKind, EqSettings, Equalizer};
use wavelyne_studio::loudness::LoudnessMeter;
use wavelyne_studio::width::{Width, WidthSettings};
use wavelyne_studio::yin::Yin;
use wavelyne_studio::Processor;

// ⚠ With `--features model` this binary links the settings' serde and ts-rs, and
// `unused_crate_dependencies` would fire on both. Linked, deliberately unused here.
#[cfg(feature = "model")]
use serde as _;
#[cfg(feature = "model")]
use ts_rs as _;

thread_local! {
    /// Is this thread inside a measured window?
    static ARMED: Cell<bool> = const { Cell::new(false) };
    /// Allocations (and reallocations) seen while this thread was armed.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Frees seen while this thread was armed.
    static DEALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Adds one to a thread-local counter, from inside the allocator hook.
///
/// ⛔ `try_with`, not `with`: a thread-local is gone while its thread is torn down, and `with`
/// would panic inside the global allocator, which aborts.
fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    let _ = counter.try_with(|cell| cell.set(cell.get() + 1));
}

/// Is this thread armed? ⚠ `false` once the thread-local is gone.
fn is_armed() -> bool {
    ARMED.try_with(Cell::get).unwrap_or(false)
}

struct CountingAllocator;

// ⛔ `unsafe impl` is required by `GlobalAlloc` itself; every method here only bumps a counter
// and forwards to `System`, unchanged.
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

    // ⛔ Not left to the default, which would be seen only when the block cannot grow in place:
    // a `Vec::push` that grows in place is still an allocation on the audio thread.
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

/// What `body` allocated and freed on this thread: `(allocations, frees)`.
///
/// ⚠ Nothing inside the window may allocate but the code under test, so every buffer and every
/// settings value is built before it opens.
fn armed(body: impl FnOnce()) -> (usize, usize) {
    ALLOCATIONS.with(|cell| cell.set(0));
    DEALLOCATIONS.with(|cell| cell.set(0));
    ARMED.with(|flag| flag.set(true));
    body();
    ARMED.with(|flag| flag.set(false));
    (ALLOCATIONS.with(Cell::get), DEALLOCATIONS.with(Cell::get))
}

const MAX_BLOCK: usize = 512;
const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];
/// Block lengths around `MAX_BLOCK`: none, one sample, short, exact, one over, much longer.
const BLOCKS: [usize; 6] = [0, 1, 37, MAX_BLOCK, MAX_BLOCK + 1, 3 * MAX_BLOCK + 5];
/// Passes: four, so each processor's two settings alternate twice and a reset falls between.
const PASSES: usize = 4;

/// A loud, noisy signal (a seeded xorshift), so every stage — every detector over its
/// threshold, every limiter reducing — has work to do.
fn noise(len: usize) -> Vec<f32> {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state >> 40) as f32 / (1u64 << 24) as f32;
            (unit * 2.0 - 1.0) * 0.9
        })
        .collect()
}

/// `processor` run over every block length.
fn feed(processor: &mut dyn Processor, input: &[f32], left: &mut [f32], right: &mut [f32]) {
    for &n in &BLOCKS {
        left[..n].copy_from_slice(&input[..n]);
        right[..n].copy_from_slice(&input[..n]);
        processor.process(&mut left[..n], &mut right[..n]);
    }
}

/// Every processor's settings for each pass: two of each, alternating (so a value glides and a
/// switch flips inside the window).
///
/// ⛔ Wavelyne's TASK-411 (*never two of the same*) took out the studio's de-esser, gate, glue
/// compressor, saturation, limiter, delay and reverb (and the saturation's oversampler): each
/// was measured against the roster's device of its kind and the roster's was kept
/// (`wavelyne-dsp/tests/never_two_of_the_same.rs`). What is left here is what Wavelyne runs.
struct Plan {
    eq: [EqSettings; 2],
    doubler: [DoublerSettings; 2],
    width: [WidthSettings; 2],
    ducker: [DuckerSettings; 2],
}

fn plan() -> Plan {
    // Every band on, cut and boosted, so every section runs; then moved (frequency, gain and Q
    // glide) and two of them changed in kind (taken at once).
    let mut eq_a = EqSettings::default();
    for (i, band) in eq_a.bands.iter_mut().enumerate() {
        band.on = true;
        band.gain_db = if i % 2 == 0 { 6.0 } else { -6.0 };
    }
    let mut eq_b = eq_a;
    for band in &mut eq_b.bands {
        band.hz *= 1.5;
        band.gain_db = -band.gain_db;
        band.q *= 2.0;
    }
    eq_b.bands[0].kind = EqKind::HighPass24;
    eq_b.bands[7].kind = EqKind::LowPass24;
    eq_b.output_db = -6.0;
    Plan {
        eq: [eq_a, eq_b],
        doubler: [
            DoublerSettings {
                voices: 4,
                detune_cents: 15.0,
                ..DoublerSettings::default()
            },
            DoublerSettings {
                voices: 2,
                delay_ms: 30.0,
                spread: 1.0,
                mix: 0.6,
                ..DoublerSettings::default()
            },
        ],
        width: [
            WidthSettings {
                width: 1.5,
                bass_mono: true,
                ..WidthSettings::default()
            },
            WidthSettings {
                width: 0.5,
                bass_mono: true,
                bass_hz: 250.0,
            },
        ],
        ducker: [
            DuckerSettings {
                depth_db: 12.0,
                threshold_db: -30.0,
                ..DuckerSettings::default()
            },
            DuckerSettings {
                depth_db: 24.0,
                attack_ms: 1.0,
                hold_ms: 50.0,
                release_ms: 200.0,
                key_hp_hz: 150.0,
                ..DuckerSettings::default()
            },
        ],
    }
}

#[test]
fn every_processor_sets_and_processes_without_allocating() {
    let longest = BLOCKS.iter().copied().max().unwrap_or(0);
    let input = noise(longest);
    let mut left = vec![0.0f32; longest];
    let mut right = vec![0.0f32; longest];
    let mut key = noise(longest);
    key.iter_mut().for_each(|x| *x *= 0.5);
    let plan = plan();
    for rate in RATES {
        let mut eq = Equalizer::new(rate, MAX_BLOCK);
        let mut doubler = Doubler::new(rate, MAX_BLOCK, 7);
        let mut width = Width::new(rate, MAX_BLOCK);
        let mut phone = PhoneSpeaker::new(rate, MAX_BLOCK);
        let mut car = CarCabin::new(rate, MAX_BLOCK);
        let mut ducker = Ducker::new(rate, MAX_BLOCK);
        let mut meter = LoudnessMeter::new(rate);
        let made = armed(|| {
            for pass in 0..PASSES {
                let ab = pass % 2;
                eq.set(&plan.eq[ab]);
                doubler.set(&plan.doubler[ab]);
                width.set(&plan.width[ab]);
                ducker.set(&plan.ducker[ab]);
                let processors: [&mut dyn Processor; 5] =
                    [&mut eq, &mut doubler, &mut width, &mut phone, &mut car];
                for processor in processors {
                    feed(processor, &input, &mut left, &mut right);
                    black_box(processor.latency());
                    // A reset half-way, so a pass after it starts from silence.
                    if pass == PASSES / 2 {
                        processor.reset();
                    }
                }
                for &n in &BLOCKS {
                    left[..n].copy_from_slice(&input[..n]);
                    right[..n].copy_from_slice(&input[..n]);
                    ducker.process_keyed(&mut left[..n], &mut right[..n], &key[..n], &key[..n]);
                    ducker.process(&mut left[..n], &mut right[..n]);
                    meter.push(&input[..n], &input[..n]);
                }
                // Every card's reading, read after the blocks as the bridge would.
                black_box(doubler.voice_states());
                black_box((ducker.key_db(), ducker.reduction_db()));
                black_box(width.correlation());
                black_box((meter.momentary(), meter.short_term(), meter.integrated()));
                black_box((meter.range(), meter.true_peak_db(), meter.sample_peak_db()));
            }
            ducker.reset();
            meter.reset();
        });
        assert_eq!(
            made,
            (0, 0),
            "(allocations, frees) by a processor at {rate} Hz"
        );
    }
}

/// ⛔ Wavelyne's Phase M6 (TASK-418): the monitor's *hear it as* lens runs on the live
/// stream's audio thread — every profile switched to and from, crossfading, over interleaved
/// blocks of every length and channel count, and through the stereo door, allocating nothing.
#[test]
fn the_monitor_lens_switches_and_processes_without_allocating() {
    use wavelyne_studio::lens::{Lens, Profile};
    let longest = BLOCKS.iter().copied().max().unwrap_or(0);
    let input = noise(longest * 6);
    let mut block = vec![0.0f32; longest * 6];
    let mut left = vec![0.0f32; longest];
    let mut right = vec![0.0f32; longest];
    for rate in RATES {
        let mut lens = Lens::new(rate, MAX_BLOCK);
        let made = armed(|| {
            for pass in 0..PASSES {
                // ⚠ Every profile each pass, in a different order each time, so every switch
                // between two of them crossfades at least once.
                for profile in Profile::ALL
                    .into_iter()
                    .cycle()
                    .skip(pass)
                    .take(Profile::ALL.len())
                {
                    for &channels in &[1_usize, 2, 6] {
                        for &n in &BLOCKS {
                            lens.set_profile(profile);
                            let len = n * channels;
                            block[..len].copy_from_slice(&input[..len]);
                            lens.process_interleaved(&mut block[..len], channels);
                            black_box(&block[..len]);
                        }
                    }
                    feed(&mut lens, &input[..longest], &mut left, &mut right);
                    black_box(lens.makeup(profile));
                }
            }
            lens.reset();
        });
        assert_eq!(
            made,
            (0, 0),
            "(allocations, frees) by the lens at {rate} Hz"
        );
    }
}

#[test]
fn the_pitch_detector_never_allocates() {
    let window = 2048;
    let frame = noise(window);
    for rate in RATES {
        let mut yin = Yin::new(rate, window);
        let made = armed(|| {
            black_box(yin.detect(&frame));
        });
        assert_eq!(made, (0, 0), "(allocations, frees) at {rate} Hz");
    }
}

/// ⛔ **The low-end core (Wavelyne's TASK-441) never allocates** — the bank, the decays, the
/// onset and the pitch, tracked, at every rate, across a kick's whole ring.
#[test]
fn the_low_end_core_never_allocates() {
    use wavelyne_studio::lowend::LowEnd;
    for rate in RATES {
        let mut core = LowEnd::new(f64::from(rate));
        core.set_pitch(true);
        let kick = |n: usize| {
            #[allow(clippy::cast_precision_loss)]
            let t = (n % 24_000) as f64 / f64::from(rate);
            0.8 * (std::f64::consts::TAU * 55.0 * t).sin() * (-t / 0.1).exp()
        };
        // ⚠ Warmed for a moment outside the window.
        for n in 0..1_000 {
            black_box(core.tick(kick(n)));
        }
        let made = armed(|| {
            for n in 1_000..60_000 {
                black_box(core.tick(kick(n)));
            }
            black_box(core.pitch.pitch());
            black_box(core.decay.t20_ms(5));
        });
        assert_eq!(made, (0, 0), "(allocations, frees) at {rate} Hz");
    }
}

/// ⛔ **The pitch engine's live path (Wavelyne's TASK-650) never allocates** — a sung vowel
/// moved in every way it can be, at every rate and over blocks of every length: shifted up and
/// down, its formants moved up and down, linked, left unmoved, each mode switched to and from, and
/// reset — with a steer that snaps the pitch heard to a note, as Wavelyne Voice Changer's does.
#[test]
fn the_live_pitch_path_never_allocates() {
    use wavelyne_studio::pitch::live::{Latency, Live, LiveSettings};
    let longest = BLOCKS.iter().copied().max().unwrap_or(0);
    for rate in RATES {
        #[allow(clippy::cast_precision_loss)]
        let voice: Vec<f32> = (0..longest * 8)
            .map(|n| {
                let t = n as f32 / rate;
                (1..=10_u8)
                    .map(|k| {
                        let k = f32::from(k);
                        (std::f32::consts::TAU * 196.0 * k * t).sin() / k
                    })
                    .sum::<f32>()
                    * 0.2
            })
            .collect();
        let mut left = vec![0.0f32; longest];
        let mut right = vec![0.0f32; longest];
        let mut live = Live::new(rate);
        let settings = [
            LiveSettings {
                formant_semitones: 7.0,
                ..LiveSettings::default()
            },
            LiveSettings {
                formant_semitones: -9.0,
                link: true,
            },
            LiveSettings::default(),
        ];
        let made = armed(|| {
            let mut at = 0;
            for pass in 0..PASSES * 2 {
                live.set(&settings[pass % settings.len()]);
                live.set_latency(if pass % 3 == 2 {
                    Latency::Low
                } else {
                    Latency::Normal
                });
                let semitones = [12.0f32, -12.0, 0.0, 19.0][pass % 4];
                // A snap to the note, or (each fourth pass, at 0) nothing moved past a point of
                // the voice.
                let mut steer = |hz: f32, at: u64| {
                    if semitones == 0.0 && at % 4_000 < 2_000 {
                        return hz;
                    }
                    let note = (12.0 * (hz / 440.0).log2() + semitones).round();
                    440.0 * (note / 12.0).exp2()
                };
                for &n in &BLOCKS {
                    let from = at % (voice.len() - n);
                    left[..n].copy_from_slice(&voice[from..from + n]);
                    right[..n].copy_from_slice(&voice[from..from + n]);
                    live.process(&mut left[..n], &mut right[..n], &mut steer);
                    at += n;
                }
                black_box((live.reading(), live.latency(), live.mode()));
                if pass == PASSES {
                    live.reset();
                }
            }
        });
        assert_eq!(
            made,
            (0, 0),
            "(allocations, frees) by the live pitch path at {rate} Hz"
        );
    }
}

/// ⛔ **The counter counts.** Without this, a `#[global_allocator]` that stops being registered
/// turns both tests above into green tests of nothing.
#[test]
fn an_allocation_is_actually_detected() {
    let (allocations, frees) = armed(|| drop(black_box(vec![0u8; 64])));
    assert!(
        allocations > 0,
        "an allocation inside the window was not seen"
    );
    assert!(frees > 0, "a free inside the window was not seen");
}
