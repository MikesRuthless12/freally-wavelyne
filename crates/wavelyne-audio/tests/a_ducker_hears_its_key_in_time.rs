//! ⛔⛔ **WAVELYNE DUCKER HEARS ANOTHER TRACK ON ITS SIDECHAIN — IN TIME** —
//! TASK-416, FR-124.
//!
//! # What was missing
//!
//! A track's key (`Channel::key_from`, TASK-361H) reached a hosted plugin's
//! side-chain input and **no stock device's**: `StockDevice` had no second
//! input, and the graph keyed only a `ForeignDevice`. So Freally Handscore's
//! ducker, in the tree since Phase M1, could duck a bass under nothing.
//!
//! # Why every gate here is a null
//!
//! ⛔ **FR-124's own test: PDC kept across the key.** The key track may carry a
//! latent device and the ducked track another before the ducker; each moves its
//! own sound later. Levelled, the ducker hears exactly what it would with no
//! latency anywhere — the same signal and the same key, sample for sample — so
//! the latent rig's output is the plain rig's, **later by the latest path and
//! otherwise identical**. Anything out of step moves the duck against the
//! sound it ducks, and the difference is a residual the size of the duck.
//!
//! ⚠ The latent devices are pure delays standing in for plugins
//! (`a_keyed_plugin_hears_its_key_in_time.rs`'s), so the null is exact; the
//! ducker is the real one, `Wavelyne Ducker`, built through the one door.

use std::collections::VecDeque;

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{
    ChainSlot, ChannelId, ChannelKind, HostedSlot, Mixer, StockSlot, Voices,
};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_dsp::device::{Context, TimedNote};

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// One block of frames.
const FRAMES: usize = 128;

/// How many blocks a render runs: past two of the input's bursts and every
/// delay below.
const BLOCKS: usize = 400;

/// ⛔ **The noise floor.** The two paths are the same samples through the same
/// arithmetic, so the null is exact; the floor keeps a rounding a later change
/// introduces from reading as a misalignment.
const FLOOR: f32 = 1e-6;

/// A latent plugin on the key track: 480 frames, ten milliseconds.
const LATE_BEAT: [u8; 16] = [4; 16];
/// A latent plugin on the ducked track, before the ducker: 300 frames.
const LATE_BASS: [u8; 16] = [5; 16];
/// ⛔ The sabotage: 480 frames of delay on the key track that it does NOT
/// declare, so nothing can level it.
const HIDDEN_BEAT: [u8; 16] = [6; 16];
/// The dry copy's polarity flip.
const INVERTER: [u8; 16] = [9; 16];

/// What `LATE_BEAT` and `HIDDEN_BEAT` delay by.
const BEAT_DELAY: u32 = 480;
/// What `LATE_BASS` delays by.
const BASS_DELAY: u32 = 300;

/// ⛔ **A plugin that delays its signal by `frames`**, declaring `declared`.
struct Late {
    declared: u32,
    /// One line per lane, primed with silence.
    lines: [VecDeque<f64>; 2],
}

impl Late {
    fn new(frames: u32, declared: u32) -> Self {
        let line = || VecDeque::from(vec![0.0; frames as usize]);
        Self {
            declared,
            lines: [line(), line()],
        }
    }
}

impl ForeignDevice for Late {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        let frames = samples.len() / 2;
        for (lane, line) in self.lines.iter_mut().enumerate() {
            for frame in 0..frames {
                let at = lane * frames + frame;
                line.push_back(samples[at]);
                samples[at] = line.pop_front().unwrap_or(0.0);
            }
        }
    }

    fn latency_samples(&self) -> u32 {
        self.declared
    }

    fn name(&self) -> &str {
        "Late"
    }
}

/// ⛔ **The dry copy's polarity flip**, with no delay of its own.
struct Invert;

impl ForeignDevice for Invert {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        for sample in samples.iter_mut() {
            *sample = -*sample;
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Invert"
    }
}

/// Every stand-in plugin above, by key.
struct Rack;

impl Voices for Rack {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            LATE_BEAT => Some(Box::new(Late::new(BEAT_DELAY, BEAT_DELAY))),
            LATE_BASS => Some(Box::new(Late::new(BASS_DELAY, BASS_DELAY))),
            HIDDEN_BEAT => Some(Box::new(Late::new(BEAT_DELAY, 0))),
            INVERTER => Some(Box::new(Invert)),
            _ => None,
        }
    }
}

/// A hosted stand-in.
fn hosted(key: [u8; 16]) -> ChainSlot {
    HostedSlot {
        key,
        name: "Plugin".to_owned(),
        latency: 0,
    }
    .into()
}

/// ⛔ `Wavelyne Ducker`, at `depth_db` and its other defaults.
fn ducker(depth_db: f64) -> ChainSlot {
    StockSlot {
        type_id: "ducker".to_owned(),
        params: vec![depth_db],
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()
}

/// A track hearing the live input, with `chain` on it.
fn listening(mixer: &mut Mixer, name: &str, chain: Vec<ChainSlot>) -> ChannelId {
    let id = mixer.add(ChannelKind::Track, name);
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the channel that was just added is not there");
    };
    // ⚠ The capture node exists only for a monitoring track — without it
    // every strip is silence and a null of silences proves nothing.
    strip.input = Some(0);
    strip.monitor = true;
    strip.chain = chain;
    id
}

/// ⛔ **The key rig**: a MUTED beat (the ghost kick) carrying `beat`, and a
/// bass carrying `bass` — the ducker among it — keyed from the beat when
/// `keyed`. Only the bass reaches the master.
fn key_rig(beat: Vec<ChainSlot>, bass: Vec<ChainSlot>, keyed: bool) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let beat_id = listening(&mut mixer, "Beat", beat);
    let bass_id = listening(&mut mixer, "Bass", bass);
    if let Some(strip) = mixer.get_mut(beat_id) {
        strip.mute = true;
    }
    if keyed {
        if let Some(strip) = mixer.get_mut(bass_id) {
            strip.key_from = Some(beat_id);
        }
    }
    mixer
}

/// How often a burst comes, in frames: every half second.
const EVERY: usize = 24_000;
/// How long a burst lasts, in frames: 50 ms.
const BURST: usize = 2_400;

/// ⛔ **Input frame `n`**: a sawtooth that is loud (−4 dBFS peaks) for the first
/// 50 ms of every half second and quiet (−40 dBFS) for the rest — so the duck
/// comes and goes, and a duck out of step with the bursts is a difference.
fn bursts(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let saw = 2.0 * ((n % 97) as f32 / 97.0) - 1.0;
    if n % EVERY < BURST {
        0.6 * saw
    } else {
        0.01 * saw
    }
}

/// Renders the bursts through `mixer` and answers the left output.
fn render(mixer: &Mixer) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut Rack) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let mut out = Vec::with_capacity(BLOCKS * FRAMES);
    for block in 0..BLOCKS {
        let input: Vec<f32> = (block * FRAMES..(block + 1) * FRAMES).map(bursts).collect();
        let mut output = vec![0.0_f32; FRAMES * 2];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        assert_eq!(rendered, FRAMES, "the plan rendered a short block");
        out.extend((0..FRAMES).map(|frame| output[frame * 2]));
    }
    out
}

/// The loudest sample of a render.
fn peak(signal: &[f32]) -> f32 {
    signal
        .iter()
        .fold(0.0_f32, |worst, sample| worst.max(sample.abs()))
}

/// The first frame where a render that should be silence is not.
fn first_residual(signal: &[f32]) -> Option<(usize, f32)> {
    signal
        .iter()
        .copied()
        .enumerate()
        .find(|(_, sample)| sample.abs() > FLOOR)
}

/// ⛔ **Where `late` stops being `plain` played `by` frames later**, if it does
/// — and silence before `by`, where nothing has arrived yet.
fn first_departure(late: &[f32], plain: &[f32], by: usize) -> Option<(usize, f32)> {
    if let Some((at, sample)) = first_residual(&late[..by]) {
        return Some((at, sample));
    }
    late[by..]
        .iter()
        .zip(plain)
        .map(|(late, plain)| late - plain)
        .enumerate()
        .find(|(_, difference)| difference.abs() > FLOOR)
        .map(|(at, difference)| (at + by, difference))
}

/// ⚠ **The rig measures something**: keyed, the ducker turns the bass down
/// under every burst — so the nulls below are about the duck, not about a
/// ducker that never moved.
#[test]
fn the_key_ducks_the_bass() {
    let unkeyed = render(&key_rig(Vec::new(), vec![ducker(12.0)], false));
    let keyed = render(&key_rig(Vec::new(), vec![ducker(12.0)], true));
    // ⚠ −4 dBFS in, through a centred strip's −3 dB pan law.
    assert!(peak(&unkeyed) > 0.3, "the bass rendered silence unkeyed");
    // Under the second burst, well past the attack: 12 dB down, a quarter.
    let window = EVERY + 480..EVERY + BURST - 100;
    let ratio = peak(&keyed[window.clone()]) / peak(&unkeyed[window]);
    assert!(
        (0.2..0.3).contains(&ratio),
        "⛔ keyed from the beat, the bass under a burst was {ratio} of itself — the ducker \
         never heard its key"
    );
    // ⚠ And it lets go between the bursts: within 1 dB once the detector's fall,
    // the hold and the release (about 300 ms in all) are past.
    let after = EVERY + BURST + 14_400..2 * EVERY;
    let back = peak(&keyed[after.clone()]) / peak(&unkeyed[after]);
    assert!(
        back > 0.89,
        "between bursts the bass stayed at {back} of itself"
    );
}

/// ⛔⛔ **A LATE KEY: THE BASS WAITS FOR IT** — and the mix is the plain one,
/// later by the beat's delay and otherwise the same, sample for sample.
#[test]
fn a_key_from_a_late_track_is_met_by_a_delayed_signal() {
    let plain = render(&key_rig(Vec::new(), vec![ducker(12.0)], true));
    let late = render(&key_rig(vec![hosted(LATE_BEAT)], vec![ducker(12.0)], true));
    assert_eq!(
        first_departure(&late, &plain, BEAT_DELAY as usize),
        None,
        "⛔ the beat carries a {BEAT_DELAY}-frame plugin and the ducker did not hear its key \
         in step with the bass"
    );
}

/// ⛔⛔ **A LATE SIGNAL: THE KEY WAITS FOR IT** — the bass's own 300-frame
/// device runs before the ducker.
#[test]
fn a_signal_late_by_its_own_chain_is_met_by_a_delayed_key() {
    let plain = render(&key_rig(Vec::new(), vec![ducker(12.0)], true));
    let late = render(&key_rig(
        Vec::new(),
        vec![hosted(LATE_BASS), ducker(12.0)],
        true,
    ));
    assert_eq!(
        first_departure(&late, &plain, BASS_DELAY as usize),
        None,
        "⛔ the bass's own {BASS_DELAY}-frame device ran before the ducker and its key \
         arrived that much early"
    );
}

/// ⛔⛔ **THE PDC NULL ACROSS THE KEY** — latency on the key path AND on the
/// ducked path: they meet at the later of the two, and the mix is the plain
/// one that much later.
#[test]
fn latency_on_both_paths_still_nulls_across_the_key() {
    let plain = render(&key_rig(Vec::new(), vec![ducker(12.0)], true));
    let late = render(&key_rig(
        vec![hosted(LATE_BEAT)],
        vec![hosted(LATE_BASS), ducker(12.0)],
        true,
    ));
    assert_eq!(
        first_departure(&late, &plain, BEAT_DELAY.max(BASS_DELAY) as usize),
        None,
        "⛔ a {BEAT_DELAY}-frame key and a {BASS_DELAY}-frame signal did not meet at the ducker"
    );
}

/// ⛔ **The null is not blind** — the negative control: 480 frames on the key
/// path that its plugin does NOT declare cannot be levelled, and the duck lands
/// late against the bass. If this passed, the nulls above would prove nothing.
#[test]
fn an_undeclared_delay_on_the_key_path_breaks_the_null() {
    let plain = render(&key_rig(Vec::new(), vec![ducker(12.0)], true));
    let hidden = render(&key_rig(
        vec![hosted(HIDDEN_BEAT)],
        vec![hosted(LATE_BASS), ducker(12.0)],
        true,
    ));
    let by = BASS_DELAY as usize;
    let departure = first_departure(&hidden, &plain, by);
    assert!(
        departure.is_some(),
        "⛔ a key 480 frames out of step nulled against one in step"
    );
    // ⚠ And by the size of a duck, not a rounding: the bass under the burst is
    // whole where it should be ducked, or ducked where it should be whole.
    let largest = hidden[by..]
        .iter()
        .zip(&plain)
        .fold(0.0_f32, |worst, (hidden, plain)| {
            worst.max((hidden - plain).abs())
        });
    assert!(
        largest > 0.1,
        "⛔ a key 480 frames out of step moved the mix by only {largest}"
    );
}

/// ⛔⛔ **AND PDC HOLDS ACROSS THE KEY FOR THE MIX**: the bass held back to
/// meet a late key is later by it, and every other track is levelled to that.
///
/// ▶ The ducker here ducks by 0 dB — keyed, but changing nothing — and a dry
/// copy of the bass sits inverted beside it. A mix that did not count the
/// alignment delay would put the bass behind its own copy by the beat's 480.
#[test]
fn the_bass_held_for_its_key_stays_level_with_the_mix() {
    let mut mixer = key_rig(vec![hosted(LATE_BEAT)], vec![ducker(0.0)], true);
    listening(&mut mixer, "Dry", vec![hosted(INVERTER)]);
    assert_eq!(
        first_residual(&render(&mixer)),
        None,
        "⛔ the bass was held back {BEAT_DELAY} frames to meet its key and the mix did not \
         count it, so the bass no longer lines up with a dry copy of itself"
    );

    // ⚠ The sabotage: without the inversion the two add, which is not silence.
    let mut doubled = key_rig(vec![hosted(LATE_BEAT)], vec![ducker(0.0)], true);
    listening(&mut doubled, "Dry", Vec::new());
    assert!(
        peak(&render(&doubled)) > 0.5,
        "the bass and an uninverted copy cancelled, so the null measures nothing"
    );
}

/// ⛔ **A ducker with no key is the track, untouched and on time** — nothing
/// routed, nothing held back: a late beat named nowhere moves nothing.
#[test]
fn a_ducker_with_no_key_passes_the_track_on_time() {
    let mut mixer = key_rig(vec![hosted(LATE_BEAT)], vec![ducker(12.0)], false);
    listening(&mut mixer, "Dry", vec![hosted(INVERTER)]);
    assert_eq!(
        first_residual(&render(&mixer)),
        None,
        "⛔ an unkeyed ducker changed the bass, or held it back"
    );
}

/// ⛔ **The key track gone: no key, and the bass plays as if unkeyed** — the
/// ducker passes it, rather than the session failing or going quiet.
#[test]
fn a_key_from_a_removed_track_is_no_key() {
    let unkeyed = render(&key_rig(Vec::new(), vec![ducker(12.0)], false));
    let mut mixer = key_rig(Vec::new(), vec![ducker(12.0)], true);
    let beat = mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "Beat")
        .map(|channel| channel.id);
    let Some(beat) = beat else {
        panic!("the beat is not in the rig");
    };
    assert!(mixer.remove(beat));
    let gone = render(&mixer);
    assert_eq!(
        first_departure(&gone, &unkeyed, 0),
        None,
        "⛔ with its key track removed the bass was not the unkeyed bass"
    );
}

/// ⛔ **THE KEY'S SOURCE RENDERS FIRST**, whatever order the channels were
/// added in — the ducked track first here, so only the ordering edge can save
/// it.
#[test]
fn the_key_is_this_blocks_whatever_the_channel_order() {
    let plain = render(&key_rig(Vec::new(), vec![ducker(12.0)], true));
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let bass = listening(&mut mixer, "Bass", vec![ducker(12.0)]);
    let beat = listening(&mut mixer, "Beat", Vec::new());
    if let Some(strip) = mixer.get_mut(beat) {
        strip.mute = true;
    }
    if let Some(strip) = mixer.get_mut(bass) {
        strip.key_from = Some(beat);
    }
    assert_eq!(
        first_departure(&render(&mixer), &plain, 0),
        None,
        "⛔ the bass was rendered before the beat that keys it, so its key is a block late"
    );
}
