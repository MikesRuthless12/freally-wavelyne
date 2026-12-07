//! ⛔⛔ **TASK-379 — THE GUITAR AMP AGAINST FURNACE AND BAFFLE, MEASURED.**
//!
//! ▶ The owner's rule for Phase M3's overlaps (TASK-370, 2026-10-30): *"Measure,
//! keep the better, he listens"* — each pair measured; the better kept, or both
//! where they serve different jobs, with the reason written down. This is the
//! measurement. It prints its table —
//! `cargo test --release -p wavelyne-dsp --test the_amps_measured -- --nocapture`
//! — and asserts only what the decision written on `devices::amp::GuitarAmp`
//! stands on, so a change that took the reason away fails here by name.
//!
//! ⛔ **TASK-379A** fixed what it found against the Wavelyne Amp Head, and
//! `the_amp_head_measured_at_every_drive` measures and pins that: its floor off
//! the harmonics at every drive, as it ships and in class A, and its cost.
//! Its latency at every Gain is `effects_hold_their_shape.rs`'s.
//!
//! **The rigs**, each fed the same signal, in the same 128-frame blocks:
//!
//! - **Wavelyne Guitar Amp, Crunch** and **Wavelyne Guitar Amp, High Gain** — `wavelyne-amp`,
//!   Freally Handscore's amp, its closed-back 4×12 built in;
//! - **Wavelyne Amp Head → Wavelyne Cabinet** — `Wavelyne Amp Head` into `Wavelyne Cabinet`, both at their
//!   defaults but `Wavelyne Amp Head`'s Gain, which is set so the rig distorts a held
//!   220 Hz note as much as the Wavelyne Guitar Amp's voicing does (**matched drive**);
//! - **Wavelyne Amp Head alone** at the same Gains, for what each head does before a
//!   cabinet has smoothed it.
//!
//! **The DI** is MIDI Master's own electric-guitar string — the shared `synth`
//! at the workspace's tag, the factory Electric Guitar, its drive, delay and
//! reverb off — exactly the clean string Freally Handscore put through this amp
//! for its Overdriven and Distortion guitars: an E5 power chord (E2 and B2),
//! held two seconds, at −12 dBFS peak.

use std::f64::consts::{PI, TAU};
use std::time::Instant;

use freally_library::presets::{Genre, Instrument, PresetId};
use wavelyne_dsp::device::{Block, Context, StockDevice, CHANNELS};
use wavelyne_dsp::registry;

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

const RATE: f64 = 48_000.0;
/// The block every rig is run in: 128 frames, the period the CPU figure is
/// asked at.
const BLOCK: usize = 128;

/// A chain of stock devices, run in order on one buffer.
struct Rig {
    name: String,
    devices: Vec<Box<dyn StockDevice>>,
}

/// `type_id` built for [`BLOCK`] with `settings` (control id, value) applied
/// and settled, as the engine builds one.
fn device(type_id: &str, settings: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let Some(spec) = registry::find(type_id) else {
        panic!("{type_id} is not in the roster")
    };
    let params: Vec<(usize, f64)> = settings
        .iter()
        .map(|(id, value)| match spec.index_of(id) {
            Some(index) => (index, *value),
            None => panic!("{type_id} has no control {id}"),
        })
        .collect();
    match registry::build_with(type_id, &params, RATE, BLOCK) {
        Some(device) => device,
        None => panic!("{type_id} did not build"),
    }
}

impl Rig {
    fn new(name: impl Into<String>, devices: Vec<Box<dyn StockDevice>>) -> Self {
        Self {
            name: name.into(),
            devices,
        }
    }

    /// What the rig declares, end to end.
    fn latency(&self) -> usize {
        self.devices
            .iter()
            .map(|device| device.latency_samples() as usize)
            .sum()
    }

    fn reset(&mut self) {
        for device in &mut self.devices {
            device.reset();
        }
    }

    /// One block through every device, in place (planar: left, then right).
    fn block(&mut self, buf: &mut [f64]) {
        for device in &mut self.devices {
            let context = Context {
                sample_rate: RATE,
                ..Context::default()
            };
            device.process(&mut Block::split(buf, context));
        }
    }

    /// `input` on both sides, from a reset, in [`BLOCK`]s; the left side out.
    fn run(&mut self, input: &[f64]) -> Vec<f64> {
        self.reset();
        let mut out = Vec::with_capacity(input.len());
        let mut buf = vec![0.0; BLOCK * CHANNELS];
        for piece in input.chunks(BLOCK) {
            let n = piece.len();
            buf[..n].copy_from_slice(piece);
            buf[n..2 * n].copy_from_slice(piece);
            self.block(&mut buf[..2 * n]);
            out.extend_from_slice(&buf[..n]);
        }
        out
    }
}

fn sine(hz: f64, peak: f64, seconds: f64) -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (RATE * seconds) as usize;
    (0..n)
        .map(|i| peak * (TAU * hz * i as f64 / RATE).sin())
        .collect()
}

/// The DI: MIDI Master's clean electric string, an E5 power chord held for
/// `seconds`, scaled to `peak`.
fn di(peak: f64, seconds: f64) -> Vec<f64> {
    let mut engine = synth::SynthEngine::new(48_000.0);
    let mut patch = PresetId::new(Instrument::ElectricGuitar, Genre::Jazz, 0).build();
    patch.fx.drive = 0.0;
    patch.fx.delay.enabled = false;
    patch.fx.reverb.enabled = false;
    engine.set_patch(patch);
    engine.prime();
    engine.note_on(40, 0.9);
    engine.note_on(47, 0.9);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (RATE * seconds) as usize;
    let mut raw = Vec::with_capacity(n);
    let (mut left, mut right) = (vec![0.0_f32; BLOCK], vec![0.0_f32; BLOCK]);
    while raw.len() < n {
        engine.process(&mut left, &mut right);
        raw.extend(left.iter().map(|&x| f64::from(x)));
    }
    raw.truncate(n);
    let loudest = raw.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    assert!(loudest > 1e-4, "the electric string made no sound");
    raw.iter().map(|x| x * peak / loudest).collect()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.max(1e-30).log10()
}

/// The energy of DFT bin `k` of `x` (Goertzel), as the time-domain energy of
/// the sinusoid it holds.
fn bin_energy(x: &[f64], k: usize) -> f64 {
    let n = x.len();
    if k == 0 {
        let sum: f64 = x.iter().sum();
        return sum * sum / n as f64;
    }
    let coefficient = 2.0 * (2.0 * PI * k as f64 / n as f64).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &v in x {
        let s = v + coefficient * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    let power = s1 * s1 + s2 * s2 - coefficient * s1 * s2;
    if 2 * k == n {
        power / n as f64
    } else {
        2.0 * power / n as f64
    }
}

/// A steady tenth of a second from one second in: 10 Hz bins, so a tone on a
/// multiple of 10 Hz, its harmonics and their aliases all sit on bins.
fn steady(out: &[f64]) -> &[f64] {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (start, n) = (RATE as usize, (RATE / 10.0) as usize);
    &out[start..start + n]
}

/// Harmonics 2..=`last` of `hz` in `out`, each dB over the fundamental.
fn harmonics(out: &[f64], hz: f64, last: usize) -> Vec<f64> {
    let window = steady(out);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (hz / 10.0).round() as usize;
    let fundamental = bin_energy(window, step);
    (2..=last)
        .map(|k| {
            10.0 * (bin_energy(window, k * step) / fundamental)
                .max(1e-30)
                .log10()
        })
        .collect()
}

/// Every harmonic past the first over the first, dB — "how distorted".
fn distortion_db(out: &[f64], hz: f64) -> f64 {
    let window = steady(out);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (hz / 10.0).round() as usize;
    let half = window.len() / 2;
    let fundamental = bin_energy(window, step);
    let overtones: f64 = (2 * step..=half)
        .step_by(step)
        .map(|k| bin_energy(window, k))
        .sum();
    10.0 * (overtones / fundamental).log10()
}

/// What is NOT a harmonic of `hz` — aliases folded back — measured three
/// ways, each dB over the fundamental: all of it, all of it above 16 kHz, and
/// the single worst bin.
fn aliasing(out: &[f64], hz: f64) -> (f64, f64, f64) {
    let window = steady(out);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (hz / 10.0).round() as usize;
    let half = window.len() / 2;
    let fundamental = bin_energy(window, step);
    let (mut all, mut high, mut worst) = (0.0_f64, 0.0_f64, 0.0_f64);
    for k in 1..=half {
        if k % step == 0 {
            continue;
        }
        let energy = bin_energy(window, k);
        all += energy;
        if k * 10 >= 16_000 {
            high += energy;
        }
        worst = worst.max(energy);
    }
    let rel = |e: f64| 10.0 * (e / fundamental).max(1e-30).log10();
    (rel(all), rel(high), rel(worst))
}

/// The level of `hz` in the last second of `out`, correlated against the
/// probe — an integer `hz` makes a second a whole number of its cycles.
fn level_db(out: &[f64], hz: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let start = out.len() - RATE as usize;
    let (mut s, mut c) = (0.0, 0.0);
    for (i, y) in out.iter().enumerate().skip(start) {
        let phase = TAU * hz * i as f64 / RATE;
        s += y * phase.sin();
        c += y * phase.cos();
    }
    let n = (out.len() - start) as f64;
    db((2.0 * s / n).hypot(2.0 * c / n))
}

/// Where an impulse first arrives (1 % of its loudest) and where it peaks,
/// samples after it went in.
fn impulse(rig: &mut Rig) -> (usize, usize) {
    let at = 64;
    let mut input = vec![0.0; 1 << 14];
    input[at] = 1.0;
    let out = rig.run(&input);
    let loudest = out.iter().skip(at).fold(0.0_f64, |m, x| m.max(x.abs()));
    let onset = out
        .iter()
        .enumerate()
        .skip(at)
        .find(|(_, x)| x.abs() > loudest * 0.01)
        .map_or(0, |(i, _)| i - at);
    let peak = out
        .iter()
        .enumerate()
        .skip(at)
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map_or(0, |(i, _)| i - at);
    (onset, peak)
}

/// ⛔ **The lag at which `rig`'s output lines up best with Gaussian noise at
/// −18 dBFS RMS**, samples. For a bend with no memory the cross-correlation
/// is the linear path's impulse response, scaled (Bussgang's theorem), so its
/// peak is the delay at working level however hard the rig is driven.
fn lines_up(rig: &mut Rig) -> usize {
    let mut stream = wavelyne_dsp::rng::stream(379, "test/amps-lines-up");
    let noise: Vec<f64> = (0..48_000).map(|_| 0.125 * stream.gaussian()).collect();
    let out = rig.run(&noise);
    let longest = rig.latency() + 64;
    (0..=longest)
        .map(|lag| {
            let together: f64 = (4_800..noise.len() - longest)
                .map(|n| out[n + lag] * noise[n])
                .sum();
            (lag, together.abs())
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(lag, _)| lag)
}

/// Mean and 95th-percentile time of one 128-frame stereo block, µs, over the
/// DI looped (printed only: a debug build or a busy machine is no failure).
fn cpu(rig: &mut Rig, input: &[f64]) -> (f64, f64) {
    rig.reset();
    let mut buf = vec![0.0; BLOCK * CHANNELS];
    let blocks: Vec<&[f64]> = input.chunks_exact(BLOCK).collect();
    for piece in blocks.iter().cycle().take(400) {
        buf[..BLOCK].copy_from_slice(piece);
        buf[BLOCK..].copy_from_slice(piece);
        rig.block(&mut buf);
    }
    let mut times: Vec<f64> = Vec::with_capacity(8_000);
    for piece in blocks.iter().cycle().take(8_000) {
        buf[..BLOCK].copy_from_slice(piece);
        buf[BLOCK..].copy_from_slice(piece);
        let start = Instant::now();
        rig.block(&mut buf);
        times.push(start.elapsed().as_secs_f64() * 1e6);
    }
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    times.sort_by(f64::total_cmp);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p95 = times[(times.len() as f64 * 0.95) as usize];
    (mean, p95)
}

/// The Wavelyne Guitar Amp in one voicing (0 Crunch, 1 High Gain).
fn guitar_amp(model: f64) -> Rig {
    let name = if model < 0.5 {
        "Wavelyne Guitar Amp, Crunch"
    } else {
        "Wavelyne Guitar Amp, High Gain"
    };
    Rig::new(name, vec![device("guitar_amp", &[("model", model)])])
}

fn head(gain_db: f64) -> Rig {
    Rig::new(
        format!("Wavelyne Amp Head {gain_db:.0} dB"),
        vec![device("amp_head", &[("gain", gain_db)])],
    )
}

fn head_and_cabinet(gain_db: f64) -> Rig {
    Rig::new(
        format!("Wavelyne Amp Head {gain_db:.0} dB > Cabinet"),
        vec![
            device("amp_head", &[("gain", gain_db)]),
            device("cabinet", &[]),
        ],
    )
}

/// The held note matched drive is judged on: 220 Hz at −18 dBFS.
const HELD_HZ: f64 = 220.0;
const HELD_PEAK: f64 = 0.125_9;

/// `Wavelyne Amp Head`'s Gain (whole dB, 0–48) at which head → cabinet distorts the held
/// note as much as `target` dB, and how far off that is.
fn matched_gain(target: f64) -> (f64, f64) {
    let note = sine(HELD_HZ, HELD_PEAK, 1.2);
    let mut best = (0.0, f64::INFINITY);
    for gain in 0..=48 {
        let gain = f64::from(gain);
        let got = distortion_db(&head_and_cabinet(gain).run(&note), HELD_HZ);
        if (got - target).abs() < best.1.abs() {
            best = (gain, got - target);
        }
    }
    best
}

#[test]
fn the_guitar_amp_measured_against_the_amp_head_and_the_cabinet() {
    let held = sine(HELD_HZ, HELD_PEAK, 1.2);
    let crunch_drive = distortion_db(&guitar_amp(0.0).run(&held), HELD_HZ);
    let high_drive = distortion_db(&guitar_amp(1.0).run(&held), HELD_HZ);
    let (crunch_gain, crunch_off) = matched_gain(crunch_drive);
    let (high_gain, high_off) = matched_gain(high_drive);
    println!(
        "matched drive (220 Hz at -18 dBFS, harmonics over the fundamental): \
         Crunch {crunch_drive:.1} dB = Wavelyne Amp Head at {crunch_gain:.0} dB ({crunch_off:+.1}); \
         High Gain {high_drive:.1} dB = Wavelyne Amp Head at {high_gain:.0} dB ({high_off:+.1})"
    );

    let mut rigs = vec![
        guitar_amp(0.0),
        head_and_cabinet(crunch_gain),
        head(crunch_gain),
        guitar_amp(1.0),
        head_and_cabinet(high_gain),
        head(high_gain),
    ];

    // ── Harmonics ───────────────────────────────────────────────────────────
    println!("\nharmonics 2-9 of 220 Hz at -18 dBFS, dB over the fundamental");
    let mut spectra = Vec::new();
    for rig in &mut rigs {
        let h = harmonics(&rig.run(&held), HELD_HZ, 9);
        let cells: Vec<String> = h.iter().map(|v| format!("{v:6.1}")).collect();
        println!("  {:<34} {}", rig.name, cells.join(" "));
        spectra.push(h);
    }

    // ── Aliasing ────────────────────────────────────────────────────────────
    println!(
        "\naliasing: 3.1 kHz, energy off its harmonics over the fundamental, dB \
         (all / above 16 kHz / worst bin)"
    );
    let mut alias = Vec::new();
    for rig in &mut rigs {
        let quiet = aliasing(&rig.run(&sine(3_100.0, 0.25, 1.2)), 3_100.0);
        let loud = aliasing(&rig.run(&sine(3_100.0, 1.0, 1.2)), 3_100.0);
        println!(
            "  {:<34} -12 dBFS {:6.1} {:6.1} {:6.1} | 0 dBFS {:6.1} {:6.1} {:6.1}",
            rig.name, quiet.0, quiet.1, quiet.2, loud.0, loud.1, loud.2
        );
        alias.push((quiet, loud));
    }

    // ── Dynamics, on the DI ─────────────────────────────────────────────────
    let chord = di(0.25, 2.0);
    let soft = di(0.0625, 2.0);
    let crest = |x: &[f64]| db(x.iter().fold(0.0_f64, |m, v| m.max(v.abs())) / rms(x));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let span = |x: &[f64], from: f64, to: f64| -> f64 {
        rms(&x[(from * RATE) as usize..(to * RATE) as usize])
    };
    println!(
        "\nthe DI chord (E2+B2, 2 s, -12 dBFS peak): crest {:.1} dB, \
         decays {:.1} dB from 0.05-0.25 s to 1.5-1.7 s",
        crest(&chord),
        db(span(&chord, 1.5, 1.7) / span(&chord, 0.05, 0.25))
    );
    println!("  rig                                out RMS  crest  +12 dB in gives  decay");
    let mut dynamics = Vec::new();
    for rig in &mut rigs {
        let out = rig.run(&chord);
        let quiet = rig.run(&soft);
        let loud_rms = db(rms(&out));
        let rise = loud_rms - db(rms(&quiet));
        let decay = db(span(&out, 1.5, 1.7) / span(&out, 0.05, 0.25));
        println!(
            "  {:<34} {:6.1}  {:5.1}  {:+6.1} dB         {:+5.1}",
            rig.name,
            loud_rms,
            crest(&out),
            rise,
            decay
        );
        dynamics.push((crest(&out), rise, decay));
    }

    // ── Small-signal response ───────────────────────────────────────────────
    const PROBES: [f64; 9] = [
        63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 12_000.0,
    ];
    println!("\nresponse at -50 dBFS, dB against 1 kHz (63 125 250 500 1k 2k 4k 8k 12k Hz)");
    for rig in &mut rigs {
        let levels: Vec<f64> = PROBES
            .iter()
            .map(|hz| level_db(&rig.run(&sine(*hz, 0.003_16, 1.5)), *hz))
            .collect();
        let cells: Vec<String> = levels
            .iter()
            .map(|v| format!("{:6.1}", v - levels[4]))
            .collect();
        println!("  {:<34} {}", rig.name, cells.join(" "));
    }
    let cabinet = device("cabinet", &[]);
    let built_in: Vec<f64> = PROBES
        .iter()
        .map(|hz| wavelyne_amp::cabinet_db_at(48_000.0, *hz))
        .collect();
    let cabinet: Vec<f64> = PROBES
        .iter()
        .map(|hz| cabinet.curve_db_at(*hz).unwrap_or(f64::NAN))
        .collect();
    println!("the cabinets alone, dB against 1 kHz");
    for (name, curve) in [
        ("Wavelyne Guitar Amp's 4x12", &built_in),
        ("Wavelyne Cabinet (defaults)", &cabinet),
    ] {
        let cells: Vec<String> = curve
            .iter()
            .map(|v| format!("{:6.1}", v - curve[4]))
            .collect();
        println!("  {name:<34} {}", cells.join(" "));
    }

    // ── Latency and CPU ─────────────────────────────────────────────────────
    // ⚠ "Lines up" is where −18 dBFS noise lines up best with what comes out:
    // a delay that means something through a head driven hard, where a
    // full-scale impulse's onset and peak are its clipped ringing — see
    // `the_amp_head_declares_its_latency_at_every_gain` (TASK-379A).
    println!("\nlatency (declared / impulse onset / impulse peak / noise lines up, samples) and one 128-frame stereo block at 48 kHz (mean / p95 µs, of 2,667)");
    let loop_input = di(0.25, 2.0);
    for rig in &mut rigs {
        let declared = rig.latency();
        let (onset, peak) = impulse(rig);
        let lag = lines_up(rig);
        let (mean, p95) = cpu(rig, &loop_input);
        println!(
            "  {:<34} {declared:4} / {onset:4} / {peak:4} / {lag:4}    {mean:7.1} / {p95:7.1}",
            rig.name
        );
    }

    // ⛔ Every number is a number.
    for (quiet, loud) in &alias {
        for v in [quiet.0, quiet.1, quiet.2, loud.0, loud.1, loud.2] {
            assert!(v.is_finite(), "an aliasing figure is not a number");
        }
    }
    for (crest, rise, decay) in &dynamics {
        assert!(crest.is_finite() && rise.is_finite() && decay.is_finite());
    }

    // ⛔⛔ **WHAT KEEPING BOTH STANDS ON** — see `devices::amp::GuitarAmp`. Each
    // line is a measured difference the decision names; a change that took one
    // away fails here by name, and the decision has to be made again.
    //
    // ▶ The comparison is fair: the Wavelyne Amp Head can be set to distort the held
    // note as much as each voicing does.
    assert!(
        crunch_off.abs() < 1.0 && high_off.abs() < 1.0,
        "the Wavelyne Amp Head no longer reaches the Wavelyne Guitar Amp's drive \
         ({crunch_off:+.1} dB, {high_off:+.1} dB), so nothing below compares like with like"
    );
    // ▶ At matched drive, the Wavelyne Guitar Amp puts far less energy anywhere but on
    // the harmonics — at least 10 dB less, at both levels and in both voicings.
    // ⚠ **It was 20 and is 10 since TASK-379A, which made the Wavelyne Amp Head cleaner
    // rather than the Wavelyne Guitar Amp worse**: the head's class AB crossover is
    // averaged now, and at the Crunch match (36 dB) a −12 dBFS tone through
    // head and cabinet went from −65 to −85 dB. Measured: 15 dB less at the
    // closest (35 before), 41 at the High Gain match, where the head's triodes
    // set its floor.
    let worst_of = |rig: usize| alias[rig].0 .0.max(alias[rig].1 .0);
    let best_of = |rig: usize| alias[rig].0 .0.min(alias[rig].1 .0);
    for (amp, heads) in [(0, [1, 2]), (3, [4, 5])] {
        for head in heads {
            assert!(
                worst_of(amp) < best_of(head) - 10.0,
                "{} aliases {:.1} dB and {} {:.1} dB",
                rigs[amp].name,
                worst_of(amp),
                rigs[head].name,
                best_of(head)
            );
        }
    }
    // ▶ The Wavelyne Guitar Amp's stages are biased, so its second harmonic stands well
    // above the Wavelyne Amp Head's at the same drive (measured: 11 and 24 dB).
    for (amp, head) in [(0, 1), (3, 4)] {
        assert!(
            spectra[amp][0] > spectra[head][0] + 6.0,
            "{}'s second harmonic is {:.1} dB and {}'s {:.1} dB",
            rigs[amp].name,
            spectra[amp][0],
            rigs[head].name,
            spectra[head][0]
        );
    }
    // ▶ And the cabinets are different cabinets: the Wavelyne Guitar Amp's closed-back
    // 4×12 takes the top away (−14.5 dB at 8 kHz against 1 kHz) where the
    // Wavelyne Cabinet at its defaults keeps it (−1.9 dB).
    let at_8k = |curve: &[f64]| curve[7] - curve[4];
    assert!(
        at_8k(&cabinet) - at_8k(&built_in) > 6.0,
        "at 8 kHz the built-in 4x12 is {:.1} dB and the Wavelyne Cabinet {:.1} dB",
        at_8k(&built_in),
        at_8k(&cabinet)
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// TASK-379A — the Wavelyne Amp Head, as the Wavelyne Guitar Amp's measurement found it
// ─────────────────────────────────────────────────────────────────────────────

/// The Wavelyne Amp Head at `gain_db` in class A — the same head without the crossover.
fn head_class_a(gain_db: f64) -> Rig {
    Rig::new(
        format!("Wavelyne Amp Head {gain_db:.0} dB, class A"),
        vec![device("amp_head", &[("gain", gain_db), ("class", 0.0)])],
    )
}

/// One 128-frame stereo block of `a` and of `b`, µs, the two timed turn about
/// over the DI looped, so a busy machine slows both alike: each one's median
/// and its fastest tenth (the 10th percentile — what a block costs when
/// nothing else is running).
fn cpu_side_by_side(a: &mut Rig, b: &mut Rig, input: &[f64]) -> [(f64, f64); 2] {
    a.reset();
    b.reset();
    let mut buf = vec![0.0; BLOCK * CHANNELS];
    let blocks: Vec<&[f64]> = input.chunks_exact(BLOCK).collect();
    let mut times = [Vec::with_capacity(6_000), Vec::with_capacity(6_000)];
    for (turn, piece) in blocks.iter().cycle().take(6_400).enumerate() {
        for (rig, slot) in [(&mut *a, 0), (&mut *b, 1)] {
            buf[..BLOCK].copy_from_slice(piece);
            buf[BLOCK..].copy_from_slice(piece);
            let start = Instant::now();
            rig.block(&mut buf);
            if turn >= 400 {
                times[slot].push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
    }
    times.map(|mut times| {
        times.sort_by(f64::total_cmp);
        (times[times.len() / 2], times[times.len() / 10])
    })
}

#[test]
fn the_amp_head_measured_at_every_drive() {
    // ⛔⛔ **TASK-379A — WHAT THE GUITAR AMP'S MEASUREMENT FOUND AGAINST THE
    // AMP HEAD, MEASURED AT EVERY DRIVE AND PINNED AS FIXED.** Its latency at
    // every Gain is `effects_hold_their_shape.rs`'s gate; this is its floor and
    // its cost.
    //
    // ## The floor: energy off the harmonics of a 3.1 kHz tone
    //
    // ▶ **Two things made it, and the second is the design's limit.**
    //
    // - **The class AB crossover, point by point** — the one bend in the head
    //   its antiderivative did not average. A corner folds harmonics into the
    //   band from the 8× rate, and it set the floor at every Gain up to 30 dB:
    //   −66 dB at the default with a full-scale tone, where class A — the same
    //   head without the crossover — puts −104. Averaged (`Crossover` in
    //   `devices::amp`), −85; and at −12 dBFS, −104 where it was −77.
    // - **The first triode, driven 30–45 dB past its knee** from 36 dB of
    //   Gain: −60 dB whatever the class. All of the head's gain is in front of
    //   that one stage and its edges outrun 8× and first-order averaging — the
    //   honest limit written in `devices::amp`'s header. The pins below say
    //   so: from 42 dB up, class AB's floor IS class A's.
    //
    // ⚠ Not noise by design: the head has no hiss or hum control, and a
    // −12 dBFS tone at 0 dB of Gain reads −121 dB.
    println!(
        "\nAmp Head alone, 3.1 kHz: energy off its harmonics over the fundamental, dB \
         (all / above 16 kHz / worst bin), as it ships (class AB) and in class A"
    );
    let mut floors = Vec::new();
    for gain in [0.0, 6.0, 12.0, 18.0, 24.0, 30.0, 36.0, 42.0, 47.0, 48.0] {
        for level in [0.25, 1.0] {
            let tone = sine(3_100.0, level, 1.2);
            let ab = aliasing(&head(gain).run(&tone), 3_100.0);
            let a = aliasing(&head_class_a(gain).run(&tone), 3_100.0);
            println!(
                "  {gain:4.0} dB at {:>3} dBFS: AB {:6.1} {:6.1} {:6.1} | A {:6.1} {:6.1} {:6.1}",
                if level < 0.5 { "-12" } else { "0" },
                ab.0,
                ab.1,
                ab.2,
                a.0,
                a.1,
                a.2
            );
            floors.push((gain, level, ab.0, a.0));
        }
    }

    // ── The cost ────────────────────────────────────────────────────────────
    // ▶ **Most of it was the loop order, not the arithmetic.** The power
    // section is a chain (its feedback is one sample deep), and the three
    // triodes used to run inside the same per-sample loop, queued behind it.
    // Run stage by stage over the block they overlap, and their arithmetic is
    // unchanged to the bit. See `AmpHead::process`.
    //
    // ▶ **Measured both ways back to back**, the per-sample loop put back for
    // one run (2026-10-31, fastest tenth): **464 µs before, 370 after**, the
    // Wavelyne Guitar Amp 54 both times — 8.6 Guitar Amps before, 6.8 after, a fifth
    // off. On a quieter run the head took 183 µs to the Wavelyne Guitar Amp's 31
    // (5.8). ⚠ What is left is `crate::oversample` (about 36 µs a stereo block),
    // the base-rate `Svf`s (about 30), the triodes' `cosh` and `ln`, and the
    // power section's chain — shared code, or the sound.
    //
    // ⚠ **Against the Wavelyne Guitar Amp, timed turn about**, because a wall-clock
    // figure on a shared machine moves with whatever else runs, and a ratio of
    // two things timed together moves far less. The pin uses each one's
    // fastest tenth: what a block costs when nothing else is in the way.
    let loop_input = di(0.25, 2.0);
    let [(head_median, head_fast), (amp_median, amp_fast)] =
        cpu_side_by_side(&mut head(18.0), &mut guitar_amp(0.0), &loop_input);
    println!(
        "\none 128-frame stereo block at 48 kHz, µs of 2,667 (median / fastest tenth): \
         Wavelyne Amp Head at its defaults {head_median:.1} / {head_fast:.1}, \
         Wavelyne Guitar Amp (Crunch) {amp_median:.1} / {amp_fast:.1} — {:.1} / {:.1} times",
        head_median / amp_median,
        head_fast / amp_fast
    );

    for (gain, _, ab, a) in &floors {
        assert!(
            ab.is_finite() && a.is_finite(),
            "a floor at {gain} dB is not a number"
        );
    }
    // ⛔ At its defaults: −104 at −12 dBFS (−77 before), −85 at full scale (−66).
    for (gain, level, ab, _) in &floors {
        if (*gain - 18.0).abs() < 0.5 {
            let limit = if *level < 0.5 { -100.0 } else { -80.0 };
            assert!(
                *ab < limit,
                "at its default Gain and {level} the floor is {ab:.1} dB"
            );
        }
    }
    for (gain, level, ab, a) in &floors {
        // ⛔ The crossover's share, anywhere: at most 21 dB over class A —
        // measured 20 at the worst, where a full-scale tone meets the default
        // Gain (41 before).
        assert!(
            *ab < a + 21.0,
            "at {gain} dB and {level}, class AB's floor is {ab:.1} dB and class A's {a:.1}"
        );
        // ⛔ From 42 dB up, the floor is the triodes', not the crossover's.
        if *gain >= 42.0 {
            assert!(
                (ab - a).abs() < 3.0,
                "at {gain} dB and {level}, class AB reads {ab:.1} dB and class A {a:.1}"
            );
        }
        // ⚠ And nowhere worse than the hard-driven limit it has.
        assert!(
            *ab < -55.0,
            "at {gain} dB and {level} the floor is {ab:.1} dB"
        );
    }
    // ⛔ The cost: under 7.5 Guitar Amps — 8.6 before, 5.8 to 6.9 after, as
    // measured above — a stereo head at 8× against a mono amp at 8×.
    assert!(
        head_fast < 7.5 * amp_fast,
        "the Wavelyne Amp Head's fastest tenth is {head_fast:.1} µs a block, {:.1} Guitar Amps",
        head_fast / amp_fast
    );
}
