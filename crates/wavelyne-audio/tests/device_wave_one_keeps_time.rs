//! ⛔⛔ **DEVICE WAVE 1 KEEPS TIME THROUGH THE REAL GRAPH** — Phase M8 (TASK-442, TASK-446).
//!
//! Two claims only the render graph can prove, each through `Mixer::to_graph` and the plan's
//! own `process`, on the devices built through the one door:
//!
//! - **Wavelyne Kick Carve's lookahead is compensated.** It delays the bass so its cut leads
//!   the kick, declares that delay, and the mix holds every other track to it: keyed but
//!   cutting nothing, the bass nulls against an inverted dry copy of itself on another track.
//! - **Wavelyne Groove moves a clip's note EARLY with no latency.** First in a drum track's
//!   note chain it is handed the clip's notes read ahead, and the snare on two reaches the kit
//!   as many milliseconds early as the feel says — the track declaring no delay at all.

use std::sync::Arc;

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{
    ChainSlot, ChannelId, ChannelKind, HostedSlot, Mixer, NoVoices, StockSlot, Voices,
};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_dsp::device::{Context, TimedNote};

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
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// One block of frames.
const FRAMES: usize = 128;
/// The noise floor of a null.
const FLOOR: f32 = 1e-6;
/// The dry copy's polarity flip.
const INVERTER: [u8; 16] = [9; 16];

/// ⛔ A device's controls: its defaults with `set` (by id) over them.
fn controls(type_id: &str, set: &[(&str, f64)]) -> Vec<f64> {
    let Some(spec) = wavelyne_dsp::registry::find(type_id) else {
        panic!("{type_id} is not on the roster");
    };
    let mut values = spec.defaults();
    for (id, value) in set {
        match spec.params.iter().position(|param| param.id == *id) {
            Some(at) => values[at] = *value,
            None => panic!("{type_id} has no {id}"),
        }
    }
    values
}

/// One of Wavelyne's own devices.
fn stock(type_id: &str, params: Vec<f64>) -> ChainSlot {
    StockSlot {
        type_id: type_id.to_owned(),
        params,
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()
}

/// ⛔ The dry copy's polarity flip, with no delay of its own.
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

/// The stand-in plugins, by key.
struct Rack;

impl Voices for Rack {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == INVERTER).then(|| Box::new(Invert) as Box<dyn ForeignDevice>)
    }
}

/// A track hearing the live input, with `chain` on it.
fn listening(mixer: &mut Mixer, name: &str, chain: Vec<ChainSlot>) -> ChannelId {
    let id = mixer.add(ChannelKind::Track, name);
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the channel that was just added is not there");
    };
    strip.input = Some(0);
    strip.monitor = true;
    strip.chain = chain;
    id
}

/// ⛔ Input frame `n`: a 50 Hz kick every half second, under a saw bass held throughout.
fn kicks_over_a_bass(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let t = (n % 24_000) as f32 / 48_000.0;
    #[allow(clippy::cast_precision_loss)]
    let saw = 2.0 * ((n % 873) as f32 / 873.0) - 1.0;
    0.5 * (core::f32::consts::TAU * 50.0 * t).sin() * (-t / 0.08).exp() + 0.2 * saw
}

/// Renders `blocks` of the input through `mixer`, answering the left output.
fn render(mixer: &Mixer, blocks: usize) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut Rack) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let mut out = Vec::with_capacity(blocks * FRAMES);
    for block in 0..blocks {
        let input: Vec<f32> = (block * FRAMES..(block + 1) * FRAMES)
            .map(kicks_over_a_bass)
            .collect();
        let mut output = vec![0.0_f32; FRAMES * 2];
        let _ = plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        out.extend((0..FRAMES).map(|frame| output[frame * 2]));
    }
    out
}

/// ⛔ **The key rig**: a muted Beat (the key), and a Bass carrying Kick Carve keyed from it.
fn carve_rig(carve: Vec<f64>) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let beat = listening(&mut mixer, "Beat", Vec::new());
    let bass = listening(&mut mixer, "Bass", vec![stock("kick_carve", carve)]);
    if let Some(strip) = mixer.get_mut(beat) {
        strip.mute = true;
    }
    if let Some(strip) = mixer.get_mut(bass) {
        strip.key_from = Some(beat);
    }
    mixer
}

/// ⛔⛔ **TASK-442's Verify: the PDC null test.** Kick Carve at its longest lookahead (5 ms,
/// 240 frames), keyed and cutting nothing: the bass nulls against an inverted dry copy — so
/// the delay it declared is the delay it has, and the mix held the copy to it.
#[test]
fn kick_carves_lookahead_is_held_level_with_the_mix() {
    let carving = controls("kick_carve", &[("depth", 0.0), ("lookahead", 5.0)]);
    let mut mixer = carve_rig(carving.clone());
    listening(
        &mut mixer,
        "Dry",
        vec![HostedSlot {
            key: INVERTER,
            name: "Invert".to_owned(),
            latency: 0,
        }
        .into()],
    );
    let nulled = render(&mixer, 300);
    let residual = nulled
        .iter()
        .copied()
        .enumerate()
        .find(|(_, sample)| sample.abs() > FLOOR);
    assert_eq!(
        residual, None,
        "⛔ Kick Carve's 5 ms lookahead was not held level with the mix"
    );

    // ⚠ The presence half: uninverted the two add, and with a Depth the bass is carved.
    let mut doubled = carve_rig(carving);
    listening(&mut doubled, "Dry", Vec::new());
    let loud = render(&doubled, 300)
        .iter()
        .fold(0.0_f32, |a, s| a.max(s.abs()));
    assert!(
        loud > 0.3,
        "the bass and an uninverted copy cancelled ({loud})"
    );
    let plain = render(&carve_rig(controls("kick_carve", &[("depth", 0.0)])), 300);
    let carved = render(&carve_rig(controls("kick_carve", &[("depth", 24.0)])), 300);
    let difference = plain
        .iter()
        .zip(&carved)
        .fold(0.0_f32, |a, (x, y)| a.max((x - y).abs()));
    assert!(
        difference > 0.05,
        "keyed at 24 dB the bass was not carved ({difference})"
    );
}

/// How many subticks block `block` starts at, at 90 BPM.
fn span_at(block: usize) -> u64 {
    // ⚠ Exact: frames × PPQ × BPM × subticks / (60 × rate).
    let frames = u128::try_from(block * FRAMES).unwrap_or(0);
    let subticks = frames * 960 * 90 * u128::from(SUBTICKS_PER_TICK) / (60 * 48_000);
    u64::try_from(subticks).unwrap_or(u64::MAX)
}

/// ⛔ **A drum track**: the Groove Kit, `chain` in front of it, and a clip's snare on beat two.
/// Answers the left output over two beats at 90 BPM.
fn drums(chain: Vec<ChainSlot>) -> Vec<f32> {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let id = mixer.add(ChannelKind::Track, "Drums");
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the strip was not made");
    };
    strip.notes = Some(0);
    strip.instrument = Some(stock("groove_kit", controls("groove_kit", &[])));
    strip.notes_chain = chain;
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let bank = Arc::new(NoteBank::new(1));
    if let Some(ring) = bank.ring(0) {
        let beat_two = 960 * SUBTICKS_PER_TICK;
        ring.push(&[
            NoteEvent::on(beat_two, 38, 110),
            NoteEvent::off(beat_two + 120 * SUBTICKS_PER_TICK, 38),
        ]);
    }
    plan.set_notes(bank);
    plan.set_tempo(90.0);
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let input = vec![0.0_f32; FRAMES];
    let blocks = 64_000 / FRAMES;
    let mut out = Vec::with_capacity(blocks * FRAMES);
    for block in 0..blocks {
        plan.set_span(span_at(block), span_at(block + 1));
        let mut output = vec![0.0_f32; FRAMES * 2];
        let _ = plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        out.extend((0..FRAMES).map(|frame| output[frame * 2]));
    }
    out
}

/// Where a render first sounds.
fn onset(signal: &[f32]) -> usize {
    signal
        .iter()
        .position(|sample| sample.abs() > 1e-4)
        .unwrap_or(usize::MAX)
}

/// ⛔⛔ **TASK-446's Verify: a clip's early note lands early with no reported latency.**
#[test]
fn a_clips_early_note_reaches_the_kit_early_with_no_latency() {
    let plain = drums(Vec::new());
    let on_time = onset(&plain);
    // ⚠ 90 BPM: beat two is 32,000 frames in.
    assert!(
        on_time.abs_diff(32_000) <= 1,
        "with no Groove the snare sounded at {on_time}"
    );

    let spec = wavelyne_dsp::registry::find("groove").expect("on the roster");
    let feels = spec.params[0].choices;
    let pushed = feels
        .iter()
        .position(|name| *name == "Pushed Backbeat")
        .expect("a feel");
    #[allow(clippy::cast_precision_loss)]
    let groove = controls("groove", &[("feel_a", pushed as f64), ("between", 0.0)]);
    let grooved = drums(vec![stock("groove", groove)]);
    let early = onset(&grooved);
    // ⚠ Pushed Backbeat: the snare on two 12 ms ahead at 120 BPM, scaled to 90 by its k, 0.4.
    let want = 12.0 * (120.0_f64 / 90.0).powf(0.4) * 48.0;
    #[allow(clippy::cast_precision_loss)]
    let moved = on_time as f64 - early as f64;
    assert!(
        (moved - want).abs() <= 2.0,
        "⛔ the clip's snare reached the kit {moved} frames early, not {want:.0}"
    );
    let device = wavelyne_dsp::registry::build("groove", RATE, 512).expect("it builds");
    assert_eq!(device.latency_samples(), 0, "⛔ Groove declared a latency");
}

/// ⛔ The kick's own track is not touched by the bass's device: its render is the same with
/// Kick Carve on the bass as without (the key is read, never written).
#[test]
fn the_key_track_is_only_read() {
    let mut with = carve_rig(controls("kick_carve", &[("depth", 24.0)]));
    let mut without = carve_rig(controls("kick_carve", &[("depth", 0.0)]));
    for mixer in [&mut with, &mut without] {
        let beat = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Beat")
            .map(|channel| channel.id);
        if let Some(strip) = beat.and_then(|id| mixer.get_mut(id)) {
            strip.mute = false;
        }
        let bass = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Bass")
            .map(|channel| channel.id);
        if let Some(strip) = bass.and_then(|id| mixer.get_mut(id)) {
            strip.mute = true;
        }
    }
    let a = render(&with, 200);
    let b = render(&without, 200);
    let worst = a
        .iter()
        .zip(&b)
        .fold(0.0_f32, |w, (x, y)| w.max((x - y).abs()));
    assert!(worst < FLOOR, "the kick's own track changed by {worst}");
}

/// What the stand-in hosted instrument heard: the range MIDI's RPN told it, and every bend as
/// it would sound — its wheel position times that range.
#[derive(Default)]
struct Heard {
    /// The RPN being written: 101, 100, then the data.
    rpn: [Option<u8>; 2],
    /// The range it was told, in semitones.
    range: Option<f32>,
    /// Each bend, in semitones as the plugin would bend: position × its range.
    bends: Vec<(f32, f32)>,
}

/// ⛔ A hosted instrument that reads RPN 0,0 the way a plugin does and bends by its own range.
struct RangeListener(Arc<std::sync::Mutex<Heard>>);

impl ForeignDevice for RangeListener {
    fn process_foreign(
        &mut self,
        _samples: &mut [f64],
        notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        use wavelyne_dsp::device::{Expression, NoteMessage};
        let Ok(mut heard) = self.0.lock() else {
            return;
        };
        for note in notes {
            match note.message {
                NoteMessage::Channel(Expression::Controller { controller, value }) => {
                    match controller {
                        101 => heard.rpn[0] = Some(value),
                        100 => heard.rpn[1] = Some(value),
                        6 if heard.rpn == [Some(0), Some(0)] => {
                            heard.range = Some(f32::from(value))
                        }
                        _ => {}
                    }
                }
                NoteMessage::Channel(Expression::Bend {
                    semitones,
                    position,
                }) => {
                    let range = heard.range.unwrap_or(2.0);
                    heard.bends.push((position * range, semitones));
                }
                _ => {}
            }
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "RangeListener"
    }
}

/// The listener, by key.
struct Listening(Arc<std::sync::Mutex<Heard>>);

impl Voices for Listening {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == [7; 16])
            .then(|| Box::new(RangeListener(Arc::clone(&self.0))) as Box<dyn ForeignDevice>)
    }
}

/// ⛔⛔ **TASK-449's acceptance: a bend's range agreed by RPN with a hosted test instrument.**
/// Glide tells the hosted instrument its 12-semitone range, then slides C1 to G1: every bend the
/// plugin hears — its wheel position times the range it was told — is the bend Glide meant, to a
/// cent, and the last lands home.
#[test]
fn a_hosted_instrument_is_told_the_range_and_bends_where_glide_means() {
    let heard = Arc::new(std::sync::Mutex::new(Heard::default()));
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let id = mixer.add(ChannelKind::Track, "808");
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the strip was not made");
    };
    strip.notes = Some(0);
    strip.instrument = Some(
        HostedSlot {
            key: [7; 16],
            name: "Listener".to_owned(),
            latency: 0,
        }
        .into(),
    );
    strip.notes_chain = vec![stock(
        "glide",
        controls("glide", &[("rule", 0.0), ("time", 50.0)]),
    )];
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut Listening(Arc::clone(&heard))) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let bank = Arc::new(NoteBank::new(1));
    if let Some(ring) = bank.ring(0) {
        let tick = |ticks: u64| ticks * SUBTICKS_PER_TICK;
        ring.push(&[
            NoteEvent::on(tick(0), 24, 110),
            NoteEvent::on(tick(480), 31, 110),
            NoteEvent::off(tick(500), 24),
            NoteEvent::off(tick(1_400), 31),
        ]);
    }
    plan.set_notes(bank);
    plan.set_tempo(90.0);
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let input = vec![0.0_f32; FRAMES];
    for block in 0..400 {
        plan.set_span(span_at(block), span_at(block + 1));
        let mut output = vec![0.0_f32; FRAMES * 2];
        let _ = plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }
    let heard = heard.lock().expect("not poisoned");
    assert_eq!(
        heard.range,
        Some(12.0),
        "⛔ the hosted instrument was never told its range"
    );
    assert!(
        heard.bends.len() > 10,
        "only {} bends reached the plugin",
        heard.bends.len()
    );
    let first = heard.bends[0];
    assert!(
        (first.0 + 7.0).abs() < 0.01,
        "the slide began at {} semitones",
        first.0
    );
    for (as_heard, meant) in &heard.bends {
        assert!(
            (as_heard - meant).abs() * 100.0 < 1.0,
            "⛔ the plugin bent {as_heard} where Glide meant {meant}"
        );
    }
    assert_eq!(
        heard.bends.last().map(|bend| bend.0),
        Some(0.0),
        "the slide did not land home"
    );
}

/// ⛔⛔ **TASK-613's Verify: the PDC null test with the low-end pair on a track.** Wavelyne Sub
/// at Best — the band sub's frame, its longest latency but one — generating nothing, then
/// Wavelyne Width at no width: the track nulls against an inverted dry copy to the last bit, so the
/// delay Sub declared is the delay it has, and the mix held the copy to it. ⚠ With Tone's
/// oversampler on as well (the longest), its half-band filters are not a wire, so the null is held
/// to −60 dB of the copy — a single sample's error leaves −30 dB on this material. ⚠ And with Sub's subs on and Width wide the two no longer null: the pair
/// is in the path, not beside it.
#[test]
fn the_low_end_pair_is_held_level_with_the_mix() {
    let quiet_sub = controls("sub", &[("sub1_on", 0.0), ("quality", 0.0)]);
    let no_width = controls(
        "width",
        &[("low_width", 0.0), ("mid_width", 0.0), ("high_width", 0.0)],
    );
    let rig = |sub: Vec<f64>, width: Vec<f64>, inverted: bool| {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        listening(
            &mut mixer,
            "Bass",
            vec![stock("sub", sub), stock("width", width)],
        );
        let dry = if inverted {
            vec![HostedSlot {
                key: INVERTER,
                name: "Invert".to_owned(),
                latency: 0,
            }
            .into()]
        } else {
            Vec::new()
        };
        listening(&mut mixer, "Dry", dry);
        mixer
    };
    let nulled = render(&rig(quiet_sub.clone(), no_width.clone(), true), 400);
    let residual = nulled
        .iter()
        .copied()
        .enumerate()
        .find(|(_, sample)| sample.abs() > FLOOR);
    assert_eq!(
        residual, None,
        "⛔ Wavelyne Sub's latency was not held level with the mix"
    );

    // Oversampled too: within −60 dB of the copy.
    let oversampled = controls(
        "sub",
        &[("sub1_on", 0.0), ("quality", 0.0), ("oversample", 1.0)],
    );
    // ⚠ Compared under about 6 kHz (an eight-sample average, three times): the material's naive
    // saw reaches 24 kHz, and the oversampler's half-band filters rightly take its top octave away
    // — −52 dB of the copy, all of it above 20 kHz. A sample's misalignment shows down here.
    let low = |x: &[f32]| {
        let mut y = x.to_vec();
        for _ in 0..3 {
            y = y.windows(8).map(|w| w.iter().sum::<f32>() / 8.0).collect();
        }
        y
    };
    #[allow(clippy::cast_precision_loss)]
    let rms = |x: &[f32]| (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt();
    let left = low(&render(&rig(oversampled.clone(), no_width.clone(), true), 400)[4_096..]);
    let copy = low(&render(&rig(oversampled, no_width.clone(), false), 400)[4_096..]);
    let ratio = rms(&left) / rms(&copy).max(1e-9);
    assert!(
        ratio < 1e-3,
        "⛔ oversampled, the pair left {:.1} dB of the copy",
        20.0 * ratio.max(1e-12).log10()
    );

    let loud = render(&rig(quiet_sub, no_width, false), 400)
        .iter()
        .fold(0.0_f32, |a, s| a.max(s.abs()));
    assert!(
        loud > 0.3,
        "the pair and an uninverted copy cancelled ({loud})"
    );
    let working = render(
        &rig(
            controls(
                "sub",
                &[("quality", 0.0), ("oversample", 1.0), ("sub1_gain", 0.0)],
            ),
            controls("width", &[("high_width", 200.0)]),
            true,
        ),
        400,
    );
    let moved = working.iter().fold(0.0_f32, |a, s| a.max(s.abs()));
    assert!(
        moved > 0.01,
        "the pair at work still nulled ({moved}): it is not in the path"
    );
}
