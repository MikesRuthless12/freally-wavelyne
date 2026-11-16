//! ⛔⛔⛔ **WAVELYNE STORM — A STORM DRAWN ON A MAP AND PLAYED** — Phase M9, TASK-467–469 (PRD
//! FR-143; TASK-460's answers: stereo only, its three layers a render option).
//!
//! Rain, thunder and wind from their physics, on one map, so they agree:
//!
//! - **Rain** — each zone's drops arrive as a Poisson process at the Marshall–Palmer flux of the
//!   rain rate, each drop's size drawn from the distribution and its speed from Gunn–Kinzer; it
//!   strikes its zone's surface (eight impact models), traps a Minnaert bubble on water, and
//!   reaches the listener late by its distance. The drops a tier cannot ring live are the same
//!   physics cached ([`surfaces::Kernels`]).
//! - **Thunder** — a drawn bolt's channel ([`map::channel`]) is cut into segments; a strike makes
//!   each segment burst when its sound has crossed the air to the listener (`r/c`, the
//!   temperature's speed of sound), each filtered by ISO 9613-1's absorption over its own
//!   distance: the branches crackle, the trunk rumbles, the terrain echoes.
//! - **Wind** — turbulence tilted toward −5/3, gusts (an Ornstein–Uhlenbeck process), two Aeolian
//!   whistles; it slants the rain toward the downwind side.
//!
//! ## ⛔ Played (TASK-468)
//!
//! - A key at or above **Split** runs the weather while it is held — the rain and wind come in,
//!   and go out over **Release** when the last is let go — and lets one drop fall at its pitch
//!   (a bubble tuned to the note, velocity its size).
//! - A key below Split **strikes a bolt**: its pitch class picks one of the four, its velocity the
//!   energy; the flash is now and the thunder is as late as the bolt is far.
//! - **CC 1** adds Storm on top of the knob (the wheel at rest adds nothing); **CC 11** scales the
//!   rain (at rest at 127, full); **CC 74** moves the wind either side of its centre, 64; the
//!   **pitch wheel** moves the listener from the storm — two semitones of bend halve or double
//!   the distance, and the thunder's delay with it.
//! - **Output** is the render option: the full storm, or one of its three layers alone — rain,
//!   thunder, wind — each rendered from the SAME simulation, so the three sum to the full storm.
//!
//! ## ⛔ Nothing loops and no sample is used
//!
//! Every drop is drawn when it lands, from the device's seed; no buffer is ever read twice from
//! the start.
//!
//! ## ⚠ The audio thread
//!
//! `prepare` builds every table of all three tiers (the far field's cached strikes, the channel's
//! segments) and every pool at the largest tier's size, so a tier change is a number, never a
//! table built or a byte allocated (TASK-469). `set_param` and `load_state` are off the audio
//! thread for an instrument (the rack's rule); `process` allocates nothing, locks nothing and
//! waits for nothing. ⚠ Every event is scheduled sample by sample on the device's own clock, and
//! every voice's end is known when it starts, so the output does not depend on how the host splits
//! the stream.

pub mod map;
pub mod physics;
pub mod presets;
pub mod surfaces;

use core::f64::consts::{SQRT_2, TAU};

use crate::device::{Block, DeviceSpec, Expression, NoteMessage, StockDevice};
use crate::level;
use crate::rng::{self, Stream};

use super::{Params, Smoothed};
use map::{Segment, StormMap, Surface};
use surfaces::{Kernels, MAX_MODES};

/// ⛔ **The controls, by index**, in panel order — each held to the registry by
/// `the_control_indices_name_the_controls_they_say`.
pub mod controls {
    /// The Rain macro, %.
    pub const RAIN: usize = 0;
    /// The Storm macro, %.
    pub const STORM: usize = 1;
    /// How the Storm macro builds.
    pub const STORM_CURVE: usize = 2;
    /// The drop-size bias, %.
    pub const DROP_SIZE: usize = 3;
    /// How often a drop on water traps a bubble, and how loud it rings, %.
    pub const BUBBLES: usize = 4;
    /// The key the bubbles are tuned to.
    pub const ROOT: usize = 5;
    /// Its scale.
    pub const SCALE: usize = 6;
    /// How far the bubbles are pulled onto the scale, %.
    pub const KEY_SNAP: usize = 7;
    /// The wind, %.
    pub const WIND: usize = 8;
    /// Where it blows from, degrees.
    pub const DIRECTION: usize = 9;
    /// How much it gusts, %.
    pub const GUST: usize = 10;
    /// Its whistle, %.
    pub const WHISTLE: usize = 11;
    /// Strikes a minute while the weather runs.
    pub const FLASH_RATE: usize = 12;
    /// The storm's distance, % of the map's.
    pub const DISTANCE: usize = 13;
    /// The trunk's rumble, %.
    pub const RUMBLE: usize = 14;
    /// The branches' crackle, %.
    pub const CRACKLE: usize = 15;
    /// How many strokes a strike has.
    pub const STROKES: usize = 16;
    /// The terrain's echo, %.
    pub const ECHO: usize = 17;
    /// The air's temperature, °C.
    pub const TEMPERATURE: usize = 18;
    /// Its humidity, %.
    pub const HUMIDITY: usize = 19;
    /// The key below which a note strikes.
    pub const SPLIT: usize = 20;
    /// What is rendered: the storm, or one layer.
    pub const LAYER: usize = 21;
    /// Draft, Normal or Ultra.
    pub const QUALITY: usize = 22;
    /// How long the weather takes to stop, s.
    pub const RELEASE: usize = 23;
    /// The stereo width, %.
    pub const WIDTH: usize = 24;
    /// The seed every drop and strike is drawn from.
    pub const SEED: usize = 25;
    /// The output level, dB.
    pub const LEVEL: usize = 26;
}

/// ⛔ **What Output renders**: the storm, or one of its three layers alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// All three.
    Full,
    /// Rain alone.
    Rain,
    /// Thunder alone.
    Thunder,
    /// Wind alone.
    Wind,
}

impl Layer {
    /// The three a full storm is the sum of, in Output's order after Full.
    pub const STEMS: [Self; 3] = [Self::Rain, Self::Thunder, Self::Wind];

    /// Its place in Output's choices.
    #[must_use]
    pub const fn choice(self) -> f64 {
        match self {
            Self::Full => 0.0,
            Self::Rain => 1.0,
            Self::Thunder => 2.0,
            Self::Wind => 3.0,
        }
    }

    /// What a choice index means.
    #[must_use]
    pub const fn from_choice(index: usize) -> Self {
        match index {
            1 => Self::Rain,
            2 => Self::Thunder,
            3 => Self::Wind,
            _ => Self::Full,
        }
    }

    /// Its name, as a stem file is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Full => "Storm",
            Self::Rain => "Rain",
            Self::Thunder => "Thunder",
            Self::Wind => "Wind",
        }
    }
}

/// ⛔⛔ **A QUALITY TIER** — TASK-469 (the plan's FR-025): how much of the storm rings live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    /// Its name.
    pub name: &'static str,
    /// Drops ringing live, through their modes.
    pub drop_voices: usize,
    /// The most modes a live drop rings.
    pub modes: usize,
    /// Far-field drops, struck from the cache.
    pub kernel_voices: usize,
    /// How many of each cached strike's places are used.
    pub kernel_variants: usize,
    /// Bubbles ringing at once.
    pub bubbles: usize,
    /// Thunder bursts at once.
    pub bursts: usize,
    /// The channel's segment length, metres.
    pub segment_m: f64,
    /// The most segments a bolt is cut into.
    pub max_segments: usize,
    /// Terrain echoes per rumble.
    pub echoes: usize,
    /// One-poles in each burst's air filter.
    pub air_stages: usize,
    /// Whether the wind whistles.
    pub whistle: bool,
}

/// ⛔ **Draft, Normal and Ultra.**
pub const TIERS: [Tier; 3] = [
    Tier {
        name: "Draft",
        drop_voices: 12,
        modes: 4,
        kernel_voices: 64,
        kernel_variants: 2,
        bubbles: 12,
        bursts: 24,
        segment_m: 80.0,
        max_segments: 160,
        echoes: 0,
        air_stages: 1,
        whistle: false,
    },
    Tier {
        name: "Normal",
        drop_voices: 32,
        modes: 8,
        kernel_voices: 192,
        kernel_variants: 4,
        bubbles: 24,
        bursts: 80,
        segment_m: 30.0,
        max_segments: 480,
        echoes: 1,
        air_stages: 2,
        whistle: true,
    },
    Tier {
        name: "Ultra",
        drop_voices: 64,
        modes: 12,
        kernel_voices: 320,
        kernel_variants: 8,
        bubbles: 48,
        bursts: 128,
        segment_m: 12.0,
        max_segments: 1_200,
        echoes: 2,
        air_stages: 3,
        whistle: true,
    },
];

/// The largest tier: what every pool is sized to.
const ULTRA: Tier = TIERS[2];

/// ⛔ The share of a zone's real drops the storm models as events — so a 100 % downpour over the
/// default map is several thousand drops a second, not a hundred thousand.
const CATCH: f64 = 0.01;

/// How often the derived figures (rates, the wind's speed) are worked out, in samples.
const DERIVE_EVERY: u64 = 32;

/// How many distances the air's absorption is tabled at.
const AIR_BUCKETS: usize = 64;
/// The nearest distance tabled, metres.
const AIR_NEAR_M: f64 = 10.0;
/// The farthest, metres.
const AIR_FAR_M: f64 = 20_000.0;

/// The most strikes in flight at once.
const STRIKES: usize = 8;

/// ⛔ A bubble's chirp, `ξ`: its pitch rises by `ξ·β·t` as it rings (van den Doel).
const CHIRP: f64 = 0.1;

/// The thunder's level, calibrated so the heaviest close strike stays inside full scale.
const THUNDER_LEVEL: f64 = 0.12;

/// The rain's level per drop, calibrated the same way.
const RAIN_LEVEL: f64 = 0.45;

/// The scales the bubbles can be tuned to, as pitch classes over the root.
const SCALES: [&[u8]; 7] = [
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 4, 7, 9],
    &[0, 3, 5, 7, 10],
    &[0, 2, 3, 5, 7, 9, 10],
    &[0, 2, 4, 6, 8, 10],
];

/// ⛔ **An inhomogeneous Poisson process at sample resolution** — time rescaling: a target drawn
/// from Exp(1), and each sample's expected count added until it is reached. Exact for a rate that
/// moves, and the same however the stream is split.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hazard {
    /// The expected count so far.
    pub acc: f64,
    /// The count at which the next event arrives.
    pub target: f64,
}

impl Hazard {
    /// A fresh process whose first target is drawn from `stream`.
    #[must_use]
    pub fn new(stream: &mut Stream) -> Self {
        Self {
            acc: 0.0,
            target: physics::exponential(stream.unit()),
        }
    }

    /// ⛔ **One sample at `per_sample` expected events**: answers whether one arrives now (call
    /// again for a second in the same sample).
    pub fn fire(&mut self, stream: &mut Stream) -> bool {
        if self.acc >= self.target {
            self.acc -= self.target;
            self.target = physics::exponential(stream.unit());
            return true;
        }
        false
    }

    /// Adds a sample's expected count.
    pub fn add(&mut self, per_sample: f64) {
        self.acc += per_sample;
    }
}

/// ⛔ A zone, as the engine plays it: where it is from the listener and how it rings.
#[derive(Clone, Copy, Debug)]
struct ZoneRow {
    surface: Surface,
    azimuth_pan: f64,
    spread: f64,
    delay: u64,
    area: f64,
    gain: f64,
    air: f64,
    ratios: [f64; MAX_MODES],
    modes: usize,
}

impl Default for ZoneRow {
    fn default() -> Self {
        Self {
            surface: Surface::Concrete,
            azimuth_pan: 0.0,
            spread: 0.0,
            delay: 0,
            area: 0.0,
            gain: 0.0,
            air: 1.0,
            ratios: [0.0; MAX_MODES],
            modes: 0,
        }
    }
}

/// ⛔ One segment of a bolt, as a strike emits it: its distance from the listener and its place.
#[derive(Clone, Copy, Debug, Default)]
struct SegmentRow {
    distance: f64,
    pan: f64,
    weight: f64,
    order: u8,
}

/// ⛔ **A pool's slots**: which are ringing, when each began and ends, and where the next claim
/// looks — what every pool below shares.
#[derive(Clone, Debug, Default)]
struct Slots {
    active: Vec<bool>,
    start: Vec<u64>,
    end: Vec<u64>,
    cursor: usize,
    next_free: u64,
}

impl Slots {
    fn with(cap: usize) -> Self {
        Self {
            active: vec![false; cap],
            start: vec![0; cap],
            end: vec![0; cap],
            cursor: 0,
            next_free: 0,
        }
    }

    /// ⛔ **A free slot among the first `cap` at `now`**, round robin — or none, and then the
    /// soonest any will be free, so the next draws before it do not look. ⚠ Free means its voice
    /// has ended: known when it began, so the choice does not depend on the block.
    fn claim(&mut self, cap: usize, now: u64) -> Option<usize> {
        let cap = cap.min(self.active.len()).min(self.end.len());
        if cap == 0 || now < self.next_free {
            return None;
        }
        let mut soonest = u64::MAX;
        for step in 0..cap {
            let slot = (self.cursor + step) % cap;
            if !self.active[slot] || self.end[slot] <= now {
                self.cursor = (slot + 1) % cap;
                return Some(slot);
            }
            soonest = soonest.min(self.end[slot]);
        }
        self.next_free = soonest;
        None
    }

    /// `slot` ringing from `start` until `end`.
    fn begin(&mut self, slot: usize, start: u64, end: u64) {
        self.active[slot] = true;
        self.start[slot] = start;
        self.end[slot] = end;
    }

    /// ⛔ **How far into its voice `slot` is at `now`** — `None` while it is silent or yet to
    /// begin; a voice that has reached its end is let go here.
    #[inline]
    fn sounding(&mut self, slot: usize, now: u64) -> Option<u64> {
        if !self.active[slot] {
            return None;
        }
        if now >= self.end[slot] {
            self.active[slot] = false;
            return None;
        }
        now.checked_sub(self.start[slot])
    }

    /// Whether any slot is ringing.
    fn any(&self) -> bool {
        self.active.iter().any(|active| *active)
    }

    /// ⚠ Every slot from `cap` on stopped, and the next claim looking from the top. Nothing
    /// allocated.
    fn stop_from(&mut self, cap: usize) {
        for active in self.active.iter_mut().skip(cap) {
            *active = false;
        }
        self.cursor = 0;
        self.next_free = 0;
    }
}

/// ⛔ The live drops: a pool of modal voices, struct-of-arrays.
#[derive(Clone, Debug, Default)]
struct Drops {
    slots: Slots,
    zone: Vec<u8>,
    pan: Vec<(f64, f64)>,
    pulse: Vec<u32>,
    pulse_amp: Vec<f64>,
    click: Vec<u32>,
    click_amp: Vec<f64>,
    key: Vec<u64>,
    modes: Vec<u8>,
    /// Each mode's state and pole, real and imaginary, struct-of-arrays so a voice's modes
    /// run as one loop the processor can widen.
    sr: Vec<f64>,
    si: Vec<f64>,
    pr: Vec<f64>,
    pi: Vec<f64>,
    gains: Vec<f64>,
}

impl Drops {
    fn with(cap: usize) -> Self {
        Self {
            slots: Slots::with(cap),
            zone: vec![0; cap],
            pan: vec![(0.0, 0.0); cap],
            pulse: vec![1; cap],
            pulse_amp: vec![0.0; cap],
            click: vec![1; cap],
            click_amp: vec![0.0; cap],
            key: vec![0; cap],
            modes: vec![0; cap],
            sr: vec![0.0; cap * MAX_MODES],
            si: vec![0.0; cap * MAX_MODES],
            pr: vec![0.0; cap * MAX_MODES],
            pi: vec![0.0; cap * MAX_MODES],
            gains: vec![0.0; cap * MAX_MODES],
        }
    }
}

/// ⛔ The far field: cached strikes struck as events.
#[derive(Clone, Debug, Default)]
struct Far {
    slots: Slots,
    /// Where it is reading in the cache, and where it stops.
    pos: Vec<usize>,
    stop: Vec<usize>,
    zone: Vec<u8>,
    gain: Vec<(f64, f64)>,
}

impl Far {
    fn with(cap: usize) -> Self {
        Self {
            slots: Slots::with(cap),
            pos: vec![0; cap],
            stop: vec![0; cap],
            zone: vec![0; cap],
            gain: vec![(0.0, 0.0); cap],
        }
    }
}

/// ⛔ Minnaert bubbles, each a chirping, decaying phasor.
#[derive(Clone, Debug, Default)]
struct Bubbles {
    slots: Slots,
    zone: Vec<u8>,
    gain: Vec<(f64, f64)>,
    z: Vec<(f64, f64)>,
    w: Vec<(f64, f64)>,
    u: Vec<(f64, f64)>,
    decay: Vec<f64>,
}

impl Bubbles {
    fn with(cap: usize) -> Self {
        Self {
            slots: Slots::with(cap),
            zone: vec![0; cap],
            gain: vec![(0.0, 0.0); cap],
            z: vec![(0.0, 0.0); cap],
            w: vec![(1.0, 0.0); cap],
            u: vec![(1.0, 0.0); cap],
            decay: vec![0.0; cap],
        }
    }
}

/// ⛔ Thunder's bursts: one per segment heard, rumble or crackle.
#[derive(Clone, Debug, Default)]
struct Bursts {
    slots: Slots,
    crackle: Vec<bool>,
    gain: Vec<(f64, f64)>,
    attack: Vec<u32>,
    env: Vec<f64>,
    decay: Vec<f64>,
    crack: Vec<u32>,
    tone: Vec<f64>,
    tone_state: Vec<f64>,
    air: Vec<f64>,
    air_state: Vec<[f64; 3]>,
    /// Each burst's own noise (xorshift64*), from its segment's key.
    noise: Vec<u64>,
}

impl Bursts {
    fn with(cap: usize) -> Self {
        Self {
            slots: Slots::with(cap),
            crackle: vec![false; cap],
            gain: vec![(0.0, 0.0); cap],
            attack: vec![1; cap],
            env: vec![0.0; cap],
            decay: vec![0.0; cap],
            crack: vec![0; cap],
            tone: vec![0.0; cap],
            tone_state: vec![0.0; cap],
            air: vec![1.0; cap],
            air_state: vec![[0.0; 3]; cap],
            noise: vec![1; cap],
        }
    }
}

/// ⛔ A strike in flight: a bolt's segments emitted as their sound arrives.
#[derive(Clone, Copy, Debug, Default)]
struct Strike {
    active: bool,
    bolt: usize,
    start: u64,
    energy: f64,
    next: usize,
    serial: u64,
}

/// ⛔ One side of the wind.
#[derive(Clone, Copy, Debug, Default)]
struct WindLane {
    pink: [f64; 7],
    low: f64,
}

/// ⛔ A two-pole band-pass, the whistle's.
#[derive(Clone, Copy, Debug, Default)]
struct Resonator {
    a1: f64,
    a2: f64,
    gain: f64,
    y1: f64,
    y2: f64,
}

impl Resonator {
    fn tune(&mut self, hz: f64, q: f64, sample_rate: f64) {
        let w = TAU * hz.clamp(20.0, 0.45 * sample_rate) / sample_rate;
        let r = (-w / (2.0 * q)).exp();
        self.a1 = 2.0 * r * w.cos();
        self.a2 = -r * r;
        self.gain = 1.0 - r;
    }

    fn tick(&mut self, x: f64) -> f64 {
        let y = self.gain * x + self.a1 * self.y1 + self.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// ⛔ The figures worked out every [`DERIVE_EVERY`] samples from the smoothed controls.
#[derive(Clone, Copy, Debug, Default)]
struct Derived {
    zone_rate: [f64; map::MAX_ZONES],
    lambda: f64,
    rain_on: bool,
    wind_amp: f64,
    wind_speed: f64,
    drift: f64,
    flash_per_sample: f64,
    distance: f64,
    gust_from: f64,
    gust_to: f64,
    wind_low: f64,
}

/// ⛔⛔ **WAVELYNE STORM.**
pub struct Storm {
    params: Params,
    rate: f64,
    clock: u64,
    map: StormMap,
    zones: [ZoneRow; map::MAX_ZONES],
    zone_count: usize,
    /// Each bolt's segments at each tier, nearest first.
    bolts: Vec<[Vec<SegmentRow>; 3]>,
    kernels: Kernels,
    air_f6: [f64; AIR_BUCKETS],
    drops: Drops,
    far: Far,
    bubbles: Bubbles,
    bursts: Bursts,
    strikes: [Strike; STRIKES],
    strike_serial: u64,
    hazards: [Hazard; map::MAX_ZONES],
    flash: Hazard,
    /// How many drops have landed since the start — the rain's count, for its tests.
    landed: u64,
    held: [bool; 128],
    held_count: u32,
    gate: f64,
    derived: Derived,
    zone_low: [[f64; 2]; map::MAX_ZONES],
    wind: [WindLane; 2],
    whistle: [Resonator; 2],
    gust: f64,
    rain_stream: Stream,
    flash_stream: Stream,
    wind_stream: [Stream; 2],
    gust_stream: Stream,
    rain: Smoothed,
    storm: Smoothed,
    wind_knob: Smoothed,
    level: Smoothed,
    width: Smoothed,
    cc1: Smoothed,
    cc11: Smoothed,
    cc74: Smoothed,
    bend: Smoothed,
    /// The tier Quality names, kept so a sample never looks it up.
    tier_now: Tier,
}

impl Storm {
    /// A storm at its defaults over the default map. ⚠ Sized by `prepare`.
    #[must_use]
    pub fn new(spec: &'static DeviceSpec) -> Self {
        let params = Params::new(spec);
        let mut storm = Self {
            rain: Smoothed::seconds(0.0, 0.05),
            storm: Smoothed::seconds(0.0, 0.05),
            wind_knob: Smoothed::seconds(0.0, 0.05),
            level: Smoothed::glide(1.0),
            width: Smoothed::glide(1.0),
            cc1: Smoothed::seconds(0.0, 0.02),
            cc11: Smoothed::seconds(1.0, 0.02),
            cc74: Smoothed::seconds(0.0, 0.02),
            bend: Smoothed::seconds(1.0, 0.03),
            params,
            rate: 48_000.0,
            clock: 0,
            map: StormMap::default(),
            zones: [ZoneRow::default(); map::MAX_ZONES],
            zone_count: 0,
            bolts: Vec::new(),
            kernels: Kernels::default(),
            air_f6: [20_000.0; AIR_BUCKETS],
            drops: Drops::default(),
            far: Far::default(),
            bubbles: Bubbles::default(),
            bursts: Bursts::default(),
            strikes: [Strike::default(); STRIKES],
            strike_serial: 0,
            hazards: [Hazard::default(); map::MAX_ZONES],
            flash: Hazard::default(),
            landed: 0,
            held: [false; 128],
            held_count: 0,
            gate: 0.0,
            derived: Derived::default(),
            zone_low: [[0.0; 2]; map::MAX_ZONES],
            wind: [WindLane::default(); 2],
            whistle: [Resonator::default(); 2],
            gust: 1.0,
            rain_stream: rng::stream(0, "storm/rain"),
            flash_stream: rng::stream(0, "storm/flash"),
            wind_stream: [
                rng::stream(0, "storm/wind/l"),
                rng::stream(0, "storm/wind/r"),
            ],
            gust_stream: rng::stream(0, "storm/gust"),
            tier_now: TIERS[1],
        };
        storm.tier_now = storm.tier_from_params();
        storm.aim();
        storm
    }

    /// ⛔ **The map it plays.**
    #[must_use]
    pub const fn map(&self) -> &StormMap {
        &self.map
    }

    /// The tier its Quality control names.
    const fn tier(&self) -> Tier {
        self.tier_now
    }

    /// The tier, read from the control.
    fn tier_from_params(&self) -> Tier {
        TIERS[self.tier_index()]
    }

    /// The tier's index.
    fn tier_index(&self) -> usize {
        self.params.index_at(controls::QUALITY).min(TIERS.len() - 1)
    }

    /// The seed every drop and strike is drawn from.
    fn seed(&self) -> u64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let seed = self.params.get(controls::SEED).round().max(0.0) as u64;
        seed
    }

    /// Every smoothed control aimed at its knob.
    fn aim(&mut self) {
        let p = &self.params;
        self.rain.set(p.get(controls::RAIN) / 100.0);
        self.storm.set(p.get(controls::STORM) / 100.0);
        self.wind_knob.set(p.get(controls::WIND) / 100.0);
        self.level.set(level::from_db(p.get(controls::LEVEL)));
        self.width.set(p.get(controls::WIDTH) / 100.0);
    }

    /// ⛔ The seed's streams, from the start. ⚠ Off the audio thread: hashes a domain.
    fn seed_streams(&mut self) {
        let seed = self.seed();
        self.rain_stream = rng::stream(seed, "storm/rain");
        self.flash_stream = rng::stream(seed, "storm/flash");
        self.wind_stream = [
            rng::stream(seed, "storm/wind/l"),
            rng::stream(seed, "storm/wind/r"),
        ];
        self.gust_stream = rng::stream(seed, "storm/gust");
        for hazard in &mut self.hazards {
            *hazard = Hazard::new(&mut self.rain_stream);
        }
        self.flash = Hazard::new(&mut self.flash_stream);
    }

    /// The air the thunder crosses, from the controls.
    fn air(&self) -> physics::Air {
        physics::Air {
            temp_c: self.params.get(controls::TEMPERATURE),
            humidity_pct: self.params.get(controls::HUMIDITY),
            pressure_kpa: 101.325,
        }
    }

    /// ⛔ **The air's table**: the 6-dB frequency at each tabled distance. ⚠ A fixed array,
    /// nothing allocated.
    fn table_air(&mut self) {
        let air = self.air();
        for (bucket, slot) in self.air_f6.iter_mut().enumerate() {
            *slot = physics::frequency_absorbed_by(6.0, bucket_distance(bucket), air);
        }
    }

    /// ⛔ **The map as the engine plays it** — each zone's distance, place and modes, each bolt's
    /// segments at all three tiers, nearest first. ⚠ Off the audio thread.
    fn lay_out(&mut self) {
        let listener = self.map.listener;
        let c = physics::speed_of_sound(self.params.get(controls::TEMPERATURE));
        let seed = self.seed();
        self.zone_count = self.map.zones.len().min(map::MAX_ZONES);
        let air = self.air();
        for (index, zone) in self.map.zones.iter().take(map::MAX_ZONES).enumerate() {
            let (dx, dy) = (zone.x - listener.x, zone.y - listener.y);
            let distance = dx.hypot(dy).hypot(listener.height).max(0.5);
            let azimuth = dx.atan2(dy);
            let mut ratios = [0.0; MAX_MODES];
            let modes = surfaces::ratios(zone.surface, &mut ratios)
                .min(surfaces::model(zone.surface).modes);
            // ⚠ A roof is one roof: its modes drawn once, from the seed and the zone.
            let mut detune = rng::stream(seed ^ ((index as u64) << 8), "storm/zone");
            for ratio in ratios.iter_mut().take(modes).skip(1) {
                *ratio *= 1.0 + 0.02 * detune.bipolar();
            }
            let f6 = physics::frequency_absorbed_by(6.0, distance, air);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let delay = (distance / c * self.rate).round() as u64;
            self.zones[index] = ZoneRow {
                surface: zone.surface,
                azimuth_pan: azimuth.sin(),
                spread: (zone.radius / distance).min(1.0),
                delay,
                area: core::f64::consts::PI * zone.radius * zone.radius,
                gain: level::from_db(zone.gain_db) / distance.max(1.0),
                air: physics::one_pole(physics::cascade_pole_hz(f6, 1), self.rate),
                ratios,
                modes,
            };
        }
        let bolts = self.map.bolts.len().min(map::MAX_BOLTS);
        for (index, bolt) in self.map.bolts.iter().take(bolts).enumerate() {
            let paths = map::channel(bolt);
            for (tier_index, tier) in TIERS.iter().enumerate() {
                let rows = &mut self.bolts[index][tier_index];
                rows.clear();
                for segment in map::segments(&paths, bolt.seed, tier.segment_m, tier.max_segments) {
                    rows.push(row_for(segment, listener, bolt.energy));
                }
                rows.sort_by(|a, b| a.distance.total_cmp(&b.distance));
            }
        }
        for rows in self.bolts.iter_mut().skip(bolts) {
            for tier in rows.iter_mut() {
                tier.clear();
            }
        }
    }

    /// ⛔ **The figures every [`DERIVE_EVERY`] samples**: the rain's rate per zone, the drops'
    /// size distribution, the wind and the flash rate, from the smoothed macros and the wheels.
    fn derive(&mut self) {
        let p = &self.params;
        let storm = curve(
            p.index_at(controls::STORM_CURVE),
            (self.storm.now() + self.cc1.now()).clamp(0.0, 1.0),
        );
        // ⛔ The weather's gate scales the RAIN RATE, so a shower that stops does as rain does:
        // fewer drops, and (Marshall–Palmer) smaller ones.
        let rain = ((self.rain.now() + storm * (1.0 - self.rain.now()) * 0.8)
            * self.cc11.now()
            * self.gate)
            .clamp(0.0, 1.0);
        let wind = (self.wind_knob.now()
            + storm * (1.0 - self.wind_knob.now()) * 0.7
            + 0.5 * self.cc74.now())
        .clamp(0.0, 1.0);
        // ⚠ Cubed: 1 % is a drip or two a minute, 40 % moderate rain, 100 % a 200 mm/h cloudburst.
        let rate_mm_h = if rain > 0.0 {
            200.0 * rain.powi(3)
        } else {
            0.0
        };
        let flux = physics::drop_flux(rate_mm_h);
        let bias = p.get(controls::DROP_SIZE) / 100.0;
        self.derived.lambda = physics::mp_lambda(rate_mm_h.max(0.01)) * 2f64.powf(-bias);
        self.derived.rain_on = flux > 0.0;
        for (index, zone) in self.zones.iter().take(self.zone_count).enumerate() {
            self.derived.zone_rate[index] = flux * zone.area * CATCH / self.rate;
        }
        self.derived.wind_speed = 30.0 * wind;
        self.derived.wind_low = physics::one_pole(150.0 + 750.0 * wind, self.rate);
        self.derived.wind_amp = 0.08 * wind.powf(1.5);
        let from = p.get(controls::DIRECTION).to_radians();
        self.derived.drift = -from.sin() * wind * 0.35;
        let flashes = p.get(controls::FLASH_RATE) + 12.0 * storm;
        self.derived.flash_per_sample = flashes / 60.0 / self.rate;
        self.derived.distance =
            (p.get(controls::DISTANCE) / 100.0) * (1.0 - 0.7 * storm) * self.bend.now();
    }

    /// ⛔ **A drop lands on `zone`** — drawn from the distribution, rung live if a voice is free,
    /// else struck from the cache; and on water, perhaps a bubble.
    fn drop_on(&mut self, zone: usize) {
        let row = self.zones[zone];
        let tier = self.tier();
        self.landed += 1;
        let now = self.clock;
        let live = self.drops.slots.claim(tier.drop_voices, now);
        let far = if live.is_none() {
            self.far.slots.claim(tier.kernel_voices, now)
        } else {
            None
        };
        // ⚠ Every voice ringing and nothing to trap a bubble: the drop has landed, and is lost in
        // the downpour before anything about it is drawn.
        if live.is_none() && far.is_none() && !row.surface.is_water() {
            return;
        }
        let d = physics::mp_diameter(self.rain_stream.unit(), self.derived.lambda);
        let v = physics::terminal_velocity(d);
        let half = d / 2.0;
        let size = half * half.sqrt() * (v / 6.5);
        let model = surfaces::model(row.surface);
        let pan = (row.azimuth_pan + row.spread * self.rain_stream.bipolar() + self.derived.drift)
            .clamp(-1.0, 1.0);
        let amp = RAIN_LEVEL * size * row.gain * model.level;
        let place = self.rain_stream.unit();
        let key = self.rain_stream.next_u64();
        let start = now + row.delay;
        if let Some(slot) = live {
            self.ring(
                slot, zone, row, model, tier.modes, d, v, amp, pan, place, key, start,
            );
        } else if let Some(slot) = far {
            self.strike_far(
                slot,
                zone,
                row,
                d,
                amp / model.level.max(1e-6),
                pan,
                key,
                start,
            );
        }
        if row.surface.is_water() {
            let chance = physics::entrainment(d, self.params.get(controls::BUBBLES) / 100.0);
            if self.rain_stream.unit() < chance {
                let radius = physics::bubble_radius_for_drop(d);
                let loud =
                    0.25 * size.sqrt() * row.gain * (self.params.get(controls::BUBBLES) / 100.0);
                self.bubble(zone, radius, loud, pan, start, true);
            }
        }
    }

    /// ⛔ A live drop in `slot`.
    #[allow(clippy::too_many_arguments)]
    fn ring(
        &mut self,
        slot: usize,
        zone: usize,
        row: ZoneRow,
        model: surfaces::Model,
        tier_modes: usize,
        d: f64,
        v: f64,
        amp: f64,
        pan: f64,
        place: f64,
        key: u64,
        start: u64,
    ) {
        let modes = row.modes.min(tier_modes);
        let detune = 1.0 + model.jitter * surfaces::hashed(key, 7);
        let base = slot * MAX_MODES;
        // ⚠ The modes share the strike: their gains sum to one, at any tier.
        let total: f64 = (0..modes).map(|k| surfaces::strike_gain(k, place)).sum();
        for k in 0..modes {
            let hz = model.base_hz * row.ratios[k] * detune;
            let (pr, pi) = surfaces::pole(hz, surfaces::beta(model, row.ratios[k]), self.rate);
            self.drops.pr[base + k] = pr;
            self.drops.pi[base + k] = pi;
            self.drops.gains[base + k] = surfaces::strike_gain(k, place) / total.max(1e-9);
            self.drops.sr[base + k] = 0.0;
            self.drops.si[base + k] = 0.0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pulse = ((physics::contact_seconds(d, v) * self.rate) as u32).max(1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let click = ((model.click_s * self.rate) as u32).max(1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let life = (surfaces::lifetime(model) * self.rate) as u64;
        let drops = &mut self.drops;
        drops
            .slots
            .begin(slot, start, start + life.max(u64::from(pulse) + 1));
        #[allow(clippy::cast_possible_truncation)]
        {
            drops.zone[slot] = zone as u8;
            drops.modes[slot] = modes as u8;
        }
        drops.pan[slot] = equal_power(pan);
        drops.pulse[slot] = pulse;
        drops.pulse_amp[slot] = amp * core::f64::consts::FRAC_PI_2 / f64::from(pulse);
        drops.click[slot] = click;
        drops.click_amp[slot] = amp * model.click * 0.5;
        drops.key[slot] = key;
    }

    /// ⛔ A far drop, struck from the cache — or, with every far voice ringing, let go.
    #[allow(clippy::too_many_arguments)]
    fn strike_far(
        &mut self,
        slot: usize,
        zone: usize,
        row: ZoneRow,
        d: f64,
        amp: f64,
        pan: f64,
        key: u64,
        start: u64,
    ) {
        let tier = self.tier();
        let size = surfaces::KERNEL_SIZES_MM
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - d).abs().total_cmp(&(b.1 - d).abs()))
            .map_or(0, |(index, _)| index);
        #[allow(clippy::cast_possible_truncation)]
        let variant = (key % tier.kernel_variants.max(1) as u64) as usize;
        let kernel = Kernels::index(row.surface.index(), size, variant);
        // ⚠ A cached strike is a unit drop of its class: struck at this drop's own amplitude.
        let scale = amp;
        let (l, r) = equal_power(pan);
        let (Some(offset), Some(length)) = (
            self.kernels.offsets.get(kernel).copied(),
            self.kernels.lengths.get(kernel).copied(),
        ) else {
            return;
        };
        let far = &mut self.far;
        far.slots.begin(slot, start, start + length as u64);
        far.pos[slot] = offset;
        far.stop[slot] = offset + length;
        #[allow(clippy::cast_possible_truncation)]
        {
            far.zone[slot] = zone as u8;
        }
        far.gain[slot] = (scale * l, scale * r);
    }

    /// ⛔ **A Minnaert bubble** of `radius` metres in `zone`, `loud`, starting at `start`; key-
    /// snapped when `snapped`.
    fn bubble(&mut self, zone: usize, radius: f64, loud: f64, pan: f64, start: u64, snapped: bool) {
        self.bubble_chirping(zone, radius, loud, pan, start, snapped, CHIRP);
    }

    /// The same, chirping by `xi` — zero for a ring held to Minnaert alone (its test).
    #[allow(clippy::too_many_arguments)]
    fn bubble_chirping(
        &mut self,
        zone: usize,
        radius: f64,
        loud: f64,
        pan: f64,
        start: u64,
        snapped: bool,
        xi: f64,
    ) {
        let cap = self.tier().bubbles;
        let Some(slot) = self.bubbles.slots.claim(cap, self.clock) else {
            return;
        };
        let mut hz = physics::minnaert_hz(radius);
        if snapped {
            hz = self.snap(hz);
        }
        let radius =
            physics::bubble_radius_for_hz(hz).clamp(physics::BUBBLE_MIN_M, physics::BUBBLE_MAX_M);
        let hz = physics::minnaert_hz(radius);
        let beta = physics::bubble_damping(radius);
        let step = TAU * hz / self.rate;
        // ⚠ The chirp: f(t) = f₀·(1 + ξ·β·t), ξ = 0.1 — the rotation itself turned a little more
        // each sample.
        let chirp = step * xi * beta / self.rate;
        let b = &mut self.bubbles;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let life = ((10_000f64.ln() / beta) * self.rate) as u64;
        b.slots.begin(slot, start, start + life.max(8));
        #[allow(clippy::cast_possible_truncation)]
        {
            b.zone[slot] = zone as u8;
        }
        let (l, r) = equal_power(pan);
        b.gain[slot] = (loud * l, loud * r);
        b.z[slot] = (1.0, 0.0);
        b.w[slot] = (step.cos(), step.sin());
        b.u[slot] = (chirp.cos(), chirp.sin());
        b.decay[slot] = (-beta / self.rate).exp();
    }

    /// ⛔ **A frequency pulled toward the scale** by Key Snap, inside the bubbles' range.
    fn snap(&self, hz: f64) -> f64 {
        let strength = self.params.get(controls::KEY_SNAP) / 100.0;
        if strength <= 0.0 {
            return hz;
        }
        let root = self.params.index_at(controls::ROOT) % 12;
        let scale = SCALES[self.params.index_at(controls::SCALE).min(SCALES.len() - 1)];
        let note = 69.0 + 12.0 * (hz / 440.0).log2();
        let mut best = note;
        let mut gap = f64::MAX;
        #[allow(clippy::cast_possible_truncation)]
        let octave = (note / 12.0).floor() as i64;
        for o in (octave - 1)..=(octave + 1) {
            for degree in scale {
                #[allow(clippy::cast_precision_loss)]
                let candidate = (o * 12 + i64::from(*degree) + root as i64) as f64;
                if (candidate - note).abs() < gap {
                    gap = (candidate - note).abs();
                    best = candidate;
                }
            }
        }
        let pulled = note + (best - note) * strength;
        440.0 * 2f64.powf((pulled - 69.0) / 12.0)
    }

    /// ⛔⛔ **A STRIKE** of bolt `key` at `energy`: its strokes scheduled, its segments emitted as
    /// their sound arrives.
    fn strike(&mut self, key: usize, energy: f64) {
        let bolts = self.map.bolts.len().min(map::MAX_BOLTS);
        if bolts == 0 {
            return;
        }
        let bolt = key % bolts;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let strokes = (self.params.get(controls::STROKES).round() as usize).clamp(1, 6);
        let mut at = self.clock;
        let mut stroke_energy = energy;
        for stroke in 0..strokes {
            if stroke > 0 {
                // ⚠ Return strokes 40–200 ms apart, each weaker.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let gap = ((0.04 + 0.16 * self.flash_stream.unit()) * self.rate) as u64;
                at += gap;
                stroke_energy *= 0.6;
            }
            let Some(slot) = self.strikes.iter().position(|s| !s.active) else {
                return;
            };
            self.strike_serial += 1;
            self.strikes[slot] = Strike {
                active: true,
                bolt,
                start: at,
                energy: stroke_energy,
                next: 0,
                serial: self.strike_serial,
            };
        }
    }

    /// ⛔ **The segments whose sound has arrived**, each a burst (and its echoes).
    fn emit_strikes(&mut self) {
        let c = physics::speed_of_sound(self.params.get(controls::TEMPERATURE));
        let factor = self.derived.distance.clamp(0.05, 16.0);
        let tier_index = self.tier_index();
        for index in 0..STRIKES {
            let strike = self.strikes[index];
            if !strike.active || strike.start > self.clock {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let elapsed = (self.clock - strike.start) as f64 / self.rate;
            let count = self.bolts[strike.bolt][tier_index].len();
            let near = self.bolts[strike.bolt][tier_index]
                .first()
                .map_or(1_000.0, |row| (row.distance * factor).clamp(1.0, AIR_FAR_M));
            let mut next = strike.next;
            while next < count {
                let row = self.bolts[strike.bolt][tier_index][next];
                let distance = (row.distance * factor).clamp(1.0, AIR_FAR_M);
                if distance / c > elapsed {
                    break;
                }
                self.burst(row, distance, near, strike, next);
                next += 1;
            }
            self.strikes[index].next = next;
            if next >= count {
                self.strikes[index].active = false;
            }
        }
    }

    /// ⛔ **One segment heard**: a crackle from a branch, a rumble from the trunk — filtered by the
    /// air over its distance — and the terrain's echo of a rumble.
    fn burst(&mut self, row: SegmentRow, distance: f64, near: f64, strike: Strike, index: usize) {
        let tier = self.tier();
        let crackle = row.order >= 1;
        let level = if crackle {
            self.params.get(controls::CRACKLE) / 100.0
        } else {
            self.params.get(controls::RUMBLE) / 100.0
        };
        // ⛔ Within a strike each segment falls as 1/r — the roll's own shape; between strikes the
        // nearest point sets the level, so a far storm is darker and later rather than inaudible.
        let spread = (near.max(50.0) / 1_000.0).powf(0.75) * 1_000.0 / distance.max(50.0);
        let base = strike.energy * row.weight * spread * level * THUNDER_LEVEL;
        if base <= 0.0 {
            return;
        }
        let key = strike.serial.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ ((index as u64) << 20);
        let unit = surfaces::hashed(key, 3).mul_add(0.5, 0.5);
        self.place_burst(
            crackle, base, row.pan, distance, key, self.clock, unit, tier,
        );
        if !crackle {
            let echo = self.params.get(controls::ECHO) / 100.0;
            let c = physics::speed_of_sound(self.params.get(controls::TEMPERATURE));
            for (tap, (reach, share)) in [(420.0, 0.45), (1_100.0, 0.25)]
                .iter()
                .take(tier.echoes)
                .enumerate()
            {
                if echo <= 0.0 {
                    break;
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let late = (2.0 * reach / c * self.rate) as u64;
                let pan = -row.pan * 0.5;
                self.place_burst(
                    false,
                    base * echo * share,
                    pan,
                    distance + 2.0 * reach,
                    key ^ ((tap as u64 + 1) << 40),
                    self.clock + late,
                    unit,
                    tier,
                );
            }
        }
    }

    /// One burst into the pool.
    #[allow(clippy::too_many_arguments)]
    fn place_burst(
        &mut self,
        crackle: bool,
        gain: f64,
        pan: f64,
        distance: f64,
        key: u64,
        start: u64,
        unit: f64,
        tier: Tier,
    ) {
        let Some(slot) = self.bursts.slots.claim(tier.bursts, self.clock) else {
            return;
        };
        let rate = self.rate;
        let (seconds, attack, crack, tone) = if crackle {
            let crack = (0.0006 + 0.0014 * unit) * (distance / 100.0).powf(0.25).min(4.0);
            (
                0.004 + 0.012 * unit,
                0.0002,
                crack,
                1.0 - physics::one_pole(1_500.0, rate),
            )
        } else {
            let smear = 1.0 + distance / 5_000.0;
            (
                (0.06 + 0.24 * unit) * smear,
                0.008,
                0.0,
                physics::one_pole(90.0 + 160.0 * unit, rate),
            )
        };
        let f6 = self.air_f6[bucket_of(distance)];
        let air = physics::one_pole(physics::cascade_pole_hz(f6, tier.air_stages), rate);
        let b = &mut self.bursts;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            b.slots
                .begin(slot, start, start + ((seconds * rate) as u64).max(4));
            b.attack[slot] = ((attack * rate) as u32).max(1);
            b.crack[slot] = (crack * rate) as u32;
        }
        b.crackle[slot] = crackle;
        let (l, r) = equal_power(pan);
        b.gain[slot] = (gain * l, gain * r);
        b.env[slot] = 1.0;
        b.decay[slot] = (-6.9 / (seconds * rate)).exp();
        b.tone[slot] = tone;
        b.tone_state[slot] = 0.0;
        b.air[slot] = air;
        b.air_state[slot] = [0.0; 3];
        b.noise[slot] = key | 1;
    }

    /// ⛔ **A note**, at the frame it arrives.
    fn hear(&mut self, message: NoteMessage) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let split = self.params.get(controls::SPLIT).round().clamp(0.0, 128.0) as u8;
        match message {
            NoteMessage::On { note, velocity, .. } => {
                let note = note.min(127);
                let velocity = f64::from(velocity).clamp(0.0, 1.0);
                if note < split {
                    self.strike(usize::from(note % 4), 0.3 + 0.7 * velocity);
                } else {
                    if !self.held[usize::from(note)] {
                        self.held[usize::from(note)] = true;
                        self.held_count += 1;
                    }
                    self.played_drop(note, velocity);
                }
            }
            NoteMessage::Off { note, .. } => {
                let note = usize::from(note.min(127));
                if self.held[note] {
                    self.held[note] = false;
                    self.held_count = self.held_count.saturating_sub(1);
                }
            }
            NoteMessage::AllOff => {
                self.held = [false; 128];
                self.held_count = 0;
                for strike in &mut self.strikes {
                    strike.active = false;
                }
                // ⚠ What has not started yet never will: a playhead moved.
                let bursts = &mut self.bursts.slots;
                for slot in 0..bursts.active.len() {
                    if bursts.start[slot] > self.clock {
                        bursts.active[slot] = false;
                    }
                }
                bursts.next_free = 0;
            }
            NoteMessage::Channel(Expression::Modulation { amount }) if amount.is_finite() => {
                self.cc1.set(f64::from(amount).clamp(0.0, 1.0));
            }
            NoteMessage::Channel(Expression::Controller {
                controller: 11,
                value,
            }) => {
                self.cc11.set(f64::from(value.min(127)) / 127.0);
            }
            NoteMessage::Channel(Expression::Controller {
                controller: 74,
                value,
            }) => {
                self.cc74
                    .set(((f64::from(value.min(127)) - 64.0) / 63.0).clamp(-1.0, 1.0));
            }
            NoteMessage::Channel(Expression::Bend { semitones, .. }) if semitones.is_finite() => {
                self.bend
                    .set(2f64.powf(f64::from(semitones) / 2.0).clamp(0.125, 8.0));
            }
            // ⚠ The pedal, per-note expression, pressure and every other controller move nothing
            // here.
            NoteMessage::ChangePedal
            | NoteMessage::Pressure { .. }
            | NoteMessage::Timbre { .. }
            | NoteMessage::Bend { .. }
            | NoteMessage::Channel(_) => {}
        }
    }

    /// ⛔ **One drop at the note's pitch** — a bubble tuned to it (folded into the bubbles'
    /// range), on the first water zone, else the first zone, else just ahead.
    fn played_drop(&mut self, note: u8, velocity: f64) {
        let mut hz = 440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0);
        let (low, high) = (
            physics::minnaert_hz(physics::BUBBLE_MAX_M),
            physics::minnaert_hz(physics::BUBBLE_MIN_M),
        );
        while hz < low {
            hz *= 2.0;
        }
        while hz > high {
            hz /= 2.0;
        }
        let zone = (0..self.zone_count)
            .find(|z| self.zones[*z].surface.is_water())
            .or((self.zone_count > 0).then_some(0));
        let (row_gain, pan, delay) = zone.map_or((0.5, 0.0, 0), |z| {
            (
                self.zones[z].gain,
                self.zones[z].azimuth_pan,
                self.zones[z].delay,
            )
        });
        let pan = (pan + self.derived.drift).clamp(-1.0, 1.0);
        let radius = physics::bubble_radius_for_hz(hz);
        let loud = 0.35 * velocity * row_gain.clamp(0.05, 1.0).sqrt();
        self.bubble(
            zone.unwrap_or(0),
            radius,
            loud,
            pan,
            self.clock + delay,
            false,
        );
    }

    /// ⛔ **Whether anything at all is sounding or waiting** — when not, the output is exact
    /// silence and the filters are emptied.
    fn idle(&self) -> bool {
        self.gate <= 0.0
            && self.held_count == 0
            && !self.strikes.iter().any(|s| s.active)
            && !self.drops.slots.any()
            && !self.far.slots.any()
            && !self.bubbles.slots.any()
            && !self.bursts.slots.any()
    }

    /// ⛔ **One sample of rain**, into the zones' filters: answers left and right.
    fn render_rain(&mut self) -> (f64, f64) {
        let now = self.clock;
        let tier = self.tier();
        let mut zone_in = [[0.0_f64; 2]; map::MAX_ZONES];
        // The live drops.
        let d = &mut self.drops;
        for slot in 0..tier.drop_voices.min(d.slots.active.len()) {
            let Some(t) = d.slots.sounding(slot, now) else {
                continue;
            };
            #[allow(clippy::cast_precision_loss)]
            let x = if t < u64::from(d.pulse[slot]) {
                (physics::HALF_TURN * (t as f64 + 0.5) / f64::from(d.pulse[slot])).sin()
                    * d.pulse_amp[slot]
            } else {
                0.0
            };
            #[allow(clippy::cast_precision_loss)]
            let mut sum = if t < u64::from(d.click[slot]) {
                d.click_amp[slot]
                    * surfaces::hashed(d.key[slot], t)
                    * (1.0 - t as f64 / f64::from(d.click[slot]))
            } else {
                0.0
            };
            let base = slot * MAX_MODES;
            let span = base..base + usize::from(d.modes[slot]);
            let (sr, si) = (&mut d.sr[span.clone()], &mut d.si[span.clone()]);
            let (pr, pi, gains) = (&d.pr[span.clone()], &d.pi[span.clone()], &d.gains[span]);
            for ((((yr, yi), pr), pi), g) in
                sr.iter_mut().zip(si.iter_mut()).zip(pr).zip(pi).zip(gains)
            {
                let nr = pr * *yr - pi * *yi + g * x;
                let ni = pi * *yr + pr * *yi;
                *yr = nr;
                *yi = ni;
                sum += ni;
            }
            let zone = usize::from(d.zone[slot]);
            zone_in[zone][0] += sum * d.pan[slot].0;
            zone_in[zone][1] += sum * d.pan[slot].1;
        }
        // The far field.
        let f = &mut self.far;
        for slot in 0..tier.kernel_voices.min(f.slots.active.len()) {
            if !f.slots.active[slot] || now < f.slots.start[slot] {
                continue;
            }
            let at = f.pos[slot];
            let x = f64::from(self.kernels.samples.get(at).copied().unwrap_or(0.0));
            f.pos[slot] = at + 1;
            if at + 1 >= f.stop[slot] {
                f.slots.active[slot] = false;
            }
            let zone = usize::from(f.zone[slot]);
            zone_in[zone][0] += x * f.gain[slot].0;
            zone_in[zone][1] += x * f.gain[slot].1;
        }
        // The bubbles.
        let b = &mut self.bubbles;
        for slot in 0..tier.bubbles.min(b.slots.active.len()) {
            if b.slots.sounding(slot, now).is_none() {
                continue;
            }
            let (zr, zi) = b.z[slot];
            let (wr, wi) = b.w[slot];
            let (ur, ui) = b.u[slot];
            let zone = usize::from(b.zone[slot]);
            zone_in[zone][0] += zi * b.gain[slot].0;
            zone_in[zone][1] += zi * b.gain[slot].1;
            let decay = b.decay[slot];
            b.z[slot] = ((zr * wr - zi * wi) * decay, (zr * wi + zi * wr) * decay);
            b.w[slot] = (wr * ur - wi * ui, wr * ui + wi * ur);
        }
        // Each zone through its air.
        let (mut left, mut right) = (0.0, 0.0);
        for (zone, input) in zone_in.iter().enumerate() {
            let coefficient = if zone < self.zone_count {
                self.zones[zone].air
            } else {
                1.0
            };
            let low = &mut self.zone_low[zone];
            low[0] += coefficient * (input[0] - low[0]);
            low[1] += coefficient * (input[1] - low[1]);
            if low[0].abs() < 1e-15 {
                low[0] = 0.0;
            }
            if low[1].abs() < 1e-15 {
                low[1] = 0.0;
            }
            left += low[0];
            right += low[1];
        }
        (left, right)
    }

    /// ⛔ **One sample of thunder**: every burst that has begun.
    fn render_thunder(&mut self) -> (f64, f64) {
        let now = self.clock;
        let tier = self.tier();
        let stages = tier.air_stages;
        let b = &mut self.bursts;
        let (mut left, mut right) = (0.0, 0.0);
        for slot in 0..tier.bursts.min(b.slots.active.len()) {
            let Some(t) = b.slots.sounding(slot, now) else {
                continue;
            };
            // ⚠ xorshift64*: one multiply a sample, the burst's own sequence.
            let mut z = b.noise[slot];
            z ^= z >> 12;
            z ^= z << 25;
            z ^= z >> 27;
            b.noise[slot] = z;
            #[allow(clippy::cast_precision_loss)]
            let noise = ((z.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64)
                .mul_add(2.0 / 9_007_199_254_740_992.0, -1.0);
            let rise = if t < u64::from(b.attack[slot]) {
                #[allow(clippy::cast_precision_loss)]
                let r = (t as f64 + 1.0) / f64::from(b.attack[slot]);
                r
            } else {
                1.0
            };
            let env = b.env[slot] * rise;
            b.env[slot] *= b.decay[slot];
            let source = if b.crackle[slot] {
                // ⛔ The N-wave: +1 falling to −1 across its length, then the crackle's bright
                // noise (a one-pole high-pass).
                #[allow(clippy::cast_precision_loss)]
                let wave = if t < u64::from(b.crack[slot]) {
                    1.0 - 2.0 * t as f64 / f64::from(b.crack[slot]).max(1.0)
                } else {
                    0.0
                };
                let low = b.tone_state[slot];
                let high = noise - low;
                b.tone_state[slot] = low + (1.0 - b.tone[slot]) * (noise - low);
                1.4 * wave + high * env
            } else {
                let low = b.tone_state[slot] + b.tone[slot] * (noise - b.tone_state[slot]);
                b.tone_state[slot] = low;
                3.0 * low * env
            };
            let mut x = source;
            let air = b.air[slot];
            for stage in b.air_state[slot].iter_mut().take(stages) {
                *stage += air * (x - *stage);
                x = *stage;
            }
            left += x * b.gain[slot].0;
            right += x * b.gain[slot].1;
        }
        (left, right)
    }

    /// ⛔ **One sample of wind.**
    fn render_wind(&mut self) -> (f64, f64) {
        let amp = self.derived.wind_amp * self.gate * self.gate;
        // ⚠ The gust between its two points, worked out every DERIVE_EVERY samples.
        #[allow(clippy::cast_precision_loss)]
        let along = (self.clock % DERIVE_EVERY) as f64 / DERIVE_EVERY as f64;
        let gust = self.derived.gust_from + (self.derived.gust_to - self.derived.gust_from) * along;
        let low = self.derived.wind_low;
        let mut out = [0.0; 2];
        let mut mono = 0.0;
        for (side, lane) in self.wind.iter_mut().enumerate() {
            let white = self.wind_stream[side].bipolar();
            mono += 0.5 * white;
            let p = &mut lane.pink;
            p[0] = 0.998_86 * p[0] + white * 0.055_517_9;
            p[1] = 0.993_32 * p[1] + white * 0.075_075_9;
            p[2] = 0.969_00 * p[2] + white * 0.153_852_0;
            p[3] = 0.866_50 * p[3] + white * 0.310_485_6;
            p[4] = 0.550_00 * p[4] + white * 0.532_952_2;
            p[5] = -0.761_6 * p[5] - white * 0.016_898_0;
            let pink = p[0] + p[1] + p[2] + p[3] + p[4] + p[5] + p[6] + white * 0.536_2;
            p[6] = white * 0.115_926;
            lane.low += low * (pink - lane.low);
            out[side] = lane.low * 0.35;
        }
        let whistle = if self.tier_now.whistle {
            let share = self.params.get(controls::WHISTLE) / 100.0;
            (self.whistle[0].tick(mono) + 0.7 * self.whistle[1].tick(mono)) * share * 6.0
        } else {
            0.0
        };
        let level = amp * gust.max(0.0);
        ((out[0] + whistle) * level, (out[1] + whistle) * level)
    }

    /// ⛔ **The gust's next point and the whistles' tuning**, every [`DERIVE_EVERY`] samples:
    /// Ornstein–Uhlenbeck around one, as hard as Gust says.
    fn step_gust(&mut self) {
        #[allow(clippy::cast_precision_loss)]
        let dt = DERIVE_EVERY as f64 / self.rate;
        let sigma = 1.2 * self.params.get(controls::GUST) / 100.0;
        let theta = 0.6;
        let draw = self.gust_stream.gaussian();
        self.gust += theta * (1.0 - self.gust) * dt + sigma * dt.sqrt() * draw;
        self.gust = self.gust.clamp(0.0, 2.5);
        self.derived.gust_from = self.derived.gust_to;
        self.derived.gust_to = self.gust;
        let speed = self.derived.wind_speed * self.gust.max(0.1);
        // ⚠ Aeolian tones: f = 0.2·v/d, over wires of 6 and 9 mm.
        self.whistle[0].tune(0.2 * speed / 0.006, 28.0, self.rate);
        self.whistle[1].tune(0.2 * speed / 0.009, 22.0, self.rate);
    }

    /// ⛔ **A smaller tier's pools**: a voice past its caps stops, so nothing is left ringing that
    /// the tier no longer renders. ⚠ Nothing allocated.
    fn trim_to_tier(&mut self) {
        let tier = self.tier();
        self.drops.slots.stop_from(tier.drop_voices);
        self.far.slots.stop_from(tier.kernel_voices);
        self.bubbles.slots.stop_from(tier.bubbles);
        self.bursts.slots.stop_from(tier.bursts);
    }

    /// ⛔ Every voice, strike and filter empty; the clock and the streams from the start.
    fn silence(&mut self) {
        self.drops.slots.stop_from(0);
        self.far.slots.stop_from(0);
        self.bubbles.slots.stop_from(0);
        self.bursts.slots.stop_from(0);
        self.strikes = [Strike::default(); STRIKES];
        self.strike_serial = 0;
        self.landed = 0;
        self.held = [false; 128];
        self.held_count = 0;
        self.gate = 0.0;
        self.clock = 0;
        self.zone_low = [[0.0; 2]; map::MAX_ZONES];
        self.wind = [WindLane::default(); 2];
        self.whistle = [Resonator::default(); 2];
        self.gust = 1.0;
        self.derived = Derived::default();
        self.derived.gust_from = 1.0;
        self.derived.gust_to = 1.0;
        self.cc1.jump(0.0);
        self.cc11.jump(1.0);
        self.cc74.jump(0.0);
        self.bend.jump(1.0);
        self.seed_streams();
    }
}

/// The distance a bucket of the air's table stands for, metres.
fn bucket_distance(bucket: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let t = bucket as f64 / (AIR_BUCKETS - 1) as f64;
    AIR_NEAR_M * (AIR_FAR_M / AIR_NEAR_M).powf(t)
}

/// The bucket nearest a distance.
fn bucket_of(distance: f64) -> usize {
    let t = (distance.max(AIR_NEAR_M) / AIR_NEAR_M).ln() / (AIR_FAR_M / AIR_NEAR_M).ln();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let bucket = (t * (AIR_BUCKETS - 1) as f64).round() as usize;
    bucket.min(AIR_BUCKETS - 1)
}

/// ⛔ **A segment as a strike emits it**, from the listener.
fn row_for(segment: Segment, listener: map::Listener, energy: f64) -> SegmentRow {
    let (dx, dy, dz) = (
        segment.x - listener.x,
        segment.y - listener.y,
        segment.z - listener.height,
    );
    let distance = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0);
    SegmentRow {
        distance,
        pan: dx.atan2(dy).sin(),
        weight: energy * (segment.length / 30.0).sqrt(),
        order: segment.order,
    }
}

/// ⛔ **The Storm macro's curve**: Even, Slow Build, Fast Build or S-Curve.
#[must_use]
pub fn curve(kind: usize, s: f64) -> f64 {
    let s = s.clamp(0.0, 1.0);
    match kind {
        1 => s * s,
        2 => s.sqrt(),
        3 => s * s * (3.0 - 2.0 * s),
        _ => s,
    }
}

/// Equal-power gains for a pan in `-1 ..= 1` — the product's own pan law ([`level::pan_gains`]),
/// unity at each side's full turn rather than −3 dB at centre.
fn equal_power(pan: f64) -> (f64, f64) {
    let (left, right) = level::pan_gains(pan);
    (left * SQRT_2, right * SQRT_2)
}

impl StockDevice for Storm {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    /// ⛔ TASK-679D: weather sounds by itself, and falls quiet between two thunderclaps for
    /// longer than a stopped, silent device is left running — so it is never rested.
    fn sounds_alone(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        for smoothed in [
            &mut self.rain,
            &mut self.storm,
            &mut self.wind_knob,
            &mut self.level,
            &mut self.width,
            &mut self.cc1,
            &mut self.cc11,
            &mut self.cc74,
            &mut self.bend,
        ] {
            smoothed.prepare(self.rate);
        }
        // ⛔ Every pool at the largest tier's size, every table of every tier: a tier change is
        // then a number.
        self.drops = Drops::with(ULTRA.drop_voices);
        self.far = Far::with(ULTRA.kernel_voices);
        self.bubbles = Bubbles::with(ULTRA.bubbles);
        self.bursts = Bursts::with(ULTRA.bursts);
        self.bolts = (0..map::MAX_BOLTS)
            .map(|_| {
                [
                    Vec::with_capacity(TIERS[0].max_segments),
                    Vec::with_capacity(TIERS[1].max_segments),
                    Vec::with_capacity(TIERS[2].max_segments),
                ]
            })
            .collect();
        self.kernels = Kernels::build(self.rate);
        self.table_air();
        self.lay_out();
        self.settle();
        self.silence();
    }

    fn settle(&mut self) {
        self.aim();
        let p = &self.params;
        self.rain.jump(p.get(controls::RAIN) / 100.0);
        self.storm.jump(p.get(controls::STORM) / 100.0);
        self.wind_knob.jump(p.get(controls::WIND) / 100.0);
        self.level.jump(level::from_db(p.get(controls::LEVEL)));
        self.width.jump(p.get(controls::WIDTH) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.aim();
        match index {
            controls::TEMPERATURE | controls::HUMIDITY => {
                self.table_air();
                if !self.bolts.is_empty() {
                    self.lay_out();
                }
            }
            controls::QUALITY => {
                self.tier_now = self.tier_from_params();
                self.trim_to_tier();
            }
            controls::SEED => {
                self.seed_streams();
                if !self.bolts.is_empty() {
                    self.lay_out();
                }
            }
            _ => {}
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.settle();
        self.silence();
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(map) = StormMap::read(state) else {
            return false;
        };
        self.map = map;
        if !self.bolts.is_empty() {
            self.lay_out();
        }
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        let notes = block.notes;
        let layer = Layer::from_choice(self.params.index_at(controls::LAYER));
        #[allow(clippy::cast_precision_loss)]
        let release = self.params.get(controls::RELEASE).max(0.01) * self.rate;
        let fall = (-1.0 / release).exp();
        let rise = crate::filter::time_coefficient(0.03, self.rate);
        let mut next_note = 0;
        let [left, right] = &mut block.lanes;
        for n in 0..frames {
            while next_note < notes.len() && notes[next_note].frame as usize <= n {
                self.hear(notes[next_note].message);
                next_note += 1;
            }
            let level = self.level.advance();
            let width = self.width.advance();
            self.rain.advance();
            self.storm.advance();
            self.wind_knob.advance();
            self.cc1.advance();
            self.cc11.advance();
            self.cc74.advance();
            self.bend.advance();
            if self.held_count > 0 {
                self.gate = 1.0 - rise * (1.0 - self.gate);
            } else if self.gate > 0.0 {
                self.gate *= fall;
                if self.gate < 1e-5 {
                    self.gate = 0.0;
                }
            }
            if self.clock.is_multiple_of(DERIVE_EVERY) {
                self.derive();
                self.step_gust();
            }
            if self.idle() {
                left[n] = 0.0;
                right[n] = 0.0;
                self.zone_low = [[0.0; 2]; map::MAX_ZONES];
                self.clock += 1;
                continue;
            }
            // ⛔ The rain: each zone's Poisson arrivals, as long as the weather is held.
            if self.derived.rain_on && self.gate > 0.0 {
                for zone in 0..self.zone_count {
                    self.hazards[zone].add(self.derived.zone_rate[zone]);
                    let mut fired = 0;
                    while fired < 16 && self.hazards[zone].fire(&mut self.rain_stream) {
                        self.drop_on(zone);
                        fired += 1;
                    }
                }
            }
            // ⛔ The flashes the weather brings by itself.
            if self.gate > 0.5 && self.derived.flash_per_sample > 0.0 && !self.map.bolts.is_empty()
            {
                self.flash.add(self.derived.flash_per_sample);
                if self.flash.fire(&mut self.flash_stream) {
                    #[allow(clippy::cast_possible_truncation)]
                    let bolt = self.flash_stream.below(map::MAX_BOLTS as u64) as usize;
                    let energy = 0.6 + 0.4 * self.flash_stream.unit();
                    self.strike(bolt, energy);
                }
            }
            self.emit_strikes();
            let rain = self.render_rain();
            let thunder = self.render_thunder();
            let wind = self.render_wind();
            let (l, r) = match layer {
                Layer::Full => (rain.0 + thunder.0 + wind.0, rain.1 + thunder.1 + wind.1),
                Layer::Rain => rain,
                Layer::Thunder => thunder,
                Layer::Wind => wind,
            };
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r) * width;
            left[n] = (mid + side) * level;
            right[n] = (mid - side) * level;
            self.clock += 1;
        }
    }
}

#[cfg(test)]
mod tests;
