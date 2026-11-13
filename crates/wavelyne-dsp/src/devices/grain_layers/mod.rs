//! ⛔⛔ **`WAVELYNE GRAIN LAYERS`** — a granular sampler played like a geologist reads rock
//! (TASK-464–466; Freally Stratum's plan, Part A).
//!
//! Up to eight samples stacked as the layers of a column. A **drill** passes down through it;
//! the layers near the bit speak, each in grains from its own region. **Erosion** wears the
//! top away on a clock, **Uplift** brings deeper layers to the drill, **Fold** bends the column
//! so the drill revisits a layer, a **Fault** throws everything below it, and the
//! **Unconformity** is how hard the step is when the drill crosses from one layer to another.
//!
//! ## ⛔ What it promises, and the test that holds each
//!
//! - **Seeded** (PCG32, [`pcg`]): one stream a voice a layer, seeded from the project's seed,
//!   its own Seed, the note-on count and the layer — two renders of one take are the same
//!   bytes (`a_seeded_render_is_the_same_twice_and_another_seed_is_not`).
//! - **Pitch and time apart**: a grain is read at the note's ratio whatever the scan speed
//!   (`a_grains_pitch_is_its_note_to_the_cent_at_any_scan_speed`).
//! - **Three tiers, the sinc with mip levels** ([`grain`]).
//! - **Sixteen voices, four LFOs, two envelopes and a sixteen-slot matrix** ([`controls`]).
//! - ⛔ **The audio thread allocates nothing**: the grain pool ([`MAX_GRAINS`]), every voice and every
//!   buffer are sized at construction; files and presets are prepared in `load_sample` and
//!   `load_state`, off it (`tests/wave_two_grain_layers_within_its_budget.rs`).
//! - ⛔ **The host's block size cannot move it**: every control is read at a tick every
//!   [`TICK`] frames of its own clock, never at a block's edge.
//!
//! ## ⛔ Its expression — Wavelyne's note-expression lanes (TASK-460's answer)
//!
//! A note's **bend** (a slide or portamento note bends the track's wheel; a per-note
//! [`NoteMessage::Bend`] its own voice), its **slide** (Mod X, the mod wheel set at its strike,
//! or a per-note [`NoteMessage::Timbre`]) moving the drill, and its **pressure** (Mod Y, channel
//! pressure at its strike, or a per-note [`NoteMessage::Pressure`]) going where *Pressure To*
//! says. ⚠ A wheel moved just before a strike, at its frame, is that strike's own and moves no
//! held note — which is how the lanes send it; moved on its own, it moves every held note, as a
//! keyboard's wheel does. Hardware MPE stays Part II's TASK-184.

pub mod controls;
// ⚠ `pub(crate)`: Wavelyne Wavetable's granular kind reads its grains through the same levels,
// read heads and windows (TASK-665; never two of the same).
pub(crate) mod grain;
mod modulation;
mod pcg;
pub mod presets;
pub mod strata;

use std::sync::Arc;

use serde::Serialize;

use crate::device::{
    Block, Context, DeviceSpec, Expression, NoteMessage, Place, StockDevice, TimedNote,
};
use crate::devices::{Params, Smoothed, Wheels};
use crate::level;
use crate::sample::SampleData;
use controls::{self as c, layer, LAYERS};
use grain::{read_hermite, read_linear, read_sinc, LayerData, Sinc, Tier, Windows};
use modulation::{lfo, Adsr, LfoShape, Rates};
use pcg::{mix, Pcg32};
use presets::FactorySet;
use strata::{Column, Kernel, Normalise, Shape};

pub use grain::MIPS;

/// ⛔ **The most notes that sound at once.**
pub const MAX_VOICES: usize = 16;
/// ⛔ **What the pool's vector holds room for**: four times the cap. ⚠ Grains that end inside a
/// piece are cleared at its end, so for a moment the vector holds them beside those that have
/// begun since — never more than four caps' worth (a grain lives at least [`SHORTEST`] frames and
/// a piece is at most [`TICK`]), and a pool at its room sheds rather than grows.
const POOL_ROOM: usize = 4 * MAX_GRAINS;
/// The voices a stolen note fades out in, beyond the sixteen.
const PHYSICAL: usize = MAX_VOICES + 4;
/// ⛔⛔ **The grain pool** — the Grain Cap's ceiling.
///
/// ▶ **64, measured (TASK-470)**: the most grains the High tier plays at 48 kHz in a 128-frame
/// block inside wave 1's line — under a quarter of the block on average — on the owner's shared
/// machine at half its threads, with margin for the days it is busiest: 410–468 µs a block at 64,
/// 629–847 at 128 (over the line on a busy day), 1,138 at 256 and 2,397 at 512. ⚠ The plan asked
/// 512 by default and up to 2,048; a full pool sheds every new grain until one ends, rather than
/// drop out.
pub const MAX_GRAINS: usize = 64;
/// ⛔ **How often the controls are read**, in frames of the device's own clock.
pub const TICK: usize = 32;
/// ⛔⛔ **THE SAMPLE BUDGET: 1 GiB** — FR-021: what the layers' decoded audio and mip levels
/// may hold, together.
pub const MAX_BYTES: u64 = 1 << 30;
/// How long a stolen voice takes to fade, in milliseconds.
const STEAL_FADE_MS: f64 = 2.0;
/// The shortest grain, in frames.
const SHORTEST: f32 = 16.0;
/// ⚠ A layer weighing less than this share of the strongest emits nothing.
const QUIET_SHARE: f64 = 1e-3;

/// ⛔ **The matrix's sources** — `controls::SOURCES`' order.
pub struct Source;

impl Source {
    /// How many.
    pub const COUNT: usize = 13;
    /// The first LFO.
    const LFO: usize = 1;
    /// The first envelope.
    const ENVELOPE: usize = 5;
    /// The strike's velocity.
    const VELOCITY: usize = 7;
    /// The key, bipolar about the root.
    const KEY: usize = 8;
    /// The mod wheel, as it stands.
    const MOD_WHEEL: usize = 9;
    /// The note's pressure.
    const PRESSURE: usize = 10;
    /// The note's slide.
    const SLIDE: usize = 11;
    /// A number of the note's own.
    const RANDOM: usize = 12;
}

/// ⛔ **The matrix's targets** — `controls::TARGETS`' order.
pub struct Target;

impl Target {
    /// How many.
    pub const COUNT: usize = 15;
    const DRILL: usize = 0;
    const WIDTH: usize = 1;
    const EROSION: usize = 2;
    const UPLIFT: usize = 3;
    const FOLD: usize = 4;
    const THROW: usize = 5;
    const SHARPNESS: usize = 6;
    const SCAN: usize = 7;
    const PITCH: usize = 8;
    const SIZE: usize = 9;
    const DENSITY: usize = 10;
    const SPRAY: usize = 11;
    const JITTER: usize = 12;
    const PAN: usize = 13;
    const LEVEL: usize = 14;
}

/// A value that ramps across a tick: `base + step·k` at frame `k` of it.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// Where it is at the tick's frame 0.
    base: f32,
    /// How far it moves a frame.
    step: f32,
}

impl Ramp {
    /// At frame `k` of the tick.
    fn at(self, k: usize) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let k = k as f32;
        // ⚠ Not `mul_add`: a software call on this build's target (see `grain`'s header).
        self.step * k + self.base
    }
}

/// ⛔ **One voice: a note, its envelopes and, per layer, its scheduler and what its grains
/// are read with** — solved at every tick.
#[derive(Clone, Copy, Debug)]
struct Voice {
    /// Sounding (held, releasing or fading).
    live: bool,
    /// Whether its key is still down.
    held: bool,
    /// Its note.
    note: u8,
    /// How hard, `0 ..= 1`.
    velocity: f32,
    /// Which strike it was.
    order: u64,
    /// Frames since its strike.
    age: u64,
    /// Its amplitude.
    amp: Adsr,
    /// The matrix's two envelopes.
    envelopes: [Adsr; 2],
    /// Frames left of a steal's fade; 0 while not stolen.
    dying: u32,
    /// Its own bend, semitones.
    bend: f32,
    /// Its slide, `-1 ..= 1`.
    slide: f32,
    /// Its pressure, `0 ..= 1`.
    pressure: f32,
    /// Its own random number, `-1 ..= 1`.
    random: f32,
    /// Its place: fine tune in semitones and pan.
    place: Place,
    /// The layer it was last heard most from.
    dominant: Option<usize>,
    /// Frames left of a crack, its level and its noise.
    crack_left: u32,
    crack_level: f32,
    crack: Pcg32,
    /// Per layer: its stream.
    dice: [Pcg32; LAYERS],
    /// The scan pointer at the tick's frame 0, frames into the region at the sample's own level
    /// — at frame `k` it is `scan + scan_step·k`, folded into the region.
    scan: [f64; LAYERS],
    /// Frames to the next grain.
    until: [f64; LAYERS],
    /// Frames between grains; 0 while the layer is silent.
    interval: [f64; LAYERS],
    /// How far the spacing wanders, `0 ..= 1`.
    jitter: [f64; LAYERS],
    /// The layer's weight, ramped across the tick.
    gain: [Ramp; LAYERS],
    /// Source frames read a frame of output, at the sample's own level.
    ratio: [f64; LAYERS],
    /// How far the scan pointer moves a frame.
    scan_step: [f64; LAYERS],
    /// The region's start and length, at the sample's own level.
    region: [(f64, f64); LAYERS],
    /// The fault's time shift.
    shift: [f64; LAYERS],
    /// How worn the layer is, `0 ..= 1`: the share of its grains thinned.
    worn: [f64; LAYERS],
    /// The weathering low-pass's coefficient (1: none).
    pole: [f32; LAYERS],
    /// A grain's life, frames.
    life: [f32; LAYERS],
    /// How far a grain's start scatters, `0 ..= 1` of the region.
    spray: [f64; LAYERS],
    /// The share of grains played backwards.
    reverse: [f64; LAYERS],
    /// A grain's two gains: level, velocity, density normalisation and pan.
    gains: [(f32, f32); LAYERS],
}

impl Voice {
    /// A voice not sounding.
    const fn silent() -> Self {
        Self {
            live: false,
            held: false,
            note: 0,
            velocity: 0.0,
            order: 0,
            age: 0,
            amp: Adsr::IDLE,
            envelopes: [Adsr::IDLE; 2],
            dying: 0,
            bend: 0.0,
            slide: 0.0,
            pressure: 0.0,
            random: 0.0,
            place: Place::CENTRE,
            dominant: None,
            crack_left: 0,
            crack_level: 0.0,
            crack: Pcg32::new(0, 0),
            dice: [Pcg32::new(0, 0); LAYERS],
            scan: [0.0; LAYERS],
            until: [0.0; LAYERS],
            interval: [0.0; LAYERS],
            jitter: [0.0; LAYERS],
            gain: [Ramp {
                base: 0.0,
                step: 0.0,
            }; LAYERS],
            ratio: [1.0; LAYERS],
            scan_step: [0.0; LAYERS],
            region: [(0.0, 2.0); LAYERS],
            shift: [0.0; LAYERS],
            worn: [0.0; LAYERS],
            pole: [1.0; LAYERS],
            life: [SHORTEST; LAYERS],
            spray: [0.0; LAYERS],
            reverse: [0.0; LAYERS],
            gains: [(0.0, 0.0); LAYERS],
        }
    }
}

/// ⛔ **One grain in flight.** `Copy`, in a pool that never grows.
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    /// Whose.
    voice: u8,
    /// Which layer.
    layer: u8,
    /// Which mip level it reads.
    level: u8,
    /// Which tier reads it — the one in force when it began.
    tier: Tier,
    /// The frame of the tick it began on.
    born: u8,
    /// Where its head is, in its level's frames.
    position: f64,
    /// How far it moves a frame — negative backwards.
    step: f64,
    /// Its region, in its level's frames.
    from: f64,
    span: f64,
    /// How far through its window, `0 ..= 1`.
    phase: f32,
    phase_step: f32,
    /// Its two gains.
    left: f32,
    right: f32,
    /// Its weathering low-pass: the coefficient and the two lanes' state.
    pole: f32,
    held: [f32; 2],
    /// How many frames it has still to sound.
    frames_left: u32,
    /// ⛔ The frame of the device's own clock after its last — what the pool counts it by.
    ends: u64,
    /// Whether it has finished.
    done: bool,
}

/// ⛔ **What a voice's tick is solved from** — the whole device's state at that tick.
#[derive(Clone, Copy, Debug)]
struct Shared {
    /// The four LFOs' values.
    lfos: [f64; c::LFOS],
    /// Seconds of the device's own clock.
    seconds: f64,
    /// Beats of the transport (or the clock, stopped).
    beats: f64,
    /// The mod wheel.
    wheel: f64,
    /// The wheel's bend, semitones.
    bend: f64,
    /// The rate.
    rate: f64,
    /// The window's mean.
    window_mean: f64,
}

/// ⛔⛔ `Wavelyne Grain Layers` — the device.
pub(crate) struct GrainLayers {
    /// Its controls.
    params: Params,
    /// The producer's own sample on each slot.
    own: [Option<Arc<LayerData>>; LAYERS],
    /// A factory preset's layers, under the producer's own.
    factory: Option<Arc<FactorySet>>,
    /// Every voice.
    voices: Box<[Voice; PHYSICAL]>,
    /// ⛔ The grain pool: capacity [`MAX_GRAINS`], never grown.
    grains: Vec<Grain>,
    /// The windows.
    windows: &'static Windows,
    /// The High tier's kernel.
    sinc: &'static Sinc,
    /// The rate it was prepared at.
    rate: f64,
    /// ⛔ Its own clock, frames since a reset.
    clock: u64,
    /// Strikes since a reset — every voice's stream is seeded from it.
    strikes: u64,
    /// The seed in force.
    seed: u64,
    /// The track's wheels.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// Each voice's amplitude at each frame of the tick.
    levels: Box<[[f32; TICK]; PHYSICAL]>,
    /// The tick's mix, both lanes.
    mix: [[f32; TICK]; 2],
    /// The envelopes' coefficients.
    amp_rates: Rates,
    env_rates: [Rates; 2],
    /// The tick's shared state.
    shared: Shared,
    /// The tier and the window in force.
    tier: Tier,
    window: usize,
    /// The grain cap in force.
    cap: usize,
    /// What the pool has done.
    counts: Counts,
}

/// ⛔ **What the grain pool has done** since the device was made — read by its tests and its
/// budget's.
#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    /// Grains begun, by layer.
    sown: [u64; LAYERS],
    /// Grains not begun for want of room.
    shed: u64,
}

/// The frames a stolen voice fades over.
fn steal_frames(rate: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (STEAL_FADE_MS * rate / 1_000.0).round().max(1.0) as u32;
    frames
}

impl GrainLayers {
    /// A new one at its defaults, empty.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            own: Default::default(),
            factory: None,
            voices: Box::new([Voice::silent(); PHYSICAL]),
            grains: Vec::with_capacity(POOL_ROOM),
            windows: Windows::get(),
            sinc: Sinc::get(),
            rate: 48_000.0,
            clock: 0,
            strikes: 0,
            seed: 0,
            wheels: Wheels::default(),
            output: Smoothed::glide(level::from_db(c::PARAMS[c::LEVEL].default)),
            levels: Box::new([[0.0; TICK]; PHYSICAL]),
            mix: [[0.0; TICK]; 2],
            amp_rates: Rates::default(),
            env_rates: [Rates::default(); 2],
            shared: Shared {
                lfos: [0.0; c::LFOS],
                seconds: 0.0,
                beats: 0.0,
                wheel: 0.0,
                bend: 0.0,
                rate: 48_000.0,
                window_mean: 0.5,
            },
            tier: Tier::Normal,
            window: 0,
            cap: 48,
            counts: Counts::default(),
        }
    }

    /// ⛔ The layer a slot plays: the producer's own, else the preset's. ⚠ A borrow, never a
    /// clone: this is read on the audio thread.
    fn data<'a>(
        own: &'a [Option<Arc<LayerData>>; LAYERS],
        factory: Option<&'a Arc<FactorySet>>,
        slot: usize,
    ) -> Option<&'a LayerData> {
        own[slot]
            .as_deref()
            .or_else(|| factory.and_then(|set| set.layers[slot].as_deref()))
    }

    /// ⛔ **Every grain of `voice` ended** — its slot is about to be someone else's.
    fn forget_grains(&mut self, voice: usize) {
        for grain in &mut self.grains {
            if usize::from(grain.voice) == voice {
                grain.done = true;
            }
        }
    }

    /// ⛔⛔ **A strike's own slide and pressure** — TASK-437T, the roll's Mod X and Mod Y as the
    /// note's own [`NoteMessage::Timbre`] and [`NoteMessage::Pressure`], sent just after its
    /// strike at its frame (`wavelyne_app::playback`). ⚠ Read ahead so the strike is SOLVED
    /// with them — the drill where its first grains come from, not a tick late — and only for
    /// its own key, up to that key struck again.
    fn own_expression(notes: &[TimedNote], at: usize, note: u8) -> (Option<f32>, Option<f32>) {
        let mut own = (None, None);
        for next in notes[at + 1..]
            .iter()
            .take_while(|next| next.frame == notes[at].frame)
        {
            match next.message {
                NoteMessage::Timbre { note: of, amount } if of == note && amount.is_finite() => {
                    own.0 = Some(amount.clamp(-1.0, 1.0));
                }
                NoteMessage::Pressure { note: of, amount } if of == note && amount.is_finite() => {
                    own.1 = Some(amount.clamp(0.0, 1.0));
                }
                NoteMessage::On { note: of, .. } if of == note => break,
                _ => {}
            }
        }
        own
    }

    /// ⛔ **A key struck** at frame `k` of the tick, with its own slide and pressure when its
    /// frame sends them ([`Self::own_expression`]) and the wheels' otherwise.
    fn strike(
        &mut self,
        note: u8,
        velocity: f32,
        place: Place,
        own: (Option<f32>, Option<f32>),
        k: usize,
    ) {
        let limit = self.params.index_at(c::VOICES).clamp(1, MAX_VOICES);
        let sounding = self
            .voices
            .iter()
            .filter(|voice| voice.live && voice.dying == 0)
            .count();
        if sounding >= limit {
            if let Some(victim) = self.victim() {
                self.voices[victim].dying = steal_frames(self.rate);
            }
        }
        let slot = self
            .voices
            .iter()
            .position(|voice| !voice.live)
            .or_else(|| {
                // ⚠ Every slot sounding and fading: the oldest fade gives way at once.
                (0..PHYSICAL)
                    .filter(|&v| self.voices[v].dying > 0)
                    .min_by_key(|&v| self.voices[v].order)
            })
            .unwrap_or(0);
        self.forget_grains(slot);
        let seed = self.seed;
        let order = self.strikes;
        self.strikes += 1;
        let mut voice = Voice::silent();
        voice.live = true;
        voice.held = true;
        voice.note = note;
        voice.velocity = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.8
        };
        voice.order = order;
        voice.amp.on();
        voice.envelopes[0].on();
        voice.envelopes[1].on();
        voice.slide = own.0.unwrap_or(self.wheels.modulation);
        voice.pressure = own.1.unwrap_or(self.wheels.pressure);
        #[allow(clippy::cast_possible_truncation)]
        let random = (pcg::hashed_unit(&[seed, order, 0x7261_6e64]).mul_add(2.0, -1.0)) as f32;
        voice.random = random;
        voice.place = place;
        voice.crack = Pcg32::new(mix(&[seed, order, 0x63_7261_636b]), 99);
        for (index, dice) in voice.dice.iter_mut().enumerate() {
            *dice = Pcg32::new(mix(&[seed, order, index as u64]), index as u64);
        }
        self.voices[slot] = voice;
        // ⛔ Heard from this frame: its tick solved now, its weights ramping up from nothing.
        self.solve_voice(slot, k);
        // ⚠ Its scan pointer at nought on this frame, so at the tick's frame 0 it was behind.
        let struck = &mut self.voices[slot];
        for index in 0..LAYERS {
            #[allow(clippy::cast_precision_loss)]
            let back = struck.scan_step[index] * k as f64;
            struck.scan[index] = -back;
        }
    }

    /// ⛔ **Which voice gives way**, by *Voice Steal*.
    fn victim(&self) -> Option<usize> {
        let candidates =
            (0..PHYSICAL).filter(|&v| self.voices[v].live && self.voices[v].dying == 0);
        match self.params.index_at(c::VOICE_STEAL) {
            1 => candidates.min_by(|&a, &b| {
                self.voices[a]
                    .amp
                    .value
                    .total_cmp(&self.voices[b].amp.value)
                    .then(self.voices[a].order.cmp(&self.voices[b].order))
            }),
            2 => {
                let released = (0..PHYSICAL)
                    .filter(|&v| {
                        self.voices[v].live && self.voices[v].dying == 0 && !self.voices[v].held
                    })
                    .min_by_key(|&v| self.voices[v].order);
                released.or_else(|| candidates.min_by_key(|&v| self.voices[v].order))
            }
            _ => candidates.min_by_key(|&v| self.voices[v].order),
        }
    }

    /// ⛔ **One note message**, at frame `k` of the tick — `notes[at]`, read with what follows
    /// it at its frame.
    fn hear(&mut self, notes: &[TimedNote], at: usize, k: usize) {
        let message = notes[at].message;
        match message {
            NoteMessage::On {
                note,
                velocity,
                place,
            } => {
                let own = Self::own_expression(notes, at, note);
                self.strike(note, velocity, place, own, k);
            }
            NoteMessage::Off { note, velocity } => {
                // ⛔ TASK-437T: the amp's release as long as the lift says.
                let stretch = crate::device::release_stretch(velocity);
                for voice in self.voices.iter_mut() {
                    if voice.live && voice.held && voice.note == note {
                        voice.held = false;
                        voice.amp.off_by(stretch);
                        voice.envelopes[0].off();
                        voice.envelopes[1].off();
                    }
                }
            }
            NoteMessage::AllOff => {
                for voice in self.voices.iter_mut().filter(|voice| voice.live) {
                    voice.held = false;
                    voice.amp.off();
                    voice.envelopes[0].off();
                    voice.envelopes[1].off();
                }
            }
            // ⚠ A pedal change damps a ringing piano; a grain cloud has nothing to damp.
            NoteMessage::ChangePedal => {}
            // ⛔ MPE's three, per note — see `NoteMessage::is_expression`.
            NoteMessage::Pressure { note, amount } => {
                if amount.is_finite() {
                    for voice in self
                        .voices
                        .iter_mut()
                        .filter(|voice| voice.live && voice.note == note)
                    {
                        voice.pressure = amount.clamp(0.0, 1.0);
                    }
                }
            }
            NoteMessage::Timbre { note, amount } => {
                if amount.is_finite() {
                    for voice in self
                        .voices
                        .iter_mut()
                        .filter(|voice| voice.live && voice.note == note)
                    {
                        voice.slide = amount.clamp(-1.0, 1.0);
                    }
                }
            }
            NoteMessage::Bend { note, semitones } => {
                if semitones.is_finite() {
                    for voice in self
                        .voices
                        .iter_mut()
                        .filter(|voice| voice.live && voice.note == note)
                    {
                        voice.bend = semitones.clamp(-96.0, 96.0);
                    }
                }
            }
            NoteMessage::Channel(expression) => {
                self.wheels.hear(expression);
                // ⛔ A wheel moved at the frame of a strike that follows it is that strike's
                // (the note-expression lanes' Mod X and Mod Y); on its own it moves every
                // held note.
                let for_a_strike = notes[at + 1..]
                    .iter()
                    .take_while(|next| next.frame == notes[at].frame)
                    .find(|next| !matches!(next.message, NoteMessage::Channel(_)))
                    .is_some_and(|next| matches!(next.message, NoteMessage::On { .. }));
                if !for_a_strike {
                    let (wheel, pressure) = (self.wheels.modulation, self.wheels.pressure);
                    for voice in self
                        .voices
                        .iter_mut()
                        .filter(|voice| voice.live && voice.held)
                    {
                        match expression {
                            Expression::Modulation { .. } => voice.slide = wheel,
                            Expression::Pressure { .. } => voice.pressure = pressure,
                            // ⚠ The pitch wheel bends every voice as it stands; a controller is
                            // nothing here.
                            Expression::Bend { .. } | Expression::Controller { .. } => {}
                        }
                    }
                }
            }
        }
    }

    /// ⛔⛔ **THE TICK: every control read once, every voice solved.** `at` is the frame of the
    /// block the tick falls on.
    fn tick(&mut self, context: &Context<'_>, at: usize) {
        // ⚠ Last tick's ramps landed: each voice's weight now is where it ramped to, and its scan
        // pointers a whole tick on.
        for voice in self.voices.iter_mut().filter(|voice| voice.live) {
            for index in 0..LAYERS {
                #[allow(clippy::cast_precision_loss)]
                let whole = TICK as f64;
                voice.scan[index] = voice.scan_step[index].mul_add(whole, voice.scan[index]);
            }
            for gain in &mut voice.gain {
                #[allow(clippy::cast_precision_loss)]
                let whole = TICK as f32;
                *gain = Ramp {
                    base: gain.step * whole + gain.base,
                    step: 0.0,
                };
            }
        }
        // ⛔ A released voice's grains go at a tick — whose frames are the device's own clock's,
        // not the host's block edges — so what the pool counts never follows how a stream is cut.
        let voices = &self.voices;
        for grain in &mut self.grains {
            grain.born = 0;
            if !voices[usize::from(grain.voice)].live {
                grain.done = true;
            }
        }
        self.grains.retain(|grain| !grain.done);
        let p = &self.params;
        self.tier = Tier::from_index(p.index_at(c::QUALITY));
        self.window = p.index_at(c::WINDOW);
        self.cap = p.index_at(c::GRAIN_CAP).clamp(1, MAX_GRAINS);
        self.amp_rates = Rates::of(
            p.get(c::ATTACK),
            p.get(c::DECAY),
            p.get(c::SUSTAIN) / 100.0,
            p.get(c::RELEASE),
            self.rate,
        );
        for (index, rates) in self.env_rates.iter_mut().enumerate() {
            *rates = Rates::of(
                p.get(c::envelope(index, c::E_ATTACK)),
                p.get(c::envelope(index, c::E_DECAY)),
                p.get(c::envelope(index, c::E_SUSTAIN)) / 100.0,
                p.get(c::envelope(index, c::E_RELEASE)),
                self.rate,
            );
        }
        #[allow(clippy::cast_precision_loss)]
        let seconds = self.clock as f64 / self.rate;
        let tempo = if context.tempo_bpm > 0.0 {
            context.tempo_bpm
        } else {
            120.0
        };
        let beats = if context.rolling && context.ppq > 0 {
            #[allow(clippy::cast_precision_loss)]
            let from = context.playhead_ticks as f64 / f64::from(context.ppq);
            #[allow(clippy::cast_precision_loss)]
            let into = at as f64 * tempo / (60.0 * self.rate);
            from + into
        } else {
            seconds * tempo / 60.0
        };
        let mut lfos = [0.0; c::LFOS];
        for (index, value) in lfos.iter_mut().enumerate() {
            let shape = LfoShape::from_index(p.index_at(c::lfo(index, c::LFO_SHAPE)));
            let sync = p
                .index_at(c::lfo(index, c::LFO_SYNC))
                .min(c::LFO_SYNC_BEATS.len() - 1);
            let cycles = if sync == 0 {
                p.get(c::lfo(index, c::LFO_RATE)) * seconds
            } else {
                beats / c::LFO_SYNC_BEATS[sync]
            };
            *value = lfo(shape, cycles, self.seed, index as u64);
        }
        self.shared = Shared {
            lfos,
            seconds,
            beats,
            wheel: f64::from(self.wheels.modulation),
            bend: f64::from(self.wheels.bend),
            rate: self.rate,
            window_mean: self.windows.mean(self.window),
        };
        for voice in 0..PHYSICAL {
            if self.voices[voice].live {
                self.solve_voice(voice, 0);
                let solved = &mut self.voices[voice];
                for index in 0..LAYERS {
                    let span = solved.region[index].1.max(1.0);
                    solved.scan[index] = solved.scan[index].rem_euclid(span);
                }
            }
        }
    }

    /// ⛔⛔ **ONE VOICE SOLVED** — its modulation, its column, its weights and what every one
    /// of its grains is read with — from frame `k` of the tick.
    #[allow(clippy::too_many_lines)]
    fn solve_voice(&mut self, slot: usize, k: usize) {
        let p = &self.params;
        let shared = self.shared;
        let rate = shared.rate;
        let voice = self.voices[slot];
        // ── The matrix ────────────────────────────────────────────────────────
        let mut sources = [0.0; Source::COUNT];
        sources[Source::LFO..Source::LFO + c::LFOS].copy_from_slice(&shared.lfos);
        sources[Source::ENVELOPE] = f64::from(voice.envelopes[0].value);
        sources[Source::ENVELOPE + 1] = f64::from(voice.envelopes[1].value);
        sources[Source::VELOCITY] = f64::from(voice.velocity);
        sources[Source::KEY] =
            ((f64::from(voice.note) - p.get(c::ROOT_KEY)) / 60.0).clamp(-1.0, 1.0);
        sources[Source::MOD_WHEEL] = shared.wheel;
        sources[Source::PRESSURE] = f64::from(voice.pressure);
        sources[Source::SLIDE] = f64::from(voice.slide);
        sources[Source::RANDOM] = f64::from(voice.random);
        let mut moved = [0.0; Target::COUNT];
        for index in 0..c::SLOTS {
            let source = p.index_at(c::slot(index, c::M_SOURCE));
            if source == 0 || source >= Source::COUNT {
                continue;
            }
            let target = p
                .index_at(c::slot(index, c::M_TARGET))
                .min(Target::COUNT - 1);
            moved[target] += sources[source] * p.get(c::slot(index, c::M_AMOUNT)) / 100.0;
        }
        // ── The expression ───────────────────────────────────────────────────
        moved[Target::DRILL] +=
            p.get(c::VELOCITY_TO_DRILL) / 100.0 * (f64::from(voice.velocity) - 0.5);
        moved[Target::DRILL] += p.get(c::SLIDE_TO_DRILL) / 100.0 * f64::from(voice.slide);
        let pressed = f64::from(voice.pressure) * p.get(c::PRESSURE_DEPTH) / 100.0;
        let mut level_scale = 1.0;
        match p.index_at(c::PRESSURE_TO) {
            1 => moved[Target::DRILL] += pressed,
            2 => moved[Target::EROSION] += pressed,
            3 => level_scale = 1.0 - p.get(c::PRESSURE_DEPTH) / 100.0 + pressed,
            4 => moved[Target::SIZE] += pressed,
            5 => moved[Target::DENSITY] += pressed,
            6 => moved[Target::SPRAY] += pressed,
            _ => {}
        }
        // ── The column ────────────────────────────────────────────────────────
        let mut present = [false; LAYERS];
        let mut thickness = [0.0; LAYERS];
        let mut hardness = [1.0; LAYERS];
        let mut frames = [0usize; LAYERS];
        let mut native = [1.0; LAYERS];
        for index in 0..LAYERS {
            if let Some(data) = Self::data(&self.own, self.factory.as_ref(), index) {
                if data.frames() >= 2 {
                    present[index] = true;
                    frames[index] = data.frames();
                    native[index] = data.source().native_ratio(rate);
                }
            }
            thickness[index] = p.get(layer(index, c::L_THICKNESS));
            hardness[index] = p.get(layer(index, c::L_HARDNESS));
        }
        let erosion = (p.get(c::EROSION) / 100.0 + moved[Target::EROSION]).clamp(0.0, 1.0);
        #[allow(clippy::cast_precision_loss)]
        let worn_share = match p.index_at(c::EROSION_CLOCK) {
            1 => shared.beats / 4.0 / p.get(c::EROSION_BARS).max(1.0),
            2 => voice.age as f64 / rate / p.get(c::EROSION_TIME).max(1.0),
            _ => shared.seconds / p.get(c::EROSION_TIME).max(1.0),
        };
        let whole: f64 = (0..LAYERS)
            .filter(|&i| present[i])
            .map(|i| thickness[i])
            .sum();
        let worn = strata::eroded(
            &thickness,
            &hardness,
            &present,
            erosion * worn_share * whole,
        );
        let column = Column::of(&thickness, &worn, &present);
        #[allow(clippy::cast_possible_truncation)]
        let fold_count = p.index_at(c::FOLD_COUNT).clamp(1, 4) as u32;
        let shape = Shape {
            drill: (p.get(c::DRILL) / 100.0 + moved[Target::DRILL]).clamp(0.0, 1.0),
            uplift: p.get(c::UPLIFT) / 100.0
                + moved[Target::UPLIFT]
                + p.get(c::UPLIFT_RATE) / 100.0 * shared.seconds,
            fold: (p.get(c::FOLD) / 100.0 + moved[Target::FOLD]).clamp(0.0, 1.0),
            fold_count,
            fault: p.get(c::FAULT) / 100.0,
            throw: (p.get(c::THROW) / 100.0 + moved[Target::THROW]).clamp(-1.0, 1.0),
            kernel: Kernel::from_index(p.index_at(c::KERNEL)),
            width: (p.get(c::KERNEL_WIDTH) / 100.0 * (2.0 * moved[Target::WIDTH]).exp2())
                .clamp(0.02, 1.0),
            sharpness: (p.get(c::SHARPNESS) / 100.0 + moved[Target::SHARPNESS]).clamp(0.0, 1.0),
            normalise: Normalise::from_index(p.index_at(c::NORMALISE)),
        };
        let z = strata::coordinate(&shape, column.total);
        let weights = strata::weights(&column, z, &shape);
        let strongest = weights.iter().copied().fold(0.0, f64::max);
        let dominant = (strongest > 0.0)
            .then(|| weights.iter().position(|w| *w == strongest))
            .flatten();
        // ── What every layer's grains are read with ──────────────────────────
        let weight_to = p.index_at(c::WEIGHT_TO);
        let fade_frames = (p.get(c::CROSSFADE).max(2.0) * rate / 1_000.0).max(1.0);
        #[allow(clippy::cast_precision_loss)]
        let left_frames = (TICK - k) as f64;
        let toward = (-left_frames / fade_frames).exp();
        let scan = p.get(c::SCAN_SPEED) + 4.0 * moved[Target::SCAN];
        let size_scale = (2.0 * moved[Target::SIZE]).exp2();
        let density_scale = (2.0 * moved[Target::DENSITY]).exp2();
        let level_db = 24.0 * moved[Target::LEVEL];
        let velocity_gain = 0.75f64.mul_add(f64::from(voice.velocity), 0.25) * level_scale.max(0.0);
        let root = p.get(c::ROOT_KEY);
        let bend = shared.bend
            + f64::from(voice.bend)
            + f64::from(voice.place.fine)
            + 24.0 * moved[Target::PITCH];
        let crack_on = p.on(c::CRACK);
        let sharpness = shape.sharpness;
        let fault_at = shape.fault * column.total;
        let mut solved = voice;
        if dominant != voice.dominant {
            if voice.dominant.is_some() && dominant.is_some() && crack_on {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let frames = (0.012 * rate) as u32;
                solved.crack_left = frames;
                #[allow(clippy::cast_possible_truncation)]
                let level = (0.25 * (0.5 + 0.5 * sharpness) * f64::from(voice.velocity)) as f32;
                solved.crack_level = level;
            }
            solved.dominant = dominant;
        }
        for index in 0..LAYERS {
            let weight = weights[index];
            let active = present[index]
                && column.thickness[index] > 0.0
                && strongest > 0.0
                && weight >= QUIET_SHARE * strongest;
            let (amplitude, share) = if active {
                match weight_to {
                    0 => (weight, 1.0),
                    1 => (strongest, weight / strongest),
                    _ => ((weight * strongest).sqrt(), (weight / strongest).sqrt()),
                }
            } else {
                (0.0, 0.0)
            };
            // ⛔ The weight glides toward where the drill puts it, over the crossfade.
            let now = f64::from(voice.gain[index].at(k));
            let next = (now - amplitude).mul_add(toward, amplitude);
            #[allow(clippy::cast_possible_truncation)]
            let step = ((next - now) / left_frames) as f32;
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let base = (now as f32) - step * k as f32;
            solved.gain[index] = Ramp { base, step };
            if !active {
                solved.interval[index] = 0.0;
                continue;
            }
            let density = (p.get(layer(index, c::L_DENSITY)) * density_scale).clamp(0.1, 2_000.0);
            if solved.interval[index] <= 0.0 {
                solved.until[index] = 0.0;
            }
            solved.interval[index] = rate / (density * share).max(1e-3);
            let life = (p.get(layer(index, c::L_SIZE)) * size_scale * rate / 1_000.0)
                .max(f64::from(SHORTEST));
            solved.life[index] = life as f32;
            #[allow(clippy::cast_precision_loss)]
            let length = frames[index] as f64;
            let (mut start, mut end) = (
                p.get(layer(index, c::L_START)) / 100.0 * length,
                p.get(layer(index, c::L_END)) / 100.0 * length,
            );
            if end < start {
                core::mem::swap(&mut start, &mut end);
            }
            let start = start.clamp(0.0, (length - 2.0).max(0.0));
            let span = (end - start).max(2.0).min(length - start);
            solved.region[index] = (start, span);
            let semitones = f64::from(voice.note) - root + p.get(layer(index, c::L_PITCH)) + bend;
            solved.ratio[index] = native[index] * (semitones / 12.0).exp2();
            solved.scan_step[index] = scan * native[index];
            let worn_share = if thickness[index] > 0.0 {
                worn[index] / thickness[index]
            } else {
                0.0
            };
            solved.worn[index] = worn_share;
            let cutoff = 20_000.0 * 0.9f64.mul_add(-worn_share, 1.0).powi(2);
            solved.pole[index] = if worn_share <= 0.0 {
                1.0
            } else {
                (1.0 - (-core::f64::consts::TAU * cutoff / rate).exp()) as f32
            };
            solved.spray[index] =
                (p.get(layer(index, c::L_SPRAY)) / 100.0 + moved[Target::SPRAY]).clamp(0.0, 1.0);
            solved.jitter[index] =
                (p.get(layer(index, c::L_JITTER)) / 100.0 + moved[Target::JITTER]).clamp(0.0, 1.0);
            solved.reverse[index] = p.get(layer(index, c::L_REVERSE)) / 100.0;
            // ⛔ The cloud holds its level as it thickens: the overlap divided back out.
            let overlap = shared.window_mean * life * density / rate;
            let normalise = if overlap > 0.0 {
                (1.0 / overlap).min(1.0)
            } else {
                1.0
            };
            let gain = level::from_db(p.get(layer(index, c::L_LEVEL)) + level_db)
                * velocity_gain
                * normalise;
            let pan = p.get(layer(index, c::L_PAN)) / 100.0
                + f64::from(voice.place.pan)
                + moved[Target::PAN];
            // ⚠ `pan_gains` clamps the pan itself, and takes a NaN to the centre.
            let (left, right) = level::pan_gains(pan);
            solved.gains[index] = (
                (gain * left * core::f64::consts::SQRT_2) as f32,
                (gain * right * core::f64::consts::SQRT_2) as f32,
            );
            solved.shift[index] = if column.centre(index) > fault_at {
                shape.throw * 0.5 * span
            } else {
                0.0
            };
        }
        self.voices[slot] = solved;
    }
}

/// ⛔ **A grain begun**, for `voice`'s layer `index` at frame `k` of the tick (`now` on the
/// device's own clock) — or not, if erosion thins it or the pool is full. ⚠ Its draws are made
/// first, so a full pool never moves the stream.
///
/// ⛔⛔ **Full means full AT `now`**: the grains still sounding at this frame, by their own end
/// frames. ▶ It used to count the vector, which holds a grain that ended until the end of its
/// piece — and a piece ends at the host's block edges, so a 480-frame block shed grains a
/// one-frame block began (`instruments_hold_their_shape`, 2026-11-04).
fn sow(
    grains: &mut Vec<Grain>,
    cap: usize,
    counts: &mut Counts,
    voice: &mut Voice,
    slot: usize,
    index: usize,
    (k, now): (usize, u64),
    tier: Tier,
) {
    let spray = voice.dice[index].bipolar();
    let backwards = voice.dice[index].unit() < voice.reverse[index];
    let thinned = voice.dice[index].unit() < voice.worn[index];
    if thinned {
        return;
    }
    let sounding = grains
        .iter()
        .filter(|grain| !grain.done && grain.ends > now)
        .count();
    if sounding >= cap.min(MAX_GRAINS) || grains.len() >= grains.capacity() {
        counts.shed += 1;
        return;
    }
    counts.sown[index] += 1;
    let (from, span) = voice.region[index];
    #[allow(clippy::cast_precision_loss)]
    let scan = voice.scan_step[index].mul_add(k as f64, voice.scan[index]);
    let start =
        from + (scan + voice.shift[index] + spray * voice.spray[index] * span).rem_euclid(span);
    let ratio = voice.ratio[index];
    let level = tier.level_for(ratio);
    #[allow(clippy::cast_precision_loss)]
    let scale = (1u32 << level) as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames_left = (voice.life[index].ceil() as u32).max(1);
    #[allow(clippy::cast_possible_truncation)]
    let grain = Grain {
        voice: slot as u8,
        layer: index as u8,
        level: level as u8,
        tier,
        born: k as u8,
        position: start / scale,
        step: if backwards {
            -ratio / scale
        } else {
            ratio / scale
        },
        from: from / scale,
        span: span / scale,
        phase: 0.0,
        phase_step: 1.0 / voice.life[index],
        left: voice.gains[index].0,
        right: voice.gains[index].1,
        pole: voice.pole[index],
        held: [0.0; 2],
        frames_left,
        ends: now + u64::from(frames_left),
        done: false,
    };
    grains.push(grain);
}

/// ⛔⛔ **ONE GRAIN OVER `from .. to` OF THE TICK** — its window, its read, its weathering, its
/// voice's level and its layer's weight, into the mix. ⚠ The audio thread's innermost loop:
/// slices only, the read monomorphised per tier.
#[inline(always)]
fn render(
    grain: &mut Grain,
    (from, to): (usize, usize),
    shape: &[f32],
    levels: &[f32; TICK],
    ramp: Ramp,
    mix: &mut [[f32; TICK]; 2],
    read: impl Fn(f64) -> (f32, f32),
) {
    // ⚠ The grain's state in locals for the loop, written back once; the slices zipped so the
    // loop carries no bounds check but the window's.
    let (start, span, step, phase_step, pole) = (
        grain.from,
        grain.span,
        grain.step,
        grain.phase_step,
        grain.pole,
    );
    let (gain_left, gain_right) = (grain.left, grain.right);
    let end = start + span;
    let last = shape.len() - 2;
    #[allow(clippy::cast_precision_loss)]
    let points = (shape.len() - 1) as f32;
    let (mut position, mut phase) = (grain.position, grain.phase);
    let mut frames_left = grain.frames_left;
    let [mut held_left, mut held_right] = grain.held;
    let [mix_left, mix_right] = mix;
    let lanes = mix_left[from..to]
        .iter_mut()
        .zip(mix_right[from..to].iter_mut())
        .zip(&levels[from..to]);
    for (offset, ((out_left, out_right), level)) in lanes.enumerate() {
        let x = phase * points;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = (x as usize).min(last);
        let (w0, w1) = (shape[i], shape[i + 1]);
        #[allow(clippy::cast_precision_loss)]
        let window = (w1 - w0) * (x - i as f32) + w0;
        let (left, right) = read(position);
        held_left += pole * (left - held_left);
        held_right += pole * (right - held_right);
        let amplitude = window * level * ramp.at(from + offset);
        *out_left += held_left * gain_left * amplitude;
        *out_right += held_right * gain_right * amplitude;
        position += step;
        if position >= end {
            position -= span;
        } else if position < start {
            position += span;
        }
        phase += phase_step;
        // ⚠ It ends by its count of frames — the frame the pool counts it to — not by its phase.
        frames_left -= 1;
        if frames_left == 0 {
            grain.done = true;
            break;
        }
    }
    grain.position = position;
    grain.phase = phase.min(1.0);
    grain.frames_left = frames_left;
    grain.held = [held_left, held_right];
}

impl StockDevice for GrainLayers {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    /// ⛔ TASK-437T: a note's own timbre is its slide, its own pressure its pressure.
    fn note_axes(&self) -> crate::device::NoteAxes {
        crate::device::NoteAxes {
            timbre: true,
            pressure: true,
        }
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = if sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        self.output.prepare(self.rate);
        self.reset();
        self.settle();
    }

    fn settle(&mut self) {
        self.output.jump(level::from_db(self.params.get(c::LEVEL)));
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
        for voice in self.voices.iter_mut() {
            *voice = Voice::silent();
        }
        self.grains.clear();
        self.clock = 0;
        self.strikes = 0;
        self.mix = [[0.0; TICK]; 2];
        for levels in self.levels.iter_mut() {
            *levels = [0.0; TICK];
        }
    }

    /// ⛔ **Off the audio thread**: the file's mip levels are built (or found) here.
    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        if slot >= LAYERS {
            return;
        }
        let prepared = sample.map(|sample| LayerData::prepared(&sample));
        let _replaced = core::mem::replace(&mut self.own[slot], prepared);
        for grain in &mut self.grains {
            if usize::from(grain.layer) == slot {
                grain.done = true;
            }
        }
        self.grains.retain(|grain| !grain.done);
    }

    /// ⛔ **Its own data: which factory preset's layers lie under the producer's own** —
    /// `{"factory":"<id>"}`, or `{}` for none. ⛔ Untrusted: anything else is refused whole.
    fn load_state(&mut self, state: &[u8]) -> bool {
        let Ok(serde_json::Value::Object(read)) =
            serde_json::from_slice::<serde_json::Value>(state)
        else {
            return false;
        };
        let factory = match read.get("factory") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(id)) => match presets::find(id) {
                Some(preset) => Some(presets::layers(preset)),
                None => return false,
            },
            Some(_) => return false,
        };
        let _replaced = core::mem::replace(&mut self.factory, factory);
        self.grains.clear();
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.factory.as_ref().map(|_| "factoryLayers")
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(c::SEED) as u64;
        self.seed = block.context.seed ^ own;
        self.output.set(level::from_db(self.params.get(c::LEVEL)));
        let notes = block.notes;
        let context = block.context;
        let mut next = 0;
        let mut at = 0;
        while at < frames {
            #[allow(clippy::cast_possible_truncation)]
            let into = (self.clock % TICK as u64) as usize;
            if into == 0 {
                self.tick(&context, at);
            }
            let piece = (TICK - into).min(frames - at);
            let (k0, k1) = (into, into + piece);
            self.mix[0][k0..k1].fill(0.0);
            self.mix[1][k0..k1].fill(0.0);
            // ── Phase 1: notes, envelopes and the schedulers, a frame at a time ──
            let fade = steal_frames(self.rate);
            // The device's own clock at the tick's frame 0.
            let tick_start = self.clock - k0 as u64;
            for k in k0..k1 {
                let frame = at + (k - k0);
                while next < notes.len() && notes[next].frame as usize <= frame {
                    self.hear(notes, next, k);
                    next += 1;
                }
                let Self {
                    voices,
                    grains,
                    levels,
                    amp_rates,
                    env_rates,
                    cap,
                    counts,
                    tier,
                    ..
                } = self;
                for (slot, voice) in voices.iter_mut().enumerate() {
                    if !voice.live {
                        levels[slot][k] = 0.0;
                        continue;
                    }
                    let mut amplitude = voice.amp.advance(amp_rates);
                    voice.envelopes[0].advance(&env_rates[0]);
                    voice.envelopes[1].advance(&env_rates[1]);
                    if voice.dying > 0 {
                        #[allow(clippy::cast_precision_loss)]
                        let left = voice.dying as f32 / fade as f32;
                        amplitude *= left;
                        voice.dying -= 1;
                        if voice.dying == 0 {
                            voice.live = false;
                        }
                    }
                    if voice.amp.is_over() {
                        voice.live = false;
                    }
                    levels[slot][k] = amplitude;
                    voice.age += 1;
                    if !voice.live {
                        continue;
                    }
                    for index in 0..LAYERS {
                        if voice.interval[index] <= 0.0 {
                            continue;
                        }
                        voice.until[index] -= 1.0;
                        if voice.until[index] <= 0.0 {
                            let wander = voice.jitter[index] * voice.dice[index].bipolar();
                            voice.until[index] += (voice.interval[index] * (1.0 + wander)).max(1.0);
                            let now = tick_start + k as u64;
                            sow(grains, *cap, counts, voice, slot, index, (k, now), *tier);
                        }
                    }
                }
            }
            // ── Phase 2: every grain, over the piece ─────────────────────────
            {
                let Self {
                    voices,
                    grains,
                    levels,
                    mix,
                    own,
                    factory,
                    windows,
                    sinc,
                    window,
                    ..
                } = self;
                let mut layers: [Option<&LayerData>; LAYERS] = [None; LAYERS];
                for (index, slot) in layers.iter_mut().enumerate() {
                    *slot = own[index].as_deref().or_else(|| {
                        factory
                            .as_ref()
                            .and_then(|set| set.layers[index].as_deref())
                    });
                }
                let (windows, sinc): (&Windows, &Sinc) = (windows, sinc);
                for grain in grains.iter_mut() {
                    // ⚠ A grain whose voice was struck again this piece belongs to nobody now.
                    if grain.done {
                        continue;
                    }
                    let voice = &voices[usize::from(grain.voice)];
                    let Some(data) = layers[usize::from(grain.layer)] else {
                        grain.done = true;
                        continue;
                    };
                    let (left, right) = data.lanes(usize::from(grain.level));
                    let shape = windows.row(*window);
                    let ramp = voice.gain[usize::from(grain.layer)];
                    let level_frames = &levels[usize::from(grain.voice)];
                    let from = usize::from(grain.born).max(k0);
                    let span = (from, k1);
                    // ⛔ One loop per tier, each over the level's own slices.
                    match grain.tier {
                        Tier::Draft => render(grain, span, shape, level_frames, ramp, mix, |at| {
                            read_linear(left, right, at)
                        }),
                        Tier::Normal => render(grain, span, shape, level_frames, ramp, mix, |at| {
                            read_hermite(left, right, at)
                        }),
                        Tier::High => render(grain, span, shape, level_frames, ramp, mix, |at| {
                            read_sinc(sinc, left, right, at)
                        }),
                    }
                    // ⚠ A released voice's grains are NOT ended here, at the piece's end (the
                    // host's block edge): they sound silence until the next tick ends them.
                }
                grains.retain(|grain| !grain.done);
            }
            // ── Phase 3: the cracks, the level, and out ──────────────────────
            for voice in self.voices.iter_mut().filter(|voice| voice.crack_left > 0) {
                for k in k0..k1 {
                    if voice.crack_left == 0 {
                        break;
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let noise = (f64::from(voice.crack_level) * voice.crack.bipolar()) as f32;
                    self.mix[0][k] += noise;
                    self.mix[1][k] += noise;
                    voice.crack_level *= 0.996;
                    voice.crack_left -= 1;
                }
            }
            let [left, right] = &mut block.lanes;
            for k in k0..k1 {
                let gain = self.output.advance();
                let frame = at + (k - k0);
                left[frame] = f64::from(self.mix[0][k]) * gain;
                right[frame] = f64::from(self.mix[1][k]) * gain;
            }
            self.clock += piece as u64;
            at += piece;
        }
        // ⚠ A note past the block's last frame is heard at its end rather than lost.
        while next < notes.len() {
            #[allow(clippy::cast_possible_truncation)]
            let k = ((self.clock + TICK as u64 - 1) % TICK as u64) as usize;
            self.hear(notes, next, k);
            next += 1;
        }
    }
}

/// ⛔⛔ **THE COLUMN AS THE PANEL SETS IT** — what the face draws: each layer's place, what
/// erosion has worn from it, where the drill is and what each layer weighs there. ⚠ The very
/// functions a voice is solved with ([`strata`]), at the controls as they stand (no note, no
/// matrix) and `seconds` (or `beats`) into the erosion clock.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Each layer's thickness, unworn — `0` for a slot with nothing on it.
    pub thickness: [f64; LAYERS],
    /// What erosion has worn from each.
    pub worn: [f64; LAYERS],
    /// The column's height, unworn.
    pub whole: f64,
    /// The column's height, worn.
    pub total: f64,
    /// ⛔ Where the drill is, in the WORN column's units, `0 ..= total`.
    pub drill: f64,
    /// Each layer's weight there.
    pub weights: [f64; LAYERS],
}

/// ⛔ **[`Section`] for `values` (every control, in panel order)**, the slots in `present`
/// holding a sample, `seconds` (Free, Per Note) or `beats` (Sync) into the clock.
#[must_use]
pub fn section(values: &[f64], present: [bool; LAYERS], seconds: f64, beats: f64) -> Section {
    let get = |index: usize| {
        values
            .get(index)
            .copied()
            .map_or(c::PARAMS[index].default, |v| c::PARAMS[index].clamp(v))
    };
    let mut thickness = [0.0; LAYERS];
    let mut hardness = [1.0; LAYERS];
    for index in 0..LAYERS {
        thickness[index] = if present[index] {
            get(layer(index, c::L_THICKNESS))
        } else {
            0.0
        };
        hardness[index] = get(layer(index, c::L_HARDNESS));
    }
    let whole: f64 = thickness.iter().sum();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let clock = get(c::EROSION_CLOCK).round() as usize;
    let share = match clock {
        1 => beats / 4.0 / get(c::EROSION_BARS).max(1.0),
        _ => seconds / get(c::EROSION_TIME).max(1.0),
    };
    let worn = strata::eroded(
        &thickness,
        &hardness,
        &present,
        get(c::EROSION) / 100.0 * share * whole,
    );
    let column = Column::of(&thickness, &worn, &present);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let shape = Shape {
        drill: get(c::DRILL) / 100.0,
        uplift: get(c::UPLIFT) / 100.0 + get(c::UPLIFT_RATE) / 100.0 * seconds,
        fold: get(c::FOLD) / 100.0,
        fold_count: get(c::FOLD_COUNT).round() as u32,
        fault: get(c::FAULT) / 100.0,
        throw: get(c::THROW) / 100.0,
        kernel: Kernel::from_index(get(c::KERNEL).round() as usize),
        width: get(c::KERNEL_WIDTH) / 100.0,
        sharpness: get(c::SHARPNESS) / 100.0,
        normalise: Normalise::from_index(get(c::NORMALISE).round() as usize),
    };
    let drill = strata::coordinate(&shape, column.total);
    Section {
        thickness,
        worn,
        whole,
        total: column.total,
        drill,
        weights: strata::weights(&column, drill, &shape),
    }
}

/// ⛔ **What a sample of `frames` frames costs the budget**, in bytes — its two lanes and
/// every mip level, exactly as [`grain::LayerData::bytes`] counts it, from the length alone.
#[must_use]
pub fn bytes_for(frames: u64) -> u64 {
    let mut lanes = frames;
    let mut level = frames;
    for _ in 0..MIPS {
        level = level.div_ceil(2);
        lanes += level;
    }
    lanes * 2 * core::mem::size_of::<f32>() as u64
}

#[cfg(test)]
mod tests;
