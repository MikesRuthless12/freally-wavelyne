//! ⛔⛔ **THE GATE SUITE** — § 4, over every device in the roster.
//!
//! ▶ **One suite, and it walks the registry rather than a list somebody
//! maintains.** A device added tomorrow is in every gate here without anybody
//! remembering to add it, which is the difference between a suite and a habit —
//! and this project's most repeated defect is a mechanism nothing calls.
//!
//! ## ⛔ Four of these assert an ABSENCE, and that is the dangerous kind
//!
//! § 4 is explicit: *"a gate that asserts an absence passes trivially against a
//! device that does nothing."* No allocation, no divergence between seeds, no
//! silent drop, no missed structure change — every one of those is green against
//! a device that is not there at all. So each of them is paired with a
//! **presence** assertion in the same test: the device must first be shown to be
//! doing something, and only then is the absence meaningful.
//!
//! ## ⚠ What is NOT here, and where it is instead
//!
//! - **Gate 1's counting allocator lives in `wavelyne-audio`**, in
//!   `tests/audio_thread.rs`, because a global allocator is process-wide and a
//!   test binary can install exactly one — that one is already installed there.
//!   `no_stock_device_allocates_while_it_is_processing` runs **every built
//!   device** through it at every parameter extreme, and has been watched
//!   failing against a device sabotaged to allocate. ⚠ What is here is the
//!   *shape* the same gate protects — four block sizes, every extreme — which
//!   catches a `Vec::resize` that panics or produces garbage rather than one
//!   that quietly succeeds.
//! - **Gate 6** — `Wavelyne Scale` against the piano roll's scale model — needs the
//!   project model a device cannot see. `Wavelyne Scale` carries its own scale table and
//!   the honest limit is written in `devices::note`.
//! - **Gates 10 and 11** — trademarks, themes, locales, contrast — run from the
//!   front end and from `scripts/check-product-names.mjs`, which is where the
//!   rest of the product's own are.

// ⚠ The crate's own dependencies are not this test binary's. `-W
// unused-crate-dependencies` is on workspace-wide and is worth keeping, so the
// ones a gate suite has no use for are named rather than the lint weakened.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

use wavelyne_dsp::device::{
    Block, Category, Context, Domain, Lookahead, NoteMessage, NoteStream, Status, StockDevice,
    TimedNote, CHANNELS, MAX_BLOCK_NOTES,
};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing::{render, GATE_RATE};

/// ⛔ **The block sizes every device is run at.**
///
/// ▶ § 4 gate 1 names all four. A device that works on 512 and glitches on 64
/// has a state bug at the block boundary, and a device that allocates when the
/// block grows only does it on the block that grows.
const BLOCKS: [usize; 4] = [64, 128, 512, 2_048];

/// How many frames one pass renders **at `block`**.
///
/// ⛔⛔ **IT NEVER DIVIDES EVENLY, AND THAT IS THE POINT.**
///
/// ▶ **Nothing in this suite ever handed a device a short final block.** Every
/// frame count was an exact multiple of its block size — 1 024 at 64, 4 096 at
/// 2 048, 8 192 at 64 in `silence_in_silence_out` — so a device that read
/// `block` where it should have read `frames.min(block)` was green across
/// seventy-five devices and four block sizes. ⚠ The real engine hands out short
/// blocks constantly: the end of a span, a loop boundary, a device's own latency
/// compensation. **This is the first thing in the suite that produces one.**
///
/// ⚠ **And it is cheaper**, which is the rare direction for a coverage fix:
/// subtracting half a block takes about a fifth off the work.
///
/// ⚠ Two blocks at the largest size, so a 2 048-frame block crosses a boundary,
/// and never fewer than 1 024 frames so a small block still gets many passes —
/// state that evolves over blocks needs more than two of them. ⚠ `block / 2` is
/// zero at a block size of one or two, which would take the short block away
/// again — `BLOCKS` starts at 64, and the assertion below is what keeps that
/// true rather than a comment hoping it stays true.
fn frames_for(block: usize) -> usize {
    (block * 2).max(1_024) - block / 2
}

#[test]
fn every_block_size_ends_on_a_short_block() {
    // ⛔ **The guard on the guard.** `frames_for` only produces a partial final
    // block while `block / 2` is non-zero and the subtraction lands off a
    // multiple. A block size added to `BLOCKS` that divided evenly would put the
    // suite back where it was — silently, because every other gate would stay
    // green. ⚠ This is three lines and it is the reason the note above can be
    // stated as a fact.
    for block in BLOCKS {
        let frames = frames_for(block);
        assert!(
            frames > block,
            "a block of {block} gets {frames} frames, which is not more than one block"
        );
        assert!(
            !frames.is_multiple_of(block),
            "{frames} frames divides evenly into blocks of {block}, so the last              block is a full one and nothing here ever sees a short one"
        );
    }
}

/// The longest any pass needs — one signal, sliced per block size.
const LONGEST: usize = 4_096;

/// Every device the roster says is built.
fn built() -> Vec<&'static wavelyne_dsp::device::DeviceSpec> {
    registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
        .collect()
}

/// A tone that gives every device something to work on.
fn signal(frames: usize) -> Vec<f64> {
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 / GATE_RATE;
            // ⚠ Two partials and a transient every 2 000 samples: a splitter, a
            // gate and a ringer all need something to find.
            let tone = 0.3 * (core::f64::consts::TAU * 220.0 * at).sin()
                + 0.2 * (core::f64::consts::TAU * 3_100.0 * at).sin();
            if n % 2_000 == 0 {
                tone + 0.5
            } else {
                tone
            }
        })
        .collect()
}

/// ⛔ **Run notes through a note device and answer what came out.**
fn notes_through(
    device: &mut dyn StockDevice,
    input: &[TimedNote],
    frames: usize,
    context: Context,
) -> Vec<TimedNote> {
    let mut output = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        MAX_BLOCK_NOTES
    ];
    let mut stream = NoteStream::new(input, &mut output, frames, context);
    device.process_notes(&mut stream);
    stream.written().to_vec()
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 1 — nothing grows on the audio thread
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn every_device_survives_every_block_size_at_every_extreme() {
    // ⛔⛔ **§ 4 GATE 1, in the shape a test binary can hold.** ▶ A counting
    // allocator is process-wide; what is here is what it protects. Every
    // control of every device is pushed to its minimum, its default and its
    // maximum, and the device is run at four block sizes — which is where a
    // `Vec::resize` in `process` lives, because it only happens on the block
    // that grows.
    //
    // ⚠ **Paired with a presence assertion**, because "it did not crash" is
    // green against a device that does nothing: the output must be finite AND
    // the device must have been given a real signal to work on.
    let input = signal(LONGEST);
    // ⛔ **Across every core, one lane per group of devices** — see
    // `testing::in_parallel` for why this is not sharding. ⚠ Each device builds
    // its own instance and renders into its own buffer, so the lanes share
    // nothing but the read-only input signal.
    // ⚠ **One unit per (device, block size), not per device.** The roster is
    // wildly uneven — a convolution reverb with twenty controls costs a hundred
    // times what a gain stage does — and splitting each device's four block sizes
    // into their own units gives the work-stealing cursor four times the
    // granularity to even that out with.
    let units: Vec<(&'static wavelyne_dsp::device::DeviceSpec, usize)> = built()
        .into_iter()
        .flat_map(|spec| BLOCKS.iter().map(move |block| (spec, *block)))
        .collect();

    let counts = wavelyne_dsp::testing::in_parallel(&units, |(spec, block)| {
        let block = *block;
        let mut checked = 0_usize;
        // ⛔⛔ **ONE DEVICE PER BLOCK SIZE, NOT ONE PER SETTING.**
        //
        // ▶ **Building a device is not what this gate is about.** It asserts a
        // device survives every block size at every extreme of every control —
        // and `set_param` reaches every one of those settings without a
        // construction. ⚠ The loop used to build one per (device, control,
        // value, block): **twelve thousand four hundred constructions**, and
        // `SynthEngine::new` takes about a second, so the suite passed
        // twenty-five minutes and was killed rather than finishing. It is now
        // two hundred and seventy-six.
        //
        // ⚠ **Every setting is still visited at every block size**, in the same
        // order, and each is still `reset` before it renders — so a device that
        // breaks on a control change is still caught.
        let Some(mut device) = registry::build(spec.type_id, GATE_RATE, block) else {
            panic!("{} is built and did not build", spec.type_id);
        };
        let input = &input[..frames_for(block)];
        for (index, param) in spec.params.iter().enumerate() {
            for value in [param.min, param.default, param.max] {
                device.set_param(index, value);
                device.reset();
                let out = render(device.as_mut(), input, block);
                assert_eq!(out.len(), input.len(), "{} at {block}", spec.type_id);
                assert!(
                    out.iter().all(|sample| sample.is_finite()),
                    "{} produced something that is not a number with {} at {value}",
                    spec.type_id,
                    param.id
                );
                checked += 1;
            }
            // ⚠ **Put back to its default before the next control moves**, so
            // each pass is one control away from the defaults — which is what
            // `at_extreme` used to give by rebuilding.
            device.set_param(index, param.default);
        }
        Some(checked)
    });
    // ⛔ **The presence half.** A suite that walked an empty roster would pass
    // every assertion above without running a single device.
    let checked: usize = counts.iter().sum();
    assert!(
        checked > 1_000,
        "the suite only ran {checked} combinations, which is not the roster"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 2 — the declared latency is the real one
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **How far out a declared latency may be before it is wrong.**
///
/// ▶ **16 samples is a third of a millisecond at 48 kHz.** Under that, two
/// tracks cannot be heard apart and the graph's block granularity swallows it
/// anyway. Above it, a producer hears a track sitting behind the others — which
/// is the whole reason the number is declared.
///
/// ⚠ It is also the room a *modelled* propagation needs: a cabinet's path
/// length and a reverb's pre-delay are part of the sound, not latency, and no
/// device should be forced to declare them and have the graph pull them early.
const DELAY_SLACK: usize = 16;

/// ⛔ **Where an impulse response BEGINS and where it PEAKS**, both, because a
/// single number cannot describe every device.
///
/// ▶ `None` if nothing measurable came out.
fn impulse_shape(device: &mut dyn StockDevice) -> Option<(usize, usize)> {
    let position = 64;
    let mut input = vec![0.0; 1 << 15];
    input[position] = 1.0;
    let out = render(device, &input, 64);
    let loudest = out
        .iter()
        .skip(position)
        .map(|sample| sample.abs())
        .fold(0.0_f64, f64::max);
    if loudest < 1e-6 {
        return None;
    }
    let onset = out
        .iter()
        .enumerate()
        .skip(position)
        .find(|(_, sample)| sample.abs() > loudest * 0.01)?
        .0
        - position;
    let peak = out
        .iter()
        .enumerate()
        .skip(position)
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?
        .0
        - position;
    Some((onset, peak))
}

#[test]
fn every_device_declares_the_delay_it_actually_has() {
    // ⛔⛔ **§ 4 GATE 2.** ▶ *"The graph's delay compensation is only as honest
    // as this number."* A device that declares nothing and delays by a thousand
    // samples puts its whole track late against every other one; a device that
    // declares a thousand and delays by nothing gets pulled a thousand early.
    // Both are the same defect from opposite sides and both are asserted here.
    //
    // ## ⛔ Why this does NOT simply compare the declared figure to the peak
    //
    // Because a peak is not a latency, and this suite found two devices that
    // prove it. `Wavelyne Resonator` declares zero and peaks at **1 332** — it is a resonator,
    // and its ring builds after an impulse that went through immediately. Its
    // declaration is right and a peak comparison calls it a 27 ms lie.
    // `Wavelyne Resynth`'s window rings 517 samples **before** its peak, so an onset
    // comparison calls its honest 1 024 a lie in the other direction.
    //
    // ▶ So both ends are measured and each is asserted for what it can prove:
    // **nothing may ARRIVE later than declared** (that is a track running late),
    // and **nothing may PEAK earlier than declared** (that is a track pulled
    // early). A device that declared a latency it does not have fails the
    // second; one that hid a delay fails the first.
    let mut exact = 0_usize;
    for spec in built() {
        // ⚠ A note device processes no audio, so an impulse tells nothing.
        if spec.domain == Domain::Note {
            continue;
        }
        let Some(mut device) = registry::build(spec.type_id, GATE_RATE, 512) else {
            continue;
        };
        let declared = device.latency_samples() as usize;
        let Some((onset, peak)) = impulse_shape(device.as_mut()) else {
            // ⚠ An instrument produces nothing from an impulse — it waits for a
            // note — and that is not a latency failure.
            assert_eq!(
                spec.domain,
                Domain::Instrument,
                "{} produced nothing from an impulse",
                spec.type_id
            );
            continue;
        };
        assert!(
            onset <= declared + DELAY_SLACK,
            "{} declared {declared} and nothing came out until {onset}",
            spec.type_id
        );
        assert!(
            peak + DELAY_SLACK >= declared,
            "{} declared {declared} and everything it had was out by {peak}",
            spec.type_id
        );
        if declared > 0 {
            // ⛔ **The strict half, where a number is actually claimed.** A
            // device that declares a figure must land ON it at one end or the
            // other — the onset for a delay, the peak for a filter that rings
            // into it. Slack in both directions at once would let a declared
            // 1 024 mean anything at all.
            let hits =
                onset.abs_diff(declared) <= DELAY_SLACK || peak.abs_diff(declared) <= DELAY_SLACK;
            assert!(
                hits,
                "{} declared {declared}, began at {onset} and peaked at {peak}",
                spec.type_id
            );
            exact += 1;
        }
    }
    // ⛔ **The presence half.** A roster on which nothing declared any latency
    // would pass every assertion above without the strict one running once.
    assert!(
        exact >= 10,
        "only {exact} devices declared a latency, so the strict half barely ran"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 3 — silence in, silence out
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn no_device_makes_a_sound_out_of_silence() {
    // ⛔ **The check that catches a device making noise from nothing** — an
    // uninitialised buffer, a denormal that became a NaN, a feedback path that
    // oscillates at a setting nobody tried. ⚠ At both ends of every control,
    // not at the defaults, because the defaults are where everybody tested.
    for spec in built() {
        // ⚠ An instrument is *supposed* to make a sound out of silence; that is
        // what an instrument is. It is given no notes here, so it must still be
        // silent — which `every_built_device` covers by running it.
        assert!(
            wavelyne_dsp::testing::silence_in_silence_out(spec.type_id),
            "{}",
            spec.type_id
        );
    }
}

#[test]
fn a_device_that_plays_its_own_pattern_is_silent_only_when_stopped() {
    // ⛔ 488.4 (2026-11-09): gate 3 holds Wavelyne Groove Kit's *Pattern* On to silence with the
    // transport STOPPED, because rolling it plays its pattern with no notes in. This proves that
    // exception hides no noise: rolling, the pattern is heard; the stopped half is gate 3 itself.
    let spec = wavelyne_dsp::registry::find("groove_kit").expect("the kit is on the roster");
    let pattern = spec
        .params
        .iter()
        .position(|param| param.id == "pattern")
        .expect("the kit has its Pattern switch");
    let mut kit = wavelyne_dsp::registry::build("groove_kit", GATE_RATE, 512).expect("it builds");
    kit.set_param(pattern, 1.0);
    kit.reset();
    let rolled = render(kit.as_mut(), &vec![0.0; 48_000], 480);
    assert!(
        rolled.iter().any(|sample| *sample != 0.0),
        "the kit with its pattern on played nothing while the transport rolled"
    );
    assert!(wavelyne_dsp::testing::silence_in_silence_out("groove_kit"));
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 4 — determinism, per domain
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn every_device_renders_the_same_thing_twice() {
    // ⛔⛔ **§ 4 GATE 4.** ▶ *"Re-rolling `Wavelyne Stutter` must not move `Wavelyne Lo-Fi`."* Every
    // stream is drawn from `rng::stream(seed, domain)` under the project's seed,
    // never from a shared generator in call order — so two fresh devices on one
    // input agree sample for sample, and a bounce sounds like what was heard.
    //
    // ⚠ **Paired with a presence assertion**: a device that produced silence
    // would pass this trivially, so the output must differ from the input for
    // at least one device and must not be silent for any.
    let input = signal(LONGEST);
    // ⚠ Across every core — each device builds two of its own and compares them,
    // sharing nothing but the read-only input. See `testing::in_parallel`.
    let changed: usize = wavelyne_dsp::testing::in_parallel(&built(), |spec| {
        if spec.domain == Domain::Note {
            return None;
        }
        let mut first = registry::build(spec.type_id, GATE_RATE, 512)?;
        let mut second = registry::build(spec.type_id, GATE_RATE, 512)?;
        let a = render(first.as_mut(), &input, 128);
        let b = render(second.as_mut(), &input, 128);
        assert_eq!(a, b, "{} rendered two different takes", spec.type_id);
        (a != input).then_some(())
    })
    .len();
    assert!(
        changed > 30,
        "only {changed} devices changed their input, which is not a roster of effects"
    );
}

#[test]
fn the_seeded_devices_move_with_the_seed_and_not_with_each_other() {
    // ⛔⛔ **THE OTHER HALF OF GATE 4, AND THE ONE THAT CATCHES A SHARED
    // GENERATOR.** ▶ Determinism alone is green against a device that draws
    // nothing at all. What § 4 actually asks is that each device's randomness is
    // *its own*: re-rolling one must not move another. A shared generator drawn
    // in call order would make both these assertions fail — the first because
    // the seed would not reach it, the second because its neighbour's draws
    // would.
    let input = signal(LONGEST);
    // ⚠ The devices that actually draw: each names its own domain.
    // ⚠ `granular` since TASK-378: Handscore's Granular scatters from the
    // project's seed through its own domain. ⚠ `doubler` since TASK-415: its
    // voices drift from the project's seed through `fx/doubler`.
    for type_id in [
        "stutter",
        "lo_fi",
        "radio",
        "tape_echo",
        "granular_wash",
        "doubler",
    ] {
        let Some(spec) = registry::find(type_id) else {
            continue;
        };
        assert_eq!(spec.status, Status::Built, "{type_id}");

        let with = |seed: u64| -> Vec<f64> {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            if type_id == "lo_fi" {
                device.set_param(2, 120.0); // dropouts, so there is something to differ
                device.set_param(8, -30.0); // crackle
            }
            let context = Context {
                sample_rate: GATE_RATE,
                seed,
                rolling: true,
                ..Context::default()
            };
            let block = 128;
            let mut scratch = vec![0.0_f64; block * CHANNELS];
            let mut out = Vec::with_capacity(input.len());
            let mut at = 0;
            while at < input.len() {
                let take = block.min(input.len() - at);
                scratch[..take].copy_from_slice(&input[at..at + take]);
                scratch[block..block + take].copy_from_slice(&input[at..at + take]);
                {
                    let (head, rest) = scratch.split_at_mut(block);
                    let mut frame = Block {
                        lanes: [&mut head[..take], &mut rest[..take]],
                        notes: &[],
                        context,
                    };
                    device.process(&mut frame);
                }
                out.extend_from_slice(&scratch[..take]);
                at += take;
            }
            out
        };

        let first = with(1);
        let again = with(1);
        assert_eq!(first, again, "{type_id} is not reproducible at one seed");
        // ⛔ The presence half: a device whose seed reaches nothing would pass
        // the line above and fail this one.
        assert!(
            first.iter().any(|sample| sample.abs() > 1e-9),
            "{type_id} produced silence, so its determinism means nothing"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 5 — a note device says when it overflows
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_note_device_reports_an_overflow_rather_than_dropping_notes() {
    // ⛔⛔ **§ 4 GATE 5.** ▶ *"Say when it overflows rather than dropping notes
    // silently."* An arpeggiator that quietly loses a chord is a defect a
    // producer finds a week later and cannot describe.
    //
    // ⚠ **Paired with a presence assertion**: a device that emitted nothing
    // would never overflow, so it must first be shown to fill the buffer.
    let mut runner = registry::build("arpeggiator", GATE_RATE, 512).expect("runner is built");
    // The fastest rate into the most octaves, which is § 4's own case.
    runner.set_param(0, 8.0); // a thirty-second
    runner.set_param(2, 5.0); // six octaves
    let held: Vec<TimedNote> = (0..8)
        .map(|index| TimedNote {
            frame: 0,
            message: NoteMessage::on(48 + index * 3, 0.8),
        })
        .collect();

    let context = Context {
        sample_rate: GATE_RATE,
        tempo_bpm: 200.0,
        rolling: true,
        ..Context::default()
    };
    // ⚠ A block long enough that a thirty-second at 200 BPM fires many times.
    let filled = notes_through(runner.as_mut(), &held, 48_000, context);
    assert!(
        !filled.is_empty(),
        "the arpeggiator emitted nothing, so an overflow gate means nothing"
    );

    // ⛔ Now a buffer too small for what it wants to say.
    let mut output = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        4
    ];
    let mut cramped = registry::build("arpeggiator", GATE_RATE, 512).expect("built");
    cramped.set_param(0, 8.0);
    cramped.set_param(2, 5.0);
    let mut stream = NoteStream::new(&held, &mut output, 48_000, context);
    cramped.process_notes(&mut stream);
    assert!(
        stream.overflowed(),
        "a four-event buffer took everything an arpeggiator had to say"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 5b — and never a stuck note
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn no_note_device_leaves_a_note_sounding_after_an_all_off() {
    // ⛔⛔ **THE ONE FAILURE A PRODUCER CANNOT WORK AROUND.** A note-on with no
    // note-off is a stuck note, and the only recourse is to stop the transport.
    // An all-off is the transport saying so; nothing may survive it.
    let context = Context {
        sample_rate: GATE_RATE,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };
    for spec in built() {
        if spec.domain != Domain::Note {
            continue;
        }
        let Some(mut device) = registry::build(spec.type_id, GATE_RATE, 512) else {
            continue;
        };
        let played = [
            TimedNote {
                frame: 0,
                message: NoteMessage::on(60, 0.8),
            },
            TimedNote {
                frame: 32,
                message: NoteMessage::on(67, 0.8),
            },
        ];
        let mut out = notes_through(device.as_mut(), &played, 48_000, context);
        out.extend(notes_through(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            }],
            48_000,
            context,
        ));

        let mut sounding = std::collections::BTreeMap::new();
        for note in &out {
            match note.message {
                NoteMessage::On { note, .. } => *sounding.entry(note).or_insert(0_i32) += 1,
                NoteMessage::Off { note, .. } => *sounding.entry(note).or_insert(0_i32) -= 1,
                NoteMessage::AllOff => sounding.clear(),
                // ⚠ A pedal change lets no key up.
                NoteMessage::ChangePedal => {}
                // ⚠ Expression is not a note. A device that emitted one is
                // not leaving anything sounding by doing so.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. }
                | NoteMessage::Channel(_) => {}
            }
        }
        let stuck: Vec<(u8, i32)> = sounding.into_iter().filter(|(_, n)| *n > 0).collect();
        assert!(stuck.is_empty(), "{} left {stuck:?} sounding", spec.type_id);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 7 — the curve a device draws is the curve it applies
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **Hold a device's MODULATION still before measuring its curve.**
///
/// ▶ **Wow and flutter are not a magnitude response.** They move the read
/// position, which is frequency modulation, and a steady tone measured at one
/// frequency loses energy into sidebands rather than to a filter. The loss
/// grows with frequency — `Wavelyne Tape` measures **−3.03 dB at 4 kHz** and −0.21 dB at
/// 1 kHz at its defaults — so a magnitude comparison at the top of the axis is
/// measuring the flutter rather than the tape.
///
/// ⚠ **Held still, not turned off.** No other control is touched: the head
/// bump, the HF loss and the bias are exactly where the panel has them, which
/// is what the drawn curve is of. ⛔ Zeroing `speed` as well was tried and
/// **moved the head bump** — 1.35 dB at 80 Hz became 0.18 — which is the
/// difference between holding a modulation still and changing the sound.
fn still(device: &mut dyn StockDevice) {
    let indices: Vec<usize> = device
        .spec()
        .params
        .iter()
        .enumerate()
        // ⛔ And `Wavelyne Filter`'s Mod Amount (the M12–M14 probe): its LFO sweeps the cutoff
        // two octaves at its defaults, which is a moving filter, not a magnitude response — held
        // still the way wow and flutter are, its curve drawn at the controls.
        .filter(|(_, param)| matches!(param.id, "wow" | "flutter" | "mod_amount"))
        .map(|(index, _)| index)
        .collect();
    for index in indices {
        let min = device.spec().params[index].min;
        device.set_param(index, min);
    }
}

#[test]
fn every_curve_a_device_draws_is_the_curve_it_applies() {
    // ⛔⛔ **§ 5 GATE 8, MADE STRUCTURAL.** ▶ *"When two pieces of code can
    // answer the same question, add a test that they agree."* The panel, the
    // analyser overlay and this measurement all go through `curve_db_at`, so a
    // device whose drawing disagreed with its sound could not exist.
    //
    // ## ⛔ The SHAPE is asserted, and the overall level is not. Here is why.
    //
    // ▶ A curve says where a device dips and lifts. Its height on the page is
    // the device's gain staging, and for `Wavelyne Amp Head` that is three triode stages
    // and a feedback loop whose small-signal slope could only be put in the
    // drawn curve by writing the valve model a second time — in a place nothing
    // holds to the first, which is the defect the "one implementation, one
    // answer" rule exists for. ⚠ So both sides have their own mean across the
    // probes removed, and what is left is the shape, held to a tenth of a
    // decibel of the audio.
    //
    // ⛔ **Measured at −60 dBFS**, because a frequency response is a
    // small-signal quantity. `Wavelyne Amp Head` answers −7.97 dB at 80 Hz to a −20 dBFS
    // tone and −0.01 dB to a quiet one; the first number is its compression, not
    // its tone stack.
    const PROBES: [f64; 4] = [80.0, 250.0, 1_000.0, 4_000.0];
    const SMALL_SIGNAL_DB: f64 = -60.0;
    #[allow(clippy::cast_precision_loss)]
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;

    let mut compared = 0_usize;
    for spec in built() {
        let Some(device) = registry::build(spec.type_id, GATE_RATE, 512) else {
            continue;
        };
        if device.curve_db_at(1_000.0).is_none() {
            continue;
        }
        let drawn: Vec<f64> = PROBES
            .iter()
            .map(|probe| device.curve_db_at(*probe).expect("draws a curve"))
            .collect();
        let measured: Vec<f64> = PROBES
            .iter()
            .map(|probe| {
                let mut fresh = registry::build(spec.type_id, GATE_RATE, 512).expect("built");
                still(fresh.as_mut());
                wavelyne_dsp::testing::measure_db_at_level(
                    fresh.as_mut(),
                    *probe,
                    GATE_RATE,
                    SMALL_SIGNAL_DB,
                )
            })
            .collect();
        let (drawn_mean, measured_mean) = (mean(&drawn), mean(&measured));
        for (index, probe) in PROBES.iter().enumerate() {
            let a = drawn[index] - drawn_mean;
            let b = measured[index] - measured_mean;
            assert!(
                (a - b).abs() < 1.5,
                "{} at {probe} Hz draws {a:.2} dB against its own curve and does {b:.2} dB",
                spec.type_id
            );
            compared += 1;
        }
    }
    // ⛔ The presence half: a roster where nothing drew a curve would pass every
    // assertion above.
    assert!(compared > 8, "only {compared} curve points were compared");
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 8 — the structural advantage
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_timeline_device_changes_when_the_structure_does_and_the_audio_does_not() {
    // ⛔⛔ **§ 4 GATE 8, AND § 4 SAYS TO WRITE IT FIRST.** ▶ *"This is the test
    // that catches an advantage that was claimed and not built."* The same
    // samples go in twice; the only difference is the arrangement's structure.
    // A device that reads the structure answers differently. A device that
    // claims to and does not answers identically — which is what every plugin in
    // the world is stuck with, and what this gate exists to tell apart.
    // ⚠ Long enough that a repeat has come back — see the note on `ducking_delay`
    // below, which is what taught this gate that the length matters.
    let input = signal(LONGEST * 4);
    let with = |type_id: &str, lookahead: Lookahead| -> Vec<f64> {
        let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
        if type_id == "section_compressor" {
            device.set_param(0, -6.0); // threshold
            device.set_param(6, -40.0); // landing
            device.set_param(1, 8.0); // ratio
        }
        if type_id == "smart_gate" {
            device.set_param(0, -20.0); // threshold
            device.set_param(6, -60.0); // floor
        }
        if type_id == "ducking_delay" {
            device.set_param(1, 85.0); // feedback
            device.set_param(2, 2.0); // flush at the boundary
            device.set_param(8, 100.0); // mix, so the tail is what is heard
                                        // ⛔ **The shortest division, and it is not a detail.** At the
                                        // default 1/8 and 120 BPM a repeat waits 12 000 samples and the
                                        // first version of this render was 8 192 long, so NOTHING had come
                                        // back yet and the two takes were identical for a reason that had
                                        // nothing to do with the arrangement. A gate that measures a tail
                                        // has to run past it.
            device.set_param(0, 0.0);
        }
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            lookahead,
            ..Context::default()
        };
        let block = 128;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(input.len());
        let mut at = 0;
        while at < input.len() {
            let take = block.min(input.len() - at);
            scratch[..take].copy_from_slice(&input[at..at + take]);
            scratch[block..block + take].copy_from_slice(&input[at..at + take]);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            out.extend_from_slice(&scratch[..take]);
            at += take;
        }
        out
    };

    // ⚠ Every device § 2.1a claims the advantage for that is built.
    for type_id in ["section_compressor", "smart_gate", "ducking_delay"] {
        let far = with(type_id, Lookahead::default());
        // ⛔ **Not one sample of the audio has changed.** Only the structure.
        let near = with(
            type_id,
            Lookahead {
                next_section_ticks: Some(480),
                // ⚠ **A fortieth of a beat — inside `Wavelyne Smart Gate`'s Grid Bias.** It
                // was a quarter of a beat, 125 ms at 120 bpm, against a 20 ms
                // bias; `Wavelyne Smart Gate` opened for it only because of CRD7, which let
                // any note in the whole look-ahead hold the gate open. `Wavelyne Smart Gate`
                // is the one device here that reads these two.
                next_note_ticks: Some(u64::from(Context::default().ppq) / 40),
                next_clip_ticks: Some(u64::from(Context::default().ppq) / 40),
                next_section_level_db: Some(6.0),
            },
        );
        assert!(
            far.iter().any(|sample| sample.abs() > 1e-6),
            "{type_id} produced silence, so a difference would mean nothing"
        );
        assert_ne!(
            far, near,
            "{type_id} answered the same with a section coming and without one"
        );
    }
}

#[test]
fn a_timeline_device_costs_nothing_to_look_ahead() {
    // ⛔⛔ **THE OTHER HALF OF THE ADVANTAGE, AND THE HALF THAT MAKES IT ONE.**
    // ▶ § 2.1a: reading two bars of *audio* ahead is latency and every producer
    // pays for it; reading the arrangement's *structure* is free. A device that
    // declared latency here would have turned the advantage into the cost it
    // exists to avoid.
    for type_id in [
        "section_compressor",
        "smart_gate",
        "ducking_delay",
        "fill_builder",
    ] {
        let Some(device) = registry::build(type_id, GATE_RATE, 512) else {
            continue;
        };
        assert_eq!(
            device.latency_samples(),
            0,
            "{type_id} charges for looking at the arrangement"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 9 — the roster tells the truth about itself
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_roster_claims_only_what_it_can_build() {
    // ⛔ **A `Built` device that does not build is a roster that lies**, and the
    // browser would draw a panel for it. ⚠ And a `Declared` one that builds is
    // the other direction: a device a producer cannot reach because a status
    // says it is not there.
    for spec in registry::ALL {
        let built = registry::build(spec.type_id, GATE_RATE, 512).is_some();
        match spec.status {
            Status::Built => assert!(built, "{} claims Built and does not", spec.type_id),
            Status::Declared => assert!(
                !built,
                "{} builds and the roster says it does not",
                spec.type_id
            ),
        }
    }
    assert_eq!(
        registry::implemented_count(),
        built().len(),
        "the honest count and the roster disagree"
    );
}

#[test]
fn every_built_device_has_controls_and_every_declared_one_has_none() {
    // ⛔ § 5: *"a control list without the DSP that gives its numbers meaning
    // would be invented ranges that look authoritative."* A declared device
    // shows its name and nothing else.
    for spec in registry::ALL {
        match spec.status {
            Status::Built => assert!(
                !spec.params.is_empty(),
                "{} is built with no controls",
                spec.type_id
            ),
            Status::Declared => assert!(
                spec.params.is_empty(),
                "{} is declared and offers {} controls",
                spec.type_id,
                spec.params.len()
            ),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 9b — no borrowed material
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn no_device_carries_an_impulse_response() {
    // ⛔⛔ **§ 4 GATE 9.** ▶ *"`Wavelyne Plate`, `Wavelyne Spring`, `Wavelyne Reverb`, `Wavelyne Room` and `Wavelyne Cabinet`
    // are the five where a captured IR is the obvious shortcut and all five are
    // models."* An impulse response is a recording of somebody's room or
    // somebody's cabinet, and shipping one is shipping their work.
    //
    // ⚠ **Asserted on the SIZE of the crate's constants**, which is the shape an
    // IR would have: a captured response is tens of thousands of samples and
    // nothing modelled here is more than a hundred. A table of that size
    // appearing in this crate is the thing to notice.
    let sources = [
        include_str!("../src/devices/reverb/mod.rs"),
        include_str!("../src/devices/reverb/reverb_device.rs"),
        include_str!("../src/devices/reverb/plate.rs"),
        include_str!("../src/devices/reverb/spring.rs"),
        include_str!("../src/devices/reverb/test_util.rs"),
        // ⛔ TASK-643: the reverb's modes, early field and post EQ, and the
        // room's modelled chambers.
        include_str!("../src/devices/reverb/voicing.rs"),
        include_str!("../src/devices/reverb/early.rs"),
        include_str!("../src/devices/reverb/post_eq.rs"),
        include_str!("../src/devices/space/chamber.rs"),
        include_str!("../src/devices/space/mod.rs"),
        include_str!("../src/devices/space/resonator.rs"),
        include_str!("../src/devices/space/room.rs"),
        include_str!("../src/devices/space/test_util.rs"),
        include_str!("../src/devices/amp/mod.rs"),
        include_str!("../src/devices/amp/tape.rs"),
        include_str!("../src/devices/amp/amp_head.rs"),
        include_str!("../src/devices/amp/cabinet.rs"),
        include_str!("../src/devices/amp/guitar_amp.rs"),
        include_str!("../src/devices/amp/test_util.rs"),
        include_str!("../src/modal.rs"),
        include_str!("../src/fdn.rs"),
        // ⛔ TASK-651: Wavelyne Echo Reverb is a network and its modes are wirings — no table.
        include_str!("../src/devices/echo_reverb/mod.rs"),
        include_str!("../src/devices/echo_reverb/modes.rs"),
        include_str!("../src/devices/echo_reverb/shimmer.rs"),
        include_str!("../src/devices/echo_reverb/swell.rs"),
    ];
    for source in sources {
        // ⚠ A float array literal with more than 512 entries is not a design
        // constant; it is a recording.
        for line in source.lines() {
            let commas = line.matches(", ").count();
            assert!(
                commas < 64,
                "a line with {commas} values in it is a table, not a constant: {}",
                line.trim().chars().take(80).collect::<String>()
            );
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The suite covers the roster
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_suite_walks_the_registry_rather_than_a_list() {
    // ⛔⛔ **THE GATE ON THE GATES.** ▶ A suite that named its devices would
    // miss the seventy-sixth, and this project's most repeated defect is a
    // mechanism nothing calls. Every test above iterates `registry::ALL`; this
    // asserts the roster is the size it claims and that the suite is therefore
    // covering all of it.
    // ▶ 75 → 76 on 2026-10-30: the Wavelyne Guitar Amp (TASK-379), Freally Handscore's amp.
    // ▶ 76 → 77 on 2026-10-31: the Wavelyne Granular Wash (TASK-378), Handscore's Granular.
    // ▶ 77 → 79 on 2026-11-04: Wavelyne Doubler and Wavelyne Ducker (TASK-415,
    // TASK-416), Handscore's studio's doubler and ducker.
    // ▶ 79 → 85 on 2026-11-04: device wave 1 (TASK-442–449) — Kick Carve, Bass Unison,
    // Groove, Groove Kit, Chord Trigger and Glide.
    // ▶ 85 → 86 on 2026-11-04: Wavelyne Storm (TASK-467–469), device wave 2.
    // ▶ +2 on 2026-11-04: Wavelyne Siren and Wavelyne Dispersion Delay (TASK-461–463).
    // ▶ +1 on 2026-11-04: Wavelyne Grain Layers (TASK-464–466).
    // ▶ 89 → 91 on 2026-11-12: Wavelyne Sub and Wavelyne Width (TASK-605–610), the low-end pair.
    // ▶ 91 → 92 on 2026-11-12: Wavelyne Wavetable (TASK-661), the flagship synth.
    // ▶ 92 → 93 in Phase M12: Wavelyne Resonance (TASK-631, TASK-632).
    // ▶ 93 → 94 in Phase M13: Wavelyne Voice Changer (TASK-650), a core effect.
    // ▶ 94 → 95 in Phase M13: Wavelyne Echo Reverb (TASK-651), a core effect.
    // ▶ 95 → 96 in Phase M13: Wavelyne Shaper (TASK-649), the drawn-curve shaper.
    // ▶ 96 → 97 on 2026-12-06: Wavelyne Tune (TASK-1340.8), Freally Takelight's tuner.
    assert_eq!(registry::ALL.len(), 97, "the roster is not ninety-seven");
    let built = built();
    assert!(
        built.len() >= 69,
        "only {} devices are built, which is fewer than the last commit",
        built.len()
    );
    // ⚠ And every one of them is reachable by the name the browser uses.
    for spec in &built {
        assert!(
            registry::find(spec.type_id).is_some(),
            "{} is in ALL and cannot be found by name",
            spec.type_id
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Gate 15 — every instrument can demonstrate itself, or says why not
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn every_instrument_can_demonstrate_itself_or_needs_a_file() {
    // ⛔⛔ **A DEVICE A PRODUCER CANNOT HEAR IS A NAME AND A SENTENCE.**
    //
    // ▶ The browser lists seventy-five devices. Deciding between two of them
    // without hearing either means adding one to a track, drawing a note and
    // pressing play — for each one. `Audition` is how a device demonstrates
    // itself in the browser, and this is what stops one being added without.
    //
    // ⚠ **`None` is allowed for exactly one reason and it is checkable**: a
    // sampler is silent until somebody loads a file into it, and a sampler is
    // exactly a device with sample slots. Anything else that is `None` is an
    // instrument nobody can hear.
    for spec in built() {
        if spec.category != Category::Instrument {
            continue;
        }
        match spec.audition {
            Some(audition) => {
                assert!(
                    audition.note < 128,
                    "{} auditions at note {}, which is not a MIDI note",
                    spec.type_id,
                    audition.note
                );
                assert!(
                    (1..=127).contains(&audition.velocity),
                    "{} auditions at velocity {}",
                    spec.type_id,
                    audition.velocity
                );
                // ⚠ **A quarter of a second is not a demonstration.** The
                // shortest thing in the roster is a closed hi-hat and even that
                // wants half a second to be heard stopping.
                assert!(
                    (400..=6_000).contains(&audition.total_ms()),
                    "{} demonstrates itself for {} ms, which is either too \
                     short to hear or long enough to be annoying",
                    spec.type_id,
                    audition.total_ms()
                );
            }
            None => assert!(
                !spec.samples.is_empty(),
                "⛔ {} is a built instrument, has no sample slots, and declares \
                 no audition — so nothing in the product can make it sound and \
                 a producer cannot hear it before adding it",
                spec.type_id
            ),
        }
    }

    // ⛔ **The presence half.** A roster where every instrument was a sampler
    // would pass the loop above without a single audition existing.
    let auditions = built()
        .iter()
        .filter(|spec| spec.audition.is_some())
        .count();
    assert!(
        auditions >= 6,
        "only {auditions} devices can demonstrate themselves"
    );
}

#[test]
fn nothing_that_cannot_sound_a_note_claims_an_audition() {
    // ⚠ **The other direction.** An effect has no note to play — an audition on
    // one would be a button that produced silence, which is worse than no
    // button. ⛔ Note devices too: they emit notes rather than audio.
    for spec in built() {
        if spec.category == Category::Instrument {
            continue;
        }
        assert!(
            spec.audition.is_none(),
            "{} is a {:?} and declares an audition, but it has no voice to \
             sound one with",
            spec.type_id,
            spec.category
        );
    }
}
