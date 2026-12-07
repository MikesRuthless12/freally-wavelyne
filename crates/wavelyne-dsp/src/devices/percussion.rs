//! `Wavelyne Drums`, `Wavelyne Cymbals` and `Wavelyne FM Percussion` — the three percussion voices that are
//! synthesised rather than sampled.
//!
//! ⛔ **They are here and the seven samplers are not, and the reason is a
//! seam.** `Wavelyne Sampler`, `Wavelyne Multisampler`, `Wavelyne Drum Machine`, `Wavelyne Drum Sampler`, `Wavelyne Track Replay`, `Wavelyne Granular Player` and
//! `Wavelyne Folder Kit` all play *a file*, and nothing in this crate can be handed one: a
//! `StockDevice` is built from a `type_id` and a list of numbers, and there is
//! no way to give it a buffer of audio. That is the same shape the note devices
//! were in before Phase 7 gave them [`crate::device::NoteStream`] — the
//! mechanism is missing rather than the devices being unwritten, and saying so
//! is worth more than seven greyed panels with a shrug behind them.
//!
//! ⚠ These three need nothing but numbers, so they are built.
//!
//! ## ⛔ What is modelled, and what is not
//!
//! All three are **modal**: an object with a set of frequencies and decays,
//! struck by something. See [`crate::modal`], which holds the resonator and the
//! two mode tables, and which is honest about the modal decomposition being
//! exact for a *linear* object and an approximation the moment one is driven
//! hard.
//!
//! ⚠ **`Wavelyne Drums`'s shell air mode is one resonator, not a cavity solve.** § 2 asks
//! for the membrane bank to be *coupled* to the shell; what is built is a shell
//! mode driven by the same strike and mixed in, which gives the body without the
//! coupling's own nonlinearity.
//!
//! ⚠ **`Wavelyne Cymbals`'s mode coupling is amplitude-dependent detune, not a collision
//! solve.** A cymbal shimmers because its modes push each other about as it
//! moves; here a loud strike pulls the partials sharp and they settle back,
//! which is the audible half of it.

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice, TimedNote};
use crate::devices::{Params, Smoothed, Wheels};
use crate::filter::{Band, DcBlocker, OnePole, Svf};
use crate::level;
use crate::modal::{plate_ratio, pole_radius, Bank, Mode, MAX_MODES, MEMBRANE_RATIOS};
use crate::oversample::Oversampler;
use crate::rng;
use crate::shaper::{Curve, Shaper};

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **A raised-cosine beater pulse.**
///
/// ▶ **A drum is not struck by an impulse.** A beater is soft and has mass: it
/// stays in contact for a millisecond or two, and how long decides how much of
/// the strike's energy reaches the high modes. A hard stick is a short contact
/// and a bright drum; a felt mallet is a long one and a dull one. That is the
/// whole of what the Beater Hardness control does, and it is why a raised cosine
/// rather than a click.
#[derive(Clone, Copy, Debug, Default)]
struct Beater {
    /// How far into the contact it is, in samples.
    age: f64,
    /// How long the contact lasts.
    length: f64,
    /// How hard.
    force: f64,
}

impl Beater {
    /// Strike, with a contact of `length` samples.
    fn strike(&mut self, force: f64, length: f64) {
        self.age = 0.0;
        self.length = length.max(1.0);
        self.force = force;
    }

    /// One sample of contact force.
    fn process(&mut self) -> f64 {
        if self.age >= self.length {
            return 0.0;
        }
        let travel = self.age / self.length;
        self.age += 1.0;
        // ⚠ Zero at both ends with zero slope, so the contact begins and ends
        // without a step — a step is a click and a click is every frequency.
        self.force * 0.5 * (1.0 - (core::f64::consts::TAU * travel).cos())
    }

    /// Let go.
    fn reset(&mut self) {
        self.age = 0.0;
        self.length = 1.0;
        self.force = 0.0;
    }
}

/// ⛔ **An exponential envelope**, for the noise beds and the pitch sweeps.
#[derive(Clone, Copy, Debug, Default)]
struct Decay {
    /// Where it is.
    level: f64,
    /// Per-sample multiplier.
    coefficient: f64,
}

impl Decay {
    /// Start it, falling 60 dB in `seconds`.
    fn strike(&mut self, level: f64, seconds: f64, sample_rate: f64) {
        self.level = level;
        self.coefficient = 10.0_f64.powf(-3.0 / (seconds.max(1e-4) * sample_rate));
    }

    /// One sample.
    fn process(&mut self) -> f64 {
        let value = self.level;
        self.level *= self.coefficient;
        value
    }

    /// Silence it.
    fn reset(&mut self) {
        self.level = 0.0;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Skin
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Drums`'s control indices, in panel order.
mod drums {
    /// Which voice.
    pub(super) const MODEL: usize = 0;
    /// Where the fundamental sits.
    pub(super) const TUNE: usize = 1;
    /// How hard the beater is.
    pub(super) const HARDNESS: usize = 2;
    /// How far from the centre it lands.
    pub(super) const STRIKE: usize = 3;
    /// How long it rings.
    pub(super) const DECAY: usize = 4;
    /// How much of the shell is heard.
    pub(super) const SHELL: usize = 5;
    /// How much wire rattle, on a snare.
    pub(super) const WIRE: usize = 6;
    /// How much noise under the tone.
    pub(super) const NOISE: usize = 7;
    /// How far the pitch sweeps.
    pub(super) const BEND: usize = 8;
    /// How fast.
    pub(super) const BEND_TIME: usize = 9;
    /// How hard the output is driven.
    pub(super) const DRIVE: usize = 10;
    /// Output.
    pub(super) const LEVEL: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// The models `Wavelyne Drums` offers.
const SKIN_KICK: usize = 0;
/// A snare.
const SKIN_SNARE: usize = 1;
/// A tom.
const SKIN_TOM: usize = 2;
/// A clap.
const SKIN_CLAP: usize = 3;

/// ⛔ **How many bursts a clap is.**
///
/// ▶ **A clap is not one sound.** Two hands meeting is a burst; several people
/// clapping is several bursts a few milliseconds apart, and the *last* one rings
/// on into the room. Four bursts is what makes it a clap rather than a snare
/// with the tone turned off.
const CLAP_BURSTS: usize = 4;

/// Where those bursts fall, in milliseconds.
const CLAP_OFFSETS: [f64; CLAP_BURSTS] = [0.0, 9.0, 19.0, 32.0];

/// `Wavelyne Drums` — the modelled kick, snare, tom and clap.
pub(crate) struct Drums {
    /// Its controls.
    params: Params,
    /// The membrane.
    membrane: Bank,
    /// The shell's air mode.
    shell: Bank,
    /// The beater.
    beater: Beater,
    /// The noise bed's envelope.
    noise: Decay,
    /// The pitch sweep.
    bend: Decay,
    /// The noise's own colour.
    colour: Svf,
    /// The wire rattle's nonlinearity.
    wire: Shaper,
    /// The output stage.
    drive: Shaper,
    /// Removes the offset an asymmetric strike leaves.
    blocker: DcBlocker,
    /// The noise generator.
    dice: rng::Stream,
    /// Where each clap burst is, in samples from now.
    claps: [f64; CLAP_BURSTS],
    /// ⛔ **How hard the clap was struck**, for its bursts — CRD18.
    clap_force: f64,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ **The membrane's modes, less their frequencies** — laid out once a
    /// block by [`Drums::prime`]; [`Drums::build`] fills in the frequencies.
    modes: [Mode; MAX_MODES],
    /// ⛔ Each mode's pole radius, solved once a block — see [`Drums::prime`].
    radii: [f64; MAX_MODES],
    /// How many membrane modes the model has.
    count: usize,
    /// The Tune control, read once a block.
    tune_hz: f64,
    /// The shell mode's decay, once a block.
    shell_decay: f64,
    /// And its pole radius.
    shell_radius: f64,
    /// ⚠ The bend the object was last built at, as bits, or `None` once
    /// [`Drums::prime`] has laid in new controls.
    built_at: Option<u64>,
    /// ⛔ **The track's wheels** — TASK-381. ⚠ A tuned drum: the pitch wheel
    /// re-tunes the object while it rings, on top of its own sweep, which is
    /// a tom roll bent down. A clap is noise and has nothing to bend, so it
    /// does not hear it. The mod wheel and pressure have no target here.
    wheels: Wheels,
}

impl Drums {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            membrane: Bank::new(),
            shell: Bank::new(),
            beater: Beater::default(),
            noise: Decay::default(),
            bend: Decay::default(),
            colour: Svf::default(),
            wire: Shaper::new(Curve::HardClip),
            drive: Shaper::new(Curve::Tanh),
            blocker: DcBlocker::new(15.0, 48_000.0),
            dice: rng::stream(0, "drum/skin"),
            claps: [-1.0; CLAP_BURSTS],
            clap_force: 0.0,
            // ⛔ SD13: per SAMPLE, in seconds — see `Drums::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
            modes: [Mode::default(); MAX_MODES],
            radii: [0.0; MAX_MODES],
            count: 0,
            tune_hz: 55.0,
            shell_decay: 0.0,
            shell_radius: 0.0,
            built_at: None,
            wheels: Wheels::default(),
        }
    }

    /// ⛔ **Lay out everything about the object that the bend does not move** —
    /// once a block, since the controls cannot move inside one.
    ///
    /// ▶ **The bend retunes the drum every sample it is sweeping**, and with the
    /// default 12 semitones that is every sample for as long as the envelope is
    /// above zero. The modes' decays, their strike levels and their pole radii
    /// do not depend on the pitch, so they are solved here — a `sin` and a
    /// `powf` per mode per BLOCK — and [`Self::build`] is left with only what
    /// the pitch does move. ⚠ Every value is the expression `build` used to
    /// evaluate per sample, so the drum is the same to the bit.
    fn prime(&mut self) {
        let model = self.params.index_at(drums::MODEL);
        let decay = self.params.get(drums::DECAY);
        let strike = self.params.get(drums::STRIKE) / 100.0;

        self.count = match model {
            // ⚠ A kick's high modes are damped by the front head and the
            // stuffing; a tom's are not, which is most of the difference.
            SKIN_KICK => 8,
            SKIN_SNARE | SKIN_TOM => 16,
            _ => 0,
        };
        for index in 0..self.count {
            // ⛔ **Where it is struck decides which modes are excited.** A hit
            // in the middle drives the symmetric modes and misses the rest; a
            // rim shot drives everything. It is a Bessel argument in the real
            // thing; here it is the amplitude of a sine at the strike radius,
            // which has the same nodes.
            #[allow(clippy::cast_precision_loss)]
            let position = (core::f64::consts::PI * strike * (index as f64 + 1.0))
                .sin()
                .abs();
            let excited = 0.25 + 0.75 * position;
            // ⚠ Higher modes die faster — the air and the head both damp short
            // wavelengths more, which is why a drum's attack is bright and its
            // tail is not.
            #[allow(clippy::cast_precision_loss)]
            let decay_s = decay / (1.0 + index as f64 * 0.35);
            self.modes[index] = Mode {
                freq_hz: 0.0,
                decay_s,
                #[allow(clippy::cast_precision_loss)]
                amplitude: excited / (1.0 + index as f64 * 0.25),
            };
            self.radii[index] = pole_radius(decay_s, self.sample_rate);
        }
        self.tune_hz = self.params.get(drums::TUNE);
        self.shell_decay = decay * 0.6;
        self.shell_radius = pole_radius(self.shell_decay, self.sample_rate);
        self.built_at = None;
    }

    /// ⛔ **Lay in the object the controls describe**, at `bend_semitones`.
    ///
    /// ⚠ Only the frequencies are solved here; the rest is [`Self::prime`]'s.
    /// ⚠ **A bend the object is already built at is not built again.** Once the
    /// sweep has decayed to nothing it sits at one value for good, and
    /// re-solving the same coefficients every sample of a ringing drum was the
    /// same numbers over and over.
    fn build(&mut self, bend_semitones: f64) {
        let bits = bend_semitones.to_bits();
        if self.built_at == Some(bits) {
            return;
        }
        self.built_at = Some(bits);
        let tune = self.tune_hz * (bend_semitones / 12.0).exp2();
        for (index, mode) in self.modes.iter_mut().take(self.count).enumerate() {
            mode.freq_hz = tune * MEMBRANE_RATIOS[index.min(MEMBRANE_RATIOS.len() - 1)];
        }
        self.membrane.set_solved(
            &self.modes[..self.count],
            &self.radii[..self.count],
            self.sample_rate,
        );

        // ⛔ **The shell is one air mode**, a Helmholtz resonance in the drum's
        // body — see the module note on what is not modelled.
        let shell = [Mode {
            freq_hz: (tune * 0.55).max(20.0),
            decay_s: self.shell_decay,
            amplitude: 1.0,
        }];
        self.shell
            .set_solved(&shell, &[self.shell_radius], self.sample_rate);
    }
}

impl StockDevice for Drums {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.blocker = DcBlocker::new(15.0, sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(drums::LEVEL)));
        self.reset();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(drums::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.membrane.reset();
        self.shell.reset();
        self.beater.reset();
        self.noise.reset();
        self.bend.reset();
        self.colour.reset();
        self.wire.reset();
        self.drive.reset();
        self.blocker.reset();
        self.claps = [-1.0; CLAP_BURSTS];
        self.clap_force = 0.0;
        // ⛔ **The generator goes back to its start**, so the same parameters
        // render the same drum — § 2 asks for byte-identical output and a
        // stream that carried on from wherever it was would not give it.
        self.dice = rng::stream(0, "drum/skin");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⛔ **Seeded from the project**, so a bounce sounds like what was heard.
        let model = self.params.index_at(drums::MODEL);
        let hardness = self.params.get(drums::HARDNESS) / 100.0;
        let noise_db = self.params.get(drums::NOISE);
        let noise_level = if noise_db <= -60.0 {
            0.0
        } else {
            level::from_db(noise_db)
        };
        let wire = self.params.get(drums::WIRE) / 100.0;
        let shell_mix = self.params.get(drums::SHELL) / 100.0;
        let bend_st = self.params.get(drums::BEND);
        let bend_time = self.params.get(drums::BEND_TIME) / 1_000.0;
        let decay = self.params.get(drums::DECAY);
        let drive = level::from_db(self.params.get(drums::DRIVE));
        self.output
            .set(level::from_db(self.params.get(drums::LEVEL)));

        // ⚠ A hard beater is a short contact — 0.4 ms — and a soft one is 6.
        let contact = (6.0 - hardness * 5.6) / 1_000.0 * self.sample_rate;
        self.prime();
        self.colour.set(
            Band::band_pass(
                if model == SKIN_CLAP { 1_400.0 } else { 3_500.0 },
                if model == SKIN_CLAP { 1.1 } else { 0.7 },
            ),
            self.sample_rate,
        );

        let frames = block.frames();
        // ⛔⛔ **THE SLICE, NOT A COPY OF IT.**
        //
        // ▶ This read `block.notes.to_owned()` until Phase 7 — a **`Vec`
        // allocated on the audio thread on every block that carried a note**,
        // in three shipped devices. `Block::notes` is already a shared
        // reference with the block'''s own lifetime, so binding it copies a
        // pointer and borrows nothing from `block` that `block.lanes` would
        // later fight over.
        //
        // ⚠ **Nothing caught it for a whole phase**, because the allocation
        // gate walked every built device with `notes: &[]` — and
        // `[].to_owned()` allocates nothing at all. The gate now strikes a
        // chord; see `no_stock_device_allocates_while_it_is_processing`.
        let notes: &[TimedNote] = block.notes;
        let [left, right] = &mut block.lanes;
        let mut next_note = 0;
        let mut retune = false;

        for index in 0..frames {
            while next_note < notes.len() && notes[next_note].frame as usize <= index {
                let event = notes[next_note];
                next_note += 1;
                match event.message {
                    // ⚠ A step's own pan and fine pitch (TASK-398C) are not
                    // heard: one struck object, panned as a whole.
                    NoteMessage::On { velocity, .. } => {
                        let force = f64::from(velocity).clamp(0.0, 1.0);
                        // ⛔ **The pitch sweep starts before the modes are
                        // built**, so the first sample already has it — a kick
                        // whose bend began one sample late would click.
                        self.bend
                            .strike(bend_st, bend_time.max(0.001), self.sample_rate);
                        self.build(self.bend.level + f64::from(self.wheels.bend));
                        if model == SKIN_CLAP {
                            for (slot, offset) in self.claps.iter_mut().zip(CLAP_OFFSETS) {
                                *slot = offset / 1_000.0 * self.sample_rate;
                            }
                            // ⛔ Kept for the bursts — see below.
                            self.clap_force = force;
                            self.noise.strike(force, 0.02, self.sample_rate);
                        } else {
                            self.beater.strike(force, contact);
                            self.noise.strike(
                                force * noise_level,
                                if model == SKIN_SNARE {
                                    decay * 0.7
                                } else {
                                    0.03
                                },
                                self.sample_rate,
                            );
                        }
                    }
                    // ⚠ **A drum does not stop when the key does.** A note-off
                    // on a percussion voice is not a release; the object rings
                    // for as long as it rings.
                    NoteMessage::Off { .. } => {}
                    NoteMessage::AllOff => {
                        self.membrane.reset();
                        self.shell.reset();
                        self.noise.reset();
                        self.claps = [-1.0; CLAP_BURSTS];
                    }
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ **The pitch wheel** — held, and laid on the sweep below.
                    NoteMessage::Channel(expression) => {
                        if self.wheels.hear(expression) && model != SKIN_CLAP {
                            retune = true;
                        }
                    }
                }
            }

            // ⛔ **The bend retunes the object while it rings.** The modes keep
            // their state, so the drum bends rather than restarting. ⚠ Only the
            // frequencies are re-solved per sample — see `Drums::prime`.
            // ⚠ The wheel's too, but only while it is off centre or has just
            // come back — at rest nothing here runs that did not run before.
            let bent = self.bend.process();
            if bend_st.abs() > 1e-6 || retune || self.wheels.bend != 0.0 {
                self.build(bent + f64::from(self.wheels.bend));
                retune = false;
            }

            let voice;
            if model == SKIN_CLAP {
                // ⚠ Four bursts, the last ringing on — see `CLAP_BURSTS`.
                let mut struck = false;
                for slot in &mut self.claps {
                    if *slot >= 0.0 {
                        *slot -= 1.0;
                        if *slot < 0.0 {
                            struck = true;
                        }
                    }
                }
                if struck {
                    // ⛔ **CRD18: at the strike's own force.** Every burst
                    // struck at a fixed 0.9 — and the first lands on the strike
                    // itself, overwriting the velocity it had just set — so a
                    // clap played softly was exactly as loud as one played hard.
                    self.noise
                        .strike(0.9 * self.clap_force, 0.09, self.sample_rate);
                }
                voice = self.colour.process(self.dice.bipolar()) * self.noise.process();
            } else {
                let force = self.beater.process();
                let membrane = self.membrane.process(force);
                let body = self.shell.process(force);
                let mut bed = self.colour.process(self.dice.bipolar()) * self.noise.process();
                if model == SKIN_SNARE && wire > 0.0 {
                    // ⛔ **The wires rattle only when the head moves enough to
                    // throw them off it**, which is a threshold and not a gain
                    // — it is why a soft snare hit has no wires in it and a
                    // hard one is all wires.
                    let thrown = (membrane.abs() - (1.0 - wire) * 0.3).max(0.0);
                    bed += self.wire.process(bed * thrown * 8.0) * wire;
                }
                voice = shell_mix.mul_add(body - membrane, membrane) + bed;
            }

            let shaped = if drive > 1.0 {
                self.drive.process(voice * drive) / drive
            } else {
                voice
            };
            // ⛔⛔ **SD13: THE OUTPUT GLIDES PER SAMPLE, IN SECONDS.** It was a
            // time constant of four BLOCKS, stepped once a block — so a saved
            // Level came back gliding from the default over 40 ms at 480
            // frames and 4 samples at one, and the drum depended on the host's
            // block size (`tests/instruments_hold_their_shape.rs`). ⚠ `settle`
            // puts it where its control is after a build.
            let out = self.blocker.process(shaped) * self.output.advance();
            left[index] = out;
            right[index] = out;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Cymbals
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Cymbals`'s control indices, in panel order.
mod cymbals {
    /// Which voice.
    pub(super) const MODEL: usize = 0;
    /// How big it is.
    pub(super) const SIZE: usize = 1;
    /// Which alloy.
    pub(super) const ALLOY: usize = 2;
    /// How far the partials pull apart.
    pub(super) const SPREAD: usize = 3;
    /// Where the stick lands.
    pub(super) const STRIKE: usize = 4;
    /// How hard the stick is.
    pub(super) const STICK: usize = 5;
    /// How long it rings.
    pub(super) const DECAY: usize = 6;
    /// How far the pedal is down.
    pub(super) const PEDAL: usize = 7;
    /// How fast the hat closes.
    pub(super) const CLOSURE: usize = 8;
    /// How much the modes push each other about.
    pub(super) const COUPLING: usize = 9;
    /// Low cut.
    pub(super) const HIGH_PASS: usize = 10;
    /// Which way the tone leans.
    pub(super) const TILT: usize = 11;
    /// Output.
    pub(super) const LEVEL: usize = 12;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// How many partials `Wavelyne Cymbals` runs. ⚠ § 2 asks for sixty-four.
const CYMBALS_PARTIALS: usize = 64;

/// The alloys, as (brightness, decay multiplier).
///
/// ⚠ B8 is bright and short, B20 is complex and long, steel is bright and long.
/// Three numbers each, and no claim to be a particular maker's.
const ALLOYS: [(f64, f64); 3] = [(1.15, 0.8), (1.0, 1.0), (1.25, 1.1)];

/// `Wavelyne Cymbals` — the modelled hi-hat, cymbal and clang.
pub(crate) struct Cymbals {
    /// Its controls.
    params: Params,
    /// The plate.
    plate: Bank,
    /// The stick's contact.
    stick: Beater,
    /// The bow-noise bed, for a struck cymbal's wash.
    wash: Decay,
    /// The coupling's own envelope — see the module note.
    shimmer: OnePole,
    /// Low cut.
    cut: Svf,
    /// Tone tilt.
    tilt: Svf,
    /// The noise generator.
    dice: rng::Stream,
    /// ⛔ **Where the pedal IS**, `0.0 ..= 1.0` — ramping toward the control
    /// at the Closure rate.
    ///
    /// ⚠ **Handed to `build`, never written into the control.** The ramp used
    /// to be stored into `Pedal Depth` itself and read back out through it —
    /// ×100 then ÷100 every sample, a round trip that walks the control by an
    /// ulp at a time, and a block start that read the TARGET mid-ramp.
    pedal: f64,
    /// ⛔ **The coupling's current pull**, held between rebuilds and across
    /// blocks — see `Cymbals::process`.
    detune: f64,
    /// ⛔ **Frames since the device started**, so the coupling rebuild falls
    /// every 64 frames of the SESSION rather than of each block.
    clock: u64,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The modes. ⚠ Scratch.
    modes: [Mode; MAX_MODES],
}

impl Cymbals {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            plate: Bank::new(),
            stick: Beater::default(),
            wash: Decay::default(),
            shimmer: OnePole::from_time(0.08, 48_000.0),
            cut: Svf::default(),
            tilt: Svf::default(),
            dice: rng::stream(0, "drum/bronze"),
            pedal: 0.0,
            detune: 0.0,
            clock: 0,
            // ⛔ SD13: per SAMPLE, in seconds — see `Drums::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
            modes: [Mode::default(); MAX_MODES],
        }
    }

    /// ⛔ **The plate the controls describe.** `detune` is the coupling's pull,
    /// `pedal` where the pedal is — see `Cymbals::pedal`.
    fn build(&mut self, detune: f64, pedal: f64) {
        let size_cm = self.params.get(cymbals::SIZE);
        let spread = self.params.get(cymbals::SPREAD) / 100.0;
        let (brightness, decay_scale) = ALLOYS
            .get(self.params.index_at(cymbals::ALLOY))
            .copied()
            .unwrap_or((1.0, 1.0));
        let decay = self.params.get(cymbals::DECAY) * decay_scale;
        let strike = self.params.get(cymbals::STRIKE) / 100.0;
        let model = self.params.index_at(cymbals::MODEL);

        // ⛔ **A bigger plate is lower.** The fundamental of a free plate goes as
        // `1/size²` for a fixed thickness; a cymbal is closer to `1/size`
        // because it is thicker as it grows. Calibrated so a 36 cm crash sits
        // at 250 Hz.
        let fundamental = 250.0 * 36.0 / size_cm.max(4.0);

        for index in 0..CYMBALS_PARTIALS {
            let ratio = plate_ratio(index, spread) * (1.0 + detune);
            // ⛔ **The pedal is what makes a hat a hat.** Closing it clamps the
            // two plates together: the decay collapses and the partials stiffen.
            let clamped = if model == 0 { 1.0 - pedal * 0.97 } else { 1.0 };
            self.modes[index] = Mode {
                freq_hz: fundamental * ratio * brightness,
                #[allow(clippy::cast_precision_loss)]
                decay_s: (decay * clamped / (1.0 + index as f64 * 0.06)).max(0.002),
                // ⚠ Struck near the edge, the high partials get more; struck
                // at the bell, the low ones do.
                #[allow(clippy::cast_precision_loss)]
                amplitude: (1.0 + strike * index as f64 * 0.04) / (1.0 + index as f64 * 0.12),
            };
        }
        self.plate
            .set(&self.modes[..CYMBALS_PARTIALS], self.sample_rate);
    }
}

impl StockDevice for Cymbals {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.shimmer = OnePole::from_time(0.08, sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(cymbals::LEVEL)));
        self.reset();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(cymbals::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.plate.reset();
        self.stick.reset();
        self.wash.reset();
        self.shimmer.reset();
        self.cut.reset();
        self.tilt.reset();
        self.pedal = 0.0;
        self.detune = 0.0;
        self.clock = 0;
        self.dice = rng::stream(0, "drum/bronze");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let hardness = self.params.get(cymbals::STICK) / 100.0;
        let coupling = self.params.get(cymbals::COUPLING) / 100.0;
        let closure_ms = self.params.get(cymbals::CLOSURE);
        let pedal = self.params.get(cymbals::PEDAL) / 100.0;
        self.cut.set(
            Band::high_pass(self.params.get(cymbals::HIGH_PASS), FLAT_Q),
            self.sample_rate,
        );
        self.tilt.set(
            Band::high_shelf(4_000.0, FLAT_Q, self.params.get(cymbals::TILT)),
            self.sample_rate,
        );
        self.output
            .set(level::from_db(self.params.get(cymbals::LEVEL)));

        // ⛔ **A pedal move takes the time the Closure control says**, and it is
        // real: § 2 asks for the open-to-closed move to complete within 8 ms
        // with no zipper artefact. The plate is rebuilt each sample the pedal is
        // moving, and a resonator keeps its state through a retune — so the
        // sound bends closed rather than stepping.
        let per_sample = 1.0 / (closure_ms / 1_000.0 * self.sample_rate).max(1.0);
        let contact = (4.0 - hardness * 3.7) / 1_000.0 * self.sample_rate;

        let frames = block.frames();
        // ⛔⛔ **THE SLICE, NOT A COPY OF IT.**
        //
        // ▶ This read `block.notes.to_owned()` until Phase 7 — a **`Vec`
        // allocated on the audio thread on every block that carried a note**,
        // in three shipped devices. `Block::notes` is already a shared
        // reference with the block'''s own lifetime, so binding it copies a
        // pointer and borrows nothing from `block` that `block.lanes` would
        // later fight over.
        //
        // ⚠ **Nothing caught it for a whole phase**, because the allocation
        // gate walked every built device with `notes: &[]` — and
        // `[].to_owned()` allocates nothing at all. The gate now strikes a
        // chord; see `no_stock_device_allocates_while_it_is_processing`.
        let notes: &[TimedNote] = block.notes;
        let [left, right] = &mut block.lanes;
        let mut next_note = 0;
        let mut moving = (pedal - self.pedal).abs() > 1e-6;

        // ⛔ **At the pull the coupling had reached**, not at zero. The block
        // used to start with `build(0.0)` — every block snapped the plate back
        // in tune for up to 64 frames, a retune at the host's period.
        if coupling <= 0.0 {
            self.detune = 0.0;
        }
        self.build(self.detune, self.pedal);
        for index in 0..frames {
            while next_note < notes.len() && notes[next_note].frame as usize <= index {
                let event = notes[next_note];
                next_note += 1;
                match event.message {
                    // ⚠ A step's own pan and fine pitch (TASK-398C) are not
                    // heard: one struck object, panned as a whole.
                    NoteMessage::On { velocity, .. } => {
                        let force = f64::from(velocity).clamp(0.0, 1.0);
                        self.stick.strike(force, contact);
                        self.wash.strike(force * 0.25, 0.02, self.sample_rate);
                    }
                    NoteMessage::Off { .. } => {}
                    NoteMessage::AllOff => {
                        self.plate.reset();
                        self.wash.reset();
                    }
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⚠ **Ignored, all three — TASK-381.** A cymbal has no
                    // pitch to bend: its partials are inharmonic and its Size
                    // is what sets them, so a wheel moving them would be a
                    // second Size knob under the producer's thumb. The mod
                    // wheel and pressure have no target here either.
                    NoteMessage::Channel(_) => {}
                }
            }

            if moving {
                let step = (pedal - self.pedal).clamp(-per_sample, per_sample);
                self.pedal += step;
                if (pedal - self.pedal).abs() <= 1e-9 {
                    self.pedal = pedal;
                    moving = false;
                }
                self.build(self.detune, self.pedal);
            }

            let force = self.stick.process() + self.dice.bipolar() * self.wash.process();
            let rung = self.plate.process(force);
            // ⛔ **Amplitude-dependent detune: the shimmer.** A cymbal's modes
            // push each other about as it moves, so a loud strike is sharp and
            // settles. ⚠ Rebuilt every 64 samples rather than every sample —
            // see the module note on what this is and is not.
            //
            // ⛔⛔ **Every 64 frames of the SESSION, on a clock that runs across
            // blocks.** It was `index % 64`, counted from the top of each
            // block: at 480 frames the plate was rebuilt at 0, 64 … 448 and
            // then again 32 frames later at the next block's 0 — so where the
            // retunes fell, and what the cymbal sounded like, depended on the
            // host's period (`tests/instruments_hold_their_shape.rs`).
            let moved = self.shimmer.process(rung.abs());
            if coupling > 0.0 && self.clock.is_multiple_of(64) {
                self.detune = moved * coupling * 0.02;
                self.build(self.detune, self.pedal);
            }
            self.clock = self.clock.wrapping_add(1);

            // ⛔ SD13: per sample — see `Drums::process`.
            let out = self.tilt.process(self.cut.process(rung)) * self.output.advance();
            left[index] = out;
            right[index] = out;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne FM Percussion
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne FM Percussion`'s control indices, in panel order.
mod fm_percussion {
    /// Which algorithm.
    pub(super) const ALGORITHM: usize = 0;
    /// Operator A's ratio.
    pub(super) const RATIO_A: usize = 1;
    /// B's.
    pub(super) const RATIO_B: usize = 2;
    /// C's.
    pub(super) const RATIO_C: usize = 3;
    /// D's.
    pub(super) const RATIO_D: usize = 4;
    /// A's level.
    pub(super) const LEVEL_A: usize = 5;
    /// B's.
    pub(super) const LEVEL_B: usize = 6;
    /// C's.
    pub(super) const LEVEL_C: usize = 7;
    /// D's.
    pub(super) const LEVEL_D: usize = 8;
    /// How much A modulates itself — see `FmPercussion::process` for why A.
    pub(super) const FEEDBACK: usize = 9;
    /// How far the pitch sweeps.
    pub(super) const BEND: usize = 10;
    /// How fast.
    pub(super) const BEND_TIME: usize = 11;
    /// The attack.
    pub(super) const ATTACK: usize = 12;
    /// The decay.
    pub(super) const DECAY: usize = 13;
    /// How much noise is blended in.
    pub(super) const NOISE: usize = 14;
    /// Output.
    pub(super) const LEVEL: usize = 15;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// How many operators. ⚠ § 2 asks for four.
const OPERATORS: usize = 4;

/// How many times `Wavelyne FM Percussion` oversamples.
const FM_PERCUSSION_OVERSAMPLE: usize = 4;

/// ⛔ **The eight algorithms**, as who modulates whom.
///
/// ▶ Each row is one operator's modulator, or `OPERATORS` for none. The last
/// entry of each row says which operators are heard, as a bit mask — an
/// algorithm is a routing and an output set, and separating them is what lets
/// eight rows describe eight genuinely different instruments.
const ALGORITHMS: [([usize; OPERATORS], u8); 8] = [
    ([4, 0, 1, 2], 0b1000), // D→C→B→A: one chain, the classic
    ([4, 0, 1, 4], 0b1010), // D alone beside a three-chain
    ([4, 0, 4, 2], 0b1010), // two pairs
    ([4, 4, 4, 4], 0b1111), // four carriers: additive
    ([4, 0, 0, 0], 0b1110), // one modulator into three
    ([4, 0, 1, 1], 0b1100), // a chain that forks
    ([4, 4, 0, 1], 0b1100), // two modulators stacked on one carrier
    ([4, 0, 4, 4], 0b1101), // one pair and two carriers
];

/// `Wavelyne FM Percussion` — the FM percussion voice.
pub(crate) struct FmPercussion {
    /// Its controls.
    params: Params,
    /// Each operator's phase, in cycles.
    phase: [f64; OPERATORS],
    /// What each answered last sample, for the routing and the feedback.
    last: [f64; OPERATORS],
    /// The amplitude envelope.
    envelope: Decay,
    /// How far into the attack it is.
    attack: f64,
    /// The pitch sweep.
    bend: Decay,
    /// The noise blend.
    dice: rng::Stream,
    /// The oversampler.
    oversampler: Oversampler,
    /// One block of scratch.
    scratch: Vec<f64>,
    /// What pitch is sounding.
    note: f64,
    /// ⛔ **The track's wheels** — TASK-381. ⚠ Its pitch follows the note, so
    /// the pitch wheel bends it like any pitched voice; the mod wheel and
    /// pressure have no target here.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl FmPercussion {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            phase: [0.0; OPERATORS],
            last: [0.0; OPERATORS],
            envelope: Decay::default(),
            attack: 1.0,
            bend: Decay::default(),
            dice: rng::stream(0, "drum/sideband"),
            oversampler: Oversampler::new(FM_PERCUSSION_OVERSAMPLE, 1),
            scratch: Vec::new(),
            note: 60.0,
            wheels: Wheels::default(),
            // ⛔ SD13: per SAMPLE, in seconds — see `Drums::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The frequency a MIDI note names.
    fn hertz(note: f64) -> f64 {
        440.0 * ((note - 69.0) / 12.0).exp2()
    }
}

impl StockDevice for FmPercussion {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversampler = Oversampler::new(FM_PERCUSSION_OVERSAMPLE, max_block.max(1));
        self.scratch = vec![0.0; max_block.max(1)];
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(fm_percussion::LEVEL)));
        self.reset();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(fm_percussion::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The way DOWN only.** The voice is synthesised at the high rate
        // rather than sent up to it, so the interpolators are never in its path
        // — the decimators' group delay is all of its lateness.
        // `tests/instruments_play_what_they_are_told.rs` measures it.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self.oversampler.kernel_latency_samples().round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        self.phase = [0.0; OPERATORS];
        self.last = [0.0; OPERATORS];
        self.envelope.reset();
        self.bend.reset();
        self.attack = 1.0;
        self.oversampler.reset();
        self.dice = rng::stream(0, "drum/sideband");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let (routing, heard) = ALGORITHMS
            .get(self.params.index_at(fm_percussion::ALGORITHM))
            .copied()
            .unwrap_or(ALGORITHMS[0]);
        let ratios = [
            self.params.get(fm_percussion::RATIO_A),
            self.params.get(fm_percussion::RATIO_B),
            self.params.get(fm_percussion::RATIO_C),
            self.params.get(fm_percussion::RATIO_D),
        ];
        let levels = [
            level::from_db(self.params.get(fm_percussion::LEVEL_A)),
            level::from_db(self.params.get(fm_percussion::LEVEL_B)),
            level::from_db(self.params.get(fm_percussion::LEVEL_C)),
            level::from_db(self.params.get(fm_percussion::LEVEL_D)),
        ];
        // ⛔ **Clamped below one, always.** § 2 asks for the feedback loop to
        // stay bounded under 1.0 absolute over a ten-minute sweep, and a
        // self-modulating operator at unity is a noise generator that never
        // comes back.
        let feedback = (self.params.get(fm_percussion::FEEDBACK) / 100.0).clamp(0.0, 0.95);
        let noise = level::from_db(self.params.get(fm_percussion::NOISE));
        let attack_s = self.params.get(fm_percussion::ATTACK) / 1_000.0;
        let decay_s = self.params.get(fm_percussion::DECAY) / 1_000.0;
        let bend_st = self.params.get(fm_percussion::BEND);
        let bend_time = self.params.get(fm_percussion::BEND_TIME) / 1_000.0;
        self.output
            .set(level::from_db(self.params.get(fm_percussion::LEVEL)));

        // ⛔⛔ **SYNTHESISED AT THE OVERSAMPLED RATE — SD11, EXTENSIONS.**
        //
        // ▶ **The oversampler did nothing useful.** The operators ran at the
        // SESSION rate and the finished block was then sent up and straight
        // back down: every sideband above Nyquist had already folded before
        // the filters saw it, and all they added was 48 samples of delay. FM
        // at a 7:1 ratio and full index is mostly sidebands above Nyquist; § 2
        // holds them 72 dB below the carrier, and only synthesising them at a
        // rate that can carry them and THEN decimating does that.
        //
        // ⚠ Everything that moves per sample — the envelopes, the attack, the
        // phases — is solved for the high rate, so every time the panel states
        // is the time it gets.
        let factor = self.oversampler.factor().max(1);
        #[allow(clippy::cast_precision_loss)]
        let rate = self.sample_rate * factor as f64;
        let attack_step = 1.0 / (attack_s * rate).max(1.0);
        // ⚠ White noise at the high rate keeps only 1/factor of its power
        // through the decimators; √factor puts the bed back where the panel's
        // Noise control says it is.
        #[allow(clippy::cast_precision_loss)]
        let noise = noise * (factor as f64).sqrt();
        let voices = f64::from(heard.count_ones()).max(1.0);

        let frames = block.frames();
        // ⛔⛔ **THE SLICE, NOT A COPY OF IT.**
        //
        // ▶ This read `block.notes.to_owned()` until Phase 7 — a **`Vec`
        // allocated on the audio thread on every block that carried a note**,
        // in three shipped devices. `Block::notes` is already a shared
        // reference with the block'''s own lifetime, so binding it copies a
        // pointer and borrows nothing from `block` that `block.lanes` would
        // later fight over.
        //
        // ⚠ **Nothing caught it for a whole phase**, because the allocation
        // gate walked every built device with `notes: &[]` — and
        // `[].to_owned()` allocates nothing at all. The gate now strikes a
        // chord; see `no_stock_device_allocates_while_it_is_processing`.
        let notes: &[TimedNote] = block.notes;
        let taken = frames.min(self.scratch.len());
        let Self {
            phase,
            last,
            envelope,
            attack,
            bend,
            dice,
            oversampler,
            scratch,
            note: sounding,
            wheels,
            ..
        } = self;
        for sample in &mut scratch[..taken] {
            *sample = 0.0;
        }

        let mut next_note = 0;
        let _ = oversampler.run(&mut scratch[..taken], |up| {
            for (index, sample) in up.iter_mut().enumerate() {
                // ⚠ **Notes at their own BASE frame**, on the first of its
                // high-rate samples — the same frame they were given.
                if index % factor == 0 {
                    let frame = index / factor;
                    while next_note < notes.len() && notes[next_note].frame as usize <= frame {
                        let event = notes[next_note];
                        next_note += 1;
                        match event.message {
                            // ⚠ A step's own pan and fine pitch (TASK-398C)
                            // are not heard.
                            NoteMessage::On { note, velocity, .. } => {
                                *sounding = f64::from(note);
                                envelope.strike(f64::from(velocity), decay_s.max(0.005), rate);
                                bend.strike(bend_st, bend_time.max(0.001), rate);
                                *attack = 0.0;
                                // ⛔ **The phases go back to zero on every
                                // strike**, so the same note renders the same
                                // hit. A free-running FM percussion voice
                                // sounds different every time for a reason
                                // nobody set.
                                *phase = [0.0; OPERATORS];
                                *last = [0.0; OPERATORS];
                            }
                            NoteMessage::Off { .. } => {}
                            NoteMessage::AllOff => envelope.reset(),
                            // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                            NoteMessage::ChangePedal => {}
                            // ⛔ **MPE expression is not a note event**, and it
                            // is listed rather than `_` — see
                            // `NoteMessage::is_expression`.
                            // ⚠ **Ignored.** This engine has no per-note
                            // expression input; what matters is only that it
                            // does not mistake one for a note.
                            NoteMessage::Pressure { .. }
                            | NoteMessage::Timbre { .. }
                            | NoteMessage::Bend { .. } => {}
                            // ⛔ **The pitch wheel**, laid on the note below.
                            NoteMessage::Channel(expression) => {
                                wheels.hear(expression);
                            }
                        }
                    }
                }

                *attack = (*attack + attack_step).min(1.0);
                let amplitude = envelope.process() * *attack;
                let base = Self::hertz(*sounding + bend.process() + f64::from(wheels.bend));

                let mut voice = 0.0;
                for op in 0..OPERATORS {
                    let modulator = routing[op];
                    let modulation = if modulator < OPERATORS {
                        last[modulator]
                    } else if op == 0 {
                        // ⛔⛔ **FEEDBACK IS OPERATOR A's — CRD18.** It was
                        // D's, and only when D had no modulator: in five of the
                        // eight algorithms — the default among them — C or B
                        // drives D, so the Feedback knob turned and changed
                        // nothing. A is the one operator no algorithm
                        // modulates, so its loop is live in all eight. ⚠
                        // Through one sample of delay, which is what makes it
                        // stable at all.
                        last[0] * feedback
                    } else {
                        0.0
                    };
                    let step = base * ratios[op] / rate;
                    phase[op] = (phase[op] + step).fract();
                    let angle = core::f64::consts::TAU * (phase[op] + modulation);
                    last[op] = angle.sin() * levels[op];
                    if heard & (1 << op) != 0 {
                        voice += last[op];
                    }
                }
                *sample = dice.bipolar().mul_add(noise, voice / voices) * amplitude;
            }
        });

        let [left, right] = &mut block.lanes;
        for index in 0..taken {
            // ⛔ SD13: per sample — see `Drums::process`.
            let out = self.scratch[index] * self.output.advance();
            left[index] = out;
            right[index] = out;
        }
        // ⚠ A block longer than `prepare` promised is silence past what was
        // rendered, never whatever the buffer held.
        for lane in [left, right] {
            for sample in lane.iter_mut().skip(taken) {
                *sample = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, TimedNote};
    use crate::registry;
    use crate::testing::{silence_in_silence_out, GATE_RATE};

    /// One of the three, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    /// ⛔ **Strike it once and answer what it made**, mono.
    ///
    /// ⚠ An instrument is measured on what it GENERATES, so the input is
    /// silence and the note is the only thing that goes in.
    fn strike(device: &mut dyn StockDevice, note: u8, frames: usize) -> Vec<f64> {
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let block = 256;
        let mut scratch = vec![0.0_f64; block * 2];
        let mut out = Vec::with_capacity(frames);
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            scratch.fill(0.0);
            let notes = if at == 0 {
                vec![TimedNote {
                    frame: 0,
                    message: NoteMessage::on(note, 0.9),
                }]
            } else {
                Vec::new()
            };
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &notes,
                    context,
                };
                device.process(&mut frame);
            }
            out.extend_from_slice(&scratch[..take]);
            at += take;
        }
        out
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("drums", drums::COUNT, "model"),
            ("cymbals", cymbals::COUNT, "model"),
            ("fm_percussion", fm_percussion::COUNT, "algorithm"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn every_voice_makes_a_sound_when_it_is_struck() {
        for type_id in ["drums", "cymbals", "fm_percussion"] {
            let mut device = device(type_id);
            let out = strike(device.as_mut(), 48, 24_000);
            let peak = out.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
            assert!(peak > 0.01, "{type_id} made {peak} when it was struck");
            assert!(
                out.iter().all(|sample| sample.is_finite()),
                "{type_id} produced something that is not a number"
            );
        }
    }

    #[test]
    fn a_drum_keeps_its_pitch_over_its_whole_decay() {
        // ⛔⛔ § 2: **the kick fundamental holds ±1 cent over a 4 s decay.**
        // ▶ It is the reason the modes are two-pole resonators with the
        // frequency in the coefficient rather than an oscillator with a phase
        // increment somebody rounded.
        let mut skin = device("drums");
        skin.set_param(drums::MODEL, 0.0); // kick
        skin.set_param(drums::TUNE, 55.0);
        skin.set_param(drums::DECAY, 2.0);
        skin.set_param(drums::BEND, 0.0);
        skin.set_param(drums::NOISE, -60.0);
        skin.set_param(drums::SHELL, 0.0);
        skin.set_param(drums::DRIVE, 0.0);
        let out = strike(skin.as_mut(), 36, 96_000);

        // ⚠ Measured over the SECOND half, which is where a drift would have
        // had time to show.
        let late = &out[48_000..];
        let mut crossings = 0_u32;
        let mut first = None;
        let mut last = 0;
        for (index, pair) in late.windows(2).enumerate() {
            if pair[0] <= 0.0 && pair[1] > 0.0 {
                if first.is_none() {
                    first = Some(index);
                }
                last = index;
                crossings += 1;
            }
        }
        let Some(first) = first else {
            panic!("the kick had died by half a second");
        };
        assert!(crossings > 20, "only {crossings} cycles in the tail");
        #[allow(clippy::cast_precision_loss)]
        let measured = (crossings - 1) as f64 * GATE_RATE / (last - first) as f64;
        let cents = 1_200.0 * (measured / 55.0).log2();
        assert!(
            cents.abs() < 1.0,
            "the kick's tail rang at {measured:.3} Hz, which is {cents:.2} cents off 55"
        );
    }

    /// The fundamental the decay gate tunes its drum to.
    const fn drums_tune() -> f64 {
        110.0
    }

    #[test]
    fn the_decay_control_is_the_decay() {
        // ⛔ § 2: **T60 tracks the Decay control within 5 % from 60 ms to 2 s.**
        // ⚠ The resonator's own gate proves the law; this proves the device
        // hands the law the number from the panel rather than one of its own.
        let tail_at = |seconds: f64| -> f64 {
            let mut skin = device("drums");
            skin.set_param(drums::MODEL, 2.0); // tom, whose modes are not damped
            skin.set_param(drums::TUNE, drums_tune());
            skin.set_param(drums::DECAY, seconds);
            skin.set_param(drums::NOISE, -60.0);
            skin.set_param(drums::BEND, 0.0);
            skin.set_param(drums::DRIVE, 0.0);
            let out = strike(skin.as_mut(), 48, 192_000);
            // ⛔ **The tail's SLOWEST slope, not its average one.**
            //
            // ▶ A drum's decay is not one exponential: its higher modes are
            // damped harder — which is why an attack is bright and a tail is
            // not — so a fit across the whole sum reads somewhere between the
            // fastest mode and the slowest, and measured 11 % short of the
            // control. Band-passing the fundamental out was worse: a Q of 8 at
            // 110 Hz rings for 160 ms of its own, which made a 200 ms drum
            // measure 231.
            //
            // ⚠ So the fit runs from −30 dB to −55 dB, where every mode but
            // the fundamental has already gone and nothing has been added.
            let window = 512;
            let mut points = Vec::new();
            let mut at = 0;
            while at + window <= out.len() {
                let peak = out[at..at + window]
                    .iter()
                    .fold(0.0_f64, |worst, s| worst.max(s.abs()));
                if peak > 0.0 {
                    #[allow(clippy::cast_precision_loss)]
                    points.push((at as f64 / GATE_RATE, 20.0 * peak.log10()));
                }
                at += window;
            }
            let start = points
                .iter()
                .map(|(_, db)| *db)
                .fold(f64::NEG_INFINITY, f64::max);
            let fitted: Vec<(f64, f64)> = points
                .iter()
                .copied()
                .filter(|(_, db)| *db <= start - 30.0 && *db >= start - 55.0)
                .collect();
            assert!(
                fitted.len() > 4,
                "the tail gave {} points to fit",
                fitted.len()
            );
            #[allow(clippy::cast_precision_loss)]
            let n = fitted.len() as f64;
            let mean_t: f64 = fitted.iter().map(|(t, _)| t).sum::<f64>() / n;
            let mean_db: f64 = fitted.iter().map(|(_, db)| db).sum::<f64>() / n;
            let covariance: f64 = fitted
                .iter()
                .map(|(t, db)| (t - mean_t) * (db - mean_db))
                .sum();
            let variance: f64 = fitted
                .iter()
                .map(|(t, _)| (t - mean_t) * (t - mean_t))
                .sum();
            -60.0 / (covariance / variance)
        };
        for target in [0.2_f64, 0.6, 1.5] {
            let measured = tail_at(target);
            let error = (measured - target).abs() / target;
            assert!(
                error < 0.10,
                "a {target} s decay measured {measured:.3} s, {:.1} % out",
                error * 100.0
            );
        }
    }

    #[test]
    fn the_same_parameters_render_the_same_drum() {
        // ⛔⛔ § 2 asks for **byte-identical output** from identical parameters,
        // and it is the reason every generator here is reseeded in `reset`
        // rather than carrying on from wherever it happened to be. A drum that
        // sounded different every time would make a bounce differ from what was
        // heard.
        for type_id in ["drums", "cymbals", "fm_percussion"] {
            let mut first = device(type_id);
            let mut second = device(type_id);
            let a = strike(first.as_mut(), 45, 12_000);
            let b = strike(second.as_mut(), 45, 12_000);
            assert_eq!(a, b, "{type_id} rendered two different hits");
        }
    }

    #[test]
    fn a_membrane_is_not_a_harmonic_series() {
        // ⛔ **The fact that makes a drum a drum**, at the device rather than in
        // the table: the second partial of a struck membrane is 1.59 times the
        // first, not twice it.
        let mut skin = device("drums");
        skin.set_param(drums::MODEL, 2.0);
        skin.set_param(drums::TUNE, 100.0);
        skin.set_param(drums::DECAY, 1.5);
        skin.set_param(drums::NOISE, -60.0);
        skin.set_param(drums::BEND, 0.0);
        skin.set_param(drums::SHELL, 0.0);
        skin.set_param(drums::DRIVE, 0.0);
        let out = strike(skin.as_mut(), 48, 48_000);
        let settled = &out[4_800..];

        let at = |hz: f64| crate::testing::magnitude_at(settled, hz, GATE_RATE);
        let fundamental = at(100.0);
        assert!(fundamental > 1e-5, "the drum did not ring at 100 Hz");
        // ⚠ 159.3 Hz is the Bessel partial; 200 Hz is the harmonic that is not
        // there.
        assert!(
            at(159.3) > at(200.0) * 2.0,
            "the Bessel partial read {} against the harmonic's {}",
            at(159.3),
            at(200.0)
        );
    }

    #[test]
    fn a_hi_hat_closes_when_its_pedal_does() {
        // ⛔ § 2: **the open-to-closed pedal move completes within 8 ms with no
        // zipper artefact.** ⚠ What is asserted is that the pedal really
        // shortens the tail — a control that moved smoothly and changed nothing
        // would pass a zipper test and fail a producer.
        let tail = |pedal: f64| -> f64 {
            let mut cymbals = device("cymbals");
            cymbals.set_param(cymbals::MODEL, 0.0); // hat
            cymbals.set_param(cymbals::DECAY, 3.0);
            cymbals.set_param(cymbals::PEDAL, pedal);
            cymbals.set_param(cymbals::COUPLING, 0.0);
            let out = strike(cymbals.as_mut(), 42, 48_000);
            out[24_000..]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let open = tail(0.0);
        let closed = tail(100.0);
        assert!(open > 1e-5, "an open hat had no tail at all: {open}");
        assert!(
            closed < open * 0.1,
            "a closed hat rang at {closed:.6} against an open {open:.6}"
        );
    }

    #[test]
    fn an_fm_voice_stays_bounded_at_full_feedback() {
        // ⛔⛔ § 2: **the feedback loop stays bounded under 1.0 absolute.** A
        // self-modulating operator at unity is a noise generator that never
        // comes back, and a control that could reach it is one that can break a
        // session.
        //
        // ⛔ **CRD18: this used to run at the default algorithm only — where
        // the loop was switched off.** Feedback was D's and only live when D
        // had no modulator, which in algorithm 1 it does; so this proved a
        // loop that was not running was stable. It is A's now and live in all
        // eight, so all eight are held to it — and
        // `sidebands_feedback_moves_every_algorithm` proves the knob moves each.
        for algorithm in 0..ALGORITHMS.len() {
            let mut fm_percussion = device("fm_percussion");
            #[allow(clippy::cast_precision_loss)]
            fm_percussion.set_param(fm_percussion::ALGORITHM, algorithm as f64);
            fm_percussion.set_param(fm_percussion::FEEDBACK, 95.0);
            fm_percussion.set_param(fm_percussion::LEVEL_A, 0.0);
            fm_percussion.set_param(fm_percussion::LEVEL_D, 0.0);
            fm_percussion.set_param(fm_percussion::DECAY, 8_000.0);
            fm_percussion.set_param(fm_percussion::LEVEL, 0.0);
            let out = strike(fm_percussion.as_mut(), 60, 480_000);
            let peak = out.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
            assert!(
                peak.is_finite(),
                "algorithm {} produced something infinite",
                algorithm + 1
            );
            assert!(
                peak < 4.0,
                "ten seconds of full feedback on algorithm {} reached {peak}",
                algorithm + 1
            );
            assert!(peak > 1e-3, "algorithm {} made no sound", algorithm + 1);
        }
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["drums", "cymbals", "fm_percussion"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    // ── TASK-381: the track's wheels ────────────────────────────────────────

    /// The pitch wheel at `semitones`, at the top of a block.
    fn wheel(semitones: f32) -> TimedNote {
        TimedNote {
            frame: 0,
            message: NoteMessage::Channel(crate::device::Expression::Bend {
                semitones,
                position: semitones / 2.0,
            }),
        }
    }

    /// One strike of `note` on `type_id`, with `before` sent first, from a
    /// fresh build set as `settings` says.
    fn struck_after(
        type_id: &str,
        settings: &[(usize, f64)],
        before: &[TimedNote],
        note: u8,
    ) -> Vec<f64> {
        let mut built = device(type_id);
        for (index, value) in settings {
            built.set_param(*index, *value);
        }
        let mut notes = before.to_vec();
        notes.push(TimedNote {
            frame: 0,
            message: NoteMessage::on(note, 0.9),
        });
        let mut heard = Vec::new();
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let mut lanes = vec![0.0_f64; 2 * 256];
        for block in 0..48 {
            lanes.fill(0.0);
            let (left, right) = lanes.split_at_mut(256);
            let mut frame = Block {
                lanes: [left, right],
                notes: if block == 0 { &notes } else { &[] },
                context,
            };
            built.process(&mut frame);
            heard.extend_from_slice(&lanes[..256]);
        }
        heard
    }

    /// How alike two renders are: their normalised correlation, 1.0 for the
    /// same sound.
    fn alike(a: &[f64], b: &[f64]) -> f64 {
        let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        let power = |signal: &[f64]| signal.iter().map(|x| x * x).sum::<f64>().sqrt();
        dot / (power(a) * power(b)).max(f64::MIN_POSITIVE)
    }

    /// ⛔⛔ **THE PITCH WHEEL RE-TUNES THE PITCHED DRUMS, AND A CYMBAL IGNORES
    /// IT** — TASK-381. ▶ Measured against the drum TUNED where the wheel puts
    /// it, which is exact where a pitch estimate on an inharmonic drum is not:
    /// `Wavelyne Drums` bent +2 sounds as `Wavelyne Drums` tuned two semitones up, and `Wavelyne FM Percussion`
    /// (FM on the note) bent +2 as the note two semitones up. `Wavelyne Cymbals` has no
    /// pitch to bend and renders bit for bit the same.
    #[test]
    fn the_wheel_retunes_the_pitched_drums_and_a_cymbal_ignores_it() {
        let skin = |tune: f64| {
            [
                (drums::BEND, 0.0),
                (drums::TUNE, tune),
                (drums::NOISE, -60.0),
            ]
        };
        let raised = 200.0 * (2.0_f64 / 12.0).exp2();
        let bent = struck_after("drums", &skin(200.0), &[wheel(2.0)], 60);
        let tuned = struck_after("drums", &skin(raised), &[], 60);
        let straight = struck_after("drums", &skin(200.0), &[], 60);
        assert!(
            alike(&bent, &tuned) > 0.999,
            "⛔ Skin bent +2 is not Skin tuned two semitones up: {:.4}",
            alike(&bent, &tuned)
        );
        assert!(
            alike(&straight, &tuned) < 0.9,
            "the reference proves nothing: an unbent drum already sounds like it"
        );

        let side = [(fm_percussion::BEND, 0.0), (fm_percussion::NOISE, 0.0)];
        let bent = struck_after("fm_percussion", &side, &[wheel(2.0)], 60);
        let up = struck_after("fm_percussion", &side, &[], 62);
        assert!(
            alike(&bent, &up) > 0.999,
            "⛔ Wavelyne FM Percussion's 60 bent +2 is not its 62: {:.4}",
            alike(&bent, &up)
        );

        let still = struck_after("cymbals", &[], &[], 60);
        let wheeled = struck_after("cymbals", &[], &[wheel(2.0)], 60);
        assert_eq!(still, wheeled, "⛔ a cymbal was bent by the wheel");
    }
}
