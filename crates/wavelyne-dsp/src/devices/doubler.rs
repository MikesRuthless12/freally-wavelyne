//! ⛔⛔ **`Wavelyne Doubler` — Freally Handscore's doubler, as a device**
//! (TASK-415, FR-123; Handscore's FR-175).
//!
//! ▶ A part sung or played again by up to four voices just behind it, each a few
//! cents and milliseconds off and drifting its own slow way, spread across the
//! field: the double-tracked vocal or guitar without the second take. It goes on
//! any track, a bus or the master, at any point in a chain.
//!
//! ## ⛔ Handscore's, bit for bit
//!
//! The DSP is `wavelyne_studio::doubler` — Handscore's studio, imported in Phase
//! M1 and wired to nothing until now. This device only carries the lanes across:
//! each `f64` sample is narrowed to `f32`, run, and widened back, which is exact
//! both ways for anything that started as `f32` (everything the graph hands a
//! device). ⚠ **A sample the doubler left alone is not written back at all**, so
//! a Mix of zero passes any input bit for bit — a `-0.0`, or an `f64` no `f32`
//! can hold, included.
//!
//! ## ⛔ Seeded, so a print is the same every time
//!
//! Each voice's drift — its rate and where it starts — is drawn from a seed: the
//! project's (`Context::seed`) through this device's own domain
//! ([`DOMAIN`]) and its `Seed` control. A fresh device and a reset one start
//! every drift at its seeded place, so two prints of a project are the same
//! bytes; a new project seed, or another `Seed`, re-rolls the drift and nothing
//! else. ⚠ The seed is re-read every block and the voices reseeded only when it
//! changes (a compare); a reseed never allocates and never jumps a drift that is
//! already sounding.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! A stock device's preset is its recipe line (TASK-084). Four, each parsed back
//! by a test. ⚠ Since TASK-648 appended the Voices mode they are sparse lines (version
//! 2), every Voices control left at its default; the dense lines they were before carry
//! six settings, and the recipe reader refuses a dense line whose count is not the
//! device's.
//!
//! - **Tape Double** — one voice in the middle, 6 cents and 12 ms behind, half
//!   in: the classic automatic double. `wavelyne:2:doubler:MD0wLDE9NiwyPTEyLDM9MA`
//! - **Wide Double** — two voices hard left and right, 8 cents, 15 ms:
//!   `wavelyne:2:doubler:Mz0xMDA`
//! - **Stack** — four voices, 14 cents, 22 ms, nearly full width, a little
//!   more in: a section from one take. `wavelyne:2:doubler:MD0zLDE9MTQsMj0yMiwzPTkwLDQ9NjA`
//! - **Subtle** — two voices, 3 cents, 8 ms, 60 % wide, 30 % in:
//!   `wavelyne:2:doubler:MT0zLDI9OCwzPTYwLDQ9MzA`
//!
//! ## ⛔ Its face
//!
//! `StereoField`: the correlation of what it puts out, measured. Spreading the
//! voices is what a doubler does to a part — and a correlation is the one
//! picture of that which is a measurement, and the one that says whether it
//! survives a mono fold.
//!
//! ## ⛔⛔ The Voices mode — TASK-648 (the amp suite's doubler; the flagship register's row)
//!
//! `Mode` picks the engine. **Seeded**, the default, is everything above, bit for bit: an
//! old project loads into it and sounds as it did
//! (`seeded_at_its_defaults_is_the_doubler_it_was`). **Voices** sets up to four voices by
//! hand, each with:
//!
//! - on or off, its gain (0 to −48 dB) and its pan;
//! - its own delay behind the part, 0–100 ms;
//! - a detune of ±100 cents and a pitch modulation around it (±200 cents at 0.1–200 Hz, its
//!   sign the first direction);
//! - a feedback, with a high-pass in its loop (16 Hz–12 kHz);
//! - an octave-down switch.
//!
//! Beside them: the direct sound's own on/off, gain and pan; a low and a high shelf on the
//! voices only (at the bottom of its range each becomes a cut); Mono, Mono to Stereo or
//! Stereo; Align Direct; a Latency of 7 ms (Low Latency) or 24 ms (Full Range); Mod Reset;
//! Output; and meters with held peaks and a clip count, through `readings`.
//!
//! - ⛔ **The detune is `crate::shift::Shifter`**, the crate's one real-time pitch shifter
//!   (two Hann-windowed taps on a ring, TASK-443): a shift that keeps the duration, so a
//!   voice is a second take rather than a flanger. Never a second shifter. Seeded's drifting
//!   detune stays `wavelyne_studio::doubler`'s modulated delay, as it always was.
//! - ⛔ **The octave-down is `wavelyne_amp::Octave`**, the amp suite's flip-flop divider —
//!   D8's design-around: never a ring read at half speed through switched pointers.
//! - The shelves and the feedback's high-pass are the crate's `filter::Svf` bands.
//! - ⚠ **Latency**: none, unless Align Direct is on in Voices; then the direct sound waits
//!   for the voices' centre (7 or 24 ms), and that is declared, so a voice at 0 ms is in
//!   phase with it.

use wavelyne_amp::Octave;
use wavelyne_studio::doubler::{Doubler, DoublerSettings};
use wavelyne_studio::Processor;

use crate::device::{Block, DeviceSpec, Idle, StockDevice, READINGS};
use crate::devices::{bound_feedback, DryPath, Narrowed, Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::level::Correlation;
use crate::shift::Shifter;

/// How long the correlation reading averages over, in seconds.
const METER_SECONDS: f64 = 0.3;

/// ⛔ The stream the doubler's seed is drawn from — its own, so re-rolling it
/// moves nothing else (Gate 4).
const DOMAIN: &str = "fx/doubler";

/// `Wavelyne Doubler`'s control indices.
mod controls {
    /// How many voices, as an index: 0 is one voice.
    pub(super) const VOICES: usize = 0;
    /// Each voice's drift, in cents.
    pub(super) const DETUNE: usize = 1;
    /// How far behind the part the voices sit, in milliseconds.
    pub(super) const DELAY: usize = 2;
    /// How wide they are spread, in percent.
    pub(super) const SPREAD: usize = 3;
    /// How much of them is added, in percent.
    pub(super) const MIX: usize = 4;
    /// Which drift, beside the project's seed.
    pub(super) const SEED: usize = 5;
    /// ⛔ TASK-648: which engine — Seeded (everything above) or Voices.
    pub(super) const MODE: usize = 6;
    /// Mono, Mono to Stereo or Stereo.
    pub(super) const STEREO_MODE: usize = 7;
    /// Low Latency or Full Range: the shifter's grain.
    pub(super) const LATENCY: usize = 8;
    /// Whether the direct sound waits for the voices.
    pub(super) const ALIGN_DIRECT: usize = 9;
    /// The direct sound, on or off.
    pub(super) const DIRECT: usize = 10;
    /// Its gain, dB.
    pub(super) const DIRECT_GAIN: usize = 11;
    /// Its pan (a balance), percent.
    pub(super) const DIRECT_PAN: usize = 12;
    /// The low shelf's corner, Hz.
    pub(super) const LOW_SHELF_FREQUENCY: usize = 13;
    /// Its gain, dB (its bottom a cut).
    pub(super) const LOW_SHELF_GAIN: usize = 14;
    /// The high shelf's corner, Hz.
    pub(super) const HIGH_SHELF_FREQUENCY: usize = 15;
    /// Its gain, dB (its bottom a cut).
    pub(super) const HIGH_SHELF_GAIN: usize = 16;
    /// Its rise restarts every voice's modulator.
    pub(super) const MOD_RESET: usize = 17;
    /// The output trim, dB.
    pub(super) const OUTPUT: usize = 18;
    /// The first voice's first control; each voice has [`PER_VOICE`].
    pub(super) const VOICE_FIRST: usize = 19;
    /// How many controls a voice has.
    pub(super) const PER_VOICE: usize = 10;
    /// Within a voice: on or off.
    pub(super) const V_ON: usize = 0;
    /// Its gain, dB.
    pub(super) const V_GAIN: usize = 1;
    /// Its pan, percent.
    pub(super) const V_PAN: usize = 2;
    /// Its delay, ms.
    pub(super) const V_DELAY: usize = 3;
    /// Its detune, cents.
    pub(super) const V_DETUNE: usize = 4;
    /// Its modulation's depth, cents.
    pub(super) const V_MOD_DEPTH: usize = 5;
    /// Its modulation's rate, Hz.
    pub(super) const V_MOD_RATE: usize = 6;
    /// Its feedback, percent.
    pub(super) const V_FEEDBACK: usize = 7;
    /// The high-pass on its feedback, Hz.
    pub(super) const V_FEEDBACK_CUT: usize = 8;
    /// Its octave-down switch.
    pub(super) const V_OCTAVE: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = VOICE_FIRST + super::VOICE_COUNT * PER_VOICE;
}

/// ⛔ **The doubler's seed for a project seeded `project_seed` and a `Seed`
/// control at `variation`.** ⚠ A `Seed` of 0 is the project's own stream.
fn seed_for(project_seed: u64, variation: u64) -> u64 {
    crate::rng::stream(
        project_seed ^ variation.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        DOMAIN,
    )
    .next_u64()
}

// ── TASK-648: the Voices mode ────────────────────────────────────────────────

/// How many voices the Voices mode sings with.
const VOICE_COUNT: usize = 4;

/// ⛔ **The two Latency settings**, milliseconds: where a voice at 0 ms and 0 cents sits —
/// the shifter's grain is twice this, less its two samples. ▶ Low Latency is clean from
/// about 80 Hz up (a 14 ms grain holds one period of 70 Hz); Full Range down to 20 Hz.
const LATENCY_MS: [f64; 2] = [7.0, 24.0];

/// The longest a voice's own delay reaches, milliseconds.
const MAX_VOICE_DELAY_MS: f64 = 100.0;

/// ⛔ How often the voices' pitch (detune plus modulation) is re-tuned, samples: at 48 kHz
/// three thousand times a second, sixteen times a cycle of the fastest modulation.
const CONTROL_STEP: usize = 16;

/// ⛔ How long a change of Mode crossfades, seconds — as the amp line's model changes.
const MODE_FADE_S: f64 = 0.01;

/// How long a voice's delay glides when it is moved, seconds.
const DELAY_GLIDE_S: f64 = 0.05;

/// ⛔ **A shelf at the bottom of its range is a cut**: a high-pass for the low shelf, a
/// low-pass for the high one, at its frequency.
const SHELF_FLOOR_DB: f64 = -24.0;

/// The shelves' and the feedback high-pass's Q.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// Mode's choices.
const SEEDED: usize = 0;
const VOICES: usize = 1;

/// Stereo Mode's choices.
const MONO: usize = 0;
const STEREO: usize = 2;

/// ⛔ **Voices mode's controls, in Seeded mode** — which draws its voices from the seed.
const VOICES_MODE_ONLY: Idle = Idle {
    key: "voicesModeOnly",
    english: "Works in Voices mode. Seeded mode sets its voices itself.",
};
/// Seeded mode's controls, in Voices mode — where each voice is set by hand.
const SEEDED_MODE_ONLY: Idle = Idle {
    key: "seededModeOnly",
    english: "Works in Seeded mode. In Voices mode each voice is set by hand.",
};
/// A pan, in Mono.
const MONO_NO_PAN: Idle = Idle {
    key: "monoNoPan",
    english: "Mono puts everything in the middle, so there is nothing to pan.",
};

/// ⛔⛔ **WHY CONTROL `index` DOES NOTHING, AS THE DOUBLER STANDS** — [`StockDevice::idle`],
/// and `registry::idle` for a rack card: one answer, from the controls alone. ▶ Each Mode is its
/// own engine, so the other one's controls do nothing (TASK-648 put both on one panel).
pub(crate) fn idle_at(params: &Params, index: usize) -> Option<Idle> {
    let voices = params.index_at(controls::MODE) == VOICES;
    let mono = params.index_at(controls::STEREO_MODE) == MONO;
    match index {
        // ⚠ Heard in both: the mode itself, how much of the voices, and the output.
        controls::MODE | controls::MIX | controls::OUTPUT => None,
        controls::VOICES
        | controls::DETUNE
        | controls::DELAY
        | controls::SPREAD
        | controls::SEED => voices.then_some(SEEDED_MODE_ONLY),
        _ if !voices => Some(VOICES_MODE_ONLY),
        controls::DIRECT_PAN if mono => Some(MONO_NO_PAN),
        _ if mono
            && index >= controls::VOICE_FIRST
            && (index - controls::VOICE_FIRST) % controls::PER_VOICE == controls::V_PAN =>
        {
            Some(MONO_NO_PAN)
        }
        _ => None,
    }
}

/// Where each live reading sits ([`StockDevice::readings`]): the output meters, their held
/// peaks (the peak counters), how many samples clipped (the clip light) and the correlation.
mod reading {
    /// The left output's peak this block, dBFS.
    pub(super) const OUTPUT_LEFT_DB: usize = 0;
    /// The right's.
    pub(super) const OUTPUT_RIGHT_DB: usize = 1;
    /// The left's highest peak since the last reset, dBFS.
    pub(super) const HELD_LEFT_DB: usize = 2;
    /// The right's.
    pub(super) const HELD_RIGHT_DB: usize = 3;
    /// How many samples have passed full scale since the last reset.
    pub(super) const CLIPS: usize = 4;
    /// The face's correlation.
    pub(super) const CORRELATION: usize = 5;
}

/// ⛔ **Where a voice at 0 ms and 0 cents sits under Latency `choice`**, in samples at `rate`.
fn latency_for(choice: usize, rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (LATENCY_MS[choice.min(1)] * rate / 1_000.0).round() as usize;
    samples.max(4)
}

/// `db` as a gain.
fn gain_of(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// ⛔ **One side of one voice**: its own ring (its feedback is its own), the crate's one
/// shifter reading it, the high-pass in its loop and the divider for its octave.
struct Lane {
    /// What it reads, a power of two long.
    ring: Vec<f64>,
    /// Where the next sample goes.
    write: usize,
    /// ⛔ `crate::shift::Shifter`, never a second.
    shifter: Shifter,
    /// The high-pass on what is fed back.
    cut: Svf,
    /// Its last output, fed back.
    last: f64,
    /// ⛔ `wavelyne_amp::Octave`: the amp suite's flip-flop divider (D8), never a second.
    octave: Octave,
}

/// What a voice's lanes need from it, this sample.
#[derive(Clone, Copy)]
struct LaneNow {
    /// How much of its output is fed back, 0..1.
    feedback: f64,
    /// Whether it is heard at all (a voice off reads nothing).
    heard: bool,
    /// How far behind the shifter's centre it reads, samples.
    behind: f64,
    /// The octave below in place of the voice.
    octave: bool,
    /// The shifter's grain, samples.
    grain: f64,
}

impl Lane {
    fn new(length: usize, rate: f64) -> Self {
        Self {
            ring: vec![0.0; length],
            write: 0,
            shifter: Shifter::new(),
            cut: Svf::new(Band::high_pass(200.0, FLAT_Q), rate),
            last: 0.0,
            octave: Octave::new(rate),
        }
    }

    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.write = 0;
        self.shifter.restart();
        self.cut.reset();
        self.last = 0.0;
        self.octave.reset();
    }

    /// ⛔ **One sample in, the voice's out.** ⚠ The ring is written whether the voice is heard
    /// or not, so a voice switched on starts with the part behind it, not silence.
    #[inline]
    fn tick(&mut self, x: f64, now: LaneNow) -> f64 {
        let back = bound_feedback(now.feedback * self.cut.process(self.last));
        let mask = self.ring.len() - 1;
        self.ring[self.write] = x + back;
        self.write = (self.write + 1) & mask;
        if !now.heard {
            self.last = 0.0;
            return 0.0;
        }
        // ⚠ The one `read_behind` (the Chorus's doubler's too, TASK-644), at a plain splice.
        let mut y = self
            .shifter
            .read_behind(&self.ring, self.write, now.grain, now.behind, 1.0);
        if now.octave {
            y = self.octave.below(y);
        }
        // ⛔ Non-finite never enters the loop, and a tail fed back into the subnormals is
        // silence rather than a slow path on every pass.
        if !y.is_finite() || y.abs() < 1e-30 {
            y = 0.0;
        }
        self.last = y;
        y
    }
}

/// ⛔ **One voice**: a lane a side, its gains to the two sides, its delay and its modulator.
struct Voice {
    lanes: [Lane; 2],
    /// What it adds to the left and the right (its on/off, gain and pan folded in).
    gains: [Smoothed; 2],
    /// Its delay, samples.
    behind: Smoothed,
    /// Its modulator, `0.0 .. 1.0` of a cycle.
    phase: f64,
    /// Its detune, cents.
    detune: f64,
    /// Its modulation's depth, cents (its sign the first direction).
    depth: f64,
    /// How far the modulator moves each [`CONTROL_STEP`].
    step: f64,
    /// Its feedback, 0..1.
    feedback: f64,
    /// Its octave-down switch.
    octave: bool,
}

/// ⛔⛔ **The Voices mode's engine**: four voices, the shelves on them, the direct sound.
struct Bank {
    /// [`VOICE_COUNT`] once prepared; none before.
    voices: Vec<Voice>,
    /// The low and the high shelf, a side each — on the voices only.
    shelves: [[Svf; 2]; 2],
    /// The direct sound's gain to each side (on/off, gain and pan folded in).
    direct: [Smoothed; 2],
    /// ⛔ The direct sound, delayed to the voices' centre under Align Direct.
    dry: [DryPath; 2],
    /// How much of the voices is added.
    mix: Smoothed,
    /// The shifter's grain, samples.
    grain: f64,
    /// Samples to the next re-tuning.
    countdown: usize,
    /// Mono, Mono to Stereo or Stereo.
    stereo_mode: usize,
    /// The host's rate.
    rate: f64,
    /// Whether Mod Reset was on last block (a rise restarts the modulators).
    resetting: bool,
}

impl Bank {
    /// An empty bank, before `prepare`.
    fn new() -> Self {
        Self {
            voices: Vec::new(),
            shelves: [[Svf::default(); 2]; 2],
            direct: [Smoothed::glide(1.0); 2],
            dry: [DryPath::default(), DryPath::default()],
            mix: Smoothed::glide(0.5),
            grain: 0.0,
            countdown: 0,
            stereo_mode: 1,
            rate: 48_000.0,
            resetting: false,
        }
    }

    /// ⛔ Everything it will need at `rate`. Allocates — never on the audio thread.
    fn prepare(&mut self, rate: f64) {
        self.rate = rate;
        let longest = latency_for(1, rate) * 2 + 8;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let delay = (MAX_VOICE_DELAY_MS * rate / 1_000.0).ceil() as usize;
        let length = (longest + delay + 8).next_power_of_two();
        self.voices = (0..VOICE_COUNT)
            .map(|_| {
                let mut voice = Voice {
                    lanes: [Lane::new(length, rate), Lane::new(length, rate)],
                    gains: [Smoothed::glide(0.0); 2],
                    behind: Smoothed::seconds(0.0, DELAY_GLIDE_S),
                    phase: 0.0,
                    detune: 0.0,
                    depth: 0.0,
                    step: 0.0,
                    feedback: 0.0,
                    octave: false,
                };
                for gain in &mut voice.gains {
                    gain.prepare(rate);
                }
                voice.behind.prepare(rate);
                voice
            })
            .collect();
        for dry in &mut self.dry {
            dry.prepare(latency_for(1, rate) + 1);
        }
        for gain in &mut self.direct {
            gain.prepare(rate);
        }
        self.mix.prepare(rate);
    }

    /// Back to silence, every modulator at the start of its cycle.
    fn reset(&mut self) {
        for voice in &mut self.voices {
            for lane in &mut voice.lanes {
                lane.reset();
            }
            voice.phase = 0.0;
        }
        for side in &mut self.shelves {
            for shelf in side {
                shelf.reset();
            }
        }
        for dry in &mut self.dry {
            dry.reset();
        }
        self.countdown = 0;
    }

    /// ⛔ **The controls, as the engine takes them.** Arithmetic and coefficients only — the
    /// audio thread, every block. `jump`: land every glide there (a recall), not slide.
    fn set(&mut self, p: &Params, jump: bool) {
        let rate = self.rate;
        let latency = latency_for(p.index_at(controls::LATENCY), rate);
        #[allow(clippy::cast_precision_loss)]
        let grain = 2.0 * (latency as f64 - 2.0);
        self.grain = grain;
        self.stereo_mode = p.index_at(controls::STEREO_MODE).min(STEREO);
        let mono = self.stereo_mode == MONO;
        let align = p.on(controls::ALIGN_DIRECT);
        for dry in &mut self.dry {
            dry.set_delay(if align { latency } else { 0 });
        }
        let aim = |smoothed: &mut Smoothed, value: f64| {
            if jump {
                smoothed.jump(value);
            } else {
                smoothed.set(value);
            }
        };
        // ⚠ The direct sound: a balance, so its middle is the sound untouched.
        let direct = if p.on(controls::DIRECT) {
            gain_of(p.get(controls::DIRECT_GAIN))
        } else {
            0.0
        };
        let pan = p.get(controls::DIRECT_PAN) / 100.0;
        let (left, right) = if mono {
            (direct, direct)
        } else {
            (direct * (1.0 - pan).min(1.0), direct * (1.0 + pan).min(1.0))
        };
        aim(&mut self.direct[0], left);
        aim(&mut self.direct[1], right);
        aim(&mut self.mix, p.get(controls::MIX) / 100.0);
        // ⛔ The shelves, on the voices only; at the bottom of its range each is a cut.
        let low_hz = p.get(controls::LOW_SHELF_FREQUENCY);
        let low_db = p.get(controls::LOW_SHELF_GAIN);
        let low = if low_db <= SHELF_FLOOR_DB {
            Band::high_pass(low_hz, FLAT_Q)
        } else {
            Band::low_shelf(low_hz, FLAT_Q, low_db)
        };
        let high_hz = p.get(controls::HIGH_SHELF_FREQUENCY);
        let high_db = p.get(controls::HIGH_SHELF_GAIN);
        let high = if high_db <= SHELF_FLOOR_DB {
            Band::low_pass(high_hz, FLAT_Q)
        } else {
            Band::high_shelf(high_hz, FLAT_Q, high_db)
        };
        for shelf in &mut self.shelves[0] {
            shelf.set(low, rate);
        }
        for shelf in &mut self.shelves[1] {
            shelf.set(high, rate);
        }
        // ⛔ Mod Reset: its rise restarts every voice's modulator, in step.
        let resetting = p.on(controls::MOD_RESET);
        let restart = resetting && !self.resetting;
        self.resetting = resetting;
        for (index, voice) in self.voices.iter_mut().enumerate() {
            let at = |offset: usize| controls::VOICE_FIRST + index * controls::PER_VOICE + offset;
            let gain = if p.on(at(controls::V_ON)) {
                gain_of(p.get(at(controls::V_GAIN)))
            } else {
                0.0
            };
            let pan = p.get(at(controls::V_PAN)) / 100.0;
            let (left, right) = match self.stereo_mode {
                MONO => (gain, gain),
                STEREO => (gain * (1.0 - pan).min(1.0), gain * (1.0 + pan).min(1.0)),
                // ⚠ A mono voice placed in the field: constant power.
                _ => {
                    let angle = (pan + 1.0) * core::f64::consts::FRAC_PI_4;
                    (gain * angle.cos(), gain * angle.sin())
                }
            };
            aim(&mut voice.gains[0], left);
            aim(&mut voice.gains[1], right);
            aim(
                &mut voice.behind,
                p.get(at(controls::V_DELAY)) * rate / 1_000.0,
            );
            voice.detune = p.get(at(controls::V_DETUNE));
            voice.depth = p.get(at(controls::V_MOD_DEPTH));
            #[allow(clippy::cast_precision_loss)]
            let step = p.get(at(controls::V_MOD_RATE)) * CONTROL_STEP as f64 / rate;
            voice.step = step;
            voice.feedback = p.get(at(controls::V_FEEDBACK)) / 100.0;
            let cut = Band::high_pass(p.get(at(controls::V_FEEDBACK_CUT)), FLAT_Q);
            for lane in &mut voice.lanes {
                lane.cut.set(cut, rate);
            }
            voice.octave = p.on(at(controls::V_OCTAVE));
            if restart {
                voice.phase = 0.0;
            }
        }
    }

    /// ⛔ Every voice re-tuned: its detune plus its modulation now, the modulator moved on.
    fn tune(&mut self) {
        let grain = self.grain;
        for voice in &mut self.voices {
            let cents = voice
                .depth
                .mul_add((core::f64::consts::TAU * voice.phase).sin(), voice.detune);
            voice.phase = (voice.phase + voice.step).fract();
            for lane in &mut voice.lanes {
                lane.shifter.tune(cents, grain);
            }
        }
    }

    /// ⛔⛔ **The two lanes through the voices**, in place. The audio thread: nothing
    /// allocated, nothing locked.
    fn run(&mut self, left: &mut [f64], right: &mut [f64]) {
        if self.voices.is_empty() {
            return;
        }
        let stereo = self.stereo_mode == STEREO;
        let mono = self.stereo_mode == MONO;
        let grain = self.grain;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.countdown == 0 {
                self.tune();
                self.countdown = CONTROL_STEP;
            }
            self.countdown -= 1;
            let clean = |x: f64| if x.is_finite() { x } else { 0.0 };
            let (xl, xr) = (clean(*l), clean(*r));
            let sum = 0.5 * (xl + xr);
            let inputs = if stereo { [xl, xr] } else { [sum, sum] };
            let mut bus = [0.0; 2];
            for voice in &mut self.voices {
                let gains = [voice.gains[0].advance(), voice.gains[1].advance()];
                let now = LaneNow {
                    feedback: voice.feedback,
                    heard: gains[0] != 0.0 || gains[1] != 0.0,
                    behind: voice.behind.advance(),
                    octave: voice.octave,
                    grain,
                };
                if stereo {
                    bus[0] += gains[0] * voice.lanes[0].tick(inputs[0], now);
                    bus[1] += gains[1] * voice.lanes[1].tick(inputs[1], now);
                } else {
                    let y = voice.lanes[0].tick(inputs[0], now);
                    bus[0] += gains[0] * y;
                    bus[1] += gains[1] * y;
                }
            }
            let mix = self.mix.advance();
            let dry = if mono { [sum, sum] } else { [xl, xr] };
            for (side, out) in [l, r].into_iter().enumerate() {
                let [low, high] = &mut self.shelves;
                let voices = high[side].process(low[side].process(bus[side]));
                let direct = self.dry[side].tick(dry[side]);
                *out = self.direct[side].advance().mul_add(direct, mix * voices);
            }
        }
    }
}

/// `Wavelyne Doubler`.
pub(crate) struct WavelyneDoubler {
    /// Its controls.
    params: Params,
    /// ⛔ Handscore's doubler. Built in `prepare`, at the host's rate.
    core: Doubler,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The seed the voices were last drawn from; `None` until the first block.
    seeded: Option<u64>,
    /// ⚠ Whether it has heard nothing since it was built or reset — a reseed
    /// then starts each drift at its new place, so a print starts where a
    /// fresh device at that seed would.
    fresh: bool,
    /// The lanes, carried to the core and back — only what it touched
    /// written back (see the module note on a Mix of zero).
    lanes: Narrowed,
    /// What the face reads.
    meter: Correlation,
    /// Its last reading.
    last_correlation: f64,
    /// ⛔ TASK-648: the Voices mode's engine.
    bank: Bank,
    /// The engine heard ([`SEEDED`] or [`VOICES`]).
    engine: usize,
    /// The engine fading out after a change of Mode.
    leaving: Option<usize>,
    /// Samples left in that fade.
    fade_left: usize,
    /// A whole fade, samples.
    fade_len: usize,
    /// The leaving engine's lanes during a fade.
    scratch: [Vec<f64>; 2],
    /// The output trim.
    output: Smoothed,
    /// Each side's peak this block.
    peaks: [f64; 2],
    /// Each side's highest peak since the last reset.
    held: [f64; 2],
    /// How many samples passed full scale since the last reset.
    clips: u32,
}

impl WavelyneDoubler {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            core: Doubler::new(48_000.0, 512, seed_for(0, 0)),
            sample_rate: 48_000.0,
            seeded: None,
            fresh: true,
            lanes: Narrowed::new(),
            meter: Correlation::new(METER_SECONDS, 48_000.0),
            last_correlation: 0.0,
            bank: Bank::new(),
            engine: SEEDED,
            leaving: None,
            fade_left: 0,
            fade_len: 1,
            scratch: [Vec::new(), Vec::new()],
            output: Smoothed::glide(1.0),
            peaks: [0.0; 2],
            held: [0.0; 2],
            clips: 0,
        }
    }

    /// The engine the Mode control asks for.
    fn wanted(&self) -> usize {
        self.params.index_at(controls::MODE).min(VOICES)
    }

    /// ⛔ **Follow the Mode control**, at the top of a block: a change crossfades from the
    /// engine heard over [`MODE_FADE_S`], the one coming in from rest; a change back mid-fade
    /// turns the fade round.
    fn follow_mode(&mut self) {
        let wanted = self.wanted();
        if wanted == self.engine {
            return;
        }
        if self.leaving == Some(wanted) {
            self.fade_left = self.fade_len - self.fade_left;
        } else {
            self.fade_left = self.fade_len;
            if wanted == VOICES {
                self.bank.reset();
            } else {
                self.core.reset();
            }
        }
        self.leaving = Some(self.engine);
        self.engine = wanted;
    }

    /// ⛔ **One engine over the two lanes**, in place.
    fn render(&mut self, engine: usize, left: &mut [f64], right: &mut [f64]) {
        if engine == VOICES {
            self.bank.run(left, right);
        } else {
            // ⛔ Only what the doubler changed is written back — see the module note on a
            // Mix of zero.
            let core = &mut self.core;
            self.lanes
                .run_keeping_untouched(left, right, |left, right| core.process(left, right));
        }
    }

    /// ⛔ **The controls, as the studio's doubler takes them** — one place, so
    /// the panel's units (an index, percent) are turned into the DSP's (a count,
    /// a share) once.
    fn settings(&self) -> DoublerSettings {
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |value: f64| value as f32;
        DoublerSettings {
            voices: u8::try_from(self.params.index_at(controls::VOICES) + 1).unwrap_or(4),
            detune_cents: narrow(self.params.get(controls::DETUNE)),
            delay_ms: narrow(self.params.get(controls::DELAY)),
            spread: narrow(self.params.get(controls::SPREAD) / 100.0),
            mix: narrow(self.params.get(controls::MIX) / 100.0),
        }
    }

    /// The `Seed` control, as a whole number.
    fn variation(&self) -> u64 {
        u64::try_from(self.params.index_at(controls::SEED)).unwrap_or(0)
    }
}

impl StockDevice for WavelyneDoubler {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.core = Doubler::new(rate, max_block, seed_for(0, self.variation()));
        self.core.set(&self.settings());
        self.seeded = None;
        self.meter = Correlation::new(METER_SECONDS, sample_rate);
        self.bank.prepare(sample_rate);
        let block = max_block.max(1);
        self.scratch = [vec![0.0; block], vec![0.0; block]];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODE_FADE_S * sample_rate).round().max(1.0) as usize;
        self.fade_len = fade;
        self.output.prepare(sample_rate);
        self.reset();
    }

    fn settle(&mut self) {
        // ⚠ Off the audio thread, before a sample is heard: every glide lands
        // where its control is (the line it clears is still empty).
        self.reset();
    }

    fn idle(&self, index: usize) -> Option<Idle> {
        idle_at(&self.params, index)
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⚠ Arithmetic and glides only — a knob turned on the audio thread
        // glides there and allocates nothing.
        self.core.set(&self.settings());
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ The dry part passes at once; the voices' delay is the effect — unless Align
        // Direct holds it back to the Voices mode's centre.
        if self.wanted() == VOICES && self.params.on(controls::ALIGN_DIRECT) {
            let latency = latency_for(self.params.index_at(controls::LATENCY), self.sample_rate);
            u32::try_from(latency).unwrap_or(u32::MAX)
        } else {
            0
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        #[allow(clippy::cast_possible_truncation)]
        let db = |x: f64| (20.0 * x.max(1e-6).log10()) as f32;
        out[reading::OUTPUT_LEFT_DB] = db(self.peaks[0]);
        out[reading::OUTPUT_RIGHT_DB] = db(self.peaks[1]);
        out[reading::HELD_LEFT_DB] = db(self.held[0]);
        out[reading::HELD_RIGHT_DB] = db(self.held[1]);
        #[allow(clippy::cast_precision_loss)]
        let clips = self.clips as f32;
        out[reading::CLIPS] = clips;
        #[allow(clippy::cast_possible_truncation)]
        let correlation = self.last_correlation as f32;
        out[reading::CORRELATION] = correlation;
        true
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.last_correlation)
    }

    fn reset(&mut self) {
        self.core.reset();
        self.fresh = true;
        self.meter = Correlation::new(METER_SECONDS, self.sample_rate);
        self.last_correlation = 0.0;
        // ⛔ TASK-648: a reset lands on the Mode asked for, every glide where its control is.
        self.engine = self.wanted();
        self.leaving = None;
        self.fade_left = 0;
        self.bank.reset();
        self.bank.set(&self.params, true);
        self.output.jump(gain_of(self.params.get(controls::OUTPUT)));
        self.peaks = [0.0; 2];
        self.held = [0.0; 2];
        self.clips = 0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        // ⛔ The project's seed and the Seed control, every block: a compare,
        // and a reseed only on the block either changes.
        let seed = seed_for(block.context.seed, self.variation());
        if self.seeded != Some(seed) {
            self.core.reseed(seed);
            if self.fresh {
                self.core.reset();
            }
            self.seeded = Some(seed);
        }
        self.fresh = false;
        self.follow_mode();
        if self.engine == VOICES || self.leaving == Some(VOICES) {
            self.bank.set(&self.params, false);
        }
        self.output.set(gain_of(self.params.get(controls::OUTPUT)));
        let [left, right] = &mut block.lanes;
        match self.leaving {
            None => self.render(self.engine, left, right),
            Some(leaving) => {
                // ⛔ A change of Mode: both engines, blended, in pieces the scratch holds.
                let mut scratch = core::mem::take(&mut self.scratch);
                let room = scratch[0].len().max(1);
                let mut at = 0;
                while at < frames {
                    let end = (at + room).min(frames);
                    let n = end - at;
                    let [old_left, old_right] = &mut scratch;
                    let (old_left, old_right) = (&mut old_left[..n], &mut old_right[..n]);
                    let (l, r) = (&mut left[at..end], &mut right[at..end]);
                    old_left.copy_from_slice(l);
                    old_right.copy_from_slice(r);
                    self.render(leaving, old_left, old_right);
                    self.render(self.engine, l, r);
                    #[allow(clippy::cast_precision_loss)]
                    let whole = self.fade_len as f64;
                    for (((l, r), old_l), old_r) in l
                        .iter_mut()
                        .zip(r.iter_mut())
                        .zip(old_left.iter())
                        .zip(old_right.iter())
                    {
                        if self.fade_left == 0 {
                            break;
                        }
                        #[allow(clippy::cast_precision_loss)]
                        let t = 1.0 - self.fade_left as f64 / whole;
                        *l = t.mul_add(*l - old_l, *old_l);
                        *r = t.mul_add(*r - old_r, *old_r);
                        self.fade_left -= 1;
                    }
                    at = end;
                }
                self.scratch = scratch;
                if self.fade_left == 0 {
                    self.leaving = None;
                }
            }
        }
        // ⚠ At 0 dB the output is left alone, so the Seeded mode stays bit for bit.
        if !self.output.rests_at(1.0) {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let gain = self.output.advance();
                *l *= gain;
                *r *= gain;
            }
        }
        let mut peaks = [0.0_f64; 2];
        for (l, r) in left.iter().zip(right.iter()) {
            self.meter.push(*l, *r);
            for (peak, sample) in peaks.iter_mut().zip([*l, *r]) {
                let size = sample.abs();
                *peak = peak.max(size);
                if size > 1.0 {
                    self.clips = self.clips.saturating_add(1);
                }
            }
        }
        self.peaks = peaks;
        for (held, peak) in self.held.iter_mut().zip(peaks) {
            *held = held.max(peak);
        }
        self.last_correlation = self.meter.value();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, StockDevice};
    use crate::{preset, registry};

    const RATE: f64 = 48_000.0;

    /// The device, built through the one door with `controls` applied and
    /// settled, as the graph builds one.
    fn doubler(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("doubler").expect("the doubler is on the roster");
        let saved: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control it has"), *value))
            .collect();
        registry::build_with("doubler", &saved, RATE, 512).expect("it builds")
    }

    /// A 300 Hz sawtooth-ish tone with a little noise — every sample an `f32`.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn tone(frames: usize) -> Vec<f64> {
        let mut noise = crate::rng::stream(5, "test/doubler");
        (0..frames)
            .map(|n| {
                let t = n as f64 / RATE;
                let saw: f64 = (1..=8)
                    .map(|k| {
                        (core::f64::consts::TAU * 300.0 * f64::from(k) * t).sin() / f64::from(k)
                    })
                    .sum();
                f64::from((0.25 * saw + 0.001 * (noise.unit() - 0.5)) as f32)
            })
            .collect()
    }

    /// Both lanes through `device` in blocks of `block`, under the project seed `seed`.
    fn print(
        device: &mut dyn StockDevice,
        left: &[f64],
        right: &[f64],
        block: usize,
        seed: u64,
    ) -> (Vec<f64>, Vec<f64>) {
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            seed,
            ..Context::default()
        };
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        let mut at = 0;
        while at < l.len() {
            let end = (at + block).min(l.len());
            let mut frame = Block {
                lanes: [&mut l[at..end], &mut r[at..end]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
            at = end;
        }
        (l, r)
    }

    fn bits(signal: &[f64]) -> Vec<u64> {
        signal.iter().map(|sample| sample.to_bits()).collect()
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("doubler").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.index_of("voices"), Some(controls::VOICES));
        assert_eq!(spec.index_of("detune"), Some(controls::DETUNE));
        assert_eq!(spec.index_of("delay"), Some(controls::DELAY));
        assert_eq!(spec.index_of("spread"), Some(controls::SPREAD));
        assert_eq!(spec.index_of("mix"), Some(controls::MIX));
        assert_eq!(spec.index_of("seed"), Some(controls::SEED));
        // ⛔ TASK-648's, appended after the six an old project holds.
        for (index, id) in [
            (controls::MODE, "mode"),
            (controls::STEREO_MODE, "stereo_mode"),
            (controls::LATENCY, "latency"),
            (controls::ALIGN_DIRECT, "align_direct"),
            (controls::DIRECT, "direct"),
            (controls::DIRECT_GAIN, "direct_gain"),
            (controls::DIRECT_PAN, "direct_pan"),
            (controls::LOW_SHELF_FREQUENCY, "low_shelf_frequency"),
            (controls::LOW_SHELF_GAIN, "low_shelf_gain"),
            (controls::HIGH_SHELF_FREQUENCY, "high_shelf_frequency"),
            (controls::HIGH_SHELF_GAIN, "high_shelf_gain"),
            (controls::MOD_RESET, "mod_reset"),
            (controls::OUTPUT, "output"),
        ] {
            assert_eq!(spec.params[index].id, id);
        }
        for voice in 0..VOICE_COUNT {
            let n = voice + 1;
            let base = controls::VOICE_FIRST + voice * controls::PER_VOICE;
            for (offset, suffix) in [
                (controls::V_ON, ""),
                (controls::V_GAIN, "_gain"),
                (controls::V_PAN, "_pan"),
                (controls::V_DELAY, "_delay"),
                (controls::V_DETUNE, "_detune"),
                (controls::V_MOD_DEPTH, "_mod_depth"),
                (controls::V_MOD_RATE, "_mod_rate"),
                (controls::V_FEEDBACK, "_feedback"),
                (controls::V_FEEDBACK_CUT, "_feedback_cut"),
                (controls::V_OCTAVE, "_octave"),
            ] {
                assert_eq!(spec.params[base + offset].id, format!("voice{n}{suffix}"));
            }
        }
        assert!(
            spec.params[controls::MODE].default < 0.5,
            "a new doubler is the Seeded one"
        );
    }

    /// ⛔ **The panel's ranges are the DSP's**: every control's ends and default,
    /// turned into the studio's settings, are what `DoublerSettings::clamped`
    /// keeps — so a knob at its end is the doubler at its end, not clamped again
    /// to something the readout does not say.
    #[test]
    fn the_controls_are_the_studios_ranges_and_defaults() {
        let at = |controls: &[(&str, f64)]| {
            let spec = registry::find("doubler").expect("on the roster");
            let mut device = WavelyneDoubler::new(spec);
            for (id, value) in controls {
                device.set_param(spec.index_of(id).expect("it has it"), *value);
            }
            device.settings()
        };
        assert_eq!(at(&[]), DoublerSettings::default());
        let low = at(&[
            ("voices", 0.0),
            ("detune", 0.0),
            ("delay", 5.0),
            ("spread", 0.0),
            ("mix", 0.0),
        ]);
        assert_eq!(low, low.clamped());
        assert_eq!((low.voices, low.delay_ms, low.mix), (1, 5.0, 0.0));
        let high = at(&[
            ("voices", 3.0),
            ("detune", 30.0),
            ("delay", 40.0),
            ("spread", 100.0),
            ("mix", 100.0),
        ]);
        assert_eq!(high, high.clamped());
        assert_eq!(
            (
                high.voices,
                high.detune_cents,
                high.delay_ms,
                high.spread,
                high.mix
            ),
            (4, 30.0, 40.0, 1.0, 1.0)
        );
    }

    /// ⛔⛔ **FR-123's gate: two prints, byte-identical** — two fresh devices, the
    /// same project seed, the same part, cut into blocks differently; and a
    /// device reset after a print prints it again.
    #[test]
    fn two_prints_are_byte_identical() {
        let part = tone(48_000);
        let controls = [("voices", 3.0), ("detune", 20.0), ("spread", 100.0)];
        let (a_l, a_r) = print(doubler(&controls).as_mut(), &part, &part, 128, 0xC0FFEE);
        let mut again = doubler(&controls);
        let (b_l, b_r) = print(again.as_mut(), &part, &part, 1_000, 0xC0FFEE);
        assert_eq!(bits(&a_l), bits(&b_l), "two prints differ on the left");
        assert_eq!(bits(&a_r), bits(&b_r), "two prints differ on the right");
        again.reset();
        let (c_l, c_r) = print(again.as_mut(), &part, &part, 333, 0xC0FFEE);
        assert_eq!(bits(&a_l), bits(&c_l), "a print after a reset differs");
        assert_eq!(bits(&a_r), bits(&c_r));
        // ⚠ The presence half: it doubled — the voices are in it, spread apart.
        assert_ne!(a_l, part);
        assert_ne!(a_l, a_r);
    }

    /// ⛔ **The seed is the drift**: another project seed, or another `Seed`,
    /// moves the voices; the same one does not.
    #[test]
    fn the_seed_and_the_seed_control_each_move_the_drift() {
        let part = tone(24_000);
        let with = |seed: u64, variation: f64| {
            let mut device = doubler(&[("voices", 3.0), ("detune", 20.0), ("seed", variation)]);
            print(device.as_mut(), &part, &part, 256, seed).0
        };
        let first = with(1, 0.0);
        assert_eq!(bits(&first), bits(&with(1, 0.0)));
        assert_ne!(first, with(2, 0.0), "the project's seed reached no voice");
        assert_ne!(first, with(1, 1.0), "the Seed control reached no voice");
    }

    /// ⛔⛔ **A Mix of zero passes the part bit for bit** — every sample, a
    /// negative zero and values no `f32` can hold among them.
    #[test]
    fn a_mix_of_zero_is_bit_exact() {
        let mut part: Vec<f64> = tone(9_600)
            .iter()
            .enumerate()
            .map(|(n, sample)| {
                #[allow(clippy::cast_precision_loss)]
                let off = n as f64 * 1e-12;
                sample + off
            })
            .collect();
        part[11] = -0.0;
        let mut device = doubler(&[("mix", 0.0), ("voices", 3.0)]);
        let (l, r) = print(device.as_mut(), &part, &part, 256, 7);
        assert_eq!(bits(&l), bits(&part));
        assert_eq!(bits(&r), bits(&part));
    }

    /// ⛔ **Handscore's doubler, bit for bit**: the device prints what the
    /// studio's code prints, at the seed the device draws.
    #[test]
    fn it_prints_what_handscores_doubler_prints() {
        let part = tone(24_000);
        let mut device = doubler(&[("voices", 2.0), ("detune", 12.0), ("delay", 20.0)]);
        let (l, r) = print(device.as_mut(), &part, &part, 512, 42);

        let mut studio = Doubler::new(48_000.0, 512, seed_for(42, 0));
        studio.set(&DoublerSettings {
            voices: 3,
            detune_cents: 12.0,
            delay_ms: 20.0,
            ..DoublerSettings::default()
        });
        studio.reset();
        #[allow(clippy::cast_possible_truncation)]
        let narrow: Vec<f32> = part.iter().map(|sample| *sample as f32).collect();
        let (mut sl, mut sr) = (narrow.clone(), narrow);
        studio.process(&mut sl, &mut sr);
        let widened = |side: &[f32]| {
            side.iter()
                .map(|s| f64::from(*s).to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&l), widened(&sl));
        assert_eq!(bits(&r), widened(&sr));
    }

    /// ⛔ One voice in the middle stays in the middle: a mono part in, a mono
    /// double out — so the face's correlation reads it.
    #[test]
    fn one_centred_voice_stays_mono_and_the_face_reads_the_spread() {
        let part = tone(24_000);
        let mut centred = doubler(&[("voices", 0.0), ("spread", 0.0)]);
        let (l, r) = print(centred.as_mut(), &part, &part, 256, 3);
        assert_eq!(bits(&l), bits(&r));
        let mono = centred.correlation().expect("it measures one");
        assert!(mono > 0.999, "a centred double read {mono}");

        let mut wide = doubler(&[("voices", 1.0), ("spread", 100.0), ("mix", 100.0)]);
        let _ = print(wide.as_mut(), &part, &part, 256, 3);
        let spread = wide.correlation().expect("it measures one");
        assert!(spread < mono - 0.05, "two voices hard apart read {spread}");
    }

    /// ⛔ The four named in the module note, each parsed, applied and written
    /// back as itself. ⚠ TASK-648 appended the Voices mode's controls, so each is now the
    /// sparse line (version 2: only what differs from the defaults) and every control it
    /// leaves out — the whole Voices mode — stays at its default, the Seeded doubler.
    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        for (name, line, values) in [
            (
                "Tape Double",
                "wavelyne:2:doubler:MD0wLDE9NiwyPTEyLDM9MA",
                [0.0, 6.0, 12.0, 0.0, 50.0, 0.0],
            ),
            (
                "Wide Double",
                "wavelyne:2:doubler:Mz0xMDA",
                [1.0, 8.0, 15.0, 100.0, 50.0, 0.0],
            ),
            (
                "Stack",
                "wavelyne:2:doubler:MD0zLDE9MTQsMj0yMiwzPTkwLDQ9NjA",
                [3.0, 14.0, 22.0, 90.0, 60.0, 0.0],
            ),
            (
                "Subtle",
                "wavelyne:2:doubler:MT0zLDI9OCwzPTYwLDQ9MzA",
                [1.0, 3.0, 8.0, 60.0, 30.0, 0.0],
            ),
        ] {
            let recipe =
                preset::from_recipe(line).unwrap_or_else(|error| panic!("{name}: {error}"));
            let mut device = doubler(&[]);
            recipe
                .apply(device.as_mut())
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            for (index, value) in values.iter().enumerate() {
                assert!(
                    (device.param(index) - value).abs() < 1e-12,
                    "{name}'s control {index} is {}",
                    device.param(index)
                );
            }
            let spec = device.spec();
            assert!(
                (controls::MODE..controls::COUNT)
                    .all(|index| device.param(index).to_bits()
                        == spec.params[index].default.to_bits()),
                "{name} moved a Voices control"
            );
            assert_eq!(preset::to_recipe(device.as_ref()), line, "{name}");
        }
    }

    // ── The Voices mode — TASK-648 ─────────────────────────────────────────────

    /// The device in the Voices mode, with `controls` on top, every voice off unless
    /// `controls` says so.
    fn voices(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let mut all = vec![
            ("mode", 1.0),
            ("voice1", 0.0),
            ("voice2", 0.0),
            ("voice3", 0.0),
            ("voice4", 0.0),
        ];
        all.extend_from_slice(controls);
        doubler(&all)
    }

    /// A sine at `hz`, every sample an `f32`.
    #[allow(clippy::cast_possible_truncation)]
    fn sine(hz: f64, amplitude: f64, frames: usize) -> Vec<f64> {
        crate::testing::sine(hz, amplitude, frames, RATE)
            .iter()
            .map(|sample| f64::from(*sample as f32))
            .collect()
    }

    /// ⛔ **The pitch of `signal`, Hz**, by the one YIN (`wavelyne_studio::yin`): the median
    /// of its frames, so a crossover between the shifter's two taps (a frame or two in a
    /// grain) does not move it.
    fn pitch_of(signal: &[f64]) -> f64 {
        #[allow(clippy::cast_possible_truncation)]
        let narrow: Vec<f32> = signal.iter().map(|sample| *sample as f32).collect();
        #[allow(clippy::cast_possible_truncation)]
        let mut yin = wavelyne_studio::yin::Yin::new(RATE as f32, 1_024);
        let mut heard: Vec<f64> = narrow
            .windows(1_024)
            .step_by(256)
            .filter_map(|frame| yin.detect(frame).map(|(hz, _)| f64::from(hz)))
            .collect();
        heard.sort_by(f64::total_cmp);
        heard.get(heard.len() / 2).copied().unwrap_or(0.0)
    }

    fn cents(hz: f64, from: f64) -> f64 {
        1_200.0 * (hz / from).log2()
    }

    #[test]
    fn seeded_at_its_defaults_is_the_doubler_it_was() {
        // ⛔ Back-compat: a doubler saved before TASK-648 holds six values, and loads with the
        // Voices mode's controls at their defaults — the Seeded engine, every new control
        // leaving it alone — so it prints what the six alone always printed: Handscore's.
        let part = tone(24_000);
        let old = [("voices", 2.0), ("detune", 12.0), ("delay", 20.0)];
        let (l, r) = print(doubler(&old).as_mut(), &part, &part, 512, 42);
        let mut every = old.to_vec();
        for id in [
            "mode",
            "output",
            "direct_gain",
            "low_shelf_gain",
            "mod_reset",
        ] {
            let spec = registry::find("doubler").expect("on the roster");
            let index = spec.index_of(id).expect("it has it");
            every.push((id, spec.params[index].default));
        }
        let (el, er) = print(doubler(&every).as_mut(), &part, &part, 512, 42);
        assert_eq!(bits(&l), bits(&el));
        assert_eq!(bits(&r), bits(&er));
        let mut studio = Doubler::new(48_000.0, 512, seed_for(42, 0));
        studio.set(&DoublerSettings {
            voices: 3,
            detune_cents: 12.0,
            delay_ms: 20.0,
            ..DoublerSettings::default()
        });
        studio.reset();
        #[allow(clippy::cast_possible_truncation)]
        let narrow: Vec<f32> = part.iter().map(|sample| *sample as f32).collect();
        let (mut sl, mut sr) = (narrow.clone(), narrow);
        studio.process(&mut sl, &mut sr);
        assert!(l
            .iter()
            .zip(&sl)
            .all(|(a, b)| a.to_bits() == f64::from(*b).to_bits()));
        assert!(r
            .iter()
            .zip(&sr)
            .all(|(a, b)| a.to_bits() == f64::from(*b).to_bits()));
    }

    #[test]
    fn a_voice_is_detuned_within_a_cent_and_keeps_its_length() {
        // ⛔ A pitch shift that keeps the duration: a held 440 Hz tone through one voice
        // detuned by a known amount, heard alone, lands within a cent of it up and down at
        // Full Range (the default) — and the voice lasts as long as the part.
        //
        // ⚠ **Low Latency within 2.5 cents, its honest limit.** Its grain is a seventh of
        // Full Range's, so the shifter's two taps cross seven times as often, and where they
        // cross the tone's phase slips a little (on a pure tone; a tone whose period divides
        // the half grain does not slip), and a median of frames reads the slips in.
        let mut misses = Vec::new();
        for (detune, latency, within) in [
            (37.0, 1.0, 1.0),
            (-62.0, 1.0, 1.0),
            (100.0, 1.0, 1.0),
            (-100.0, 1.0, 1.0),
            (100.0, 0.0, 2.5),
            (-45.0, 0.0, 2.5),
        ] {
            let mut device = voices(&[
                ("voice1", 1.0),
                ("voice1_gain", 0.0),
                ("voice1_delay", 0.0),
                ("voice1_detune", detune),
                ("direct", 0.0),
                ("mix", 100.0),
                ("stereo_mode", 0.0),
                ("latency", latency),
            ]);
            let part = sine(440.0, 0.5, 4 * 48_000);
            let (l, _) = print(device.as_mut(), &part, &part, 512, 1);
            let steady = &l[48_000..];
            let wanted = 440.0 * 2f64.powf(detune / 1_200.0);
            let heard = pitch_of(steady);
            let off = cents(heard, wanted);
            println!("DETUNE {detune} cents at Latency {latency}: {off:+.3} cents");
            if off.abs() >= within {
                misses.push(format!("{detune} cents at Latency {latency}: {off:+.2}"));
            }
            // ⚠ Its length: the voice is still there through the part's last half second.
            // (By level over the whole half second, not by its peak at the very end: where
            // the shifter's two taps cross, a pure tone whose period does not divide the
            // half grain dips for a moment — the one shifter's known limit.)
            let tail = &l[l.len() - 24_000..];
            #[allow(clippy::cast_precision_loss)]
            let level = (tail.iter().map(|v| v * v).sum::<f64>() / tail.len() as f64).sqrt();
            assert!(
                level > 0.15,
                "{detune} cents: the voice's last half second is at {level}"
            );
        }
        assert!(misses.is_empty(), "off by: {}", misses.join(", "));
    }

    #[test]
    fn a_voices_modulation_swings_its_pitch_around_its_detune() {
        // ⛔ Depth ±200 cents around the detune at its rate, its sign the first direction:
        // a slow modulation's first half sits sharp of the detune for a positive depth and
        // flat for a negative one.
        for depth in [150.0, -150.0] {
            let mut device = voices(&[
                ("voice1", 1.0),
                ("voice1_gain", 0.0),
                ("voice1_delay", 0.0),
                ("voice1_detune", 0.0),
                ("voice1_mod_depth", depth),
                ("voice1_mod_rate", 0.25),
                ("direct", 0.0),
                ("mix", 100.0),
                ("stereo_mode", 0.0),
            ]);
            let part = sine(440.0, 0.5, 48_000 * 2);
            let (l, _) = print(device.as_mut(), &part, &part, 512, 1);
            // A quarter of the way through the first cycle the swing is at its height.
            let around = &l[48_000 - 4_800..48_000 + 4_800];
            let heard = cents(pitch_of(around), 440.0);
            assert!(
                (heard - depth).abs() < 25.0,
                "depth {depth}: at the top of the swing it heard {heard:.1} cents"
            );
        }
    }

    #[test]
    fn a_voice_sits_its_delay_behind_and_align_direct_meets_it() {
        // ⛔ A voice at 0 cents and `delay` ms puts an impulse at the voices' centre plus that
        // delay; with Align Direct the direct sound waits for that centre, declared as the
        // latency, so a voice at 0 ms lands on the direct sound.
        let centre = latency_for(1, RATE);
        let mut impulse = vec![0.0; 9_600];
        impulse[100] = 0.5;
        let peak_of = |signal: &[f64]| {
            signal
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map_or(0, |(at, _)| at)
        };
        let mut late = voices(&[
            ("voice1", 1.0),
            ("voice1_gain", 0.0),
            ("voice1_delay", 20.0),
            ("voice1_detune", 0.0),
            ("direct", 0.0),
            ("mix", 100.0),
            ("stereo_mode", 0.0),
        ]);
        assert_eq!(late.latency_samples(), 0, "unaligned: no latency");
        let (l, _) = print(late.as_mut(), &impulse, &impulse, 256, 1);
        assert_eq!(peak_of(&l), 100 + centre + 960);
        let mut aligned = voices(&[
            ("voice1", 1.0),
            ("voice1_gain", 0.0),
            ("voice1_delay", 0.0),
            ("voice1_detune", 0.0),
            ("align_direct", 1.0),
            ("mix", 100.0),
            ("stereo_mode", 0.0),
        ]);
        assert_eq!(aligned.latency_samples() as usize, centre);
        let (l, _) = print(aligned.as_mut(), &impulse, &impulse, 256, 1);
        assert_eq!(peak_of(&l), 100 + centre);
        // ⚠ The direct and the voice on one sample: twice the impulse, to the arithmetic.
        assert!((l[100 + centre] - 1.0).abs() < 1e-9, "{}", l[100 + centre]);
        let mut low = voices(&[("align_direct", 1.0), ("latency", 0.0)]);
        assert_eq!(low.latency_samples() as usize, latency_for(0, RATE));
        assert!(latency_for(0, RATE) < centre);
        let (l, _) = print(low.as_mut(), &impulse, &impulse, 256, 1);
        assert_eq!(peak_of(&l), 100 + latency_for(0, RATE));
    }

    #[test]
    fn the_octave_switch_puts_a_voice_an_octave_down() {
        // ⛔ D8's divider: a 220 Hz note through a voice with its octave switch on comes out
        // with 110 Hz in it; with it off, none.
        let part = sine(220.0, 0.5, 48_000);
        let level_at_110 = |octave: f64| {
            let mut device = voices(&[
                ("voice1", 1.0),
                ("voice1_gain", 0.0),
                ("voice1_detune", 0.0),
                ("voice1_octave", octave),
                ("direct", 0.0),
                ("mix", 100.0),
                ("stereo_mode", 0.0),
            ]);
            let (l, _) = print(device.as_mut(), &part, &part, 512, 1);
            crate::testing::magnitude_at(&l[24_000..], 110.0, RATE)
        };
        let (on, off) = (level_at_110(1.0), level_at_110(0.0));
        assert!(on > 0.1, "the octave below came out at {on}");
        assert!(off < 0.01, "an octave below without the switch: {off}");
    }

    #[test]
    fn full_feedback_stays_bounded_and_its_high_pass_takes_the_lows() {
        // ⛔ 100 % feedback on every voice, the lowest cut, a loud part: finite and bounded
        // (the crate's `bound_feedback` in every loop). And the loop's high-pass: a 60 Hz
        // note's echoes die with the cut at 2 kHz and ring on with it at 16 Hz.
        let part = sine(60.0, 0.9, 24_000);
        let mut controls = vec![("direct", 0.0), ("mix", 100.0)];
        let ids: Vec<String> = (1..=4)
            .flat_map(|n| {
                [
                    format!("voice{n}"),
                    format!("voice{n}_feedback"),
                    format!("voice{n}_feedback_cut"),
                ]
            })
            .collect();
        for (index, id) in ids.iter().enumerate() {
            let value = match index % 3 {
                0 => 1.0,
                1 => 100.0,
                _ => 16.0,
            };
            controls.push((id.as_str(), value));
        }
        let mut device = voices(&controls);
        let mut long = part.clone();
        long.extend(vec![0.0; 48_000]);
        let (l, r) = print(device.as_mut(), &long, &long, 512, 1);
        assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() < 10.0));
        let ring = |cut: f64| {
            let mut device = voices(&[
                ("voice1", 1.0),
                ("voice1_feedback", 90.0),
                ("voice1_feedback_cut", cut),
                ("voice1_delay", 30.0),
                ("direct", 0.0),
                ("mix", 100.0),
            ]);
            let (l, _) = print(device.as_mut(), &long, &long, 512, 1);
            let tail = &l[24_000 + 24_000..];
            #[allow(clippy::cast_precision_loss)]
            let length = tail.len() as f64;
            (tail.iter().map(|v| v * v).sum::<f64>() / length).sqrt()
        };
        let (open, cut) = (ring(16.0), ring(2_000.0));
        assert!(cut < open * 0.1, "the lows rang on: {cut} against {open}");
    }

    #[test]
    fn mod_reset_restarts_every_modulator_in_step() {
        let spec = registry::find("doubler").expect("on the roster");
        let mut device = WavelyneDoubler::new(spec);
        device.prepare(RATE, 512);
        for (id, value) in [
            ("mode", 1.0),
            ("voice1_mod_rate", 3.0),
            ("voice2_mod_rate", 7.0),
        ] {
            device.set_param(spec.index_of(id).expect("it has it"), value);
        }
        let part = tone(4_800);
        let _ = print(&mut device, &part, &part, 256, 1);
        assert!(device
            .bank
            .voices
            .iter()
            .take(2)
            .all(|voice| voice.phase > 0.0));
        device.set_param(controls::MOD_RESET, 1.0);
        let mut quiet = [0.0; 1];
        let mut quiet_right = [0.0; 1];
        device.process(&mut Block {
            lanes: [&mut quiet, &mut quiet_right],
            notes: &[],
            context: Context::default(),
        });
        // ⚠ Restarted at the block's top: at most one control step on since, at its own rate.
        let steps: Vec<f64> = device.bank.voices.iter().map(|voice| voice.step).collect();
        for (voice, step) in device.bank.voices.iter().zip(&steps) {
            assert!(
                voice.phase <= step + 1e-12,
                "{} against {step}",
                voice.phase
            );
        }
        // Held on, nothing restarts again: only a rise does.
        let _ = print(&mut device, &part, &part, 256, 1);
        assert!(device.bank.voices[0].phase > 2.0 * steps[0]);
    }

    #[test]
    fn the_shelves_shape_the_voices_only_and_cut_at_the_bottom() {
        let level = |controls: &[(&str, f64)], hz: f64| {
            let mut all = vec![
                ("voice1", 1.0),
                ("voice1_gain", 0.0),
                ("voice1_detune", 0.0),
                ("mix", 100.0),
                ("stereo_mode", 0.0),
            ];
            all.extend_from_slice(controls);
            let mut device = voices(&all);
            let part = sine(hz, 0.25, 24_000);
            let (l, _) = print(device.as_mut(), &part, &part, 512, 1);
            20.0 * crate::testing::magnitude_at(&l[12_000..], hz, RATE).log10()
        };
        let off = [("direct", 0.0)];
        let flat = level(&off, 30.0);
        let lifted = level(&[("direct", 0.0), ("low_shelf_gain", 12.0)], 30.0);
        assert!(
            lifted > flat + 9.0,
            "the low shelf lifted {flat:.1} to {lifted:.1}"
        );
        let cut = level(
            &[
                ("direct", 0.0),
                ("low_shelf_gain", -24.0),
                ("low_shelf_frequency", 400.0),
            ],
            30.0,
        );
        assert!(cut < flat - 30.0, "the low cut left {cut:.1} of {flat:.1}");
        let top = level(&off, 12_000.0);
        let dull = level(
            &[
                ("direct", 0.0),
                ("high_shelf_gain", -24.0),
                ("high_shelf_frequency", 1_000.0),
            ],
            12_000.0,
        );
        assert!(dull < top - 30.0, "the high cut left {dull:.1} of {top:.1}");
        // ⚠ The voices only: the direct sound alone is untouched by a shelf.
        let direct = |shelf: f64| {
            let mut device = voices(&[("low_shelf_gain", shelf), ("mix", 100.0)]);
            let part = tone(4_800);
            print(device.as_mut(), &part, &part, 512, 1).0
        };
        assert_eq!(bits(&direct(0.0)), bits(&direct(12.0)));
    }

    #[test]
    fn the_direct_sound_has_its_own_switch_gain_and_pan() {
        let part = tone(9_600);
        let run = |controls: &[(&str, f64)]| {
            let mut device = voices(controls);
            print(device.as_mut(), &part, &part, 512, 1)
        };
        // Every voice off and the direct at its defaults: the part, exactly.
        let (l, r) = run(&[]);
        assert_eq!(bits(&l), bits(&part));
        assert_eq!(bits(&r), bits(&part));
        let (l, _) = run(&[("direct", 0.0)]);
        assert!(
            l.iter().all(|v| *v == 0.0),
            "the direct switched off is heard"
        );
        let (l, _) = run(&[("direct_gain", -6.0)]);
        let half = 10f64.powf(-6.0 / 20.0);
        assert!(l
            .iter()
            .zip(&part)
            .all(|(a, b)| (a - half * b).abs() < 1e-12));
        let (l, r) = run(&[("direct_pan", 100.0)]);
        assert!(
            l.iter().all(|v| *v == 0.0) && bits(&r) == bits(&part),
            "panned right"
        );
    }

    #[test]
    fn mono_stereo_and_mono_to_stereo() {
        let left: Vec<f64> = tone(9_600);
        let right = vec![0.0; 9_600];
        let run = |mode: f64| {
            let mut device = voices(&[
                ("stereo_mode", mode),
                ("voice1", 1.0),
                ("voice1_pan", -100.0),
                ("voice2", 1.0),
                ("voice2_pan", 100.0),
                ("mix", 100.0),
            ]);
            print(device.as_mut(), &left, &right, 512, 1)
        };
        // Mono: one signal on both sides.
        let (l, r) = run(0.0);
        assert_eq!(bits(&l), bits(&r));
        // Mono to Stereo: the left-only part's voices reach the right too.
        let (_, r) = run(1.0);
        assert!(r.iter().any(|v| v.abs() > 1e-3), "no voice on the right");
        // Stereo: each side doubled on its own — a silent right stays silent.
        let (l, r) = run(2.0);
        assert!(r.iter().all(|v| *v == 0.0), "the left leaked to the right");
        assert!(
            l.iter().zip(&left).any(|(a, b)| (a - b).abs() > 1e-3),
            "no voice on the left"
        );
    }

    #[test]
    fn the_output_trims_and_the_meters_hold_their_peaks_and_count_clips() {
        let part = sine(1_000.0, 0.9, 9_600);
        let mut device = doubler(&[("mix", 0.0), ("output", 6.0)]);
        let (l, _) = print(device.as_mut(), &part, &part, 512, 1);
        let gain = 10f64.powf(6.0 / 20.0);
        assert!((l[9_000] - gain * part[9_000]).abs() < 1e-9);
        let mut readings = [0.0_f32; READINGS];
        assert!(device.readings(&mut readings));
        let held = 20.0 * (0.9 * gain).log10();
        assert!((f64::from(readings[reading::HELD_LEFT_DB]) - held).abs() < 0.05);
        assert!(
            readings[reading::CLIPS] > 0.0,
            "a +6 dB 0.9 peak is past full scale"
        );
        device.reset();
        assert!(device.readings(&mut readings));
        assert!(readings[reading::CLIPS] == 0.0 && readings[reading::HELD_LEFT_DB] < -100.0);
    }

    #[test]
    fn a_change_of_mode_crossfades_and_lands_on_the_mode_from_rest() {
        // ⛔ Seeded to Voices mid-part is a 10 ms blend, never a step; after it the doubler
        // is the Voices mode as a fresh one switched there would be (both from rest at the
        // change).
        let part = sine(220.0, 0.4, 9_600);
        let settings = [
            ("voice1", 1.0),
            ("voice1_detune", 0.0),
            ("voice1_delay", 0.0),
        ];
        let mut device = doubler(&settings);
        let (mut heard, _) = print(device.as_mut(), &part[..4_800], &part[..4_800], 480, 1);
        device.set_param(controls::MODE, 1.0);
        let (after, _) = print(device.as_mut(), &part[4_800..], &part[4_800..], 480, 1);
        heard.extend(after);
        assert!(heard.iter().all(|v| v.is_finite()));
        let largest_step = heard
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f64, f64::max);
        let around = heard[4_790..4_820]
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f64, f64::max);
        assert!(around <= largest_step * 1.01, "a click at the change");
        let mut fresh = doubler(&[
            ("mode", 1.0),
            ("voice1", 1.0),
            ("voice1_detune", 0.0),
            ("voice1_delay", 0.0),
        ]);
        let (fresh, _) = print(fresh.as_mut(), &part[4_800..], &part[4_800..], 480, 1);
        let fade = 480;
        let apart = heard[4_800 + fade..]
            .iter()
            .zip(&fresh[fade..])
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(apart < 1e-9, "after the fade it differs by {apart}");
    }

    /// ⚠ **What the Voices mode costs at its heaviest**, against real time: four voices in
    /// Stereo, each modulated, fed back and an octave down, the shelves cutting, Align Direct.
    /// A measurement to read (`-- --ignored --nocapture`), not a gate.
    #[test]
    #[ignore = "a measurement to read, not a gate"]
    fn print_what_four_voices_cost() {
        let mut controls = vec![
            ("mode", 1.0),
            ("stereo_mode", 2.0),
            ("align_direct", 1.0),
            ("low_shelf_gain", -24.0),
            ("high_shelf_gain", 6.0),
        ];
        let ids: Vec<String> = (1..=4)
            .flat_map(|n| {
                [
                    format!("voice{n}"),
                    format!("voice{n}_mod_depth"),
                    format!("voice{n}_feedback"),
                    format!("voice{n}_octave"),
                ]
            })
            .collect();
        for (index, id) in ids.iter().enumerate() {
            controls.push((id.as_str(), [1.0, 40.0, 50.0, 1.0][index % 4]));
        }
        let mut device = doubler(&controls);
        let part = tone(4 * 48_000);
        let start = std::time::Instant::now();
        let (l, _) = print(device.as_mut(), &part, &part, 128, 1);
        let took = start.elapsed().as_secs_f64();
        assert!(l.iter().all(|v| v.is_finite()));
        println!("FOUR VOICES: {:.1} % of real time", 100.0 * took / 4.0);
    }
}
