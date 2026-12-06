//! ⛔⛔ **WHAT A LESSON HEARS THROUGH WAVELYNE'S OWN INPUT** — TASK-405 (PRD FR-115).
//!
//! Handscore's capture is retired: a lesson hears the input Wavelyne records from. Phase MR's
//! dummy audio backend does not exist yet, so the input here is the one the device's callback
//! drains into every block — `engine::render_block`'s `Block::input` — and the listening tap
//! the live callback feeds (`wavelyne_audio::listentap`). Each fixture is synthesized from its
//! recipe (`tools/listensynth`, never recorded), played into that input a planted latency late,
//! and heard by [`Hearing`] exactly as Wavelyne's listening worker hears it: the tap's spans
//! drained in order, each stretch with where the song was.
//!
//! - **Pitch and onsets, a chord, the kit's strokes, the syllables**: what is heard through the
//!   tap is what the detectors hear on the whole file (`analyse`, whose accuracy
//!   `tests/listen_fixtures.rs` holds against the truth), and each is placed — less the latency
//!   — within 20 ms of where its truth puts it, on the song's tick there.
//! - **The calibration recovers a planted latency**: the tap's own clicks, sounded into the
//!   output, looped back into the input that many samples late, measured to within a
//!   millisecond.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_audio::click::Metronome;
use wavelyne_audio::engine::{render_block, Block, Controls};
use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_audio::taps::Taps;
use wavelyne_audio::transport::{Timing, Transport};
use wavelyne_listensynth::{fixture, Fixture};
use wavelyne_score::listen::hearing::{Hearing, Placed, Stretch, EARLY_MS};
use wavelyne_score::listen::latency::measure;
use wavelyne_score::listen::{analyse, Detected, ListenKind};

/// The engine's block here: WASAPI shared mode's 10 ms at 48 kHz.
const FRAMES: usize = 480;
const RATE: f32 = 48_000.0;
/// The latency planted between the song and the input: 31.25 ms.
const LATE: usize = 1_500;
/// Ticks a sample at the transport's 120 BPM, 960 PPQ and 48 kHz.
const PER_SAMPLE: f64 = 0.04;

/// One engine with its tap, and the worker's hearing of it.
struct Rig {
    audio: AudioSide<RenderPlan>,
    timing: AudioSide<Timing>,
    _plans: Scheduler<RenderPlan>,
    _timings: Scheduler<Timing>,
    transport: Transport,
    controls: Controls,
    meters: Meters,
    click: Metronome,
    hearing: Hearing,
    generation: u32,
    scratch: Vec<f32>,
    placed: Vec<Placed>,
}

impl Rig {
    /// Playing from bar 1 on the first block, the tap open on lane 0, hearing `kind`.
    fn new(kind: ListenKind) -> Self {
        let (plans, audio) = schedule::channel();
        let (timings, timing) = schedule::channel();
        let controls = Controls::default();
        let generation = controls.listen.open(0, 1);
        let mut transport = Transport::new(48_000);
        transport.play();
        Self {
            audio,
            timing,
            _plans: plans,
            _timings: timings,
            transport,
            controls,
            meters: Meters::new(2),
            click: Metronome::new(),
            hearing: Hearing::new(RATE, kind),
            generation,
            scratch: vec![0.0; 1 << 14],
            placed: Vec::new(),
        }
    }

    /// One block with `input` (mono) as the device's input: its output back.
    fn block(&mut self, input: &[f32]) -> Vec<f32> {
        let mut output = vec![0.0_f32; FRAMES * 2];
        render_block(
            &mut self.audio,
            &mut self.timing,
            &mut self.transport,
            &self.controls,
            &self.meters,
            &Taps::none(),
            Block {
                input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut self.click,
        );
        self.pump();
        output
    }

    /// ⛔ **The worker's drain**, as `wavelyne_app`'s listening worker runs it: each span's
    /// header, then its samples, heard where the song was; a span of an open before skipped.
    fn pump(&mut self) {
        let tap = &self.controls.listen;
        while let Some(beat) = tap.next_beat() {
            if beat.generation == self.generation {
                self.hearing.beat(beat.at, beat.accent);
            }
        }
        while let Some(span) = tap.next_span() {
            let taken = span.taken as usize;
            let read = tap.read(&mut self.scratch[..taken]);
            assert_eq!(read, taken, "a span's samples are in before its header");
            if span.generation != self.generation {
                continue;
            }
            let placed = &mut self.placed;
            self.hearing.hear(
                Stretch {
                    at: span.at,
                    tick: span.tick,
                    per_sample: span.per_sample,
                    playing: span.playing,
                },
                &self.scratch[..taken],
                &mut |p| placed.push(p),
            );
        }
    }

    /// `samples` played into the input `LATE` samples late, then a second of silence.
    fn play(&mut self, samples: &[f32]) -> Vec<f32> {
        let mut input = vec![0.0; LATE];
        input.extend_from_slice(samples);
        input.resize(input.len() + RATE as usize, 0.0);
        input.resize(input.len().div_ceil(FRAMES) * FRAMES, 0.0);
        for block in input.chunks_exact(FRAMES) {
            self.block(block);
        }
        input
    }
}

fn render(name: &str) -> Fixture {
    fixture(name, RATE).unwrap_or_else(|| panic!("listensynth renders {name}"))
}

/// What a fixture played through the tap, `LATE` samples late with that latency taken off, is
/// heard as — and the same fixture's detections from the whole file.
fn through_the_tap(f: &Fixture, kind: ListenKind) -> (Vec<Placed>, Vec<Detected>) {
    let mut rig = Rig::new(kind);
    rig.hearing.set_latency(LATE as u32);
    let input = rig.play(&f.samples);
    (rig.placed, analyse(&input, RATE, kind))
}

/// ⛔ The tap hears what the file holds: the same detections, sample for sample.
fn assert_same(name: &str, placed: &[Placed], whole: &[Detected]) {
    let heard: Vec<Detected> = placed.iter().map(|p| p.detected).collect();
    assert_eq!(
        heard.len(),
        whole.len(),
        "{name}: {} heard through the tap, {} in the file",
        heard.len(),
        whole.len()
    );
    assert_eq!(
        heard, whole,
        "{name}: the tap heard other than the file holds"
    );
}

/// ⛔ At least `share` of the `truth` samples have a detection `pick` accepts placed within
/// 20 ms of it — the detectors' own accuracy, held by `tests/listen_fixtures.rs` — and every
/// one placed sits on the song's tick at its sample.
fn assert_placed(
    name: &str,
    placed: &[Placed],
    truth: &[u64],
    share: f64,
    pick: impl Fn(&Detected) -> bool,
) {
    let reach = (0.02 * RATE) as u64;
    let mut found = 0;
    let mut missed = Vec::new();
    for &t in truth {
        match placed
            .iter()
            .filter(|p| pick(&p.detected))
            .min_by_key(|p| p.sample.abs_diff(t))
        {
            Some(p) if p.sample.abs_diff(t) <= reach => found += 1,
            nearest => missed.push((t, nearest.map(|p| p.sample))),
        }
    }
    let got = f64::from(found) / truth.len().max(1) as f64;
    eprintln!("{name}: {found} of {} placed within 20 ms", truth.len());
    assert!(
        !truth.is_empty() && got >= share,
        "{name}: {found} of {} placed within 20 ms; missed (truth, nearest) {missed:?}",
        truth.len()
    );
    for p in placed.iter().filter(|p| pick(&p.detected)) {
        let tick = (p.sample as f64 * PER_SAMPLE) as u32;
        assert!(
            p.tick.is_some_and(|heard| heard.abs_diff(tick) <= 1),
            "{name}: the one at {} placed on tick {:?}, the song was at {tick}",
            p.sample,
            p.tick
        );
    }
}

/// FR-158: a piano's notes through a microphone — their pitch and their onsets.
#[test]
fn a_piano_melody_is_heard_through_the_input() {
    let f = render("piano-melody");
    let (placed, whole) = through_the_tap(&f, ListenKind::Notes);
    assert_same("piano-melody", &placed, &whole);
    let first_chord = f.truth.chords.first().map_or(u64::MAX, |c| c.at);
    let singles: Vec<_> = f
        .truth
        .notes
        .iter()
        .filter(|n| n.start + ((0.5 * RATE) as u64) < first_chord)
        .collect();
    assert!(singles.len() >= 8, "the melody's single notes");
    let starts: Vec<u64> = singles.iter().map(|n| n.start).collect();
    assert_placed("piano-melody", &placed, &starts, 1.0, |d| {
        matches!(d, Detected::Note { .. })
    });
    // Each single note's pitch, by the note nearest its start.
    for n in singles {
        let note = placed
            .iter()
            .filter_map(|p| match p.detected {
                Detected::Note { midi, .. } => Some((p.sample, midi)),
                _ => None,
            })
            .min_by_key(|(at, _)| at.abs_diff(n.start))
            .map(|(_, midi)| midi);
        assert_eq!(note, Some(n.midi), "the note at {}", n.start);
    }
}

/// FR-159: a guitar's strums — each a chord, placed.
#[test]
fn a_guitars_chords_are_heard_through_the_input() {
    let f = render("guitar-chords");
    let (placed, whole) = through_the_tap(&f, ListenKind::Chords);
    assert_same("guitar-chords", &placed, &whole);
    let strums: Vec<u64> = f.truth.chords.iter().map(|c| c.at).collect();
    // ⚠ A strum's first string, within 50 ms (FR-159: its strings come 8–15 ms apart).
    let reach = (0.05 * RATE) as u64;
    for &t in &strums {
        assert!(
            placed
                .iter()
                .any(|p| matches!(p.detected, Detected::Chord { .. })
                    && p.sample.abs_diff(t) <= reach),
            "the strum at {t} was not heard"
        );
    }
}

/// FR-160: an acoustic kit's grooves through its overheads — every stroke placed, as an onset
/// (⛔ never as a piece: US 10,283,101 B2).
#[test]
fn a_kits_strokes_are_heard_through_the_input() {
    let f = render("kit-strokes");
    let (placed, whole) = through_the_tap(&f, ListenKind::Kit);
    assert_same("kit-strokes", &placed, &whole);
    let strokes: Vec<u64> = f.truth.strokes.iter().map(|s| s.at).collect();
    assert_placed("kit-strokes", &placed, &strokes, 0.95, |d| {
        matches!(d, Detected::Onset { .. })
    });
}

/// FR-161: a rapper's syllables — every one placed at its vowel.
#[test]
fn a_rappers_syllables_are_heard_through_the_input() {
    let f = render("syllables-90");
    let (placed, whole) = through_the_tap(&f, ListenKind::Syllables);
    assert_same("syllables-90", &placed, &whole);
    assert_placed("syllables-90", &placed, &f.truth.syllables, 0.95, |d| {
        matches!(d, Detected::Onset { .. })
    });
}

/// FR-162: the calibration's eight clicks, sounded by the tap into the output and looped back
/// into the input `LATE` samples later, measure the loop to within a millisecond.
#[test]
fn a_calibration_recovers_a_planted_latency() {
    let mut rig = Rig::new(ListenKind::Latency);
    let lead = (0.5 * RATE) as u32;
    let every = (0.6 * RATE) as u32;
    let run = rig.controls.listen.calibrate(lead, every);
    // The loop: what the output played, back at the input `LATE` samples later.
    let mut wire = vec![0.0_f32; LATE];
    let mut started = false;
    for _ in 0..(6 * RATE as usize / FRAMES) {
        let input: Vec<f32> = wire.drain(..FRAMES).collect();
        let output = rig.block(&input);
        wire.extend(output.chunks_exact(2).map(|frame| frame[0]));
        let sounding = rig.controls.listen.sounding();
        if !started && sounding.run == run {
            let early = (EARLY_MS / 1_000.0 * RATE) as u64;
            rig.hearing
                .listen_for_clicks(sounding.sent[0].saturating_sub(early));
            started = true;
        }
    }
    let sounding = rig.controls.listen.sounding();
    assert_eq!(sounding.run, run, "the audio thread took the run");
    assert_eq!(sounding.sounded, 8, "every click sounded");
    let measured = measure(&sounding.sent, rig.hearing.found(), RATE)
        .unwrap_or_else(|| panic!("no latency from {:?}", rig.hearing.found()));
    let planted = LATE as f32 / RATE * 1_000.0;
    assert!(
        (measured.ms - planted).abs() <= 1.0,
        "measured {:.2} ms for a {planted:.2} ms loop",
        measured.ms
    );
    assert!(measured.found >= 6, "{measured:?}");
}
