//! ⛔⛔ **TASK-679H — THE VOCAL CHAINS, RENDERED.**
//!
//! Every vocal chain on the browser's shelf (`wavelyne_app::vocal_chains`) is built the way the
//! render graph builds a rack (`registry::build_with`, each device from its type id and its saved
//! controls, settled) and a voice is sung through it, in 128-frame blocks at 48 kHz. Held to:
//!
//! - **it never clips**: no sample of either channel reaches full scale;
//! - **it lands within a loudness band**: its integrated loudness (BS.1770, the one meter) within
//!   [`BAND_LU`] of the dry voice's — a chain shapes a voice, it does not lose it or blow it up.
//!
//! ⚠ **The voice is made here, not recorded** (no file in the repository): a glottal source at a
//! sung pitch with a little vibrato, through three formants of an open vowel, cut into syllables,
//! each started by a burst of sibilance above 5 kHz — what a vocal chain's de-esser, compressors
//! and filters are for. It sits at −18 dBFS RMS, a recorded vocal's level. It prints its table:
//! `cargo test -p wavelyne-app --test the_vocal_chains_are_ready -- --nocapture`.

use wavelyne_app::vocal_chains::VOCAL;
use wavelyne_dsp::device::{Block, Context, StockDevice, CHANNELS};
use wavelyne_dsp::registry;
use wavelyne_project::track::DeviceKind;

// ⚠ Workspace dependencies this test does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 128;
/// How long the voice sings.
const SECONDS: f64 = 4.0;
/// ⛔ How far a chain's loudness may sit from the dry voice's (LU).
const BAND_LU: f64 = 9.0;
/// The voice's level: a recorded vocal's −18 dBFS RMS.
const VOICE_RMS_DB: f64 = -18.0;

/// One biquad band-pass (RBJ), for the vowel's formants and the sibilance.
#[derive(Clone, Copy)]
struct BandPass {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BandPass {
    fn new(freq: f64, q: f64) -> Self {
        let w = std::f64::consts::TAU * freq / RATE;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// ⛔ **The voice**: a sung open vowel in syllables, each started by an *s* (mono, both channels).
fn voice() -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (RATE * SECONDS) as usize;
    let mut formants = [
        (BandPass::new(700.0, 5.0), 1.0),
        (BandPass::new(1_220.0, 8.0), 0.6),
        (BandPass::new(2_600.0, 10.0), 0.35),
    ];
    let mut hiss = BandPass::new(7_000.0, 1.2);
    let mut phase = 0.0_f64;
    // A fixed noise, the same every run.
    let mut seed: u32 = 0x2545_F491;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0
    };
    let syllable = RATE / 3.0;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f64 / RATE;
        // Two notes a second apart, with a 5.5 Hz vibrato of a fifth of a semitone.
        let base = if (t as u64).is_multiple_of(2) {
            196.0
        } else {
            220.0
        };
        let freq = base * 2f64.powf(0.2 / 12.0 * (std::f64::consts::TAU * 5.5 * t).sin());
        phase = (phase + freq / RATE).fract();
        // The glottal pulse: a sawtooth's falling edge, softened.
        let source = 1.0 - 2.0 * phase;
        let vowel: f64 = formants
            .iter_mut()
            .map(|(f, gain)| f.run(source) * *gain)
            .sum();
        #[allow(clippy::cast_precision_loss)]
        let into = (i as f64 % syllable) / syllable;
        // Each syllable: a 40 ms *s*, then the vowel swelling and falling away.
        let s = if into < 0.12 { 1.0 - into / 0.12 } else { 0.0 };
        let envelope = (into * 6.0).min(1.0) * (1.0 - into).powf(0.5);
        out.push(vowel * envelope + hiss.run(noise()) * s * 0.6);
    }
    // At a recorded vocal's level.
    #[allow(clippy::cast_precision_loss)]
    let rms = (out.iter().map(|x| x * x).sum::<f64>() / out.len() as f64).sqrt();
    let gain = 10f64.powf(VOICE_RMS_DB / 20.0) / rms.max(1e-12);
    out.iter().map(|x| x * gain).collect()
}

/// ⛔ The voice through `chain`'s devices, both channels.
fn sung_through(type_ids_and_params: &[(String, Vec<f64>)], dry: &[f64]) -> Vec<[f64; CHANNELS]> {
    let mut devices: Vec<Box<dyn StockDevice>> = type_ids_and_params
        .iter()
        .map(|(type_id, params)| {
            let saved: Vec<(usize, f64)> = params.iter().copied().enumerate().collect();
            registry::build_with(type_id, &saved, RATE, BLOCK)
                .unwrap_or_else(|| panic!("{type_id} did not build"))
        })
        .collect();
    let context = || Context {
        sample_rate: RATE,
        ..Context::default()
    };
    let mut out = Vec::with_capacity(dry.len());
    let mut buf = vec![0.0; BLOCK * CHANNELS];
    for block in dry.chunks(BLOCK) {
        buf.fill(0.0);
        for (at, x) in block.iter().enumerate() {
            buf[at] = *x;
            buf[BLOCK + at] = *x;
        }
        for device in &mut devices {
            device.process(&mut Block::split(&mut buf, context()));
        }
        out.extend((0..block.len()).map(|at| [buf[at], buf[BLOCK + at]]));
    }
    out
}

/// ⛔ **Integrated loudness** (BS.1770, LUFS), both channels.
fn lufs(frames: &[[f64; CHANNELS]]) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let (left, right): (Vec<f32>, Vec<f32>) = frames
        .iter()
        .map(|frame| (frame[0] as f32, frame[1] as f32))
        .unzip();
    #[allow(clippy::cast_possible_truncation)]
    let report = wavelyne_studio::loudness::measure(&left, &right, RATE as f32);
    f64::from(report.integrated)
}

#[test]
fn every_vocal_chain_sings_without_clipping_and_within_its_band() {
    let dry = voice();
    let dry_frames: Vec<[f64; CHANNELS]> = dry.iter().map(|&x| [x, x]).collect();
    let reference = lufs(&dry_frames);
    println!("the dry voice: {reference:.1} LUFS");
    let mut failures = Vec::new();
    for vocal in VOCAL {
        let chain = wavelyne_app::chains::chain(vocal.id)
            .unwrap_or_else(|| panic!("⛔ {} did not make a chain", vocal.id));
        let rack: Vec<(String, Vec<f64>)> = chain
            .devices
            .iter()
            .map(|device| {
                let DeviceKind::Stock { type_id } = &device.kind else {
                    panic!("a vocal chain holds only Wavelyne's own devices");
                };
                (type_id.clone(), device.params.clone())
            })
            .collect();
        let sung = sung_through(&rack, &dry);
        assert!(
            sung.iter().flatten().all(|x| x.is_finite()),
            "{}: not a number",
            vocal.id
        );
        let peak = sung
            .iter()
            .flatten()
            .fold(0.0_f64, |most, x| most.max(x.abs()));
        let level = lufs(&sung);
        println!(
            "{:<28} {level:>6.1} LUFS ({:+.1}), peak {:>6.1} dBFS",
            vocal.id,
            level - reference,
            20.0 * peak.max(1e-12).log10()
        );
        if peak >= 1.0 {
            failures.push(format!("{} clips (peak {peak:.3})", vocal.id));
        }
        if (level - reference).abs() > BAND_LU {
            failures.push(format!(
                "{} sits {:+.1} LU from the dry voice",
                vocal.id,
                level - reference
            ));
        }
    }
    assert!(failures.is_empty(), "⛔ {failures:#?}");
}
