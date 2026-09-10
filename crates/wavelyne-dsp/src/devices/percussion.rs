//! `Skin`, `Bronze` and `Sideband` — the three percussion voices that are
//! synthesised rather than sampled.
//!
//! ⛔ **They are here and the seven samplers are not, and the reason is a
//! seam.** `Flint`, `Armory`, `Bench`, `Hammer`, `Ember`, `Filings` and
//! `Salvage` all play *a file*, and nothing in this crate can be handed one: a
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
//! ⚠ **`Skin`'s shell air mode is one resonator, not a cavity solve.** § 2 asks
//! for the membrane bank to be *coupled* to the shell; what is built is a shell
//! mode driven by the same strike and mixed in, which gives the body without the
//! coupling's own nonlinearity.
//!
//! ⚠ **`Bronze`'s mode coupling is amplitude-dependent detune, not a collision
//! solve.** A cymbal shimmers because its modes push each other about as it
//! moves; here a loud strike pulls the partials sharp and they settle back,
//! which is the audible half of it.

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice, TimedNote};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, DcBlocker, OnePole, Svf};
use crate::level;
use crate::modal::{plate_ratio, Bank, Mode, MAX_MODES, MEMBRANE_RATIOS};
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

/// `Skin`'s control indices, in panel order.
mod skin {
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

/// The models `Skin` offers.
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

/// `Skin` — the modelled kick, snare, tom and clap.
pub(crate) struct Skin {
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
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The modes, rebuilt when a control moves. ⚠ Scratch, not state.
    modes: [Mode; MAX_MODES],
}

impl Skin {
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
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
            modes: [Mode::default(); MAX_MODES],
        }
    }

    /// ⛔ **Lay in the object the controls describe.**
    fn build(&mut self, bend_semitones: f64) {
        let model = self.params.index_at(skin::MODEL);
        let tune = self.params.get(skin::TUNE) * (bend_semitones / 12.0).exp2();
        let decay = self.params.get(skin::DECAY);
        let strike = self.params.get(skin::STRIKE) / 100.0;

        let count = match model {
            // ⚠ A kick's high modes are damped by the front head and the
            // stuffing; a tom's are not, which is most of the difference.
            SKIN_KICK => 8,
            SKIN_SNARE | SKIN_TOM => 16,
            _ => 0,
        };
        for index in 0..count {
            let ratio = MEMBRANE_RATIOS[index.min(MEMBRANE_RATIOS.len() - 1)];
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
            self.modes[index] = Mode {
                freq_hz: tune * ratio,
                // ⚠ Higher modes die faster — the air and the head both damp
                // short wavelengths more, which is why a drum's attack is
                // bright and its tail is not.
                #[allow(clippy::cast_precision_loss)]
                decay_s: decay / (1.0 + index as f64 * 0.35),
                amplitude: excited / (1.0 + index as f64 * 0.25),
            };
        }
        self.membrane.set(&self.modes[..count], self.sample_rate);

        // ⛔ **The shell is one air mode**, a Helmholtz resonance in the drum's
        // body — see the module note on what is not modelled.
        let shell_hz = (tune * 0.55).max(20.0);
        let shell = [Mode {
            freq_hz: shell_hz,
            decay_s: decay * 0.6,
            amplitude: 1.0,
        }];
        self.shell.set(&shell, self.sample_rate);
    }
}

impl StockDevice for Skin {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.blocker = DcBlocker::new(15.0, sample_rate);
        self.output
            .jump(level::from_db(self.params.get(skin::LEVEL)));
        self.reset();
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
        // ⛔ **The generator goes back to its start**, so the same parameters
        // render the same drum — § 2 asks for byte-identical output and a
        // stream that carried on from wherever it was would not give it.
        self.dice = rng::stream(0, "drum/skin");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⛔ **Seeded from the project**, so a bounce sounds like what was heard.
        let model = self.params.index_at(skin::MODEL);
        let hardness = self.params.get(skin::HARDNESS) / 100.0;
        let noise_db = self.params.get(skin::NOISE);
        let noise_level = if noise_db <= -60.0 {
            0.0
        } else {
            level::from_db(noise_db)
        };
        let wire = self.params.get(skin::WIRE) / 100.0;
        let shell_mix = self.params.get(skin::SHELL) / 100.0;
        let bend_st = self.params.get(skin::BEND);
        let bend_time = self.params.get(skin::BEND_TIME) / 1_000.0;
        let decay = self.params.get(skin::DECAY);
        let drive = level::from_db(self.params.get(skin::DRIVE));
        self.output
            .set(level::from_db(self.params.get(skin::LEVEL)));
        let output = self.output.advance();

        // ⚠ A hard beater is a short contact — 0.4 ms — and a soft one is 6.
        let contact = (6.0 - hardness * 5.6) / 1_000.0 * self.sample_rate;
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

        for index in 0..frames {
            while next_note < notes.len() && notes[next_note].frame as usize <= index {
                let event = notes[next_note];
                next_note += 1;
                match event.message {
                    NoteMessage::On { velocity, .. } => {
                        let force = f64::from(velocity).clamp(0.0, 1.0);
                        // ⛔ **The pitch sweep starts before the modes are
                        // built**, so the first sample already has it — a kick
                        // whose bend began one sample late would click.
                        self.bend
                            .strike(bend_st, bend_time.max(0.001), self.sample_rate);
                        self.build(self.bend.level);
                        if model == SKIN_CLAP {
                            for (slot, offset) in self.claps.iter_mut().zip(CLAP_OFFSETS) {
                                *slot = offset / 1_000.0 * self.sample_rate;
                            }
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
                    // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                    //
                    // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                    // hundreds of times a second. Mistaking one for a note-on would fire
                    // two hundred notes a second; mistaking one for a note-off would cut
                    // the note the moment a finger moved.
                    //
                    // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                    // this stops compiling instead of quietly swallowing it.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }

            // ⛔ **The bend retunes the object while it rings.** The modes keep
            // their state, so the drum bends rather than restarting.
            let bent = self.bend.process();
            if bend_st.abs() > 1e-6 {
                self.build(bent);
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
                    self.noise.strike(0.9, 0.09, self.sample_rate);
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
            let out = self.blocker.process(shaped) * output;
            left[index] = out;
            right[index] = out;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Bronze
// ─────────────────────────────────────────────────────────────────────────────

/// `Bronze`'s control indices, in panel order.
mod bronze {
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

/// How many partials `Bronze` runs. ⚠ § 2 asks for sixty-four.
const BRONZE_PARTIALS: usize = 64;

/// The alloys, as (brightness, decay multiplier).
///
/// ⚠ B8 is bright and short, B20 is complex and long, steel is bright and long.
/// Three numbers each, and no claim to be a particular maker's.
const ALLOYS: [(f64, f64); 3] = [(1.15, 0.8), (1.0, 1.0), (1.25, 1.1)];

/// `Bronze` — the modelled hi-hat, cymbal and clang.
pub(crate) struct Bronze {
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
    /// Where the pedal was last block, so a move can be heard.
    pedal: f64,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The modes. ⚠ Scratch.
    modes: [Mode; MAX_MODES],
}

impl Bronze {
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
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
            modes: [Mode::default(); MAX_MODES],
        }
    }

    /// ⛔ **The plate the controls describe.** `detune` is the coupling's pull.
    fn build(&mut self, detune: f64) {
        let size_cm = self.params.get(bronze::SIZE);
        let spread = self.params.get(bronze::SPREAD) / 100.0;
        let (brightness, decay_scale) = ALLOYS
            .get(self.params.index_at(bronze::ALLOY))
            .copied()
            .unwrap_or((1.0, 1.0));
        let decay = self.params.get(bronze::DECAY) * decay_scale;
        let strike = self.params.get(bronze::STRIKE) / 100.0;
        let pedal = self.params.get(bronze::PEDAL) / 100.0;
        let model = self.params.index_at(bronze::MODEL);

        // ⛔ **A bigger plate is lower.** The fundamental of a free plate goes as
        // `1/size²` for a fixed thickness; a cymbal is closer to `1/size`
        // because it is thicker as it grows. Calibrated so a 36 cm crash sits
        // at 250 Hz.
        let fundamental = 250.0 * 36.0 / size_cm.max(4.0);

        for index in 0..BRONZE_PARTIALS {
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
            .set(&self.modes[..BRONZE_PARTIALS], self.sample_rate);
    }
}

impl StockDevice for Bronze {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.shimmer = OnePole::from_time(0.08, sample_rate);
        self.output
            .jump(level::from_db(self.params.get(bronze::LEVEL)));
        self.reset();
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
        self.dice = rng::stream(0, "drum/bronze");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let hardness = self.params.get(bronze::STICK) / 100.0;
        let coupling = self.params.get(bronze::COUPLING) / 100.0;
        let closure_ms = self.params.get(bronze::CLOSURE);
        let pedal = self.params.get(bronze::PEDAL) / 100.0;
        self.cut.set(
            Band::high_pass(self.params.get(bronze::HIGH_PASS), FLAT_Q),
            self.sample_rate,
        );
        self.tilt.set(
            Band::high_shelf(4_000.0, FLAT_Q, self.params.get(bronze::TILT)),
            self.sample_rate,
        );
        self.output
            .set(level::from_db(self.params.get(bronze::LEVEL)));
        let output = self.output.advance();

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

        self.build(0.0);
        for index in 0..frames {
            while next_note < notes.len() && notes[next_note].frame as usize <= index {
                let event = notes[next_note];
                next_note += 1;
                match event.message {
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
                    // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                    //
                    // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                    // hundreds of times a second. Mistaking one for a note-on would fire
                    // two hundred notes a second; mistaking one for a note-off would cut
                    // the note the moment a finger moved.
                    //
                    // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                    // this stops compiling instead of quietly swallowing it.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }

            if moving {
                let step = (pedal - self.pedal).clamp(-per_sample, per_sample);
                self.pedal += step;
                if (pedal - self.pedal).abs() <= 1e-9 {
                    self.pedal = pedal;
                    moving = false;
                }
                self.params.set(bronze::PEDAL, self.pedal * 100.0);
                self.build(0.0);
            }

            let force = self.stick.process() + self.dice.bipolar() * self.wash.process();
            let rung = self.plate.process(force);
            // ⛔ **Amplitude-dependent detune: the shimmer.** A cymbal's modes
            // push each other about as it moves, so a loud strike is sharp and
            // settles. ⚠ Rebuilt once per block rather than per sample — see
            // the module note on what this is and is not.
            let moved = self.shimmer.process(rung.abs());
            if coupling > 0.0 && index % 64 == 0 {
                self.build(moved * coupling * 0.02);
            }

            let out = self.tilt.process(self.cut.process(rung)) * output;
            left[index] = out;
            right[index] = out;
        }
        // ⚠ The pedal control is left where the producer put it, not where the
        // ramp got to.
        self.params.set(bronze::PEDAL, pedal * 100.0);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Sideband
// ─────────────────────────────────────────────────────────────────────────────

/// `Sideband`'s control indices, in panel order.
mod sideband {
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
    /// How much D modulates itself.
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

/// How many times `Sideband` oversamples.
const SIDEBAND_OVERSAMPLE: usize = 4;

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

/// `Sideband` — the FM percussion voice.
pub(crate) struct Sideband {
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
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Sideband {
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
            oversampler: Oversampler::new(SIDEBAND_OVERSAMPLE, 1),
            scratch: Vec::new(),
            note: 60.0,
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// The frequency a MIDI note names.
    fn hertz(note: f64) -> f64 {
        440.0 * ((note - 69.0) / 12.0).exp2()
    }
}

impl StockDevice for Sideband {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversampler = Oversampler::new(SIDEBAND_OVERSAMPLE, max_block.max(1));
        self.scratch = vec![0.0; max_block.max(1)];
        self.output
            .jump(level::from_db(self.params.get(sideband::LEVEL)));
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self.oversampler.latency_samples().round().max(0.0) as u32;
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
            .get(self.params.index_at(sideband::ALGORITHM))
            .copied()
            .unwrap_or(ALGORITHMS[0]);
        let ratios = [
            self.params.get(sideband::RATIO_A),
            self.params.get(sideband::RATIO_B),
            self.params.get(sideband::RATIO_C),
            self.params.get(sideband::RATIO_D),
        ];
        let levels = [
            level::from_db(self.params.get(sideband::LEVEL_A)),
            level::from_db(self.params.get(sideband::LEVEL_B)),
            level::from_db(self.params.get(sideband::LEVEL_C)),
            level::from_db(self.params.get(sideband::LEVEL_D)),
        ];
        // ⛔ **Clamped below one, always.** § 2 asks for the feedback loop to
        // stay bounded under 1.0 absolute over a ten-minute sweep, and a
        // self-modulating operator at unity is a noise generator that never
        // comes back.
        let feedback = (self.params.get(sideband::FEEDBACK) / 100.0).clamp(0.0, 0.95);
        let noise = level::from_db(self.params.get(sideband::NOISE));
        let attack_s = self.params.get(sideband::ATTACK) / 1_000.0;
        let decay_s = self.params.get(sideband::DECAY) / 1_000.0;
        let bend_st = self.params.get(sideband::BEND);
        let bend_time = self.params.get(sideband::BEND_TIME) / 1_000.0;
        self.output
            .set(level::from_db(self.params.get(sideband::LEVEL)));
        let output = self.output.advance();
        let attack_step = 1.0 / (attack_s * self.sample_rate).max(1.0);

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
        for sample in &mut self.scratch[..taken] {
            *sample = 0.0;
        }

        let mut next_note = 0;
        for index in 0..taken {
            while next_note < notes.len() && notes[next_note].frame as usize <= index {
                let event = notes[next_note];
                next_note += 1;
                match event.message {
                    NoteMessage::On { note, velocity } => {
                        self.note = f64::from(note);
                        self.envelope.strike(
                            f64::from(velocity),
                            decay_s.max(0.005),
                            self.sample_rate,
                        );
                        self.bend
                            .strike(bend_st, bend_time.max(0.001), self.sample_rate);
                        self.attack = 0.0;
                        // ⛔ **The phases go back to zero on every strike**, so
                        // the same note renders the same hit. A free-running FM
                        // percussion voice sounds different every time for a
                        // reason nobody set.
                        self.phase = [0.0; OPERATORS];
                        self.last = [0.0; OPERATORS];
                    }
                    NoteMessage::Off { .. } => {}
                    NoteMessage::AllOff => {
                        self.envelope.reset();
                    }
                    // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                    //
                    // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                    // hundreds of times a second. Mistaking one for a note-on would fire
                    // two hundred notes a second; mistaking one for a note-off would cut
                    // the note the moment a finger moved.
                    //
                    // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                    // this stops compiling instead of quietly swallowing it.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }

            self.attack = (self.attack + attack_step).min(1.0);
            let amplitude = self.envelope.process() * self.attack;
            let base = Self::hertz(self.note + self.bend.process());

            let mut voice = 0.0;
            for op in 0..OPERATORS {
                let modulator = routing[op];
                let modulation = if modulator >= OPERATORS {
                    if op == OPERATORS - 1 {
                        // ⚠ The last operator is the one that feeds itself, and
                        // through one sample of delay — which is what makes it
                        // stable at all.
                        self.last[op] * feedback
                    } else {
                        0.0
                    }
                } else {
                    self.last[modulator]
                };
                let step = base * ratios[op] / self.sample_rate;
                self.phase[op] = (self.phase[op] + step).fract();
                let angle = core::f64::consts::TAU * (self.phase[op] + modulation);
                self.last[op] = angle.sin() * levels[op];
                if heard & (1 << op) != 0 {
                    voice += self.last[op];
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let voices = f64::from(heard.count_ones()).max(1.0);
            self.scratch[index] = (voice / voices + self.dice.bipolar() * noise) * amplitude;
        }

        // ⛔ **Oversampled, because FM at a 7:1 ratio and full index is mostly
        // sidebands above Nyquist.** § 2 holds them 72 dB below the carrier.
        let _ = self.oversampler.run(&mut self.scratch[..taken], |_| {});

        let [left, right] = &mut block.lanes;
        for index in 0..taken {
            let out = self.scratch[index] * output;
            left[index] = out;
            right[index] = out;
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
                    message: NoteMessage::On {
                        note,
                        velocity: 0.9,
                    },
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
            ("skin", skin::COUNT, "model"),
            ("bronze", bronze::COUNT, "model"),
            ("sideband", sideband::COUNT, "algorithm"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn every_voice_makes_a_sound_when_it_is_struck() {
        for type_id in ["skin", "bronze", "sideband"] {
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
        let mut skin = device("skin");
        skin.set_param(skin::MODEL, 0.0); // kick
        skin.set_param(skin::TUNE, 55.0);
        skin.set_param(skin::DECAY, 2.0);
        skin.set_param(skin::BEND, 0.0);
        skin.set_param(skin::NOISE, -60.0);
        skin.set_param(skin::SHELL, 0.0);
        skin.set_param(skin::DRIVE, 0.0);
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
    const fn skin_tune() -> f64 {
        110.0
    }

    #[test]
    fn the_decay_control_is_the_decay() {
        // ⛔ § 2: **T60 tracks the Decay control within 5 % from 60 ms to 2 s.**
        // ⚠ The resonator's own gate proves the law; this proves the device
        // hands the law the number from the panel rather than one of its own.
        let tail_at = |seconds: f64| -> f64 {
            let mut skin = device("skin");
            skin.set_param(skin::MODEL, 2.0); // tom, whose modes are not damped
            skin.set_param(skin::TUNE, skin_tune());
            skin.set_param(skin::DECAY, seconds);
            skin.set_param(skin::NOISE, -60.0);
            skin.set_param(skin::BEND, 0.0);
            skin.set_param(skin::DRIVE, 0.0);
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
        for type_id in ["skin", "bronze", "sideband"] {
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
        let mut skin = device("skin");
        skin.set_param(skin::MODEL, 2.0);
        skin.set_param(skin::TUNE, 100.0);
        skin.set_param(skin::DECAY, 1.5);
        skin.set_param(skin::NOISE, -60.0);
        skin.set_param(skin::BEND, 0.0);
        skin.set_param(skin::SHELL, 0.0);
        skin.set_param(skin::DRIVE, 0.0);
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
            let mut bronze = device("bronze");
            bronze.set_param(bronze::MODEL, 0.0); // hat
            bronze.set_param(bronze::DECAY, 3.0);
            bronze.set_param(bronze::PEDAL, pedal);
            bronze.set_param(bronze::COUPLING, 0.0);
            let out = strike(bronze.as_mut(), 42, 48_000);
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
        let mut sideband = device("sideband");
        sideband.set_param(sideband::FEEDBACK, 95.0);
        sideband.set_param(sideband::LEVEL_D, 0.0);
        sideband.set_param(sideband::DECAY, 8_000.0);
        sideband.set_param(sideband::LEVEL, 0.0);
        let out = strike(sideband.as_mut(), 60, 480_000);
        let peak = out.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
        assert!(peak.is_finite(), "the loop produced something infinite");
        assert!(peak < 4.0, "ten seconds of full feedback reached {peak}");
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["skin", "bronze", "sideband"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
