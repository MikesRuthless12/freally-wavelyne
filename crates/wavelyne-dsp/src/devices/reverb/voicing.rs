//! ⛔⛔ **`Wavelyne Reverb`'s modes and colour eras** — TASK-643.
//!
//! ▶ **Twenty-two modes and three eras over ONE network.** Every mode is a
//! voicing of the crate's [`crate::fdn::Fdn`] — how big its lines are, how
//! densely they mix, how the top dies away, how the lines move, what reaches
//! the tank first — never a second network. The register's reference counts
//! twenty-two algorithms; each mode here answers one of their behaviours, as
//! the register describes them (`docs/flagship-register.json`), under a name
//! of ours. ⛔ No reference's mode name, era label or preset is in this file.
//!
//! ⛔ **Mode 0 is the reverb every project before TASK-643 was saved with**,
//! voiced at exactly one in every factor, so an old project sounds as it did
//! (`the_defaults_sound_as_they_did_before_the_flagship`).
//!
//! ## The three eras of ours
//!
//! The same mode heard through three generations of digital reverb hardware,
//! described by what they did rather than by any product: **Modern** is full
//! bandwidth with clean modulation; **Classic Digital** runs at the full rate
//! but band-limited near 15 kHz, its line modulation noisy; **Early Digital**
//! is band-limited near 8 kHz and run at half the rate (its samples held, so
//! the converters' images and the modulation's grain are left in), with a
//! noisier modulation still. See [`ERAS`].

use crate::fdn::LINES;
use crate::rng::Stream;

/// ⛔ **How a mode moves its lines.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motion {
    /// The slow out-of-step sine every reverb had — [`crate::fdn::Fdn::process`].
    Sine,
    /// Each line at its own rate: a detuned, ensemble chorus.
    Detuned,
    /// Each line a smoothed, seeded random walk: the randomised-delay spaces.
    Random,
    /// Wow, flutter and a fast random walk together: unstable, tape-like.
    Chaotic,
}

/// ⛔ **One mode's voicing** — every factor is one for mode 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Voicing {
    /// Its name, ours.
    pub(super) name: &'static str,
    /// × the tank size the Size control asks for.
    pub(super) size: f64,
    /// × the input diffusion.
    pub(super) diffusion: f64,
    /// The mixing's density (`1.0` the Hadamard) — see `Fdn::set_density`.
    pub(super) density: f64,
    /// × the damping corner.
    pub(super) damping: f64,
    /// Whether the Low Decay control applies. ⚠ A plate's bass does not ring
    /// longer than its top, so the plate-voiced modes leave it out.
    pub(super) low_decay: bool,
    /// × the modulation depth.
    pub(super) depth: f64,
    /// How the lines move.
    pub(super) motion: Motion,
    /// Its own early reflections, linear (`0.0` none) — the Early Level
    /// control trims this.
    pub(super) early: f64,
    /// Its own build-up, in milliseconds, before the Attack control's.
    pub(super) build_ms: f64,
    /// Tape-like saturation on the way in and out, `0.0` none.
    pub(super) saturation: f64,
    /// Fixed-point and converter grit.
    pub(super) grit: bool,
    /// ⛔ Brightened in the two older eras — the register's "aperture".
    pub(super) aperture: bool,
    /// A high-frequency roll-off on the tail, in hertz (`0.0` none).
    pub(super) air_hz: f64,
    /// ⛔ The multitap engine replaces the tank: gated and reverse shapes.
    pub(super) shaped: bool,
    /// Its early reflections drift in time (the ambience).
    pub(super) drifting_early: bool,
    /// Its early reflections are smeared by the Diffusion control (the room
    /// machine, whose early diffusion sets their density).
    pub(super) early_diffused: bool,
}

/// The voicing every factor of which is one.
const NEUTRAL: Voicing = Voicing {
    name: "Grand Hall",
    size: 1.0,
    diffusion: 1.0,
    density: 1.0,
    damping: 1.0,
    low_decay: true,
    depth: 1.0,
    motion: Motion::Sine,
    early: 0.0,
    build_ms: 0.0,
    saturation: 0.0,
    grit: false,
    aperture: false,
    air_hz: 0.0,
    shaped: false,
    drifting_early: false,
    early_diffused: false,
};

/// ⛔ **How many modes** — the register's reference counts twenty-two.
pub(super) const MODE_COUNT: usize = 22;

/// ⛔⛔ **The twenty-two modes**, each answering one behaviour of the
/// reference's (the register's `builderNotes`, mode by mode, in order).
pub(super) const MODES: [Voicing; MODE_COUNT] = [
    // 1: a large hall with a huge image, density from sparse to dense (Late
    // Diffusion), chorused — and the tank every old project was saved on.
    NEUTRAL,
    // 2: a brighter hall, a brighter onset and deeper, lusher modulation.
    Voicing {
        name: "Brilliant Hall",
        diffusion: 0.9,
        damping: 1.6,
        depth: 2.0,
        early: 0.25,
        ..NEUTRAL
    },
    // 3: an early digital plate: dense, bright, chorused tails.
    Voicing {
        name: "Studio Plate",
        size: 0.4,
        diffusion: 1.15,
        damping: 1.5,
        low_decay: false,
        depth: 1.5,
        ..NEUTRAL
    },
    // 4: an early digital room: moderate early density, a darker tone.
    Voicing {
        name: "Live Room",
        size: 0.5,
        diffusion: 0.7,
        density: 0.85,
        damping: 0.6,
        depth: 0.6,
        early: 0.5,
        ..NEUTRAL
    },
    // 5: a chamber, transparent and dense, less coloured than plate or room.
    Voicing {
        name: "Clear Chamber",
        size: 0.6,
        damping: 1.2,
        depth: 0.8,
        early: 0.3,
        ..NEUTRAL
    },
    // 6: a randomised-delay space: deep, wide, a slow attack, more diffusion.
    Voicing {
        name: "Drifting Space",
        size: 1.3,
        diffusion: 1.15,
        depth: 2.5,
        motion: Motion::Random,
        build_ms: 60.0,
        ..NEUTRAL
    },
    // 7: the same space with a lush chorus in place of the randomisation.
    Voicing {
        name: "Swirling Space",
        size: 1.3,
        diffusion: 1.15,
        depth: 3.0,
        motion: Motion::Detuned,
        build_ms: 60.0,
        ..NEUTRAL
    },
    // 8: an ambience: time-varying randomised early reflections and a tail.
    Voicing {
        name: "Halo",
        size: 0.5,
        diffusion: 0.8,
        damping: 1.2,
        early: 1.0,
        drifting_early: true,
        ..NEUTRAL
    },
    // 9: transparent and naturalistic: discrete early reflections, a fast
    // build to density, detuned modulation.
    Voicing {
        name: "Open Air",
        diffusion: 0.6,
        damping: 1.3,
        depth: 1.2,
        motion: Motion::Detuned,
        early: 0.7,
        ..NEUTRAL
    },
    // 10: a hall with fixed-point and converter grit: warm, dense, rough.
    Voicing {
        name: "Rough Hall",
        damping: 0.7,
        depth: 1.5,
        saturation: 0.3,
        grit: true,
        ..NEUTRAL
    },
    // 11: the grit on a plate: high density, wide, a slight metallic sheen.
    Voicing {
        name: "Rough Plate",
        size: 0.4,
        density: 0.8,
        damping: 1.2,
        low_decay: false,
        grit: true,
        ..NEUTRAL
    },
    // 12: the clean plate: smooth at every length, lush, no metallic edge.
    Voicing {
        name: "Silk Plate",
        size: 0.45,
        diffusion: 1.15,
        damping: 1.3,
        low_decay: false,
        depth: 2.5,
        motion: Motion::Detuned,
        ..NEUTRAL
    },
    // 13: a smooth, transparent room in the clean plate's style.
    Voicing {
        name: "Silk Room",
        size: 0.55,
        diffusion: 0.9,
        depth: 1.5,
        motion: Motion::Detuned,
        early: 0.3,
        ..NEUTRAL
    },
    // 14: a random room or hall, a tighter attack, a smoother decay.
    Voicing {
        name: "Drift Room",
        size: 0.8,
        depth: 1.2,
        motion: Motion::Random,
        early: 0.2,
        ..NEUTRAL
    },
    // 15: gated and reverse shapes from a multitap and short diffusers.
    Voicing {
        name: "Shaped Tail",
        shaped: true,
        ..NEUTRAL
    },
    // 16: the first hall with unstable modulation and tape-like saturation.
    Voicing {
        name: "Warped Hall",
        damping: 0.9,
        depth: 1.5,
        motion: Motion::Chaotic,
        saturation: 0.5,
        ..NEUTRAL
    },
    // 17: a chamber made smooth yet unstable by wow and flutter.
    Voicing {
        name: "Warped Chamber",
        size: 0.6,
        depth: 1.4,
        motion: Motion::Chaotic,
        saturation: 0.3,
        early: 0.3,
        ..NEUTRAL
    },
    // 18: the chaotic movement on a colourless network.
    Voicing {
        name: "Warped Glass",
        size: 0.8,
        diffusion: 0.7,
        damping: 4.0,
        low_decay: false,
        depth: 1.5,
        motion: Motion::Chaotic,
        ..NEUTRAL
    },
    // 19: a cathedral: big but clear, ensemble modulation, a real roll-off.
    Voicing {
        name: "Great Church",
        size: 2.0,
        damping: 0.8,
        depth: 1.8,
        motion: Motion::Detuned,
        early: 0.2,
        air_hz: 7_000.0,
        ..NEUTRAL
    },
    // 20: a room simulator after an early digital room box: high echo
    // density, lush modulation, its early diffusion setting their density.
    Voicing {
        name: "Room Machine",
        size: 0.5,
        depth: 2.0,
        early: 0.8,
        early_diffused: true,
        ..NEUTRAL
    },
    // 21: an early digital chamber rebuilt: modern modulation, brightened in
    // the older eras.
    Voicing {
        name: "Machine Chamber",
        size: 0.6,
        damping: 1.1,
        depth: 1.3,
        motion: Motion::Random,
        early: 0.3,
        aperture: true,
        ..NEUTRAL
    },
    // 22: an early digital concert hall: open, less metallic, modulation
    // spread through the network.
    Voicing {
        name: "Machine Hall",
        size: 1.1,
        damping: 1.1,
        depth: 1.6,
        motion: Motion::Random,
        early: 0.15,
        aperture: true,
        ..NEUTRAL
    },
];

/// ⛔ **One colour era**: a bandwidth, a rate, and how noisy the modulation is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Era {
    /// Where the band stops, in hertz (`0.0` full bandwidth).
    pub(super) band_hz: f64,
    /// How many samples each internal sample is held for (`1` full rate).
    pub(super) hold: usize,
    /// How far the lines' noisy modulation reaches, in samples at 48 kHz.
    pub(super) jitter: f64,
    /// How often that noise moves, in hertz.
    pub(super) jitter_hz: f64,
}

/// ⛔ **The three eras of ours**, newest first — see the module note.
pub(super) const ERAS: [Era; 3] = [
    Era {
        band_hz: 0.0,
        hold: 1,
        jitter: 0.0,
        jitter_hz: 0.0,
    },
    Era {
        band_hz: 15_000.0,
        hold: 1,
        jitter: 0.6,
        jitter_hz: 30.0,
    },
    Era {
        band_hz: 8_000.0,
        hold: 2,
        jitter: 1.2,
        jitter_hz: 12.0,
    },
];

/// ⛔ **The lines' movement** — every law but the plain sine, each seeded.
///
/// ⚠ **Drawn on the audio thread from a `Stream`**, which is two multiplies
/// and a shift and allocates nothing; re-seeded from the project's seed when
/// it changes, so the same seed re-renders the same tail
/// (`a_seed_re_renders_the_same_tail`).
#[derive(Clone, Debug)]
pub(super) struct Movement {
    /// The draws.
    rng: Stream,
    /// The project seed it was last seeded from.
    seeded: Option<u64>,
    /// Where each line's walk is.
    walk: [f64; LINES],
    /// Where each line's walk is heading.
    target: [f64; LINES],
    /// Samples until the walk draws new targets.
    countdown: usize,
    /// Each line's own phase, for the detuned law.
    phases: [f64; LINES],
    /// The era's noise, per line.
    jitter: [f64; LINES],
    /// Where the era's noise is heading, per line.
    jitter_target: [f64; LINES],
    /// Samples until the era's noise draws again.
    jitter_countdown: usize,
    /// ⛔ The one transport wobble the crate has (`devices::Wobble`).
    wobble: crate::devices::Wobble,
}

/// The domain the movement draws from.
const DOMAIN: &str = "reverb/motion";

impl Movement {
    /// At rest, seeded from zero until a project's seed arrives.
    pub(super) fn new() -> Self {
        Self {
            rng: crate::rng::stream(0, DOMAIN),
            seeded: None,
            walk: [0.0; LINES],
            target: [0.0; LINES],
            countdown: 0,
            phases: core::array::from_fn(|index| {
                #[allow(clippy::cast_precision_loss)]
                let at = index as f64 * 0.618_033_988_75;
                at.fract()
            }),
            jitter: [0.0; LINES],
            jitter_target: [0.0; LINES],
            jitter_countdown: 0,
            wobble: crate::devices::Wobble::default(),
        }
    }

    /// ⛔ **Seeded from the project** — only when the seed changed.
    pub(super) fn seed(&mut self, seed: u64) {
        if self.seeded != Some(seed) {
            self.seeded = Some(seed);
            self.restart();
        }
    }

    /// Back to the start of the seed's stream, every walk at rest.
    pub(super) fn restart(&mut self) {
        self.rng = crate::rng::stream(self.seeded.unwrap_or(0), DOMAIN);
        self.walk = [0.0; LINES];
        self.target = [0.0; LINES];
        self.countdown = 0;
        self.jitter = [0.0; LINES];
        self.jitter_target = [0.0; LINES];
        self.jitter_countdown = 0;
        self.wobble.reset();
        for (index, phase) in self.phases.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let at = index as f64 * 0.618_033_988_75;
            *phase = at.fract();
        }
    }

    /// ⛔ **One frame of every line's offset**, in samples, written into
    /// `out` — for every law but the plain sine, which the tank runs itself.
    ///
    /// `depth` is in samples, `rate` in hertz; `era` adds its noise.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn offsets(
        &mut self,
        motion: Motion,
        depth: f64,
        rate: f64,
        sine_phase: f64,
        era: Era,
        era_scale: f64,
        sample_rate: f64,
        out: &mut [f64; LINES],
    ) {
        let rate = rate.max(0.01);
        match motion {
            Motion::Sine => {
                for (index, slot) in out.iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let angle =
                        (sine_phase + index as f64 * 0.618_033_988_75) * core::f64::consts::TAU;
                    *slot = depth * angle.sin();
                }
            }
            Motion::Detuned => {
                for (index, (slot, phase)) in out.iter_mut().zip(&mut self.phases).enumerate() {
                    // ⚠ Each line at its own rate, from 0.7× to 1.3× the
                    // control: never two in step for long.
                    #[allow(clippy::cast_precision_loss)]
                    let own = rate * (0.7 + 0.6 * index as f64 / (LINES - 1) as f64);
                    *phase = (*phase + own / sample_rate).fract();
                    *slot = depth * (*phase * core::f64::consts::TAU).sin();
                }
            }
            Motion::Random => {
                self.walk_step(rate, sample_rate);
                for (slot, walk) in out.iter_mut().zip(&self.walk) {
                    *slot = depth * walk;
                }
            }
            Motion::Chaotic => {
                // ⚠ Three times as fast as the random spaces' walk, with the
                // transport's wow and flutter under it: the pitch wanders
                // and catches, as tape does.
                self.walk_step(rate * 3.0, sample_rate);
                let wobble = self.wobble.advance(1.0, 0.6, sample_rate);
                for (slot, walk) in out.iter_mut().zip(&self.walk) {
                    *slot = depth * 0.6f64.mul_add(*walk, 0.8 * wobble);
                }
            }
        }
        if era.jitter > 0.0 {
            let reach = era.jitter * era_scale;
            self.jitter_step(era.jitter_hz, sample_rate);
            for (slot, noise) in out.iter_mut().zip(&self.jitter) {
                *slot = reach.mul_add(*noise, *slot);
            }
        }
    }

    /// The random walk, one sample on: new targets `4 × rate` times a
    /// second, approached smoothly.
    fn walk_step(&mut self, rate: f64, sample_rate: f64) {
        if self.countdown == 0 {
            for target in &mut self.target {
                *target = self.rng.bipolar();
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let every = (sample_rate / (rate * 4.0)).max(1.0) as usize;
            self.countdown = every;
        }
        self.countdown -= 1;
        // ⚠ A one-pole at the rate, so the walk is a curve, never a step —
        // a stepped read position is a click.
        let pole = (-core::f64::consts::TAU * rate / sample_rate).exp();
        for (walk, target) in self.walk.iter_mut().zip(&self.target) {
            *walk = pole.mul_add(*walk - target, *target);
        }
    }

    /// The era's noise, one sample on.
    fn jitter_step(&mut self, rate: f64, sample_rate: f64) {
        if self.jitter_countdown == 0 {
            for target in &mut self.jitter_target {
                *target = self.rng.bipolar();
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let every = (sample_rate / rate.max(0.1)).max(1.0) as usize;
            self.jitter_countdown = every;
        }
        self.jitter_countdown -= 1;
        let pole = (-core::f64::consts::TAU * rate * 2.0 / sample_rate).exp();
        for (noise, target) in self.jitter.iter_mut().zip(&self.jitter_target) {
            *noise = pole.mul_add(*noise - target, *target);
        }
    }
}

/// ⛔ **Tape-like saturation**: transparent when quiet, rounding when loud,
/// its level kept — `amount` from nothing to a hard push.
pub(super) fn saturate(sample: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return sample;
    }
    let drive = 1.0 + amount * 3.0;
    (sample * drive).tanh() / drive
}

/// ⛔ **A fixed-point word of `bits`**, rounded — the grit of an early
/// converter. ⚠ No dither: the grit is the point. Silence stays silence.
pub(super) fn quantise(sample: f64, bits: f64) -> f64 {
    let steps = (bits.clamp(2.0, 30.0) - 1.0).exp2();
    (sample * steps).round() / steps
}

/// ⛔ **A word of `bits` significant bits** — the grit of early fixed-point
/// arithmetic, kept relative to the sample's own size: every sample loses the
/// same fraction of its precision however quiet it is, so the grain rides on
/// the whole tail and never cuts its end off (an absolute word would truncate
/// a quiet tail to nothing, and a decay measured through it would read short).
/// ⚠ Truncated towards zero, as the hardware's adders did; zero stays zero.
pub(super) fn coarsen(sample: f64, bits: u32) -> f64 {
    let kept = bits.clamp(1, 52);
    let mask = !((1_u64 << (52 - kept)) - 1);
    f64::from_bits(sample.to_bits() & mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coarsened_sample_keeps_its_size_and_loses_its_fine_detail() {
        for sample in [0.9_f64, -0.013, 3.7e-6, -2.0e-9] {
            let rough = coarsen(sample, 10);
            let error = ((rough - sample) / sample).abs();
            assert!(error < 1.0 / 1024.0, "{sample} → {rough}");
            assert!(rough.abs() <= sample.abs());
        }
        assert_eq!(coarsen(0.0, 10), 0.0);
        assert_ne!(coarsen(0.123_456_789, 10), 0.123_456_789);
    }

    #[test]
    fn every_mode_is_named_and_mode_zero_is_the_old_tank() {
        // ⛔ The Mode and Era selectors read the registry; the voicings are
        // here. One test holds the two lists in step.
        let spec = crate::registry::find("reverb").expect("on the roster");
        let modes = spec.params[super::super::reverb_device::MODE].choices;
        assert_eq!(modes.len(), MODES.len());
        for (voicing, name) in MODES.iter().zip(modes) {
            assert_eq!(voicing.name, *name);
        }
        assert_eq!(
            spec.params[super::super::reverb_device::ERA].choices.len(),
            ERAS.len()
        );
        assert_eq!(MODES[0], NEUTRAL);
        // ⚠ No two modes share a voicing: a mode that is another under a
        // second name is not a mode.
        for (first, a) in MODES.iter().enumerate() {
            for b in MODES.iter().skip(first + 1) {
                let same = Voicing { name: "", ..*a } == Voicing { name: "", ..*b };
                assert!(!same, "{} and {} are the same voicing", a.name, b.name);
            }
        }
    }

    #[test]
    fn a_quantised_silence_is_silence() {
        assert_eq!(quantise(0.0, 8.0), 0.0);
        assert!((quantise(0.5, 12.0) - 0.5).abs() < 1e-3);
        assert_eq!(saturate(0.0, 1.0), 0.0);
    }
}
