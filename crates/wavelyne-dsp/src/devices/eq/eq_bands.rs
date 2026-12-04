//! ⛔⛔ **`Wavelyne EQ`'s 24 bands as they run** — the minimum-phase chain (its zero-latency and
//! analog-match modes), each band's glide, its place in the stereo field and its dynamics
//! (TASK-621).
//!
//! ## Turned, as the studio's EQ turns
//!
//! A band's frequency and Q glide in octaves and its gain in decibels over the mixer's 30 ms
//! ([`Glide`], the studio's own); while any of them moves — or a dynamic band's gain does — its
//! sections are designed again every [`SEGMENT`] samples, counted across blocks, so any block
//! lengths give the same bits. A band switched on or off, or to another shape, slope or place,
//! changes at once, its filters from silence. A bell, shelf or tilt at exactly 0 dB is left out,
//! so every band flat and nothing moving is the input bit for bit.
//!
//! ## The stereo field
//!
//! Each band runs on both channels, the left, the right, the mid or the side. The stereo, left and
//! right bands run first (in band order), then the mid and side ones on the pair made mid/side —
//! the order the linear-phase frames keep too.
//!
//! ## ⛔ Dynamics — the one gain computer
//!
//! A dynamic band listens to its key (the input before the EQ, or the side chain) through its
//! detector — its own range, everything, or two corners of its own — and reads the level as a
//! sine's peak (`√(2·mean square)`). The gain it moves by is [`gain_reduction_db`]'s, never a
//! second knee: above the threshold (or below it, the band's Trigger) by the ratio, through a
//! 6 dB knee, never past its Range — a negative Range cuts, a positive one lifts. The movement
//! follows Attack while it deepens and Release while it returns; the auto threshold follows the
//! band's own level over two seconds (the Threshold then an offset from it), and the auto release
//! shortens the release where the movement is shallow (a fifth of it at rest, all of it at the
//! full Range) — always shorter than the band's setting, longer as it goes deeper.

use super::eq_layout::{BellQ, Place};
use crate::devices::gain_reduction_db;
use crate::eqdesign::{
    self, BandShape, Discretise, Listen, Section, Sections, Shape, MAX_SECTIONS,
};
use wavelyne_studio::util::Glide;

/// The bands.
pub(super) const BANDS: usize = 24;

/// While anything moves, the sections are designed again every this many samples (the studio's).
pub(super) const SEGMENT: usize = 16;

/// The knee every dynamic band computes through, dB.
const KNEE_DB: f64 = 6.0;

/// How long the auto threshold takes to follow a band's level, seconds.
const AUTO_SECONDS: f64 = 2.0;

/// ⛔ Where the Threshold control sits when the auto threshold is at the band's own level: its
/// default. Above it raises the auto threshold, below lowers it.
pub(super) const AUTO_CENTRE_DB: f64 = -24.0;

/// A level the auto threshold ignores (silence between notes), dB.
const AUTO_FLOOR_DB: f64 = -90.0;

/// What a band does dynamically.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dynamics {
    /// Nothing.
    Off,
    /// Its whole gain moves.
    Dynamic,
    /// Only the bins over the threshold move (the frames do it — `eq_frames`).
    Spectral,
}

/// ⛔ **One band as its controls ask** — its gain already scaled by the device's Gain Scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BandSetting {
    pub on: bool,
    pub shape: Shape,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    pub slope: f64,
    pub brickwall: bool,
    pub place: Place,
    pub dynamics: Dynamics,
    pub threshold_db: f64,
    pub range_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub auto_threshold: bool,
    pub below: bool,
    pub external: bool,
    /// Keyed from the other half of its pair (mid by side, left by right).
    pub opposite: bool,
    pub listen: Listen,
}

impl BandSetting {
    /// A band that changes nothing — off, at its first band's place.
    pub(super) const OFF: Self = Self {
        on: false,
        shape: Shape::Bell,
        freq_hz: 1_000.0,
        gain_db: 0.0,
        q: 1.0,
        slope: 12.0,
        brickwall: false,
        place: Place::Stereo,
        dynamics: Dynamics::Off,
        threshold_db: AUTO_CENTRE_DB,
        range_db: 0.0,
        ratio: 4.0,
        attack_ms: 10.0,
        release_ms: 150.0,
        auto_threshold: false,
        below: false,
        external: false,
        opposite: false,
        listen: Listen::Band,
    };

    /// Which channel or half its ear listens to.
    pub(super) const fn hears(&self) -> Place {
        if self.opposite {
            self.place.opposite()
        } else {
            self.place
        }
    }

    /// Whether its whole gain moves.
    pub(super) fn is_dynamic(&self) -> bool {
        self.on && self.dynamics == Dynamics::Dynamic && self.shape.takes_dynamics()
    }

    /// Whether only its bins over the threshold move.
    pub(super) fn is_spectral(&self) -> bool {
        self.on && self.dynamics == Dynamics::Spectral && self.shape.takes_dynamics()
    }

    /// What changes at once rather than gliding.
    fn structure(&self) -> (bool, Shape, u64, bool, Place, bool) {
        (
            self.on,
            self.shape,
            self.slope.to_bits(),
            self.brickwall,
            self.place,
            self.is_dynamic(),
        )
    }
}

/// ⛔ **The design a band's values make**: its Q set by the device's Bell Q for a bell —
/// proportional narrows it as the gain grows (`Q·10^(|g|/40)`), wider boosts widens a boost
/// (`Q/10^(g/40)`) and leaves a cut.
pub(super) fn shape_of(
    set: &BandSetting,
    freq_hz: f64,
    gain_db: f64,
    q: f64,
    bell_q: BellQ,
) -> BandShape {
    let q = if set.shape == Shape::Bell {
        match bell_q {
            BellQ::Constant => q,
            BellQ::Proportional => super::proportional_q(q, gain_db),
            BellQ::WiderBoosts if gain_db > 0.0 => q / 10f64.powf(gain_db / 40.0),
            BellQ::WiderBoosts => q,
        }
    } else {
        q
    };
    BandShape {
        shape: set.shape,
        freq_hz,
        gain_db,
        q: q.clamp(0.01, 400.0),
        slope: set.slope,
        brickwall: set.brickwall,
    }
}

/// One section's state, transposed direct form II — the chain's, and the EQ device's solo
/// audition's (`eq_device::through`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    z1: f64,
    z2: f64,
}

impl State {
    /// ⛔ TASK-636: **written as multiplies and adds**, as `fft::Plan`'s butterflies are: on
    /// this target `mul_add` is a call into the C runtime, four of them a section a sample — at
    /// 24 bands of 96 dB/oct, 192 sections a channel, that was most of the EQ's time. The same
    /// filter, to rounding.
    #[inline]
    pub(super) fn run(&mut self, s: &Section, x: f64) -> f64 {
        let y = s.b0 * x + self.z1;
        self.z1 = s.b1 * x - (s.a1 * y - self.z2);
        self.z2 = s.b2 * x - s.a2 * y;
        // ⚠ No state goes subnormal: a filter ringing out into silence stops at zero.
        if self.z1.abs() < 1e-30 {
            self.z1 = 0.0;
        }
        if self.z2.abs() < 1e-30 {
            self.z2 = 0.0;
        }
        y
    }
}

/// A cascade's states on one channel.
type Lane = [State; MAX_SECTIONS];

/// `sections` over `samples`, in place.
fn run_lane(sections: &Sections, lane: &mut Lane, samples: &mut [f64]) {
    for (section, state) in sections.as_slice().iter().zip(lane.iter_mut()) {
        for sample in samples.iter_mut() {
            *sample = state.run(section, *sample);
        }
    }
}

/// ⛔ TASK-636: `sections` over both channels at once, each on its own states — the two
/// recurrences side by side, so one waits while the other works. The same as [`run_lane`] on
/// each, to the bit.
fn run_pair(sections: &Sections, lanes: &mut [Lane; 2], left: &mut [f64], right: &mut [f64]) {
    let [lane0, lane1] = lanes;
    for ((section, first), second) in sections
        .as_slice()
        .iter()
        .zip(lane0.iter_mut())
        .zip(lane1.iter_mut())
    {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = first.run(section, *l);
            *r = second.run(section, *r);
        }
    }
}

/// ⛔ **A dynamic band's ear**: its detector filter on each channel it hears, and the mean square
/// it reads.
#[derive(Clone, Copy, Debug)]
struct Ear {
    filter: Sections,
    lanes: [Lane; 2],
    mean_square: [f64; 2],
    /// The one-pole's coefficient a sample.
    coefficient: f64,
    /// The band's level over two seconds, dB — the auto threshold's.
    longterm_db: f64,
}

impl Ear {
    const fn new() -> Self {
        Self {
            filter: Sections::NONE,
            lanes: [[State { z1: 0.0, z2: 0.0 }; MAX_SECTIONS]; 2],
            mean_square: [0.0; 2],
            coefficient: 0.0,
            longterm_db: AUTO_CENTRE_DB,
        }
    }

    /// Its level now, as a sine's peak, dB.
    fn level_db(&self) -> f64 {
        let ms = self.mean_square[0].max(self.mean_square[1]);
        10.0 * (2.0 * ms).max(1e-30).log10()
    }
}

/// ⛔ **One band as it runs.**
#[derive(Clone, Copy, Debug)]
struct Live {
    set: BandSetting,
    octave: Glide,
    log_q: Glide,
    gain: Glide,
    /// The dynamic movement now, dB.
    offset_db: f64,
    /// The sections it runs (its movement in them).
    sections: Sections,
    /// The sections it would run standing still — the shadow's.
    still: Sections,
    lanes: [Lane; 2],
    shadow: [Lane; 2],
    running: bool,
    ear: Ear,
}

impl Live {
    fn new(rate: f32) -> Self {
        Self {
            set: BandSetting::OFF,
            octave: Glide::new(BandSetting::OFF.freq_hz.log2() as f32, rate),
            log_q: Glide::new(0.0, rate),
            gain: Glide::new(0.0, rate),
            offset_db: 0.0,
            sections: Sections::NONE,
            still: Sections::NONE,
            lanes: [[State::default(); MAX_SECTIONS]; 2],
            shadow: [[State::default(); MAX_SECTIONS]; 2],
            running: false,
            ear: Ear::new(),
        }
    }

    /// The frequency, gain and Q it runs at now: the glides' while they move, exactly the set
    /// values once they land.
    fn now(&self) -> (f64, f64, f64) {
        let freq = if self.octave.moving() {
            f64::from(self.octave.value().exp2())
        } else {
            self.set.freq_hz
        };
        let q = if self.log_q.moving() {
            f64::from(self.log_q.value().exp2())
        } else {
            self.set.q
        };
        let gain = if self.gain.moving() {
            f64::from(self.gain.value())
        } else {
            self.set.gain_db
        };
        (freq, gain, q)
    }

    /// Whether it changes the sound now.
    fn sounds(&self) -> bool {
        let (_, gain, _) = self.now();
        self.set.on && (!self.set.shape.has_gain() || gain != 0.0 || self.set.is_dynamic())
    }

    fn clear(&mut self) {
        self.lanes = [[State::default(); MAX_SECTIONS]; 2];
        self.shadow = [[State::default(); MAX_SECTIONS]; 2];
    }
}

/// ⛔⛔ **The chain** — the minimum-phase path, and every band's glide and dynamics whichever
/// path is heard.
pub(super) struct Chain {
    bands: Vec<Live>,
    rate: f64,
    how: Discretise,
    bell_q: BellQ,
    auto_release: bool,
    /// Samples into the current segment.
    phase: usize,
    /// Whether the last block was heard through the chain (not the linear frames): one heard
    /// again starts its filters from silence rather than from where linear phase left them.
    heard: bool,
}

impl Chain {
    /// A chain at `rate`, every band off.
    pub(super) fn new(rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let rate32 = rate as f32;
        Self {
            bands: vec![Live::new(rate32); BANDS],
            rate,
            how: Discretise::Classic,
            bell_q: BellQ::Constant,
            auto_release: false,
            phase: 0,
            heard: true,
        }
    }

    /// ⛔ **The controls, once a block.** A band that stays of its kind glides to its new
    /// frequency, gain and Q; any other change is taken at once, its filters from silence.
    pub(super) fn set(
        &mut self,
        settings: &[BandSetting; BANDS],
        how: Discretise,
        bell_q: BellQ,
        auto_release: bool,
    ) {
        let redesign_all = how != self.how || bell_q != self.bell_q;
        self.how = how;
        self.bell_q = bell_q;
        self.auto_release = auto_release;
        let rate = self.rate;
        for (live, new) in self.bands.iter_mut().zip(settings) {
            let old = core::mem::replace(&mut live.set, *new);
            #[allow(clippy::cast_possible_truncation)]
            {
                live.octave.set(new.freq_hz.max(1.0).log2() as f32);
                live.log_q.set(new.q.max(0.01).log2() as f32);
                live.gain.set(new.gain_db as f32);
            }
            if old.structure() != new.structure() {
                jump_band(live, rate, how, bell_q);
                if old.on != new.on || old.is_dynamic() != new.is_dynamic() {
                    live.offset_db = 0.0;
                    live.ear.longterm_db = new.threshold_db;
                }
            } else if redesign_all || old.listen != new.listen {
                design_band(live, rate, how, bell_q, true);
            }
        }
    }

    /// Straight to the controls: every glide landed, every filter emptied, every movement at rest.
    pub(super) fn jump(&mut self) {
        let (rate, how, bell_q) = (self.rate, self.how, self.bell_q);
        for live in &mut self.bands {
            live.offset_db = 0.0;
            live.ear.mean_square = [0.0; 2];
            live.ear.lanes = [[State::default(); MAX_SECTIONS]; 2];
            live.ear.longterm_db = live.set.threshold_db;
            jump_band(live, rate, how, bell_q);
        }
        self.phase = 0;
    }

    /// Whether any band changes the sound, or listens.
    pub(super) fn any_running(&self) -> bool {
        self.bands
            .iter()
            .any(|live| live.running || live.set.is_dynamic())
    }

    /// ⛔⛔ **One block through the chain**, in place.
    ///
    /// `key` is the side chain's lanes, where there is one. `heard` false runs only the glides and
    /// the ears (the linear-phase frames are what is heard). `shadow`, where given, holds a copy of
    /// the input and comes back as the chain standing still — what Delta subtracts. The audio
    /// thread: nothing allocated.
    pub(super) fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        key: Option<[&[f64]; 2]>,
        heard: bool,
        mut shadow: Option<(&mut [f64], &mut [f64])>,
    ) {
        let frames = left.len().min(right.len());
        if heard && !self.heard {
            // ⚠ Heard again after linear phase: every band designed where it now is (its
            // movement went undesigned while nothing heard the chain) and started from silence.
            let (rate, how, bell_q) = (self.rate, self.how, self.bell_q);
            for live in &mut self.bands {
                design_band(live, rate, how, bell_q, false);
                live.clear();
            }
        }
        self.heard = heard;
        let mut at = 0;
        while at < frames {
            if self.phase == 0 {
                self.segment(heard);
            }
            let take = (SEGMENT - self.phase).min(frames - at);
            let span = at..at + take;
            self.listen(
                &left[span.clone()],
                &right[span.clone()],
                key.map(|[l, r]| [&l[span.clone()], &r[span.clone()]]),
            );
            if heard {
                run_chain(
                    &mut self.bands,
                    &mut left[span.clone()],
                    &mut right[span.clone()],
                    false,
                );
                if let Some((shadow_left, shadow_right)) = shadow.as_mut() {
                    run_chain(
                        &mut self.bands,
                        &mut shadow_left[span.clone()],
                        &mut shadow_right[span.clone()],
                        true,
                    );
                }
            }
            self.phase = (self.phase + take) % SEGMENT;
            at += take;
        }
    }

    /// ⛔ A segment begins: every glide moved on, every dynamic band's movement taken from its
    /// ear, every band whose values moved designed again. ⚠ Not `heard` (linear phase), a
    /// movement alone designs nothing — the frames design what they lay on the bins.
    fn segment(&mut self, heard: bool) {
        let (rate, how, bell_q, auto_release) =
            (self.rate, self.how, self.bell_q, self.auto_release);
        #[allow(clippy::cast_precision_loss)]
        let seconds = SEGMENT as f64 / rate;
        for live in &mut self.bands {
            let moved = live.octave.advance(SEGMENT)
                | live.log_q.advance(SEGMENT)
                | live.gain.advance(SEGMENT);
            let mut offset_moved = false;
            if live.set.is_dynamic() {
                let before = live.offset_db;
                move_offset(live, seconds, auto_release);
                offset_moved = (live.offset_db - before).abs() > 1e-9;
            }
            if moved || (offset_moved && heard) {
                design_band(live, rate, how, bell_q, moved);
            }
            let running = live.sounds();
            if running && !live.running {
                live.clear();
            }
            live.running = running;
        }
    }

    /// The ears hear this piece of the input (or the key).
    fn listen(&mut self, left: &[f64], right: &[f64], key: Option<[&[f64]; 2]>) {
        for live in &mut self.bands {
            if !live.set.is_dynamic() {
                continue;
            }
            match (live.set.external, key) {
                (true, Some([kl, kr])) => hear(&mut live.ear, live.set.place, kl, kr),
                // ⚠ A keyed band with no key routed hears silence, its level falling away.
                (true, None) => {
                    let frames = i32::try_from(left.len()).unwrap_or(i32::MAX);
                    let fall = live.ear.coefficient.powi(frames);
                    for ms in &mut live.ear.mean_square {
                        *ms *= fall;
                        if *ms < 1e-30 {
                            *ms = 0.0;
                        }
                    }
                }
                (false, _) => hear(&mut live.ear, live.set.hears(), left, right),
            }
        }
    }

    /// ⛔ Every band's movement now, dB — what the readings and the linear-phase frames read.
    pub(super) fn offsets(&self, out: &mut [f64; BANDS]) {
        for (slot, live) in out.iter_mut().zip(&self.bands) {
            *slot = if live.set.is_dynamic() {
                live.offset_db
            } else {
                0.0
            };
        }
    }

    /// ⛔ Band `index`'s shape now — glided, its movement in it when `moving`.
    pub(super) fn shape_now(&self, index: usize, moving: bool) -> Option<BandShape> {
        let live = self.bands.get(index)?;
        let (freq, gain, q) = live.now();
        let offset = if moving && live.set.is_dynamic() {
            live.offset_db
        } else {
            0.0
        };
        Some(shape_of(&live.set, freq, gain + offset, q, self.bell_q))
    }

    /// Whether band `index` sounds now.
    pub(super) fn sounds(&self, index: usize) -> bool {
        self.bands.get(index).is_some_and(|live| live.running)
    }

    /// Whether any glide is still moving.
    pub(super) fn gliding(&self) -> bool {
        self.bands
            .iter()
            .any(|live| live.octave.moving() || live.log_q.moving() || live.gain.moving())
    }

    /// The band settings it runs.
    pub(super) fn setting(&self, index: usize) -> Option<&BandSetting> {
        self.bands.get(index).map(|live| &live.set)
    }
}

/// ⛔ A band straight to its values, its filters from silence.
fn jump_band(live: &mut Live, rate: f64, how: Discretise, bell_q: BellQ) {
    #[allow(clippy::cast_possible_truncation)]
    {
        live.octave.jump(live.set.freq_hz.max(1.0).log2() as f32);
        live.log_q.jump(live.set.q.max(0.01).log2() as f32);
        live.gain.jump(live.set.gain_db as f32);
    }
    live.clear();
    design_band(live, rate, how, bell_q, true);
    live.running = live.sounds();
}

/// ⛔ A band's sections designed again from where its glides and movement are — and its still
/// sections and ear too when `values_moved`.
fn design_band(live: &mut Live, rate: f64, how: Discretise, bell_q: BellQ, values_moved: bool) {
    let (freq, gain, q) = live.now();
    let offset = if live.set.is_dynamic() {
        live.offset_db
    } else {
        0.0
    };
    if values_moved {
        live.still = eqdesign::design(&shape_of(&live.set, freq, gain, q, bell_q), how, rate);
        let listen_shape = shape_of(&live.set, freq, gain, q, BellQ::Constant);
        live.ear.filter = eqdesign::detector(&listen_shape, live.set.listen, rate);
        // ⚠ The ear's own smoothing: two periods of what it listens to, 1–40 ms.
        let lowest = match live.set.listen {
            Listen::Band => freq,
            Listen::Wide => 200.0,
            Listen::Free { low_hz, high_hz } => low_hz.min(high_hz),
        };
        let seconds = (2.0 / lowest.max(1.0)).clamp(0.001, 0.040);
        live.ear.coefficient = crate::filter::time_coefficient(seconds, rate);
    }
    live.sections = if offset == 0.0 {
        live.still
    } else {
        eqdesign::design(
            &shape_of(&live.set, freq, gain + offset, q, bell_q),
            how,
            rate,
        )
    };
}

/// ⛔ A dynamic band's movement taken from its ear for one segment of `seconds`.
fn move_offset(live: &mut Live, seconds: f64, auto_release: bool) {
    let set = &live.set;
    let level = live.ear.level_db();
    if level > AUTO_FLOOR_DB {
        let follow = 1.0 - (-seconds / AUTO_SECONDS).exp();
        live.ear.longterm_db += (level - live.ear.longterm_db) * follow;
    }
    let threshold = if set.auto_threshold {
        live.ear.longterm_db + (set.threshold_db - AUTO_CENTRE_DB)
    } else {
        set.threshold_db
    };
    let target = movement(level, threshold, set.ratio, set.range_db, set.below);
    let deeper = target.abs() > live.offset_db.abs() || target.signum() != live.offset_db.signum();
    let mut time_ms = if deeper {
        set.attack_ms
    } else {
        set.release_ms
    };
    if !deeper && auto_release {
        let depth = if set.range_db.abs() > 0.0 {
            (live.offset_db.abs() / set.range_db.abs()).min(1.0)
        } else {
            0.0
        };
        time_ms *= 0.8f64.mul_add(depth, 0.2);
    }
    let coefficient = (-seconds / (time_ms.max(0.01) / 1_000.0)).exp();
    live.offset_db = coefficient.mul_add(live.offset_db - target, target);
    if live.offset_db.abs() < 1e-12 {
        live.offset_db = 0.0;
    }
}

/// ⛔⛔ **How far a dynamic band moves at `level`** — the one gain computer. Above the threshold
/// (or below it, `below`) by the ratio through a 6 dB knee, never past `range` (its sign is the
/// direction).
pub(super) fn movement(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    range_db: f64,
    below: bool,
) -> f64 {
    let heard = if below {
        2.0f64.mul_add(threshold_db, -level_db)
    } else {
        level_db
    };
    let amount = -gain_reduction_db(heard, threshold_db, ratio, KNEE_DB);
    range_db.signum() * amount.max(0.0).min(range_db.abs())
}

/// An ear hears a piece: each channel its placement takes through its filter, into its mean square.
fn hear(ear: &mut Ear, place: Place, left: &[f64], right: &[f64]) {
    let frames = left.len().min(right.len());
    let coefficient = ear.coefficient;
    let filter = ear.filter;
    let one = |lane: &mut Lane, ms: &mut f64, value: f64| {
        let mut x = value;
        for (section, state) in filter.as_slice().iter().zip(lane.iter_mut()) {
            x = state.run(section, x);
        }
        *ms = coefficient.mul_add(*ms - x * x, x * x);
        if *ms < 1e-30 {
            *ms = 0.0;
        }
    };
    let [lane0, lane1] = &mut ear.lanes;
    let [ms0, ms1] = &mut ear.mean_square;
    for at in 0..frames {
        let (l, r) = (left[at], right[at]);
        match place {
            Place::Stereo => {
                one(lane0, ms0, l);
                one(lane1, ms1, r);
            }
            Place::Left => one(lane0, ms0, l),
            Place::Right => one(lane0, ms0, r),
            Place::Mid => one(lane0, ms0, 0.5 * (l + r)),
            Place::Side => one(lane0, ms0, 0.5 * (l - r)),
        }
    }
}

/// ⛔ The bands over one piece: the stereo, left and right bands, then the mid and side ones on
/// the pair made mid/side. `still` runs the shadow (no movement) on its own states.
fn run_chain(bands: &mut [Live], left: &mut [f64], right: &mut [f64], still: bool) {
    let mut mid_side = false;
    for live in bands.iter_mut() {
        if !live.running {
            continue;
        }
        let (sections, lanes) = if still {
            (&live.still, &mut live.shadow)
        } else {
            (&live.sections, &mut live.lanes)
        };
        match live.set.place {
            Place::Stereo => run_pair(sections, lanes, left, right),
            Place::Left => run_lane(sections, &mut lanes[0], left),
            Place::Right => run_lane(sections, &mut lanes[1], right),
            Place::Mid | Place::Side => mid_side = true,
        }
    }
    if !mid_side {
        return;
    }
    let frames = left.len().min(right.len()).min(SEGMENT);
    let mut mid = [0.0; SEGMENT];
    let mut side = [0.0; SEGMENT];
    for at in 0..frames {
        mid[at] = 0.5 * (left[at] + right[at]);
        side[at] = 0.5 * (left[at] - right[at]);
    }
    for live in bands.iter_mut() {
        if !live.running {
            continue;
        }
        let (sections, lanes) = if still {
            (&live.still, &mut live.shadow)
        } else {
            (&live.sections, &mut live.lanes)
        };
        match live.set.place {
            Place::Mid => run_lane(sections, &mut lanes[0], &mut mid[..frames]),
            Place::Side => run_lane(sections, &mut lanes[0], &mut side[..frames]),
            _ => {}
        }
    }
    for at in 0..frames {
        left[at] = mid[at] + side[at];
        right[at] = mid[at] - side[at];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_movement_is_the_one_gain_computers_held_to_its_range() {
        // 12 dB over a −20 dB threshold at 4:1 is 9 dB of cut, past the knee.
        assert!((movement(-8.0, -20.0, 4.0, -30.0, false) + 9.0).abs() < 1e-9);
        // Held to the range, and the range's sign is the direction.
        assert!((movement(-8.0, -20.0, 4.0, -6.0, false) + 6.0).abs() < 1e-9);
        assert!((movement(-8.0, -20.0, 4.0, 6.0, false) - 6.0).abs() < 1e-9);
        // Under the threshold (and its knee), nothing.
        assert_eq!(movement(-40.0, -20.0, 4.0, -30.0, false), 0.0);
        // Below: the mirror — 12 dB under the threshold moves as 12 dB over would.
        assert!((movement(-32.0, -20.0, 4.0, -30.0, true) + 9.0).abs() < 1e-9);
        assert_eq!(movement(-8.0, -20.0, 4.0, -30.0, true), 0.0);
    }
}
