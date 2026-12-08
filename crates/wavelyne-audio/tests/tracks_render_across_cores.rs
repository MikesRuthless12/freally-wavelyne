//! ⛔⛔ **TRACKS RENDERED ACROSS CORES, BIT FOR BIT THE ONE-PASS RENDER** —
//! TASK-384A.
//!
//! ▶ One thread rendered every track, and the busiest project took several
//! blocks' worth of time per block (`the_busiest_project.rs`). The fix hands
//! each track to a worker for one block (`graph`'s *Lanes*, `pool.rs`) — and a
//! render that comes out a different number on four cores than on one is a
//! mix a producer cannot trust, an export that does not null against the
//! playback, and a golden that moves on a busy day.
//!
//! ⛔ **So the same session is rendered five ways and every sample and every
//! meter compared bit for bit:** the one pass (`Mixer::to_graph_in_one_pass`,
//! every node on this thread in one order, as before TASK-384A), the lanes on
//! this thread (no pool — the one-thread path), and the lanes on pools of 1, 3
//! and 7 workers — at block lengths a loop wrap can make: a callback is split
//! anywhere, and a lane is told its block's length, its span and its float mode
//! every block.
//!
//! ⚠ **Two sweeps, because this runs in `ci:local`'s cargo gate.** The gate's
//! test walks every length from 1 to 64, a spread to 512 (primes, the powers
//! of two and their neighbours, a loop wrap's two halves) and the long ones to
//! the 8,192-frame ceiling, in a light session — seconds. ⛔ The exhaustive
//! sweep, every length from 1 to 512 with the factory synth on two tracks, is
//! `…_at_every_length_from_1_to_512`, ignored and run by hand before a phase
//! gate: `cargo test -p wavelyne-audio --test tracks_render_across_cores --
//! --ignored`. ⚠ It once held the shared cargo lock for half an hour when a
//! sabotaged lane rendered at a sample rate of zero, which is why it is not in
//! the gate.
//!
//! ⚠ The session holds what keeps a track off a lane as well as what puts it
//! on one, so the trunk and the lanes meet: a stock instrument and a device
//! chain, a note device (an arpeggiator) and a latent one (`groove_extract`, whose
//! compensation line is lent with its lane), a latent effect, a send to an
//! effects bus, a group with children, a moving fader, a muted track, a
//! player, a monitored input (the trunk) and a note route between two tracks
//! (both on the trunk).
//!
//! ⛔⛔ **And TASK-424's waves**: a bus whose inputs are all lanes is a lane
//! itself, rendered once they are home (the drums bus, the effects bus); a
//! ducker keyed by the kick splits its track in two — what comes before it a
//! lane beside the kick's, the ducker and after a lane once the kick's is
//! home; a ducker keyed by the monitored input keeps its half on the trunk.

use std::sync::Arc;
use std::time::Duration;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::automation::Curve;
use wavelyne_audio::graph::{RenderPlan, MAX_BLOCK_FRAMES};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::pool::{PoolOptions, RenderPool};

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// ⚠ About 120 bpm at 960 ticks a beat: 25 frames a tick, 65 536 subticks a
/// tick. Any constant would do — the five renders only have to agree.
const SUBTICKS_PER_FRAME: u64 = 2_621;
/// Note streams and player slots.
const STREAMS: usize = 12;

/// ⛔ The gate's sweep: every length 1 to 64, a spread to 512, the long ones.
fn spread() -> Vec<usize> {
    let mut lengths: Vec<usize> = (1..=64).collect();
    // ⚠ Primes, the powers of two and their neighbours, and the two halves a
    // loop wrap makes of a 512-frame callback.
    lengths.extend([
        67, 97, 127, 128, 129, 131, 193, 255, 256, 257, 300, 212, 17, 495, 509, 511, 512,
    ]);
    lengths.extend(long_ones());
    lengths
}

/// ⛔ The exhaustive sweep: every length 1 to 512, then the long ones.
fn every_length() -> Vec<usize> {
    let mut lengths: Vec<usize> = (1..=512).collect();
    lengths.extend(long_ones());
    lengths
}

/// The long blocks, up to the plan's ceiling.
fn long_ones() -> [usize; 5] {
    [1_024, 2_048, 4_096, MAX_BLOCK_FRAMES - 1, MAX_BLOCK_FRAMES]
}

fn stock(type_id: &str) -> wavelyne_audio::mixer::ChainSlot {
    StockSlot {
        type_id: type_id.to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()
}

/// ⛔ The session — see the module header for why each strip is there.
/// ⚠ `synth`: the factory synth (`modelled_synth`) on the two tracks that would
/// carry it, which costs seconds to build; FM percussion stands in otherwise.
fn the_session(synth: bool) -> Mixer {
    let synth_or = |light: &'static str| if synth { "modelled_synth" } else { light };
    let lead = synth_or("fm_percussion");
    let late = synth_or("fm_percussion");
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let effects = mixer.add(ChannelKind::Group, "effects");
    let drums = mixer.add(ChannelKind::Group, "drums");
    let mut stream = 0_u32;
    let mut track =
        |mixer: &mut Mixer, name: &str, set: &dyn Fn(&mut wavelyne_audio::mixer::Channel, u32)| {
            let id = mixer.add(ChannelKind::Track, name);
            if let Some(channel) = mixer.get_mut(id) {
                set(channel, stream);
            }
            stream += 1;
            id
        };
    track(&mut mixer, "lead", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock(lead));
        channel.chain = vec![stock("bus_compressor")];
        channel.sends = vec![wavelyne_audio::mixer::Send {
            to: effects,
            gain_db: -6.0,
            pre_fader: false,
        }];
        // ⚠ A fader that moves inside every block, sample-accurately.
        let mut curve = Curve::starting_at(0, 0.2);
        let _ = curve.push(40_000 * SUBTICKS_PER_FRAME, 1.0);
        let _ = curve.push(120_000 * SUBTICKS_PER_FRAME, 0.4);
        channel.automation = Some(curve);
    });
    track(&mut mixer, "arp", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("fm_percussion"));
        channel.notes_chain = vec![stock("arpeggiator")];
        channel.pan = -0.6;
    });
    track(&mut mixer, "kick", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("drums"));
        channel.parent = Some(drums);
    });
    track(&mut mixer, "ride", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("cymbals"));
        channel.parent = Some(drums);
        channel.mute = true;
    });
    track(&mut mixer, "late", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock(late));
        // ⛔ A note device that declares latency, so the track's own inputs
        // are levelled by a compensation line inside its lane.
        channel.notes_chain = vec![stock("groove_extract")];
        channel.chain = vec![stock("limiter")];
        channel.pan = 0.4;
    });
    track(&mut mixer, "clip", &|channel, at| {
        channel.player = Some(at);
        channel.chain = vec![stock("de_esser")];
    });
    track(&mut mixer, "input", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("fm_percussion"));
        // ⚠ A monitored input: `Capture` reads the callback's block, so this
        // track renders on the trunk.
        channel.input = Some(0);
        channel.monitor = true;
    });
    let source = track(&mut mixer, "source", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("drums"));
    });
    track(&mut mixer, "follower", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("fm_percussion"));
        // ⚠ A note route: source and follower share the plan's note bus, so
        // both render on the trunk.
        channel.notes_from = Some(source);
    });
    // ⛔ TASK-424: keyed by a lane, and keyed by the trunk.
    let kick = mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "kick")
        .map(|channel| channel.id);
    let input = mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "input")
        .map(|channel| channel.id);
    track(&mut mixer, "pumped", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("fm_percussion"));
        channel.chain = vec![stock("bus_compressor"), stock("ducker"), stock("de_esser")];
        channel.key_from = kick;
        channel.sends = vec![wavelyne_audio::mixer::Send {
            to: effects,
            gain_db: -9.0,
            pre_fader: false,
        }];
    });
    track(&mut mixer, "ducked by the input", &|channel, at| {
        channel.notes = Some(at);
        channel.instrument = Some(stock("drums"));
        channel.chain = vec![stock("bus_compressor"), stock("ducker")];
        channel.key_from = input;
    });
    if let Some(bus) = mixer.get_mut(effects) {
        bus.chain = vec![stock("reverb")];
    }
    if let Some(bus) = mixer.get_mut(drums) {
        bus.chain = vec![stock("bus_compressor")];
    }
    mixer
}

/// Every stream's part: a chord on each half beat, held most of it.
fn the_parts(total_frames: u64) -> Arc<NoteBank> {
    let bank = NoteBank::new(STREAMS);
    let half_beat = 12_000 * SUBTICKS_PER_FRAME;
    for stream in 0..STREAMS {
        let root = 36 + u8::try_from(stream * 3 % 24).unwrap_or(0);
        let chord = [root, root + 4, root + 7, root + 12];
        let mut events = Vec::new();
        let mut at = u64::try_from(stream).unwrap_or(0) * 997 * SUBTICKS_PER_FRAME;
        while at < total_frames * SUBTICKS_PER_FRAME {
            for note in chord {
                events.push(NoteEvent::on(at, note, 100));
            }
            for note in chord {
                events.push(NoteEvent::off(at + half_beat * 3 / 4, note));
            }
            at += half_beat;
        }
        if let Some(ring) = bank.ring(stream) {
            assert_eq!(
                ring.push(&events),
                events.len(),
                "the ring could not hold the part"
            );
        }
    }
    Arc::new(bank)
}

/// ⚠ A clip's samples, by frame: the same in every render.
fn clip_sample(frame: u64, lane: u64) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let phase = (frame * (3 + lane)) as f32 * 0.013;
    0.3 * phase.sin()
}

/// What one render produced: every output sample and every meter reading, as
/// bits.
struct Rendered {
    output: Vec<u32>,
    meters: Vec<u32>,
}

/// ⛔ Renders the session through `plan`, block by block at `lengths`.
fn render(mut plan: RenderPlan, pool: Option<Arc<RenderPool>>, lengths: &[usize]) -> Rendered {
    let total: usize = lengths.iter().sum();
    let total_frames = u64::try_from(total).unwrap_or(u64::MAX);
    let notes = the_parts(total_frames);
    let players = Arc::new(PlayerBank::new(STREAMS));
    plan.set_notes(Arc::clone(&notes));
    plan.set_players(Arc::clone(&players));
    let gate = pool.clone();
    plan.set_pool(pool);
    plan.set_rolling(true);
    let meters = Meters::new(STREAMS + 4);
    let mut rendered = Rendered {
        output: Vec::with_capacity(total * 2),
        meters: Vec::new(),
    };
    let mut fed = 0_u64;
    let mut at = 0_u64;
    for (index, &frames) in lengths.iter().enumerate() {
        // ⛔ **The heavy-block gate both ways, in one render**: every third
        // block is "light" and stays on this thread, the rest wake the pool —
        // and a block either way must be the same bits.
        if let Some(gate) = &gate {
            gate.set_engage(if index % 3 == 2 { f64::INFINITY } else { 0.0 });
        }
        // ⚠ The clip's ring kept ahead of the playhead, identically each time.
        if let Some(ring) = players.ring(5) {
            while fed < at + 9_000 {
                let pair = [clip_sample(fed, 0), clip_sample(fed, 1)];
                if ring.push(&pair) < 2 {
                    break;
                }
                fed += 1;
            }
        }
        let input: Vec<f32> = (0..frames)
            .map(|frame| clip_sample(at + frame as u64, 7))
            .collect();
        let mut output = vec![0.0_f32; frames * 2];
        let from = at * SUBTICKS_PER_FRAME;
        plan.set_span(from, from + frames as u64 * SUBTICKS_PER_FRAME);
        let done = plan.process(
            &input,
            1,
            &mut output,
            2,
            frames,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        assert_eq!(done, frames, "a block of {frames} was clamped");
        rendered
            .output
            .extend(output.iter().map(|sample| sample.to_bits()));
        for slot in 0..STREAMS + 4 {
            let reading = meters.drain(slot);
            rendered.meters.extend([
                reading.peak.to_bits(),
                reading.rms.to_bits(),
                u32::from(reading.clipped),
            ]);
        }
        at += frames as u64;
    }
    rendered
}

/// ⚠ Where two renders first part, as a sentence a failure can act on.
fn first_difference(
    name: &str,
    lengths: &[usize],
    reference: &Rendered,
    other: &Rendered,
) -> Option<String> {
    if let Some(at) = reference
        .output
        .iter()
        .zip(&other.output)
        .position(|(a, b)| a != b)
    {
        let mut frame = at / 2;
        let mut block = 0;
        for &frames in lengths {
            if frame < frames {
                break;
            }
            frame -= frames;
            block += 1;
        }
        return Some(format!(
            "{name}: sample {at} differs — frame {frame} of the block of {} frames (block {block}): \
             {} against {}",
            lengths.get(block).copied().unwrap_or(0),
            f32::from_bits(other.output[at]),
            f32::from_bits(reference.output[at]),
        ));
    }
    if reference.output.len() != other.output.len() {
        return Some(format!("{name}: rendered a different length"));
    }
    if reference.meters != other.meters {
        return Some(format!("{name}: a meter read differently"));
    }
    None
}

/// ⛔⛔ **THE COMPARISON** — the session (`synth` or light) rendered the five
/// ways at `lengths`, every one held to the one pass bit for bit.
fn the_renders_agree(synth: bool, lengths: &[usize]) {
    let mixer = the_session(synth);
    let build = |laned: bool| -> RenderPlan {
        let built = if laned {
            mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices)
        } else {
            mixer.to_graph_in_one_pass(MAX_BLOCK_FRAMES, &mut NoVoices)
        };
        match built {
            Ok(plan) => plan,
            Err(error) => panic!("the session did not build: {error:?}"),
        }
    };

    // ⛔ The guard every real renderer holds — and a worker must render in it
    // too, or a tail decaying through the subnormals parts the renders.
    let _flush = wavelyne_audio::denormal::Guard::new();

    let one_pass = build(false);
    assert_eq!(one_pass.lane_count(), 0, "the one pass has a lane in it");
    let reference = render(one_pass, None, lengths);
    let peak = reference
        .output
        .iter()
        .map(|bits| f32::from_bits(*bits).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        peak > 0.01,
        "⛔ the session rendered silence ({peak}): nothing to compare"
    );

    let laned = build(true);
    // ⛔ lead, arp, kick, ride, late, clip; both halves of the pumped track and
    // the first half of the one ducked by the input; the drums bus and the
    // effects bus (TASK-424) — and not the input, the source, the follower,
    // the second half of the one the input ducks, or the master, which hears
    // the trunk's tracks. ⚠ A half, never more: the pumped track's Bus
    // Compressor, Ducker and De-Esser all take its one key since M12, and a
    // channel splits once, at the first (13 here was each splitting again).
    assert_eq!(
        laned.lane_count(),
        11,
        "⛔ the session's lanes are not the eleven that can render apart"
    );
    let mut parted: Vec<String> = Vec::new();
    // ⚠ The one-thread path: every lane rendered on this thread.
    if let Some(difference) = first_difference(
        "lanes, no pool",
        lengths,
        &reference,
        &render(laned, None, lengths),
    ) {
        parted.push(difference);
    }
    for workers in [1, 3, 7] {
        let pool = Arc::new(RenderPool::with(PoolOptions {
            workers,
            ..PoolOptions::default()
        }));
        let rendered = render(build(true), Some(Arc::clone(&pool)), lengths);
        assert!(
            pool.lanes_on_workers() > 0,
            "⛔ a pool of {workers} rendered no lane on a worker — the calling thread did \
             everything, and this comparison proved nothing about threads"
        );
        assert!(
            pool.blocks_here() > 0,
            "⛔ the gate never kept a block on the calling thread, so its other side went \
             unchecked"
        );
        if let Some(difference) = first_difference(
            &format!("a pool of {workers}"),
            lengths,
            &reference,
            &rendered,
        ) {
            parted.push(difference);
        }
    }
    assert!(
        parted.is_empty(),
        "⛔ the renders parted from the one pass:\n  {}",
        parted.join("\n  ")
    );
}

/// ⛔ The gate's: the light session at the spread of lengths — seconds.
#[test]
fn the_pooled_render_is_the_one_pass_render_bit_for_bit() {
    the_renders_agree(false, &spread());
}

/// ⛔ By hand, before a phase gate: the factory synth, every length to 512.
#[test]
#[ignore = "the exhaustive sweep, minutes in the test profile — run by hand with --ignored (see the module header)"]
fn the_pooled_render_is_the_one_pass_render_bit_for_bit_at_every_length_from_1_to_512() {
    the_renders_agree(true, &every_length());
}

/// ⛔⛔ **A LIGHT BLOCK WAKES NO WORKER; A HEAVY ONE DOES** — TASK-384A's gate,
/// `PoolOptions::engage`.
///
/// ▶ A worker spins for the next block's lanes (`pool.rs`), which costs a
/// core per worker while it does. So a block whose lanes cost under
/// `engage` of it — a stopped transport, a small session — renders here and
/// wakes nobody. ⚠ The gate's own decision, held here with an `engage` no
/// block reaches and then one every block does, so it holds on any machine
/// however busy: what a block costs is wall-clock time, and a block
/// preempted on a loaded machine measures heavy (the M3 closeout's `ci:linux`,
/// two runs sharing the cores, 2026-10-31: three lanes went to the workers).
/// The default gate on a light session is the timing test below, run alone.
#[test]
fn a_light_block_wakes_no_worker_and_a_heavy_one_does() {
    let mut plan = two_clip_lanes();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let mut at = 0_u64;

    // ⚠ A gate no block's cost reaches: every block is light.
    pool.set_engage(f64::INFINITY);
    for _ in 0..40 {
        one_block(&mut plan, &mut at, 1_024, &meters);
    }
    assert_eq!(
        pool.lanes_on_workers(),
        0,
        "⛔ a light block woke the pool — its workers spin a core each for nothing"
    );
    assert_eq!(pool.blocks_here(), 40, "the gate did not weigh every block");

    // ⚠ And the same session, held to a gate that calls everything heavy.
    pool.set_engage(1e-12);
    for _ in 0..10 {
        one_block(&mut plan, &mut at, 1_024, &meters);
    }
    // ⛔ The gate's DECISION, which holds however busy the machine is: no heavy block was kept
    // on the calling thread.
    assert_eq!(
        pool.blocks_here(),
        40,
        "⛔ the gate kept a heavy block on the calling thread"
    );
    // ⛔ And a worker really renders one. ⚠ Not within ten blocks: a heavy block's lanes go to the
    // queue, and the calling thread takes back any lane no worker has picked up yet, so on a loaded
    // machine (two CI runs sharing the cores: 2026-10-31's ci:linux, 2026-11-03's ci:local and
    // 2026-11-09's ci:linux) the caller can render all of them before a descheduled worker wakes.
    // A pool whose workers never take a lane still fails here; one that is merely late does not.
    for _ in 0..2_000 {
        if pool.lanes_on_workers() > 0 {
            break;
        }
        one_block(&mut plan, &mut at, 1_024, &meters);
    }
    assert!(
        pool.lanes_on_workers() > 0,
        "⛔ a heavy block did not wake the pool in 2 010 blocks"
    );
}

/// ⛔⛔ **A LIGHT SESSION IS LIGHT BY WHAT IT COSTS** — the default gate, by
/// its measured cost. ⚠ Two audio tracks with one effect each, in blocks of
/// 1,024 frames (a 21 ms block, a 5 ms threshold): light by a wide margin on
/// a quiet machine. ⛔ A timing test, so it is `#[ignore]`d and run alone: on
/// a loaded machine a preempted block measures heavy and wakes the pool for
/// a block (the same bits, a worker spinning briefly).
/// `cargo test -p wavelyne-audio --test tracks_render_across_cores -- --ignored a_light_session`.
#[test]
#[ignore = "a timing test, run alone on a quiet machine (TASK-384A); see the comment above"]
fn a_light_session_is_light_by_what_it_costs() {
    let mut plan = two_clip_lanes();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let mut at = 0_u64;
    for _ in 0..40 {
        one_block(&mut plan, &mut at, 1_024, &meters);
    }
    assert_eq!(
        pool.lanes_on_workers(),
        0,
        "⛔ a light block woke the pool — its workers spin a core each for nothing"
    );
    assert_eq!(pool.blocks_here(), 40, "the gate did not weigh every block");
}

/// ⛔⛔ **BLOCKS FURTHER APART THAN THE SPIN KEEP NO WORKER SPINNING BETWEEN
/// THEM** — TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and
/// hogging the ram and cpu usage"*).
///
/// ▶ Measured on the release build, 2026-11-16: eight tracks, the transport
/// stopped, the device's own period 10 ms. Each of the seven workers spun its
/// 3 ms after every block and then parked, 7 ms before the next one: never
/// once reaching it, and 246 % of a core for it. The spin exists to be awake
/// when the next block lands (a 128-frame block comes inside it); one that
/// ends with nothing bought nothing.
///
/// ⚠ Held by the count of spins that ended with nothing
/// ([`RenderPool::idle_spins`]): a worker may pay one to learn the blocks are
/// far apart, and one more whenever a block does come inside its spin again.
/// Forty blocks, each a spin and a half apart.
#[test]
fn blocks_further_apart_than_the_spin_keep_no_worker_spinning() {
    const BLOCKS: u64 = 40;
    let spin = Duration::from_millis(4);
    let mut plan = two_clip_lanes();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        spin,
        // ⚠ Every block heavy: the pool is woken for each.
        engage: 1e-12,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let mut at = 0_u64;
    for _ in 0..BLOCKS {
        one_block(&mut plan, &mut at, 1_024, &meters);
        // ⚠ The device's period: longer than the spin, so no spin reaches the next block.
        std::thread::sleep(spin + spin / 2);
    }
    // ⚠ The workers' last spins, let run out before they are counted.
    std::thread::sleep(spin * 3);
    let wasted = pool.idle_spins();
    assert!(
        wasted <= 4,
        "⛔ {wasted} spins ended with nothing over {BLOCKS} blocks further apart than the spin: \
         a worker spins a core for each (at most one each to learn it, and one more to be sure)"
    );
}

/// ⛔ **And blocks that come inside the spin are still spun for** — the reason
/// the spin exists (`pool.rs`' header: a parked worker wakes too late to help).
/// Back to back, as an export renders and as a 128-frame device plays: a worker
/// that has rendered a lane is awake for the next block's.
#[test]
fn blocks_inside_the_spin_are_still_spun_for() {
    let mut plan = two_clip_lanes();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        spin: Duration::from_millis(50),
        engage: 1e-12,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let mut at = 0_u64;
    // ⚠ Far apart first, so the workers have learned to park at once.
    for _ in 0..4 {
        one_block(&mut plan, &mut at, 1_024, &meters);
        std::thread::sleep(Duration::from_millis(80));
    }
    let before = pool.lanes_on_workers();
    // ⛔ Then back to back. A worker that parked for good would be woken a block late every
    // block, and the calling thread would render nearly every lane itself.
    for _ in 0..4_000 {
        one_block(&mut plan, &mut at, 1_024, &meters);
    }
    let on_workers = pool.lanes_on_workers() - before;
    assert!(
        on_workers >= 1_000,
        "⛔ only {on_workers} of 8 000 lanes went to a worker with the blocks back to back: \
         the workers are no longer awake for the next block"
    );
}

/// ⚠ `blocks` blocks of 1,024 frames through `plan`, each a spin and a half after
/// the last: a device whose period no spin reaches.
fn blocks_far_apart(plan: &mut RenderPlan, at: &mut u64, blocks: u64, spin: Duration) {
    let meters = Meters::new(4);
    for _ in 0..blocks {
        one_block(plan, at, 1_024, &meters);
        std::thread::sleep(spin + spin / 2);
    }
}

/// ⛔⛔ **A BLOCK WITH NOTHING MORE TO SEND IS NOT SPUN THROUGH** — TASK-679D.
///
/// ▶ Measured on the release build, 2026-11-16: eight tracks playing, the
/// device's period 10 ms. Every lane went out in the block's one wave; each
/// worker rendered its own in a fraction of the block and then looked for
/// another until the block ended — the slowest lane's time, on eight threads:
/// 107 % of a core, where the audio thread's own blocks took 15 % of theirs.
/// A block says how many lanes it still holds back (`RenderPool::expect`); with
/// none, a worker rests as it does between two blocks, and where the blocks
/// come further apart than the spin that is parked at once.
///
/// ⚠ Held by how long workers looked for a lane inside a block
/// ([`RenderPool::block_looks`]) once they have learned the blocks are far
/// apart: not at all.
#[test]
fn a_block_with_nothing_more_to_send_is_not_spun_through() {
    let spin = Duration::from_millis(4);
    let mut plan = two_clip_lanes();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        spin,
        engage: 1e-12,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let mut at = 0_u64;
    // ⚠ First the blocks a worker learns from, and its last spin let run out.
    blocks_far_apart(&mut plan, &mut at, 8, spin);
    std::thread::sleep(spin * 3);
    let before = pool.block_looks();
    blocks_far_apart(&mut plan, &mut at, 40, spin);
    let looked = pool.block_looks() - before;
    assert_eq!(
        looked, 0,
        "⛔ workers looked for a lane {looked} × 64 times inside 40 blocks that had nothing more \
         to send: a core each, for the rest of every block"
    );
    assert!(
        pool.lanes_on_workers() > 0,
        "no lane went to a worker, so this measured nothing"
    );
}

/// ⛔ **And a block that still holds a lane back is looked through, as ever**: its next wave
/// is microseconds away (TASK-424), and a worker that parked would take it a wake-up late.
#[test]
fn a_block_that_holds_a_lane_back_is_still_spun_for() {
    let spin = Duration::from_millis(4);
    let mut plan = a_session_of_waves();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        spin,
        engage: 1e-12,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let mut at = 0_u64;
    blocks_far_apart(&mut plan, &mut at, 8, spin);
    std::thread::sleep(spin * 3);
    let before = pool.block_looks();
    blocks_far_apart(&mut plan, &mut at, 40, spin);
    assert!(
        pool.block_looks() > before,
        "⛔ no worker looked for the lane a block held back: the second wave is taken late"
    );
}

/// The gate's own session (`the_session`), built with its lanes: a drums bus and an effects
/// bus that wait for their tracks, and a track keyed by another — blocks of more than one wave.
fn a_session_of_waves() -> RenderPlan {
    match the_session(false).to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the session did not build: {error:?}"),
    }
}

/// The two clip tracks of the gate's tests: two lanes, each a player and an
/// effect.
fn two_clip_lanes() -> RenderPlan {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    for at in 0..2_u32 {
        let id = mixer.add(ChannelKind::Track, format!("clip {at}"));
        if let Some(channel) = mixer.get_mut(id) {
            channel.player = Some(at);
            channel.chain = vec![stock("de_esser")];
        }
    }
    let plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the session did not build: {error:?}"),
    };
    assert_eq!(plan.lane_count(), 2, "the two clip tracks are not lanes");
    plan
}

/// ⚠ One block of `frames` through `plan`, the span moving on with it.
fn one_block(plan: &mut RenderPlan, at: &mut u64, frames: usize, meters: &Meters) {
    let input = vec![0.0_f32; frames];
    let mut output = vec![0.0_f32; frames * 2];
    let span = frames as u64 * SUBTICKS_PER_FRAME;
    plan.set_span(*at, *at + span);
    *at += span;
    plan.process(
        &input,
        1,
        &mut output,
        2,
        frames,
        meters,
        &wavelyne_audio::taps::Taps::none(),
    );
}

/// ⛔⛔ **A SHORT SPAN DOES NOT MAKE THE NEXT LONG ONE LIGHT** — R3-4, the M3
/// review of 2026-10-31.
///
/// ▶ The gate held the lanes' cost over the LAST span against a share of THIS
/// one. A loop wrap splits a callback into two spans anywhere, and a one-frame
/// span costs next to nothing — so the long span after it read as light and
/// rendered on one thread, late, in a session that needs the pool: a click at
/// about a third of a loop's wraps. ⛔ The cost is kept per frame now, and a
/// span is weighed by what its own frames will cost.
///
/// ⚠ **The threshold is this machine's own**: a 1,024-frame block is called
/// heavy at 32 one-frame blocks' worth of its lanes, measured here first — so
/// a one-frame span's lanes cost a 32nd of the threshold the old gate held the
/// next block to, and 32 times what the new one holds each of its frames to.
#[test]
fn a_short_span_does_not_make_the_next_long_one_light() {
    let meters = Meters::new(4);
    let mut at = 0_u64;
    // ⚠ What a one-frame block costs here, the lanes rendered on this thread.
    let mut alone = two_clip_lanes();
    alone.set_rolling(true);
    let mut walls: Vec<f64> = (0..65)
        .map(|_| {
            let started = std::time::Instant::now();
            one_block(&mut alone, &mut at, 1, &meters);
            started.elapsed().as_secs_f64()
        })
        .collect();
    walls.sort_by(f64::total_cmp);
    let one_frame = walls[walls.len() / 2];
    let long_block = 1_024.0 / RATE;

    let mut plan = two_clip_lanes();
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        engage: 32.0 * one_frame / long_block,
        ..PoolOptions::default()
    }));
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    let mut at = 0_u64;
    for _ in 0..4 {
        one_block(&mut plan, &mut at, 1_024, &meters);
    }
    let mut light = 0;
    for _ in 0..20 {
        one_block(&mut plan, &mut at, 1_024, &meters);
        // ⚠ The wrap: a span one frame long.
        one_block(&mut plan, &mut at, 1, &meters);
        let before = pool.blocks_here();
        one_block(&mut plan, &mut at, 1_024, &meters);
        light += pool.blocks_here() - before;
    }
    assert_eq!(
        light, 0,
        "⛔ {light} of 20 long spans after a one-frame span rendered on one thread — the \
         short span's cost judged the long one (a one-frame block here costs {one_frame:e} s)"
    );
}

// ── A panic on the calling thread — S3-1 ─────────────────────────────────────

/// The key of the plugin that panics on the trunk.
const PANICKY: [u8; 16] = [9; 16];

/// ⛔ **A hosted device on the trunk that panics when told to** — the calling
/// thread's half of a block, after the pool was claimed and the lanes sent.
struct Panicky {
    armed: Arc<std::sync::atomic::AtomicBool>,
}

impl wavelyne_audio::rack::ForeignDevice for Panicky {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[wavelyne_dsp::device::TimedNote],
        _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        _context: wavelyne_dsp::device::Context,
    ) {
        assert!(
            !self.armed.load(std::sync::atomic::Ordering::Relaxed),
            "the trunk's device panics, as the test asked"
        );
        for sample in samples.iter_mut() {
            *sample *= 0.5;
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Panicky"
    }
}

/// A host that owns the one panicky device.
struct PanickyHost(Arc<std::sync::atomic::AtomicBool>);

impl wavelyne_audio::mixer::Voices for PanickyHost {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn wavelyne_audio::rack::ForeignDevice>> {
        (key == PANICKY).then(|| {
            Box::new(Panicky {
                armed: Arc::clone(&self.0),
            }) as Box<dyn wavelyne_audio::rack::ForeignDevice>
        })
    }
}

/// ⛔⛔ **A PANIC ON THE CALLING THREAD LEAVES THE POOL FREE AND EVERY LANE
/// HOME** — S3-1, the M3 review of 2026-10-31.
///
/// ▶ `RenderPlan::process` claimed the pool, lent each lane the plan's devices
/// and sent it, then ran the trunk; a panic there (or in a lane the calling
/// thread rendered) unwound with the claim still held, the lanes on the
/// workers' done queue and the plan's rack slots vacant. The pool is shared by
/// every plan the stream publishes, so every later block failed its claim and
/// rendered on one thread — with no lanes at all to render: their tracks fell
/// silent for good. ⛔ The block brings every lane home and frees the pool
/// before the panic carries on.
///
/// ⚠ **Three renders of one session**: the subject on a pool, its twin with
/// no pool, both panicking on the trunk in the same block, and a calm one that
/// never panics. ⛔ After the panic the subject wakes the pool again and is
/// its twin bit for bit — the pool's recovery is the one-thread path's — and
/// the lanes' own meters are the calm render's: every lane, with its devices,
/// came home to its place. ⚠ The mix itself is not the calm one's for the
/// block after the panic: the trunk stopped where it panicked, and a hosted
/// device answers a block behind. That is the panic's, not the pool's.
#[test]
fn a_panic_on_the_calling_thread_leaves_the_pool_free_and_every_lane_home() {
    const FRAMES: usize = 256;
    const BLOCKS: usize = 24;
    const PANICS_AT: usize = 6;
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let mut lanes = Vec::new();
    for (at, sound) in ["drums", "fm_percussion"].into_iter().enumerate() {
        let id = mixer.add(ChannelKind::Track, sound);
        lanes.push(id.0 as usize);
        if let Some(channel) = mixer.get_mut(id) {
            channel.notes = Some(u32::try_from(at).unwrap_or(0));
            channel.instrument = Some(stock(sound));
        }
    }
    // ⚠ A monitored input with a hosted device: the trunk, by both rules.
    let input = mixer.add(ChannelKind::Track, "input");
    if let Some(channel) = mixer.get_mut(input) {
        channel.input = Some(0);
        channel.monitor = true;
        channel.chain = vec![wavelyne_audio::mixer::HostedSlot {
            key: PANICKY,
            name: "Panicky".to_owned(),
            latency: 0,
        }
        .into()];
    }
    let total = u64::try_from(FRAMES * BLOCKS).unwrap_or(u64::MAX);
    let build = |armed: &Arc<std::sync::atomic::AtomicBool>| {
        let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut PanickyHost(Arc::clone(armed))) {
            Ok(plan) => plan,
            Err(error) => panic!("the session did not build: {error:?}"),
        };
        plan.set_notes(the_parts(total));
        plan.set_rolling(true);
        plan
    };
    let flags: [Arc<std::sync::atomic::AtomicBool>; 3] = Default::default();
    let mut calm = build(&flags[0]);
    let mut twin = build(&flags[1]);
    let mut subject = build(&flags[2]);
    assert_eq!(
        subject.lane_count(),
        2,
        "the two instrument tracks are not lanes"
    );
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 2,
        engage: 0.0,
        ..PoolOptions::default()
    }));
    subject.set_pool(Some(Arc::clone(&pool)));

    let _flush = wavelyne_audio::denormal::Guard::new();
    let meters: [Meters; 3] = [Meters::new(8), Meters::new(8), Meters::new(8)];
    // ⚠ One block: the output and every meter, as bits.
    let render = |plan: &mut RenderPlan, block: usize, meters: &Meters| -> (Vec<u32>, Vec<u32>) {
        let at = u64::try_from(block * FRAMES).unwrap_or(0);
        let input: Vec<f32> = (0..FRAMES)
            .map(|frame| clip_sample(at + frame as u64, 3))
            .collect();
        let mut output = vec![0.0_f32; FRAMES * 2];
        plan.set_span(
            at * SUBTICKS_PER_FRAME,
            (at + FRAMES as u64) * SUBTICKS_PER_FRAME,
        );
        plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        let read = (0..8)
            .flat_map(|slot| {
                let reading = meters.drain(slot);
                [reading.peak.to_bits(), reading.rms.to_bits()]
            })
            .collect();
        (output.iter().map(|sample| sample.to_bits()).collect(), read)
    };
    let lane_meters = |read: &[u32]| -> Vec<u32> {
        lanes
            .iter()
            .flat_map(|slot| read[2 * slot..2 * slot + 2].to_vec())
            .collect()
    };

    let mut heard = 0.0_f32;
    let mut on_workers = 0;
    for block in 0..BLOCKS {
        let (_, quiet) = render(&mut calm, block, &meters[0]);
        if block == PANICS_AT {
            for (plan, flag, read) in [
                (&mut twin, &flags[1], &meters[1]),
                (&mut subject, &flags[2], &meters[2]),
            ] {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    render(plan, block, read)
                }));
                flag.store(false, std::sync::atomic::Ordering::Relaxed);
                assert!(caught.is_err(), "the trunk's device did not panic");
                for slot in 0..8 {
                    let _ = read.drain(slot);
                }
            }
            continue;
        }
        let (expected, _) = render(&mut twin, block, &meters[1]);
        if block == PANICS_AT + 1 {
            on_workers = pool.lanes_on_workers();
        }
        let (got, read) = render(&mut subject, block, &meters[2]);
        let parted = got
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .map(|at| (at, f32::from_bits(got[at]), f32::from_bits(expected[at])));
        assert!(
            parted.is_none(),
            "⛔⛔ block {block} on the pool is not the render without one — a lane or its \
             devices never came home (sample, got, wanted): {parted:?}"
        );
        assert_eq!(
            lane_meters(&read),
            lane_meters(&quiet),
            "⛔⛔ block {block}: a lane's own meter is not the calm render's — its devices are \
             not where they were"
        );
        if block > PANICS_AT {
            heard = lane_meters(&read)
                .iter()
                .map(|bits| f32::from_bits(*bits))
                .fold(heard, f32::max);
        }
    }
    // ⚠ Over the blocks after the panic, not each one: a worker parked while
    // the panic unwound wakes a block late, and the calling thread may take
    // every lane of the block that wakes it. ⚠ On GitHub's shared macOS runner
    // it took every lane of all seventeen (run 47977809415), so the subject
    // renders on, up to ten seconds, until one lands on a worker: a claim never
    // released never lets one, however long it runs.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut block = BLOCKS;
    while pool.lanes_on_workers() <= on_workers && std::time::Instant::now() < deadline {
        let _ = render(&mut subject, block, &meters[2]);
        block += 1;
    }
    assert!(
        pool.lanes_on_workers() > on_workers,
        "⛔⛔ no block after the panic rendered a lane on the pool — the claim was never \
         released"
    );
    assert!(
        heard > 0.01,
        "⛔ the lanes rendered silence ({heard}): the comparison proved nothing"
    );
}

/// ⛔⛔ **EVERY WORKER IS IN THE SYSTEM'S AUDIO CLASS** — TASK-679D (the owner,
/// 2026-11-16: *"Yes, Pro Audio class"*). A worker parks between blocks it
/// cannot spin to, so it must be woken on time: on Windows each joins the
/// *Pro Audio* class as it starts (`wavelyne_audio::priority`). ⚠ Where there
/// is no door yet (macOS, Linux) none is, and the pool says so rather than
/// claiming it.
#[test]
fn every_worker_is_in_the_audio_class() {
    let pool = RenderPool::with(PoolOptions {
        workers: 3,
        ..PoolOptions::default()
    });
    let mut joined = None;
    for _ in 0..2_000 {
        joined = pool.workers_in_class();
        if joined.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let wanted = if cfg!(windows) { 3 } else { 0 };
    assert_eq!(
        joined,
        Some(wanted),
        "⛔ the workers that started are not all in the audio class"
    );
}
