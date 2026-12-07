//! ⛔⛔ **TASK-374 — THE ROCK GUITARS' SOUND, MEASURED: THE FACTORY'S OWN DRIVE
//! AGAINST ITS ELECTRIC GUITAR THROUGH THE GUITAR AMP.**
//!
//! ▶ The owner's rule for Phase M3's overlaps (TASK-370, 2026-10-30): *"Measure,
//! keep the better, he listens"*. Freally Handscore's Overdriven and Distortion
//! Guitars were MIDI Master's clean electric string through Handscore's own amp
//! (its owner instruction 126); that amp is Wavelyne's Wavelyne Guitar Amp (TASK-379),
//! and the stage stands a track's Electric Guitar played into one as those two
//! (`wavelyne-app`'s `score/stage.rs`, `through_the_amp`).
//!
//! ⚠ **The factory has no Overdriven or Distortion Guitar of its own.**
//! `freally-library`'s taxonomy names four guitars — Guitar, Muted, Nylon and
//! Electric — and no driven one; the nearest the factory offers a producer who
//! wants a rock guitar is **its Electric Guitar in a driven genre**, whose
//! profile turns its patch's drive up (`genre_profile`: Rock 0.42, Metal 0.70),
//! and the **Gritty** tone. So those are what is measured against the amp:
//!
//! - **Electric Guitar** — the factory signature (`factory.electricguitar`),
//!   as a track holds it: the dry reference;
//! - **Electric Guitar, Rock** and **Electric Guitar, Metal, Gritty** — the
//!   factory's own drive, variants a track can hold (`factory.electricguitar@…`);
//! - **Electric Guitar → Wavelyne Guitar Amp, Crunch** and **→ Wavelyne Guitar Amp, High Gain** —
//!   what the stage stands as the Overdriven and the Distortion Guitar, the amp
//!   at its defaults (Input and Output 0 dB).
//!
//! Each plays the same notes from a device emptied by `reset`, in 128-frame
//! blocks at 48 kHz: **A3 alone** (220 Hz, on a 10 Hz bin) for the harmonics, and
//! **an E5 power chord** (E2 and B2) for the level, the dynamics, the balance
//! and the cost. It prints its table —
//! `cargo test -p wavelyne-dsp --test the_rock_guitars_measured -- --nocapture`
//! — and asserts only that every rig sounds, finite: ⛔ the recommendation is
//! the main session's to act on and the owner's to hear (`Live-To-Do.md`), never
//! this file's to make. ⚠ No factory sound is changed: every rig is built as a
//! track builds it.

use std::f64::consts::PI;
use std::time::Instant;

use freally_library::presets::{Genre, Instrument, PresetId, Tone};
use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::{registry, secretarium};

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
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

const RATE: f64 = 48_000.0;
/// The block every rig runs in: the period the cost is asked at.
const BLOCK: usize = 128;
/// How hard a note is struck, and how softly for the dynamics.
const HARD: f32 = 0.9;
const SOFT: f32 = 0.35;
/// A3: 220 Hz, 22 bins of a tenth of a second.
const A3: u8 = 57;
const A3_HZ: f64 = 220.0;
/// The power chord: E2 and B2.
const E5: [u8; 2] = [40, 47];

/// What plays into a rig: a factory instrument as a track builds it, or Handscore's own string.
enum Voice {
    Track(Box<dyn StockDevice>),
    /// ⚠ Handscore's rock guitars' string exactly (`plugin/src/amped.rs`): MIDI Master's
    /// Electric Guitar at Handscore's reference genre (Jazz), its drive off, and its delay and
    /// reverb taken out from before the amp — the reference `the_amps_measured.rs`' DI is.
    String(Box<synth::SynthEngine>),
}

/// One rig: what plays, and an amp after it or none.
struct Rig {
    name: &'static str,
    voice: Voice,
    amp: Option<Box<dyn StockDevice>>,
}

/// Handscore's clean electric string ([`Voice::String`]).
fn handscores_string() -> Voice {
    let mut engine = synth::SynthEngine::new(48_000.0);
    let mut patch = PresetId::new(Instrument::ElectricGuitar, Genre::Jazz, 0).build();
    patch.fx.drive = 0.0;
    patch.fx.delay.enabled = false;
    patch.fx.reverb.enabled = false;
    engine.set_patch(patch);
    engine.prime();
    Voice::String(Box::new(engine))
}

/// The factory instrument `preset`, built as a track builds its type id.
fn factory(preset: PresetId) -> Voice {
    let id = secretarium::id_of(preset);
    assert!(secretarium::find(&id).is_some(), "{id} is the factory's");
    Voice::Track(registry::build(&id, RATE, BLOCK).unwrap_or_else(|| panic!("{id} did not build")))
}

/// The Wavelyne Guitar Amp in voicing `model` (0 Crunch, 1 High Gain), its trims at 0 dB.
fn guitar_amp(model: f64) -> Box<dyn StockDevice> {
    let spec =
        registry::find("guitar_amp").unwrap_or_else(|| panic!("the Wavelyne Guitar Amp is stock"));
    let at = spec
        .index_of("model")
        .unwrap_or_else(|| panic!("it has a Model"));
    registry::build_with("guitar_amp", &[(at, model)], RATE, BLOCK)
        .unwrap_or_else(|| panic!("the Wavelyne Guitar Amp did not build"))
}

fn electric() -> PresetId {
    // The signature: what `factory.electricguitar` is.
    let signature = secretarium::find("factory.electricguitar")
        .unwrap_or_else(|| panic!("the factory has an Electric Guitar"));
    assert_eq!(signature.instrument, Instrument::ElectricGuitar);
    let preset = PresetId::new(Instrument::ElectricGuitar, Genre::ALL[0], 0);
    assert_eq!(secretarium::id_of(preset), "factory.electricguitar");
    preset
}

fn rigs() -> Vec<Rig> {
    let rock = PresetId::new(Instrument::ElectricGuitar, Genre::Rock, 0);
    let metal = PresetId {
        tone: Tone::Gritty,
        ..PresetId::new(Instrument::ElectricGuitar, Genre::Metal, 0)
    };
    vec![
        Rig {
            name: "Electric Guitar (dry)",
            voice: factory(electric()),
            amp: None,
        },
        Rig {
            name: "Electric Guitar, Rock",
            voice: factory(rock),
            amp: None,
        },
        Rig {
            name: "Electric Guitar, Metal, Gritty",
            voice: factory(metal),
            amp: None,
        },
        Rig {
            name: "Electric > Wavelyne Guitar Amp, Crunch",
            voice: factory(electric()),
            amp: Some(guitar_amp(0.0)),
        },
        Rig {
            name: "Electric > Wavelyne Guitar Amp, High Gain",
            voice: factory(electric()),
            amp: Some(guitar_amp(1.0)),
        },
        Rig {
            name: "Handscore: clean string > Crunch",
            voice: handscores_string(),
            amp: Some(guitar_amp(0.0)),
        },
        Rig {
            name: "Handscore: clean string > High Gain",
            voice: handscores_string(),
            amp: Some(guitar_amp(1.0)),
        },
    ]
}

impl Rig {
    /// One block: `notes` struck at its first frame, the voice and then the amp.
    fn block(&mut self, buf: &mut [f64], notes: &[TimedNote]) {
        buf.fill(0.0);
        let context = || Context {
            sample_rate: RATE,
            rolling: false,
            ..Context::default()
        };
        match &mut self.voice {
            Voice::Track(device) => {
                device.process(&mut Block::split_with_notes(buf, notes, context()));
            }
            Voice::String(engine) => {
                for note in notes {
                    if let NoteMessage::On { note, velocity, .. } = note.message {
                        engine.note_on(note, velocity);
                    }
                }
                let (mut left, mut right) = ([0.0_f32; BLOCK], [0.0_f32; BLOCK]);
                engine.process(&mut left, &mut right);
                for (at, sample) in left.iter().chain(right.iter()).enumerate() {
                    buf[at] = f64::from(*sample);
                }
            }
        }
        if let Some(amp) = &mut self.amp {
            amp.process(&mut Block::split(buf, context()));
        }
    }

    /// `pitches` struck at `velocity` and held for `seconds`, from empty; the left side.
    fn play(&mut self, pitches: &[u8], velocity: f32, seconds: f64) -> Vec<f64> {
        match &mut self.voice {
            Voice::Track(device) => device.reset(),
            Voice::String(engine) => engine.all_notes_off(),
        }
        if let Some(amp) = &mut self.amp {
            amp.reset();
        }
        let on: Vec<TimedNote> = pitches
            .iter()
            .map(|&note| TimedNote {
                frame: 0,
                message: NoteMessage::on(note, velocity),
            })
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let blocks = (RATE * seconds) as usize / BLOCK;
        let mut out = Vec::with_capacity(blocks * BLOCK);
        let mut buf = vec![0.0; BLOCK * CHANNELS];
        for index in 0..blocks {
            self.block(&mut buf, if index == 0 { &on } else { &[] });
            out.extend_from_slice(&buf[..BLOCK]);
        }
        out
    }

    /// Mean and 95th-percentile time of one block (µs) with the chord sounding.
    fn cost(&mut self) -> (f64, f64) {
        let _ = self.play(&E5, HARD, 0.1);
        let mut buf = vec![0.0; BLOCK * CHANNELS];
        let mut times = Vec::with_capacity(2_000);
        for _ in 0..2_000 {
            let start = Instant::now();
            self.block(&mut buf, &[]);
            times.push(start.elapsed().as_secs_f64() * 1e6);
        }
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        times.sort_by(f64::total_cmp);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let p95 = times[(times.len() as f64 * 0.95) as usize];
        (mean, p95)
    }
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.max(1e-30).log10()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0_f64, |m, v| m.max(v.abs()))
}

/// The energy of DFT bin `k` of `x` (Goertzel), as the energy of the sinusoid it holds.
fn bin_energy(x: &[f64], k: usize) -> f64 {
    let n = x.len();
    let coefficient = 2.0 * (2.0 * PI * k as f64 / n as f64).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &v in x {
        let s = v + coefficient * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    2.0 * (s1 * s1 + s2 * s2 - coefficient * s1 * s2) / n as f64
}

/// A tenth of a second from a quarter in, past the pick's attack: 10 Hz bins.
fn steady(out: &[f64]) -> &[f64] {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (start, n) = ((RATE / 4.0) as usize, (RATE / 10.0) as usize);
    &out[start..start + n]
}

/// What A3 is made of: harmonics 2 and 3 over the fundamental, every harmonic
/// past it over it, and everything off the harmonics over it (dB).
struct Spectrum {
    second: f64,
    third: f64,
    overtones: f64,
    off: f64,
}

fn spectrum(out: &[f64]) -> Spectrum {
    let window = steady(out);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (A3_HZ / 10.0).round() as usize;
    let half = window.len() / 2;
    let fundamental = bin_energy(window, step).max(1e-30);
    let rel = |e: f64| 10.0 * (e / fundamental).max(1e-30).log10();
    let (mut overtones, mut off) = (0.0, 0.0);
    for k in 1..half {
        let energy = bin_energy(window, k);
        if k % step == 0 {
            if k > step {
                overtones += energy;
            }
        } else {
            off += energy;
        }
    }
    Spectrum {
        second: rel(bin_energy(window, 2 * step)),
        third: rel(bin_energy(window, 3 * step)),
        overtones: rel(overtones),
        off: rel(off),
    }
}

/// The share of the chord's energy above `hz` in the steady window (dB under the whole).
fn above(out: &[f64], hz: f64) -> f64 {
    let window = steady(out);
    let half = window.len() / 2;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let from = (hz / 10.0) as usize;
    let all: f64 = (1..half).map(|k| bin_energy(window, k)).sum();
    let high: f64 = (from..half).map(|k| bin_energy(window, k)).sum();
    10.0 * (high / all.max(1e-30)).max(1e-30).log10()
}

/// The chord's spectral centroid in the steady window (Hz): how bright it sits.
fn centroid(out: &[f64]) -> f64 {
    let window = steady(out);
    let half = window.len() / 2;
    let (mut weighted, mut all) = (0.0, 0.0);
    for k in 1..half {
        let energy = bin_energy(window, k);
        weighted += energy * k as f64 * 10.0;
        all += energy;
    }
    weighted / all.max(1e-30)
}

/// How long the chord stays within 20 dB of its loudest 50 ms (s): its sustain.
fn sustain(out: &[f64]) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hop = (RATE / 20.0) as usize;
    let levels: Vec<f64> = out.chunks(hop).map(rms).collect();
    let loudest = levels.iter().copied().fold(0.0_f64, f64::max);
    let held = levels
        .iter()
        .rposition(|&level| level >= loudest * 0.1)
        .map_or(0, |at| at + 1);
    held as f64 / 20.0
}

#[test]
fn the_rock_guitars_measured() {
    let mut table = Vec::new();
    for mut rig in rigs() {
        let note = rig.play(&[A3], HARD, 0.5);
        let chord = rig.play(&E5, HARD, 3.0);
        let soft = rig.play(&E5, SOFT, 3.0);
        for (what, out) in [("A3", &note), ("E5", &chord), ("E5 soft", &soft)] {
            assert!(
                out.iter().all(|x| x.is_finite()),
                "{}: {what} is not a number",
                rig.name
            );
            assert!(peak(out) > 1e-4, "{}: {what} is silent", rig.name);
        }
        let s = spectrum(&note);
        let (mean, p95) = rig.cost();
        table.push(format!(
            "{:<34} {:>6.1} {:>6.1} {:>7.1} {:>7.1} | {:>6.1} {:>5.1} {:>5.1} {:>6.1} {:>6.0} {:>5.1} {:>6.1} | {:>6.0} {:>6.0}",
            rig.name,
            s.second,
            s.third,
            s.overtones,
            s.off,
            db(peak(&chord)),
            db(peak(&chord) / rms(steady(&chord))),
            db(rms(steady(&chord))) - db(rms(steady(&soft))),
            above(&chord, 4_000.0),
            centroid(&chord),
            sustain(&chord),
            db(rms(&chord[..chord.len() / 6])) - db(rms(&chord[chord.len() * 5 / 6..])),
            mean,
            p95,
        ));
    }
    println!(
        "\nA3 alone, dB over its fundamental (2nd, 3rd, every overtone, off the harmonics) | the E5 chord: peak dBFS, crest dB, \
         hard − soft dB (velocity {HARD} against {SOFT}), energy above 4 kHz dB, centroid Hz, sustain s (within 20 dB), \
         first sixth − last sixth dB | µs per {BLOCK}-frame block, mean and p95 (of 2,667)\n"
    );
    println!(
        "{:<34} {:>6} {:>6} {:>7} {:>7} | {:>6} {:>5} {:>5} {:>6} {:>6} {:>5} {:>6} | {:>6} {:>6}",
        "",
        "2nd",
        "3rd",
        "over",
        "off",
        "peak",
        "crest",
        "dyn",
        ">4k",
        "cent",
        "sus",
        "decay",
        "mean",
        "p95"
    );
    for line in table {
        println!("{line}");
    }
}
