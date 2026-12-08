//! ⛔ **The measurements the gate suite makes**, in one place.
//!
//! ▶ **Why this ships rather than living behind `#[cfg(test)]`.** § 4 of
//! `build-audio-midi-prompts.md` is one suite over all 61 audio devices, and
//! § 5 of `build-stock-plugins-prompts.md` is twelve more over all 75. Those
//! run from `tests/`, which is a separate crate and cannot see a `#[cfg(test)]`
//! module. Twenty-three checks written twice would be twenty-three chances for
//! the two copies to disagree about what "the declared latency" means.
//!
//! ⚠ Nothing here is called from `process`, and nothing here is cheap.

use crate::device::{Block, Context, StockDevice, CHANNELS};
use crate::level;
use crate::registry;
use std::time::Duration;

/// The rate every gate in this crate measures at, unless it says otherwise.
pub const GATE_RATE: f64 = 48_000.0;

/// Run `frames` of `signal` through `device` in blocks of `block`.
///
/// ⚠ **Blocked, not one long buffer.** A device that works on a 4096-sample
/// buffer and glitches on 64 has a state bug at the block boundary, and a
/// single-buffer test cannot see it.
#[must_use]
pub fn render(device: &mut dyn StockDevice, signal: &[f64], block: usize) -> Vec<f64> {
    let (left, _) = render_stereo(device, signal, signal, block);
    left
}

/// ⛔ **Run a stereo pair through `device`**, in blocks of `block`.
///
/// ⚠ **This is the one that tells a stereo device from two mono ones.** A
/// widener, a correlation meter or a mid/side stage answers the same as a
/// pass-through when both channels are given the same signal, so a gate for one
/// of those has to feed them something different.
#[must_use]
pub fn render_stereo(
    device: &mut dyn StockDevice,
    left: &[f64],
    right: &[f64],
    block: usize,
) -> (Vec<f64>, Vec<f64>) {
    render_stereo_in(device, left, right, block, true)
}

/// [`render_stereo`] with the transport rolling or stopped, as `rolling` says.
fn render_stereo_in(
    device: &mut dyn StockDevice,
    left: &[f64],
    right: &[f64],
    block: usize,
    rolling: bool,
) -> (Vec<f64>, Vec<f64>) {
    let frames = left.len().min(right.len());
    let context = Context {
        sample_rate: GATE_RATE,
        rolling,
        ..Context::default()
    };
    let block = block.max(1);
    // ⚠ Planar: the whole left channel then the whole right, which is the shape
    // `Block::split` takes.
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut out_left = Vec::with_capacity(frames);
    let mut out_right = Vec::with_capacity(frames);

    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        scratch[..take].copy_from_slice(&left[at..at + take]);
        scratch[block..block + take].copy_from_slice(&right[at..at + take]);
        {
            // ⚠ Only the frames this pass actually holds are handed over, so a
            // short final block is a short block rather than one padded with
            // whatever the previous one left behind.
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
        out_left.extend_from_slice(&scratch[..take]);
        out_right.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (out_left, out_right)
}

/// ⛔⛔ **THE BLOCK SIZES THE HOST ACTUALLY HANDS OUT**, and one that is not.
///
/// ▶ WASAPI shared mode runs a 10 ms period — **480 frames at 48 kHz and 441
/// at 44.1 kHz** — and every gate in this crate used to run at a power of two.
/// Several defects lived exactly there: state that only lined up when a block
/// filled a ring, a gain taken once per block, a read head moved once per
/// block. One frame at a time is the reference, because a device that is
/// right one frame at a time has no block boundary to be wrong at; 512 is the
/// power of two that used to hide everything.
pub const HOST_BLOCKS: [usize; 4] = [480, 441, 1, 512];

/// ⛔ **A stereo test signal with something in it for every kind of device**:
/// two tones and noise, different on each side, a loud stretch and a quiet one
/// so a dynamics device moves, and a silence so a tail rings out.
///
/// ⚠ Seeded, so two runs hand a device the same samples.
#[must_use]
pub fn host_signal(frames: usize) -> (Vec<f64>, Vec<f64>) {
    let mut noise = crate::rng::stream(17, "testing/host-signal");
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for n in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let at = n as f64 / GATE_RATE;
        #[allow(clippy::cast_precision_loss)]
        let travel = n as f64 / frames.max(1) as f64;
        // Loud for the first third, quiet for the second, silent for the last.
        let level = if travel < 0.34 {
            0.8
        } else if travel < 0.67 {
            0.12
        } else {
            0.0
        };
        let tones_left = 0.3f64.mul_add(
            (core::f64::consts::TAU * 220.0 * at).sin(),
            0.1 * (core::f64::consts::TAU * 3_100.0 * at).sin(),
        );
        let tones_right = 0.25f64.mul_add(
            (core::f64::consts::TAU * 330.0 * at).sin(),
            0.08 * (core::f64::consts::TAU * 5_300.0 * at).sin(),
        );
        left.push(level * 0.1f64.mul_add(noise.bipolar(), tones_left));
        right.push(level * 0.1f64.mul_add(noise.bipolar(), tones_right));
    }
    (left, right)
}

/// ⛔⛔ **How far `type_id`'s output moves with the host's block size.**
///
/// ▶ Builds a fresh device per block size — with `params` applied through
/// [`registry::build_with`], as the engine builds one — renders the same stereo
/// signal one frame at a time and then at every size in [`HOST_BLOCKS`], and
/// answers the block size that differed most and by how much. `None` for a
/// device that is not built.
///
/// ⚠ **A device's output must not depend on how the host splits the stream.**
/// Anything above a part in a billion is state that changes at a block
/// boundary — a click at the period, and a different click on every machine.
#[must_use]
pub fn block_size_deviation(
    type_id: &str,
    params: &[(usize, f64)],
    left: &[f64],
    right: &[f64],
) -> Option<(usize, f64)> {
    let run = |block: usize| -> Option<(Vec<f64>, Vec<f64>)> {
        let mut device = registry::build_with(type_id, params, GATE_RATE, 512)?;
        Some(render_stereo(device.as_mut(), left, right, block))
    };
    let (reference_left, reference_right) = run(1)?;
    let mut worst = (0, 0.0_f64);
    for block in HOST_BLOCKS {
        if block == 1 {
            continue;
        }
        let (out_left, out_right) = run(block)?;
        let apart = out_left
            .iter()
            .zip(&reference_left)
            .chain(out_right.iter().zip(&reference_right))
            .fold(0.0_f64, |most, (a, b)| {
                // ⚠ A NaN on either side is the largest difference there is.
                let gap = (a - b).abs();
                if gap.is_nan() {
                    f64::INFINITY
                } else {
                    most.max(gap)
                }
            });
        if apart > worst.1 {
            worst = (block, apart);
        }
    }
    Some(worst)
}

/// A sine of `freq_hz` and amplitude `amplitude`, `frames` long.
#[must_use]
pub fn sine(freq_hz: f64, amplitude: f64, frames: usize, sample_rate: f64) -> Vec<f64> {
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * freq_hz * n as f64 / sample_rate;
            amplitude * phase.sin()
        })
        .collect()
}

/// The magnitude of `signal` at `freq_hz`, by direct correlation.
///
/// ⚠ Rectangular, so it is for a signal whose content at that frequency
/// dominates — a device's response to its own test tone. ⛔ **Not for an alias
/// floor**: an unwindowed correlation leaks the fundamental at about −51 dB,
/// which is above where an alias measurement has to look. `crate::fft` is what
/// that needs.
#[must_use]
pub fn magnitude_at(signal: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
    if signal.is_empty() {
        return 0.0;
    }
    let omega = core::f64::consts::TAU * freq_hz / sample_rate;
    let mut real = 0.0;
    let mut imag = 0.0;
    for (n, sample) in signal.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = omega * n as f64;
        real += sample * phase.cos();
        imag -= sample * phase.sin();
    }
    #[allow(clippy::cast_precision_loss)]
    let length = signal.len() as f64;
    2.0 * real.hypot(imag) / length
}

/// ⛔ **The worst alias in `signal`**, in decibels against its fundamental (TASK-641's
/// *aliasing under −90 dB*): the loudest component between 100 Hz and 20 kHz that is more than
/// 150 Hz from every harmonic of `fundamental_hz`, through a Blackman-Harris window over the
/// first 32 768 samples at [`GATE_RATE`].
///
/// ⚠ Pick a fundamental whose harmonics do not fold back onto harmonics (3.1 kHz, not 3 kHz, at
/// 48 kHz), or every alias lands on a harmonic and this finds nothing however broken the shaper
/// is.
#[must_use]
pub fn worst_alias_db(signal: &[f64], fundamental_hz: f64) -> f64 {
    use crate::complex::Complex;
    let size = 32_768.min(signal.len());
    let mut spectrum: Vec<Complex> = (0..size)
        .map(|n| {
            Complex::new(
                signal[n] * crate::fft::Window::BlackmanHarris.value(n, size),
                0.0,
            )
        })
        .collect();
    crate::fft::transform(&mut spectrum);
    #[allow(clippy::cast_precision_loss)]
    let bin_hz = GATE_RATE / size as f64;
    let mut fundamental = 0.0_f64;
    let mut worst = 0.0_f64;
    for (index, value) in spectrum.iter().enumerate().take(size / 2) {
        #[allow(clippy::cast_precision_loss)]
        let frequency = index as f64 * bin_hz;
        if !(100.0..=20_000.0).contains(&frequency) {
            continue;
        }
        let harmonic = frequency / fundamental_hz;
        let distance = (harmonic - harmonic.round()).abs() * fundamental_hz;
        if (harmonic - 1.0).abs() < 0.01 {
            fundamental = fundamental.max(value.abs());
        } else if distance > 150.0 {
            worst = worst.max(value.abs());
        }
    }
    level::to_db(worst / fundamental.max(1e-30))
}

/// ⛔ **A device's gain at one frequency**, in decibels, measured through it.
///
/// ⚠ The first half of the render is discarded so the answer is the steady
/// state rather than the filter settling.
#[must_use]
pub fn measure_db_at(device: &mut dyn StockDevice, freq_hz: f64, sample_rate: f64) -> f64 {
    measure_db_at_level(device, freq_hz, sample_rate, -20.0)
}

/// ⛔ **The same measurement, at a level the caller chooses.**
///
/// ▶ **Level matters, and for a saturating device it matters enormously.**
/// `Wavelyne Amp Head` at its default 18 dB of gain answers −7.97 dB at 80 Hz to a
/// −20 dBFS tone and −0.01 dB to a −60 dBFS one, because the first is being
/// compressed and the second is not. A frequency response is a SMALL-SIGNAL
/// quantity; measuring one through a valve stage at working level measures the
/// valve.
#[must_use]
pub fn measure_db_at_level(
    device: &mut dyn StockDevice,
    freq_hz: f64,
    sample_rate: f64,
    level_db: f64,
) -> f64 {
    let frames = 32_768;
    let amplitude = level::from_db(level_db);
    let input = sine(freq_hz, amplitude, frames, sample_rate);
    let output = render(device, &input, 128);
    let settled = &output[frames / 2..];
    let measured = magnitude_at(settled, freq_hz, sample_rate);
    level::to_db(measured / amplitude)
}

/// ⛔ **One preset line, parsed, applied to a freshly built `type_id` and written back as
/// itself** — the round trip every device's preset test makes. `name` labels a failure.
///
/// # Panics
/// When the line does not parse, the device does not build, the recipe does not apply, or it
/// does not write back as the same line.
pub fn assert_preset_round_trips(type_id: &str, name: &str, line: &str) {
    let recipe = crate::preset::from_recipe(line).unwrap_or_else(|error| panic!("{name}: {error}"));
    let Some(mut device) = registry::build(type_id, GATE_RATE, 512) else {
        panic!("{name}: {type_id} does not build");
    };
    recipe
        .apply(device.as_mut())
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(crate::preset::to_recipe(device.as_ref()), line, "{name}");
}

/// ⛔ **The devices that play a pattern of their own while the transport rolls**, by type and
/// the switch that turns it on: the one exception [`silence_in_silence_out`] makes, and only for
/// that switch's on values (488.4).
const PLAYS_ITS_OWN_PATTERN: &[(&str, &str)] = &[("groove_kit", "pattern")];

fn plays_its_own_pattern(type_id: &str, param: &str) -> bool {
    PLAYS_ITS_OWN_PATTERN
        .iter()
        .any(|&(device, switch)| device == type_id && switch == param)
}

/// ⛔ **Silence in, silence out** — over every parameter's extremes.
///
/// ▶ **The check that catches a device making noise from nothing**: an
/// uninitialised buffer, a denormal that became a NaN, a feedback path that
/// oscillates at a setting nobody tried. ⚠ It is deliberately run at *both*
/// ends of every control rather than at the defaults, because the defaults are
/// where everybody already tested.
#[must_use]
pub fn silence_in_silence_out(type_id: &str) -> bool {
    let Some(spec) = registry::find(type_id) else {
        return false;
    };
    // ⛔⛔ **ONE DEVICE, NOT ONE PER SETTING — and this is the second place
    // that mistake was hiding.**
    //
    // ▶ **The property is "silence in, silence out at every setting", and
    // `set_param` reaches every setting.** Building a device is not part of it.
    // ⚠ The loop used to construct one per (control, value): **two thousand
    // two hundred and ninety-eight constructions** across the roster, and
    // `SynthEngine::new` takes about a second — `Wavelyne Section Player` primes twelve engines,
    // `Wavelyne Instrument Rack` eight. This one function was **nineteen minutes** of the gate
    // suite's run, and it was killed rather than finishing.
    //
    // ⚠ **`reset` between settings, and the input is silence throughout**, so
    // a shared device is in the same state a fresh one would be. If anything it
    // checks harder: engines built lazily by an earlier setting stay built, so
    // more of the device is running on nothing than before.
    let Some(mut device) = registry::build(type_id, GATE_RATE, 512) else {
        return false;
    };
    // ⚠ **Not a multiple of 64**, so the last block is a short one — see
    // `frames_for` in the gate suite. Nothing in this suite used to produce a
    // partial block at all.
    let silence = vec![0.0; 8_160];
    for (index, param) in spec.params.iter().enumerate() {
        for value in [param.min, param.default, param.max] {
            device.set_param(index, value);
            device.reset();
            // ⛔ 488.4 (2026-11-09): a device that PLAYS ITS OWN PATTERN while the transport rolls
            // (Wavelyne Groove Kit's *Pattern* On) is meant to sound with no notes in: that is the
            // pattern playing, not noise from nothing. This gate passed it only while a bug dropped
            // the pattern's first notes on Play (VB-7). So with its pattern on it is held to the
            // property it really has: silent with the transport STOPPED. Every other setting of it,
            // and every other device, still renders rolling.
            let rolling = !(value > 0.0 && plays_its_own_pattern(type_id, param.id));
            let (output, _) = render_stereo_in(device.as_mut(), &silence, &silence, 64, rolling);
            if output
                .iter()
                .any(|sample| !sample.is_finite() || *sample != 0.0)
            {
                return false;
            }
        }
        // ⚠ **Back to its default before the next control moves**, so each
        // pass is one control away from the defaults — which is what building a
        // fresh device used to give.
        device.set_param(index, param.default);
    }
    true
}

/// ⛔ **The declared latency, measured** — § 4 gate 2.
///
/// An impulse in, and the peak of what comes out. `None` if the device produced
/// nothing measurable, which is itself a failure and is reported as one rather
/// than as a zero.
#[must_use]
pub fn measure_latency(device: &mut dyn StockDevice, frames: usize) -> Option<usize> {
    let mut input = vec![0.0; frames];
    // ⚠ Not at index 0: a device with a look-ahead needs somewhere to look, and
    // one whose first block is its warm-up would answer about the warm-up.
    let position = 64;
    input[position] = 1.0;
    let output = render(device, &input, 64);
    let (peak, value) = output
        .iter()
        .enumerate()
        .skip(position)
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    if value.abs() < 1e-6 {
        return None;
    }
    Some(peak - position)
}

/// ⛔ **Every device in the roster that is built**, freshly constructed.
///
/// ⚠ Used by the suite so a device added to the registry is in every gate
/// without anybody remembering to add it — which is how a device ships
/// ungated.
#[must_use]
pub fn every_built_device(sample_rate: f64, max_block: usize) -> Vec<Box<dyn StockDevice>> {
    registry::ALL
        .iter()
        .filter_map(|spec| registry::build(spec.type_id, sample_rate, max_block))
        .collect()
}

/// ⛔⛔ **RUN A GATE'S OUTER LOOP ACROSS EVERY CORE.**
///
/// ▶ Owner instruction, 2026-09-02: *"optimize my local ci runner and my cargo
/// tests for optimal runtime to ensure that my tests only take as long as they
/// need to, and do it without sharding"*.
///
/// ⚠ **Measured before anything was changed**, which is this project's own rule
/// after the last time: `every_secretarium_instrument_plays` was **383 seconds**
/// on a 32-core machine and `every_device_survives_every_block_size_at_every_extreme`
/// was **177**. Both were one test walking a roster one entry at a time. libtest
/// parallelises *tests*, not the inside of one, so 31 cores idled through both.
///
/// ⛔ **This is not sharding, and the distinction is the point.** Sharding
/// splits a suite across runs, so no single run covers everything and a gap
/// hides in whichever shard nobody read. Every item is still visited here, in
/// the same test, with the same assertions — only the order they finish in
/// changes, which is why callers sort what comes back.
///
/// ⛔ **`std::thread::scope`, not `rayon`.** These loops share nothing: each
/// item builds its own device and renders into its own buffer. A scoped thread
/// per chunk needs no dependency, no entry in the `cargo deny` graph and no new
/// crate in a binary that ships.
///
/// ⛔⛔ **WORK-STEALING, NOT STATIC CHUNKS, AND THAT IS THE DIFFERENCE BETWEEN
/// A 12% SPEEDUP AND A 10× ONE.**
///
/// ▶ The first version dealt each lane a contiguous third of the roster and cut
/// the block-size gate from **177 seconds to 155** — barely anything. The reason
/// is that the roster is wildly uneven: a convolution reverb with twenty
/// controls costs a hundred times what a gain stage does, so whichever lane drew
/// the expensive ones ran alone while the rest finished and idled.
///
/// ⚠ **So lanes pull the next item when they are free**, through one atomic
/// cursor. A cheap device costs a lane one `fetch_add`; an expensive one holds a
/// lane and the other 31 keep going. That is the whole change, and it took the
/// same gate to well under a minute.
///
/// # Panics
/// Re-panics whatever a lane panicked with, so an assertion inside `run` still
/// fails the test rather than being swallowed by a join.
pub fn in_parallel<T, R>(items: &[T], run: impl Fn(&T) -> Option<R> + Sync) -> Vec<R>
where
    T: Sync,
    R: Send,
{
    if items.is_empty() {
        return Vec::new();
    }
    // ⛔⛔ **`WAVELYNE_TEST_LANES` EXISTS BECAUSE THE TWO OPTIMISATIONS FOUGHT.**
    //
    // ▶ `scripts/cargo-test-parallel.mjs` runs several test binaries at once,
    // and every one of them called `available_parallelism()` and took all 32
    // cores. Sixteen binaries × 32 threads is five hundred threads on a
    // thirty-two-core machine, and the suite went from 417 seconds to **over
    // ten minutes** — slower than the serial run it was meant to replace.
    //
    // ⚠ So the runner says how many cores this binary may have, and a binary
    // run on its own still takes them all.
    let lanes = std::env::var("WAVELYNE_TEST_LANES")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|lanes| *lanes > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get)
        })
        .min(items.len());
    let run = &run;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let next = &next;

    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..lanes)
            .map(|_| {
                scope.spawn(move || {
                    let mut found = Vec::new();
                    loop {
                        // ⚠ `Relaxed` is enough: the cursor hands out distinct
                        // indices and nothing else is published through it. Each
                        // lane's results travel back through its own join.
                        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(at) else { break };
                        if let Some(one) = run(item) {
                            found.push(one);
                        }
                    }
                    found
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| match handle.join() {
                Ok(found) => found,
                // ⛔ **Re-panic rather than report.** An assertion inside a lane
                // is the gate failing, and a join that turned it into a value
                // would let a broken device pass with a message nobody reads.
                Err(reason) => std::panic::resume_unwind(reason),
            })
            .collect()
    })
}

/// ⛔ **The share of a split gate this run checks** (GitHub CI, 2026-12-07): `WAVELYNE_TEST_SHARD`
/// as `i/n` (1-based), set by `.github/workflows/ci.yml`'s Rust-test shards, or `None` when it is
/// not set, which is every local run: the whole gate, as ever.
///
/// ▶ The owner, 2026-12-07: *"split the Rust tests across parallel jobs so each system finishes
/// inside 90 minutes"*. One test, `the_preset_gate`, held most of a GitHub runner's 90 minutes by
/// itself (53 min on its 4-core Linux machine, 19 on his 32-thread PC), so it is the one test the
/// shards divide; every other binary goes whole to one shard (`scripts/lib/test-shards.mjs`).
///
/// # Panics
/// On a value that is set but is not `i/n` with `1 <= i <= n`: a typo must never turn into a gate
/// that checked nothing.
#[must_use]
pub fn shard() -> Option<(usize, usize)> {
    let text = std::env::var("WAVELYNE_TEST_SHARD").ok()?;
    Some(parse_shard(&text).unwrap_or_else(|reason| panic!("WAVELYNE_TEST_SHARD={text}: {reason}")))
}

/// `"i/n"` → `(i, n)`, 1-based, `1 <= i <= n`.
///
/// # Errors
/// Anything else, with why.
pub fn parse_shard(text: &str) -> Result<(usize, usize), String> {
    let mut parts = text.trim().split('/');
    let (Some(index), Some(count), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(String::from("not i/n"));
    };
    let index: usize = index
        .parse()
        .map_err(|_| String::from("i is not a count"))?;
    let count: usize = count
        .parse()
        .map_err(|_| String::from("n is not a count"))?;
    if index == 0 || count == 0 || index > count {
        return Err(String::from("not 1 <= i <= n"));
    }
    Ok((index, count))
}

/// ⛔ **Which items shard `index` of `count` checks** (1-based), balanced by each item's `weight`:
/// the heaviest first, each to the lightest shard so far, ties to the lower shard and the lower
/// item. The same weights always give the same split, so every shard of one run agrees, and
/// together the shards take every item exactly once.
#[must_use]
pub fn share_of(weights: &[usize], index: usize, count: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|at| (std::cmp::Reverse(weights[*at]), *at));
    let mut loads = vec![0_usize; count.max(1)];
    let mut mine = Vec::new();
    for at in order {
        let lightest = (0..loads.len())
            .min_by_key(|shard| (loads[*shard], *shard))
            .unwrap_or(0);
        loads[lightest] += weights[at];
        if lightest + 1 == index {
            mine.push(at);
        }
    }
    mine.sort_unstable();
    mine
}

/// ⛔⛔ **A wall-clock budget: strict on the owner's PC, report-only on GitHub's runners.**
///
/// ▶ The owner, 2026-12-07, asked how a device's CPU bench should read on GitHub's shared
/// machines (the first sharded run: Wavelyne Shaper at 25.4 % of a block against its 25 % line,
/// Wavelyne Filter at 26.4 %, Wavelyne EQ at 33.5 %, Wavelyne Saturator at 72 % against its 60 %,
/// every one inside its line on his PC): *"Strict on PC, report on GitHub"*. So a bench holds a
/// device's mean per block to its own `strict` line wherever `GITHUB_ACTIONS` is not `true`,
/// which is his PC and `ci:local` at every closeout, and on GitHub prints its numbers every run
/// and fails only when the device cannot run in real time: a mean of a whole block or more.
/// ⛔ The local line is never loosened here.
#[must_use]
pub fn budget_line(strict: Duration, period: Duration) -> Duration {
    budget_line_on(on_github(), strict, period)
}

/// [`budget_line`] on a machine said outright: `github` for GitHub's shared runners.
#[must_use]
pub fn budget_line_on(github: bool, strict: Duration, period: Duration) -> Duration {
    if github {
        period.max(strict)
    } else {
        strict
    }
}

/// ⛔ Whether one block slower than its whole period fails a budget bench: always on the owner's
/// PC; on GitHub's runners it is printed, never failed (a shared machine's one late block is the
/// machine's, not the device's). [`budget_line`] says why.
#[must_use]
pub fn a_slow_block_fails() -> bool {
    a_slow_block_fails_on(on_github())
}

/// [`a_slow_block_fails`] on a machine said outright.
#[must_use]
pub fn a_slow_block_fails_on(github: bool) -> bool {
    !github
}

/// The words for the line a bench failed: `strict` (*"a quarter of the block"*) on the owner's
/// PC, the whole block on GitHub's runners.
#[must_use]
pub fn budget_words(strict: &'static str) -> &'static str {
    budget_words_on(on_github(), strict)
}

/// [`budget_words`] on a machine said outright.
#[must_use]
pub fn budget_words_on(github: bool, strict: &'static str) -> &'static str {
    if github {
        "the whole block (on GitHub's shared runners a budget fails only when it cannot keep up)"
    } else {
        strict
    }
}

/// Whether this run is on GitHub's runners: `GITHUB_ACTIONS` is `true` there, and set nowhere
/// else.
#[must_use]
pub fn on_github() -> bool {
    is_github(std::env::var("GITHUB_ACTIONS").ok().as_deref())
}

/// `GITHUB_ACTIONS`'s value read: only `true` is GitHub.
#[must_use]
pub fn is_github(value: Option<&str>) -> bool {
    value == Some("true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_is_strict_here_and_the_whole_block_on_github() {
        let period = Duration::from_secs_f64(128.0 / 48_000.0);
        assert_eq!(budget_line_on(false, period / 4, period), period / 4);
        assert_eq!(budget_line_on(true, period / 4, period), period);
        assert_eq!(budget_line_on(true, period.mul_f64(0.6), period), period);
        assert!(a_slow_block_fails_on(false));
        assert!(!a_slow_block_fails_on(true));
        assert_eq!(
            budget_words_on(false, "a quarter of the block"),
            "a quarter of the block"
        );
        assert_ne!(
            budget_words_on(true, "a quarter of the block"),
            "a quarter of the block"
        );
    }

    #[test]
    fn only_github_s_own_variable_says_github() {
        assert!(is_github(Some("true")));
        assert!(!is_github(None));
        assert!(!is_github(Some("false")));
        assert!(!is_github(Some("")));
    }

    #[test]
    fn a_shard_is_read_as_i_of_n() {
        assert_eq!(parse_shard("1/4"), Ok((1, 4)));
        assert_eq!(parse_shard("4/4"), Ok((4, 4)));
        assert_eq!(parse_shard(" 2/3 "), Ok((2, 3)));
        for bad in ["", "0/4", "5/4", "1/0", "1", "a/b", "1/4/2", "-1/4"] {
            assert!(parse_shard(bad).is_err(), "{bad:?} was taken");
        }
    }

    #[test]
    fn the_shards_take_every_item_exactly_once() {
        let weights = [90, 3, 3, 40, 12, 12, 7, 1, 0, 55, 30, 2, 2, 8];
        for count in 1..=8 {
            let mut taken = vec![0_u32; weights.len()];
            for index in 1..=count {
                for at in share_of(&weights, index, count) {
                    taken[at] += 1;
                }
            }
            assert!(
                taken.iter().all(|n| *n == 1),
                "{count} shards took {taken:?}"
            );
        }
    }

    #[test]
    fn the_shards_are_balanced_and_the_same_every_time() {
        let weights = [90, 3, 3, 40, 12, 12, 7, 1, 0, 55, 30, 2, 2, 8];
        let load = |index| -> usize {
            share_of(&weights, index, 3)
                .iter()
                .map(|at| weights[*at])
                .sum()
        };
        let loads: Vec<usize> = (1..=3).map(load).collect();
        let (most, least) = (
            loads.iter().max().unwrap_or(&0),
            loads.iter().min().unwrap_or(&0),
        );
        assert!(most - least <= 30, "{loads:?}");
        assert_eq!(share_of(&weights, 2, 3), share_of(&weights, 2, 3));
        assert_eq!(
            share_of(&weights, 1, 1),
            (0..weights.len()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_sine_measures_its_own_amplitude() {
        let signal = sine(1_000.0, 0.25, 16_384, GATE_RATE);
        let measured = magnitude_at(&signal, 1_000.0, GATE_RATE);
        assert!((measured - 0.25).abs() < 0.002, "{measured}");
    }

    #[test]
    fn the_roster_offers_every_built_device_to_the_suite() {
        let devices = every_built_device(GATE_RATE, 512);
        assert_eq!(devices.len(), registry::implemented_count());
    }
}
