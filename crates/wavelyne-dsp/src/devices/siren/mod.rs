//! ⛔⛔ **`Wavelyne Siren` — a siren and alarm instrument** (TASK-461, TASK-463, FR-140; Freally
//! Klaxon's plan, its FR-001–FR-016 and § 8, read in that plan's own folder).
//!
//! ▶ **Four sirens, one engine.** *Police Wail* sweeps up and down a triangle; *Air-Raid* switches
//! its motor on and off and lets the rotor's own inertia make the long rise and the slow fall;
//! *Two-Tone* alternates two pitches; *Dub* rides the LFO shape of your choosing over a fast pitch
//! envelope. Under all four: the **rotor** ([`rotor`]) — a speed that lags its motor, spins up and
//! spins down through its drag (0.2 to 12 s), so a key let go falls through the rotor's inertia —
//! and **band-limited oscillators** ([`osc`]) run at up to 4× and brought down by the product's
//! own oversampler.
//!
//! ## ⛔ What plays it
//!
//! - **Mono** (last note wins), **Legato** (no new strike while a key is held), **Poly 8** (the
//!   oldest stolen) and **Latch** (a key starts it, the same key stops it).
//! - **Glide**, constant-time or constant-rate, 0 to 5 s.
//! - The **alarm pattern** ([`pattern`]): 16 to 32 steps, each with a gate, a pitch, an accent and
//!   a tie, at 1/4 to 1/32T, swung, on the host's transport — while a key is held.
//! - **Two ADSRs, three LFOs, a 16-step sequencer and a 12-slot matrix** ([`modulation`]); the
//!   pattern, the sequence and the matrix are the device's own block ([`state`]).
//!
//! ## ⛔ Its latency, declared
//!
//! The voice is made at the high rate, so only the way DOWN is in its path: the oversampler's
//! decimators, and the oscillator's own two high-rate samples ([`osc::LATENCY_HIGH_RATE`]).
//!
//! ## ⛔ Its sounds
//!
//! Sixty-two presets and twelve rotor models, every one authored here ([`presets`]).

pub mod presets;
pub mod rotor;
pub mod state;

mod modulation;
mod osc;
mod pattern;

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice, TimedNote};
use crate::devices::{Params, Smoothed, Wheels};
use crate::oversample::Oversampler;

use modulation::{Adsr, AdsrSteps, Lfo, LfoShape, DESTINATION_COUNT, SOURCE_COUNT};
use osc::{Oscillator, Wave};
use rotor::{speed_of, Rotor, RotorModel, ROTOR_MODELS};
use state::{Laid, SirenDestination as Dest, SirenSource as Src, SirenState};

pub(crate) use modulation::LFO_SHAPES;
pub(crate) use pattern::{LFO_SYNCS, MOD_SEQ_RATES, PATTERN_RATES};
pub(crate) use rotor::ROTOR_CHOICES;

/// `Wavelyne Siren`'s control indices, in the registry's panel order.
pub(crate) mod controls {
    /// Police Wail, Air-Raid, Two-Tone or Dub.
    pub(crate) const TYPE: usize = 0;
    /// Sine, Triangle, Square or Saw.
    pub(crate) const SHAPE: usize = 1;
    /// How far the sweep reaches, in semitones.
    pub(crate) const RANGE: usize = 2;
    /// The sweep LFO's rate, in hertz.
    pub(crate) const RATE: usize = 3;
    /// Off, or one of the twelve rotors.
    pub(crate) const ROTOR: usize = 4;
    /// The rotor's spin-down time constant, in seconds.
    pub(crate) const SPIN_DOWN: usize = 5;
    /// Mono, Legato, Poly 8 or Latch.
    pub(crate) const MODE: usize = 6;
    /// The glide's time, in milliseconds.
    pub(crate) const GLIDE: usize = 7;
    /// Constant time or constant rate.
    pub(crate) const GLIDE_MODE: usize = 8;
    /// The sweep LFO's shape (Dub's; the others have their own).
    pub(crate) const LFO_SHAPE: usize = 9;
    /// The sweep LFO's sync.
    pub(crate) const SYNC: usize = 10;
    /// Two-Tone's interval, in semitones.
    pub(crate) const INTERVAL: usize = 11;
    /// The pitch envelope's depth, in semitones.
    pub(crate) const PITCH_ENV: usize = 12;
    /// Its time constant, in milliseconds.
    pub(crate) const PITCH_ENV_TIME: usize = 13;
    /// The amp envelope's attack, in milliseconds.
    pub(crate) const ATTACK: usize = 14;
    /// Its decay.
    pub(crate) const DECAY: usize = 15;
    /// Its sustain, in percent.
    pub(crate) const SUSTAIN: usize = 16;
    /// Its release.
    pub(crate) const RELEASE: usize = 17;
    /// The second envelope's attack.
    pub(crate) const ENV2_ATTACK: usize = 18;
    /// Its decay.
    pub(crate) const ENV2_DECAY: usize = 19;
    /// Its sustain.
    pub(crate) const ENV2_SUSTAIN: usize = 20;
    /// Its release.
    pub(crate) const ENV2_RELEASE: usize = 21;
    /// The second LFO's rate.
    pub(crate) const LFO2_RATE: usize = 22;
    /// Its shape.
    pub(crate) const LFO2_SHAPE: usize = 23;
    /// The third LFO's rate.
    pub(crate) const LFO3_RATE: usize = 24;
    /// Its shape.
    pub(crate) const LFO3_SHAPE: usize = 25;
    /// The sequencer's step.
    pub(crate) const MOD_SEQ_RATE: usize = 26;
    /// Whether the alarm pattern plays.
    pub(crate) const PATTERN: usize = 27;
    /// How many of its steps.
    pub(crate) const STEPS: usize = 28;
    /// Its step.
    pub(crate) const PATTERN_RATE: usize = 29;
    /// Its swing, in percent.
    pub(crate) const SWING: usize = 30;
    /// The tone filter's cutoff, in hertz.
    pub(crate) const TONE: usize = 31;
    /// How much velocity moves the level, in percent.
    pub(crate) const VELOCITY: usize = 32;
    /// 1×, 2× or 4×.
    pub(crate) const OVERSAMPLING: usize = 33;
    /// The output, in decibels.
    pub(crate) const LEVEL: usize = 34;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = LEVEL + 1;
}

/// The Siren Type selector's labels.
pub(crate) const TYPES: [&str; 4] = ["Police Wail", "Air-Raid", "Two-Tone", "Dub"];
/// The Shape selector's labels.
pub(crate) const SHAPES: [&str; 4] = ["Sine", "Triangle", "Square", "Saw"];
/// The Mode selector's labels.
pub(crate) const MODES: [&str; 4] = ["Mono", "Legato", "Poly 8", "Latch"];
/// The Glide Mode selector's labels.
pub(crate) const GLIDE_MODES: [&str; 2] = ["Time", "Rate"];
/// The Oversampling selector's labels.
pub(crate) const OVERSAMPLINGS: [&str; 3] = ["1x", "2x", "4x"];

/// The oversampling factors, in the selector's order.
const FACTORS: [usize; 3] = [1, 2, 4];
/// How many voices Poly plays.
pub(crate) const MAX_VOICES: usize = 8;
/// How many keys the mono modes remember.
const HELD: usize = 16;
/// ⚠ One voice at full swing is this loud: eight together stay under the limit a chord needs.
const VOICE_GAIN: f64 = 0.35;
/// What an accented step is struck at, against an unaccented one.
const ACCENT: f64 = 1.5;
/// ⚠ Air-Raid's motor: on for this share of its cycle, off for the rest.
const AIR_RAID_DUTY: f64 = 0.6;

/// Which siren.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A triangle sweep up and down.
    Wail,
    /// The motor on and off; the rotor makes the rise and the fall.
    AirRaid,
    /// Two pitches in turn.
    TwoTone,
    /// The LFO shape of your choosing over a pitch envelope.
    Dub,
}

/// Who plays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Last note wins, struck each time.
    Mono,
    /// Last note wins, struck only from silence.
    Legato,
    /// Eight voices.
    Poly,
    /// A key starts it and the same key stops it.
    Latch,
}

/// ⛔ **The controls, worked into what a sample needs** — once per block.
#[derive(Clone, Copy, Debug)]
struct Settings {
    kind: Kind,
    wave: Wave,
    range: f64,
    rate_hz: f64,
    rotor: Option<&'static RotorModel>,
    spin_down: f64,
    mode: Mode,
    glide_s: f64,
    glide_by_rate: bool,
    lfo_shape: LfoShape,
    sync_beats: Option<f64>,
    interval: f64,
    pitch_env: f64,
    pitch_env_pole: f64,
    amp: AdsrSteps,
    env2: AdsrSteps,
    lfo2_hz: f64,
    lfo2_shape: LfoShape,
    lfo3_hz: f64,
    lfo3_shape: LfoShape,
    mod_seq_beats: f64,
    pattern: bool,
    steps: usize,
    step_beats: f64,
    swing: f64,
    tone_hz: f64,
    velocity: f64,
}

/// ⛔ **One voice.**
#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// Whether it sounds at all.
    on: bool,
    /// Whether its key is down (or latched).
    held: bool,
    /// The key.
    note: u8,
    /// How hard, `0.0 ..= 1.0`.
    velocity: f64,
    /// The key's pitch now, gliding.
    pitch: f64,
    /// Where the glide is going.
    goal: f64,
    /// How far the glide moves a sample, in semitones.
    glide_step: f64,
    /// Its own bend (MPE), in semitones.
    bend: f64,
    /// Its own pressure.
    pressure: f64,
    /// What Random drew for it.
    random: f64,
    /// The amp envelope.
    amp: Adsr,
    /// The second envelope.
    env2: Adsr,
    /// The sweep LFO.
    sweep: Lfo,
    /// The pitch envelope, `1 → 0`.
    pitch_env: f64,
    /// Its rotor.
    rotor: Rotor,
    /// Its oscillator.
    osc: Oscillator,
    /// The tone filter's state.
    tone: f64,
    /// The phase step last frame — interpolated across the high-rate samples.
    last_step: f64,
    /// The gain last frame.
    last_gain: f64,
    /// When it was struck, for stealing.
    age: u64,
    /// The pattern step's pitch, in semitones.
    step_pitch: f64,
    /// The pattern step's accent.
    accent: f64,
}

/// ⛔ **Everything a sample needs but the oversampler** — so the oversampler's closure can borrow
/// it whole.
#[derive(Clone, Debug)]
struct Engine {
    rate: f64,
    voices: [Voice; MAX_VOICES],
    held: [(u8, f32); HELD],
    held_count: usize,
    latched: Option<u8>,
    wheels: Wheels,
    lfo2: Lfo,
    lfo3: Lfo,
    laid: Laid,
    seed: u64,
    /// The siren's own beat while the transport is stopped.
    clock: f64,
    /// The pattern's last global step, `None` until it starts.
    last_step: Option<i64>,
    /// Whether the current step has let go.
    let_go: bool,
    /// ⛔ The transport's beat where the siren began following it — carried on between blocks to
    /// the sample, re-read from the playhead only when it jumps, since a playhead in whole ticks
    /// is 25 samples coarse.
    origin: f64,
    /// ⚠ Frames since [`Self::origin`], counted whole, so a beat is one multiply from it and
    /// never a sum that drifts over ten thousand blocks.
    run: u64,
    /// The beats a frame it was following at.
    pace: f64,
    /// Whether it is following a rolling transport.
    following: bool,
    /// The newest strike's count.
    age: u64,
    /// How many strikes Random has drawn for.
    strikes: u64,
}

/// What a block of frames is told about the transport.
#[derive(Clone, Copy, Debug)]
struct Transport {
    rolling: bool,
    start_beat: f64,
    beats_per_frame: f64,
    ticks_per_beat: f64,
}

/// `Wavelyne Siren`.
pub(crate) struct Siren {
    params: Params,
    rate: f64,
    oversamplers: [Oversampler; 3],
    scratch: Vec<f64>,
    engine: Engine,
    output: Smoothed,
    /// Whether the block it was handed is not the default one.
    custom: bool,
}

impl Siren {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            rate: 48_000.0,
            oversamplers: [
                Oversampler::new(1, 1),
                Oversampler::new(2, 1),
                Oversampler::new(4, 1),
            ],
            scratch: Vec::new(),
            engine: Engine::new(),
            output: Smoothed::glide(1.0),
            custom: false,
        };
        device.prepare(48_000.0, 512);
        device
    }

    /// The oversampling choice in use.
    fn factor_index(&self) -> usize {
        self.params
            .index_at(controls::OVERSAMPLING)
            .min(FACTORS.len() - 1)
    }

    /// ⛔ **The controls, read once.**
    fn settings(&self) -> Settings {
        let p = &self.params;
        let ms = |index: usize| p.get(index) / 1_000.0;
        let rotor = match p.index_at(controls::ROTOR) {
            0 => None,
            at => ROTOR_MODELS.get(at - 1),
        };
        let sync = p
            .index_at(controls::SYNC)
            .min(pattern::LFO_SYNC_BEATS.len() - 1);
        Settings {
            kind: match p.index_at(controls::TYPE) {
                0 => Kind::Wail,
                1 => Kind::AirRaid,
                2 => Kind::TwoTone,
                _ => Kind::Dub,
            },
            wave: Wave::at(p.index_at(controls::SHAPE)),
            range: p.get(controls::RANGE),
            rate_hz: p.get(controls::RATE),
            rotor,
            spin_down: p.get(controls::SPIN_DOWN),
            mode: match p.index_at(controls::MODE) {
                0 => Mode::Mono,
                1 => Mode::Legato,
                2 => Mode::Poly,
                _ => Mode::Latch,
            },
            glide_s: ms(controls::GLIDE),
            glide_by_rate: p.on(controls::GLIDE_MODE),
            lfo_shape: LfoShape::at(p.index_at(controls::LFO_SHAPE)),
            sync_beats: (sync > 0).then(|| pattern::LFO_SYNC_BEATS[sync]),
            interval: p.get(controls::INTERVAL),
            pitch_env: p.get(controls::PITCH_ENV),
            pitch_env_pole: (-1.0 / (ms(controls::PITCH_ENV_TIME).max(1e-4) * self.rate)).exp(),
            amp: AdsrSteps::new(
                ms(controls::ATTACK),
                ms(controls::DECAY),
                p.get(controls::SUSTAIN) / 100.0,
                ms(controls::RELEASE),
                self.rate,
            ),
            env2: AdsrSteps::new(
                ms(controls::ENV2_ATTACK),
                ms(controls::ENV2_DECAY),
                p.get(controls::ENV2_SUSTAIN) / 100.0,
                ms(controls::ENV2_RELEASE),
                self.rate,
            ),
            lfo2_hz: p.get(controls::LFO2_RATE),
            lfo2_shape: LfoShape::at(p.index_at(controls::LFO2_SHAPE)),
            lfo3_hz: p.get(controls::LFO3_RATE),
            lfo3_shape: LfoShape::at(p.index_at(controls::LFO3_SHAPE)),
            mod_seq_beats: pattern::MOD_SEQ_BEATS[p
                .index_at(controls::MOD_SEQ_RATE)
                .min(pattern::MOD_SEQ_BEATS.len() - 1)],
            pattern: p.on(controls::PATTERN),
            steps: p.index_at(controls::STEPS).clamp(16, state::PATTERN_STEPS),
            step_beats: pattern::PATTERN_BEATS[p
                .index_at(controls::PATTERN_RATE)
                .min(pattern::PATTERN_BEATS.len() - 1)],
            swing: p.get(controls::SWING) / 100.0,
            tone_hz: p.get(controls::TONE),
            velocity: p.get(controls::VELOCITY) / 100.0,
        }
    }
}

impl Engine {
    fn new() -> Self {
        Self {
            rate: 48_000.0,
            voices: [Voice::default(); MAX_VOICES],
            held: [(0, 0.0); HELD],
            held_count: 0,
            latched: None,
            wheels: Wheels::default(),
            lfo2: Lfo::default(),
            lfo3: Lfo::default(),
            laid: Laid::from_state(&SirenState::default()),
            seed: 0,
            clock: 0.0,
            last_step: None,
            let_go: false,
            origin: 0.0,
            run: 0,
            pace: 0.0,
            following: false,
            age: 0,
            strikes: 0,
        }
    }

    /// Silent at once, the block it was handed and the wheels kept.
    fn reset(&mut self) {
        let (laid, wheels, rate) = (self.laid, self.wheels, self.rate);
        *self = Self::new();
        self.laid = laid;
        self.wheels = wheels;
        self.rate = rate;
    }

    /// Whether any key is down.
    fn any_held(&self) -> bool {
        self.voices.iter().any(|voice| voice.held)
    }

    /// ⛔ **Where the transport is, at the top of a block** — the carried beat while it rolls on
    /// as expected, the playhead's when it jumps (a loop, a locate) or starts.
    fn follow(&mut self, transport: &Transport) {
        if !transport.rolling {
            self.following = false;
            return;
        }
        let tick = 1.0 / transport.ticks_per_beat.max(1.0);
        let carried = self.beat(transport, 0);
        if !self.following || (carried - transport.start_beat).abs() > 1.5 * tick {
            self.origin = transport.start_beat;
            self.run = 0;
        } else if self.pace != transport.beats_per_frame {
            // ⚠ A new tempo: carried on from where the old one got to.
            self.origin = carried;
            self.run = 0;
        }
        self.pace = transport.beats_per_frame;
        self.following = true;
    }

    /// The beat at frame `frame` of this block.
    fn beat(&self, transport: &Transport, frame: usize) -> f64 {
        if transport.rolling {
            #[allow(clippy::cast_precision_loss)]
            let frames = (self.run + frame as u64) as f64;
            frames.mul_add(self.pace, self.origin)
        } else {
            self.clock
        }
    }

    /// ⛔ **A voice struck** — at `note`, gliding from where it was if it was sounding.
    fn start(&mut self, at: usize, note: u8, velocity: f32, strike: bool, s: &Settings) {
        self.age += 1;
        self.strikes += 1;
        let random = {
            let mut draw = crate::rng::stream(self.seed ^ self.strikes, "siren/random");
            draw.bipolar()
        };
        let voice = &mut self.voices[at];
        let was_sounding = voice.on;
        voice.on = true;
        voice.held = true;
        voice.note = note;
        voice.velocity = f64::from(velocity.clamp(0.0, 1.0));
        voice.age = self.age;
        voice.bend = 0.0;
        voice.pressure = 0.0;
        voice.goal = f64::from(note);
        if !was_sounding || s.glide_s <= 0.0 {
            voice.pitch = voice.goal;
            voice.glide_step = 0.0;
        } else {
            voice.glide_step = glide_step(voice.goal - voice.pitch, s, self.rate);
        }
        if !was_sounding {
            voice.rotor = Rotor::default();
            voice.osc.reset();
            voice.tone = 0.0;
            voice.last_gain = 0.0;
            voice.last_step = 0.0;
            voice.step_pitch = 0.0;
            voice.accent = 1.0;
        }
        if strike {
            voice.random = random;
            voice.sweep.restart();
            voice.pitch_env = 1.0;
            // ⚠ With the pattern on, the pattern strikes it, on its step.
            if !s.pattern {
                voice.amp.trigger();
                voice.env2.trigger();
            }
        }
    }

    /// The voice Poly gives a new note: its own if it is sounding, a silent one, a released one,
    /// or the oldest.
    fn voice_for(&self, note: u8) -> usize {
        if let Some(at) = self.voices.iter().position(|v| v.on && v.note == note) {
            return at;
        }
        if let Some(at) = self.voices.iter().position(|v| !v.on) {
            return at;
        }
        let released = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.held)
            .min_by(|a, b| a.1.amp.level.total_cmp(&b.1.amp.level))
            .map(|(at, _)| at);
        released.unwrap_or_else(|| {
            self.voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| v.age)
                .map_or(0, |(at, _)| at)
        })
    }

    /// ⛔ **A key down.**
    fn note_on(&mut self, note: u8, velocity: f32, s: &Settings, beat: f64) {
        // ⚠ The first key of a phrase starts the pattern (and the siren's own beat) from the top.
        if !self.any_held() {
            self.clock = 0.0;
            self.last_step = None;
        }
        match s.mode {
            Mode::Poly => {
                let at = self.voice_for(note);
                self.start(at, note, velocity, true, s);
                if s.pattern {
                    self.join_pattern(at, s, beat);
                }
            }
            Mode::Mono | Mode::Legato => {
                self.push(note, velocity);
                let sounding = self.voices[0].held;
                let strike = !sounding || s.mode == Mode::Mono;
                self.start(0, note, velocity, strike, s);
                if s.pattern && strike && sounding {
                    self.join_pattern(0, s, beat);
                }
            }
            Mode::Latch => {
                if self.latched == Some(note) {
                    self.latched = None;
                    self.let_go_voice(0);
                    return;
                }
                let sounding = self.voices[0].held;
                self.latched = Some(note);
                self.start(0, note, velocity, !sounding, s);
            }
        }
    }

    /// ⛔ A voice joining a pattern already running: struck now if the step it lands in sounds.
    fn join_pattern(&mut self, at: usize, s: &Settings, beat: f64) {
        if self.last_step.is_none() {
            return;
        }
        let (index, into) = pattern::place(beat, s.step_beats, s.swing);
        let step = self.laid.pattern[pattern::step_of(index, s.steps)];
        if step.gate && into < pattern::GATE_SHARE {
            let voice = &mut self.voices[at];
            voice.step_pitch = f64::from(step.pitch);
            voice.accent = if step.accent { ACCENT } else { 1.0 };
            voice.amp.trigger();
            voice.env2.trigger();
        }
    }

    /// ⛔ **A key up**, as fast as `velocity` says (TASK-437T: the amp's release
    /// [`crate::device::release_stretch`] times as long).
    fn note_off(&mut self, note: u8, velocity: f32, s: &Settings) {
        let stretch = crate::device::release_stretch(velocity);
        match s.mode {
            Mode::Poly => {
                for at in 0..MAX_VOICES {
                    if self.voices[at].held && self.voices[at].note == note {
                        self.let_go_voice_by(at, stretch);
                    }
                }
            }
            Mode::Mono | Mode::Legato => {
                self.remove(note);
                if self.voices[0].held && self.voices[0].note == note {
                    if self.held_count > 0 {
                        let (top, velocity) = self.held[self.held_count - 1];
                        self.start(0, top, velocity, false, s);
                    } else {
                        self.let_go_voice_by(0, stretch);
                    }
                }
            }
            // ⚠ Latch ignores a key up: only the same key down again stops it.
            Mode::Latch => {}
        }
    }

    /// ⛔ Every key up, every latch off — an all-off releases, it never cuts.
    fn all_off(&mut self) {
        for at in 0..MAX_VOICES {
            self.let_go_voice(at);
        }
        self.held_count = 0;
        self.latched = None;
        self.last_step = None;
    }

    /// One voice let go.
    fn let_go_voice(&mut self, at: usize) {
        self.let_go_voice_by(at, 1.0);
    }

    /// One voice let go, its amp's release `stretch` times as long (TASK-437T).
    fn let_go_voice_by(&mut self, at: usize, stretch: f32) {
        let voice = &mut self.voices[at];
        voice.held = false;
        voice.amp.release_by(stretch);
        voice.env2.release();
    }

    /// Remember a held key (the newest last).
    fn push(&mut self, note: u8, velocity: f32) {
        self.remove(note);
        if self.held_count == HELD {
            self.held.copy_within(1.., 0);
            self.held_count -= 1;
        }
        self.held[self.held_count] = (note, velocity);
        self.held_count += 1;
    }

    /// Forget a held key.
    fn remove(&mut self, note: u8) {
        if let Some(at) = self.held[..self.held_count]
            .iter()
            .position(|(held, _)| *held == note)
        {
            self.held.copy_within(at + 1..self.held_count, at);
            self.held_count -= 1;
        }
    }

    /// ⛔ **One message**, at its frame.
    fn hear(&mut self, message: NoteMessage, s: &Settings, beat: f64) {
        match message {
            NoteMessage::On { note, velocity, .. } => self.note_on(note, velocity, s, beat),
            NoteMessage::Off { note, velocity } => self.note_off(note, velocity, s),
            NoteMessage::AllOff => self.all_off(),
            // ⚠ No piano here rings a released note out.
            NoteMessage::ChangePedal => {}
            // ⛔ MPE expression is not a note event — see `NoteMessage::is_expression`. Bend and
            // pressure move the voice of their note; timbre has nothing here to move.
            NoteMessage::Bend { note, semitones } if semitones.is_finite() => {
                for voice in self.voices.iter_mut().filter(|v| v.on && v.note == note) {
                    voice.bend = f64::from(semitones.clamp(-96.0, 96.0));
                }
            }
            NoteMessage::Pressure { note, amount } if amount.is_finite() => {
                for voice in self.voices.iter_mut().filter(|v| v.on && v.note == note) {
                    voice.pressure = f64::from(amount.clamp(0.0, 1.0));
                }
            }
            NoteMessage::Bend { .. }
            | NoteMessage::Pressure { .. }
            | NoteMessage::Timbre { .. } => {}
            // ⛔ The track's wheels: the bend on every voice, the mod wheel on the range.
            NoteMessage::Channel(expression) => {
                self.wheels.hear(expression);
            }
        }
    }

    /// ⛔ **The alarm pattern at one frame** — a new step struck, rested or tied on; a step's gate
    /// let go at its share.
    fn run_pattern(&mut self, s: &Settings, beat: f64) {
        if !s.pattern || !self.any_held() {
            return;
        }
        let (index, into) = pattern::place(beat, s.step_beats, s.swing);
        let step = self.laid.pattern[pattern::step_of(index, s.steps)];
        if self.last_step != Some(index) {
            let previous = self
                .last_step
                .map(|last| self.laid.pattern[pattern::step_of(last, s.steps)]);
            let tied_in =
                previous.is_some_and(|p| p.gate && p.tie) && self.last_step == Some(index - 1);
            self.last_step = Some(index);
            self.let_go = false;
            for voice in self.voices.iter_mut().filter(|v| v.held) {
                voice.step_pitch = f64::from(step.pitch);
                if step.gate && !tied_in {
                    voice.accent = if step.accent { ACCENT } else { 1.0 };
                    voice.pitch_env = 1.0;
                    voice.amp.trigger();
                    voice.env2.trigger();
                } else if !step.gate {
                    voice.amp.release();
                    voice.env2.release();
                }
            }
        }
        if !self.let_go && into >= pattern::GATE_SHARE && !(step.gate && step.tie) {
            self.let_go = true;
            for voice in self.voices.iter_mut().filter(|v| v.held) {
                voice.amp.release();
                voice.env2.release();
            }
        }
    }

    /// ⛔⛔ **The block, at the high rate, into `up`** (`frames · factor` long, zeroed) — the
    /// audio thread: nothing allocated.
    #[allow(clippy::too_many_lines)]
    fn render(
        &mut self,
        up: &mut [f64],
        factor: usize,
        notes: &[TimedNote],
        s: &Settings,
        transport: &Transport,
    ) {
        let rate = self.rate;
        #[allow(clippy::cast_precision_loss)]
        let high = rate * factor as f64;
        let frames = up.len() / factor.max(1);
        let tone_pole =
            |hz: f64| (-core::f64::consts::TAU * hz.clamp(20.0, 0.45 * high) / high).exp();
        let resting_tone = tone_pole(s.tone_hz);
        self.follow(transport);
        let mut next = 0;
        for frame in 0..frames {
            let beat = self.beat(transport, frame);
            while next < notes.len() && notes[next].frame as usize <= frame {
                let message = notes[next].message;
                next += 1;
                self.hear(message, s, beat);
            }
            self.run_pattern(s, beat);

            // ── The global sources ──────────────────────────────────────────────────────
            let lfo2 = self.lfo2.value(s.lfo2_shape);
            let lfo3 = self.lfo3.value(s.lfo3_shape);
            let seq = f64::from(self.laid.mod_seq[pattern::mod_step(beat, s.mod_seq_beats)]);
            let wheel = f64::from(self.wheels.modulation);
            let channel_pressure = f64::from(self.wheels.pressure);
            let wheel_bend = f64::from(self.wheels.bend);
            let routed = self.laid.routed;
            let mut lfo2_rate = s.lfo2_hz;
            let mut lfo3_rate = s.lfo3_hz;

            for voice in self.voices.iter_mut().filter(|v| v.on) {
                let amp = voice.amp.tick(&s.amp);
                let env2 = voice.env2.tick(&s.env2);
                if voice.pitch != voice.goal {
                    let gap = voice.goal - voice.pitch;
                    voice.pitch = if gap.abs() <= voice.glide_step {
                        voice.goal
                    } else {
                        voice.glide_step.copysign(gap) + voice.pitch
                    };
                }
                let sweep_shape = match s.kind {
                    Kind::Wail => LfoShape::Triangle,
                    Kind::AirRaid | Kind::TwoTone => LfoShape::Square,
                    Kind::Dub => s.lfo_shape,
                };
                let sweep = voice.sweep.value(sweep_shape);
                let mods = if routed {
                    let mut sources = [0.0; SOURCE_COUNT];
                    sources[Src::Lfo1.index()] = sweep;
                    sources[Src::Lfo2.index()] = lfo2;
                    sources[Src::Lfo3.index()] = lfo3;
                    sources[Src::Env1.index()] = amp;
                    sources[Src::Env2.index()] = env2;
                    sources[Src::ModSeq.index()] = seq;
                    sources[Src::Velocity.index()] = voice.velocity;
                    sources[Src::ModWheel.index()] = wheel;
                    sources[Src::Pressure.index()] = voice.pressure.max(channel_pressure);
                    sources[Src::Key.index()] = (f64::from(voice.note) - 60.0) / 60.0;
                    sources[Src::Random.index()] = voice.random;
                    modulation::route(&self.laid.matrix, &sources)
                } else {
                    [0.0; DESTINATION_COUNT]
                };
                let m = |dest: Dest| mods[dest.index()];
                if routed {
                    // ⚠ The global LFOs' rates are moved by the first voice that moves them.
                    lfo2_rate = s.lfo2_hz * (4.0 * m(Dest::Lfo2Rate)).exp2();
                    lfo3_rate = s.lfo3_hz * (4.0 * m(Dest::Lfo3Rate)).exp2();
                }

                // ── The pitch ───────────────────────────────────────────────────────────
                let range = s.range * (1.0 + wheel) * (1.0 + m(Dest::Range)).max(0.0);
                let up01 = 0.5f64.mul_add(sweep, 0.5);
                let motion = match s.kind {
                    Kind::Wail | Kind::Dub => range * up01,
                    Kind::TwoTone => {
                        (s.interval + 12.0 * m(Dest::Interval)).clamp(-24.0, 24.0) * up01
                    }
                    Kind::AirRaid => {
                        if s.rotor.is_some() {
                            range
                        } else {
                            range * air_raid_shape(voice.sweep.phase)
                        }
                    }
                };
                let pitch_env = s.pitch_env * (1.0 + m(Dest::PitchEnv)).max(0.0) * voice.pitch_env;
                voice.pitch_env *= s.pitch_env_pole;
                let target = voice.pitch
                    + wheel_bend
                    + voice.bend
                    + 24.0 * m(Dest::Pitch)
                    + voice.step_pitch
                    + motion
                    + pitch_env;

                // ── The rotor ───────────────────────────────────────────────────────────
                let (hz, airflow) = if let Some(model) = s.rotor {
                    let motor = voice.held
                        && (s.kind != Kind::AirRaid || voice.sweep.phase < AIR_RAID_DUTY);
                    let down = s.spin_down * (2.0 * m(Dest::SpinDown)).exp2();
                    let speed = voice
                        .rotor
                        .step(model, speed_of(target), motor, down, 1.0 / rate);
                    let floor = 0.5 * speed_of(voice.pitch);
                    let flow = (speed / floor).min(1.0);
                    (440.0 * speed, flow * flow)
                } else {
                    (440.0 * speed_of(target), 1.0)
                };

                // ── The level ───────────────────────────────────────────────────────────
                let velocity = s.velocity.mul_add(voice.velocity - 1.0, 1.0);
                let finished = voice.amp.finished();
                let gain = if finished {
                    0.0
                } else {
                    amp * airflow
                        * velocity
                        * voice.accent
                        * (1.0 + m(Dest::Level)).clamp(0.0, 2.0)
                        * VOICE_GAIN
                };
                let pole = if routed {
                    tone_pole(s.tone_hz * (4.0 * m(Dest::Tone)).exp2())
                } else {
                    resting_tone
                };
                let step = hz / high;

                // ── The high-rate samples ───────────────────────────────────────────────
                #[allow(clippy::cast_precision_loss)]
                let share = 1.0 / factor as f64;
                let base = frame * factor;
                for (sub, slot) in up[base..base + factor].iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let t = (sub + 1) as f64 * share;
                    // ⚠ Plain arithmetic: `mul_add` is a library call without FMA, and this runs
                    // at the high rate for every voice.
                    let now_step = t * (step - voice.last_step) + voice.last_step;
                    let now_gain = t * (gain - voice.last_gain) + voice.last_gain;
                    let raw = voice.osc.next(s.wave, now_step);
                    voice.tone = pole * (voice.tone - raw) + raw;
                    *slot += voice.tone * now_gain;
                }
                voice.last_step = step;
                voice.last_gain = gain;

                // ── The sweep moves on ──────────────────────────────────────────────────
                let sweep_hz = s.rate_hz * (4.0 * m(Dest::Lfo1Rate)).exp2();
                match s.sync_beats {
                    Some(cycle) if transport.rolling => {
                        let (phase, turn) = pattern::synced(beat, cycle);
                        voice.sweep.place(phase, turn, self.seed, "siren/lfo1");
                    }
                    Some(cycle) => {
                        let hz = transport.beats_per_frame * rate / cycle;
                        voice.sweep.advance(hz / rate, self.seed, "siren/lfo1");
                    }
                    None => voice
                        .sweep
                        .advance(sweep_hz / rate, self.seed, "siren/lfo1"),
                }
                // ⚠ A key still down keeps its voice, silent, for the pattern's next step.
                if finished && !voice.held {
                    voice.on = false;
                }
            }
            self.lfo2.advance(lfo2_rate / rate, self.seed, "siren/lfo2");
            self.lfo3.advance(lfo3_rate / rate, self.seed, "siren/lfo3");
            if !transport.rolling {
                self.clock += transport.beats_per_frame;
            }
        }
        if transport.rolling {
            self.run += frames as u64;
        }
        // ⚠ A note a block past its end is still heard, at the last frame.
        let last = frames.saturating_sub(1);
        while next < notes.len() {
            let message = notes[next].message;
            next += 1;
            let beat = self.beat(transport, last);
            self.hear(message, s, beat);
        }
    }
}

/// ⛔ The glide's step a sample: the whole way in its time, or an octave in its time.
fn glide_step(gap: f64, s: &Settings, rate: f64) -> f64 {
    let samples = (s.glide_s * rate).max(1.0);
    if s.glide_by_rate {
        12.0 / samples
    } else {
        gap.abs() / samples
    }
}

/// ⛔ Air-Raid without a rotor: a rise, a plateau and a fall (40 %, 20 %, 40 % of its cycle).
fn air_raid_shape(phase: f64) -> f64 {
    if phase < 0.4 {
        phase / 0.4
    } else if phase < 0.6 {
        1.0
    } else {
        (1.0 - phase) / 0.4
    }
}

impl StockDevice for Siren {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    /// ⛔ TASK-679D: a siren is switched on by its own controls and sweeps through silence
    /// by itself — so it is never rested.
    fn sounds_alone(&self) -> bool {
        true
    }

    /// ⛔ TASK-437T: a note's own pressure moves its voice; it has no timbre to move.
    fn note_axes(&self) -> crate::device::NoteAxes {
        crate::device::NoteAxes {
            timbre: false,
            pressure: true,
        }
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        let block = max_block.max(1);
        self.oversamplers = [
            Oversampler::new(FACTORS[0], block),
            Oversampler::new(FACTORS[1], block),
            Oversampler::new(FACTORS[2], block),
        ];
        self.scratch = vec![0.0; block];
        self.engine.rate = self.rate;
        self.output.prepare(self.rate);
        self.output
            .jump(crate::level::from_db(self.params.get(controls::LEVEL)));
        self.reset();
    }

    fn settle(&mut self) {
        self.output
            .jump(crate::level::from_db(self.params.get(controls::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ The way DOWN only, and the oscillator's two high-rate samples.
        let factor = FACTORS[self.factor_index()];
        #[allow(clippy::cast_precision_loss)]
        let osc = osc::LATENCY_HIGH_RATE as f64 / factor as f64;
        let latency = Oversampler::kernel_latency_at(factor) + osc;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = latency.round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for oversampler in &mut self.oversamplers {
            oversampler.reset();
        }
        self.scratch.fill(0.0);
        self.engine.reset();
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        let Ok(read) = SirenState::parse(state) else {
            return false;
        };
        self.custom = read != SirenState::default();
        self.engine.laid = Laid::from_state(&read);
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.custom.then_some("sirenPattern")
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames().min(self.scratch.len());
        if frames == 0 {
            return;
        }
        let settings = self.settings();
        let context = block.context;
        self.engine.seed = context.seed;
        let transport = Transport {
            rolling: context.rolling,
            start_beat: {
                #[allow(clippy::cast_precision_loss)]
                let beat = context.playhead_ticks as f64 / f64::from(context.ppq.max(1));
                beat
            },
            beats_per_frame: context.tempo_bpm.max(1.0) / 60.0 / self.rate,
            ticks_per_beat: f64::from(context.ppq.max(1)),
        };
        self.output
            .set(crate::level::from_db(self.params.get(controls::LEVEL)));
        let choice = self.factor_index();
        let factor = FACTORS[choice];
        let notes: &[TimedNote] = block.notes;
        let Self {
            oversamplers,
            scratch,
            engine,
            ..
        } = self;
        let piece = &mut scratch[..frames];
        piece.fill(0.0);
        let _ = oversamplers[choice].run(piece, |up| {
            engine.render(up, factor, notes, &settings, &transport);
        });
        let [left, right] = &mut block.lanes;
        for (n, sample) in piece.iter().enumerate() {
            let out = sample * self.output.advance();
            left[n] = out;
            right[n] = out;
        }
        for lane in [left, right] {
            for sample in lane.iter_mut().skip(frames) {
                *sample = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests;
