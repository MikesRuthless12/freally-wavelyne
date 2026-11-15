//! ⛔⛔ **What every shaper does the same way** — its place in time, the events that move it, its
//! curves read through the follower and the smoothing, its three bands and its mixes — and the one
//! loop every per-sample kind runs through ([`run_stereo`]) (TASK-649).
//!
//! ⚠ **The audio thread**: nothing here allocates. A kind's state is sized when the device is
//! built; a block only reads its tables and moves its numbers.

use super::bands::Splitter;
use super::controls::{common as offset, kind, HAS_LANE_B};
use super::curve::Table;
use super::state::{BankSlot, CurveSet, BANDS, BANK_SLOTS, LANES};
use super::timing::{self, Cycle, Runner, Timing, Trigger};
use crate::device::CHANNELS;
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};

/// ⛔ The most events one piece of a block carries: notes, restarts and bank changes. ⚠ More are
/// dropped — a piece is at most [`super::PIECE`] frames, and this is one every eight.
pub(crate) const MAX_EVENTS: usize = 128;

/// ⛔ Something that happens at a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EventKind {
    /// Restart every shaper this trigger restarts.
    Restart(Trigger),
    /// A note struck: its pitch (a `Note` rate) and its velocity (the pulse width).
    Note {
        /// MIDI note number.
        pitch: u8,
        /// 0 → 1.
        velocity: f64,
    },
    /// A note let go.
    NoteOff,
    /// Every note let go at once.
    AllNotesOff,
    /// A bank slot loaded into its shaper.
    BankSet(u8),
    /// A bank slot loaded into its shaper for the rest of the cycle it lands in (one shot).
    BankOnce(u8),
    /// A bank slot let go (momentary).
    BankRelease(u8),
    /// Every shaper back to its drawn curves.
    BankClear,
}

/// ⛔ An event and the frame of the piece it happens on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Event {
    /// Which frame of the piece.
    pub(crate) frame: usize,
    /// What.
    pub(crate) kind: EventKind,
}

/// ⛔ **What every shaper reads for one piece of a block** — shared, read-only.
pub(crate) struct Ctx<'a> {
    /// The rate.
    pub(crate) rate: f64,
    /// The transport's beat at each frame of the piece.
    pub(crate) beats: &'a [f64],
    /// What happens, in frame order.
    pub(crate) events: &'a [Event],
    /// The tables.
    pub(crate) curves: &'a CurveSet,
    /// The duck shapes' tables.
    pub(crate) ducks: &'a [Table],
    /// The bank's targets.
    pub(crate) bank: &'a [Option<BankSlot>; BANK_SLOTS],
    /// The volume's duck shape (0 → 15) and its length (0 → 1 of the cycle), or none.
    pub(crate) duck: Option<(usize, f64)>,
    /// Every cycle's swing, 0 → ⅓ of a step.
    pub(crate) swing: f64,
    /// Every cycle's pulse width, 0 → 1.
    pub(crate) pulse_width: f64,
    /// How far a note's velocity moves the pulse width.
    pub(crate) velocity_width: f64,
    /// A `Note` rate's transposition, semitones.
    pub(crate) note_transpose: f64,
    /// How many quarter notes a bar is.
    pub(crate) bar_quarters: f64,
    /// How many quarter notes the meter's beat is.
    pub(crate) beat_quarters: f64,
    /// The accent, −1 (the first beat dropped) → 1 (the first beat stressed).
    pub(crate) accent: f64,
    /// The side-chain's two lanes for the piece, when there is one.
    pub(crate) key: Option<[&'a [f64]; CHANNELS]>,
    /// Whether the followers listen to the side-chain.
    pub(crate) follow_key: bool,
    /// How every follower reads its level.
    pub(crate) follow: FollowShape,
    /// How many MIDI or audio triggers make one move (1 → 12).
    pub(crate) trigger_divide: u32,
    /// What a MIDI or audio trigger does: 1 restarts; 2 → 16 steps the curve on.
    pub(crate) trigger_steps: u32,
    /// A bank change restarts the curve it loads.
    pub(crate) bank_restart: bool,
    /// Whether the transport is playing.
    pub(crate) rolling: bool,
}

/// ⛔⛔ **How every follower reads its level** — the device's own controls, shared by every
/// shaper's followers: where a reading starts (the threshold), in proportion or all or nothing,
/// an offset added, the amounts multiplied, how far a reading pushes a free cycle's rate, and how
/// long a peak is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FollowShape {
    /// Where a reading starts, dB (−60 → 0).
    pub(crate) threshold_db: f64,
    /// All or nothing at the threshold, rather than in proportion.
    pub(crate) gate: bool,
    /// Added to every reading, −1 → 1.
    pub(crate) offset: f64,
    /// Every follower's amount multiplied by this: 1, 2, 4 or 8.
    pub(crate) range: f64,
    /// How far a full reading pushes a free or note cycle's rate, octaves.
    pub(crate) rate_octaves: f64,
    /// How long a peak is held before the reading falls, frames.
    pub(crate) hold: u32,
}

impl FollowShape {
    /// ⛔ **A follower's value as its reading**, 0 → 1: in proportion from the threshold (0) to
    /// full scale (1), or all or nothing at the threshold.
    #[must_use]
    pub(crate) fn reading(&self, value: f64) -> f64 {
        if value <= 1e-9 || !value.is_finite() {
            return 0.0;
        }
        let db = 20.0 * value.log10();
        if self.gate {
            return if db >= self.threshold_db { 1.0 } else { 0.0 };
        }
        let span = (-self.threshold_db).max(1e-6);
        ((db - self.threshold_db) / span).clamp(0.0, 1.0)
    }
}

impl Ctx<'_> {
    /// The side-chain's level at frame `i`, when the followers listen to it.
    #[inline]
    fn key_level(&self, i: usize) -> Option<f64> {
        if !self.follow_key {
            return None;
        }
        let [left, right] = self.key?;
        Some(
            left.get(i)
                .map_or(0.0, |s| s.abs())
                .max(right.get(i).map_or(0.0, |s| s.abs())),
        )
    }
}

/// ⛔ **A shaper's controls for a block**, read once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KindSettings {
    /// In the chain.
    pub(crate) on: bool,
    /// Its [`super::controls::SYNCS`] position.
    pub(crate) sync: usize,
    /// Its free rate, Hz.
    pub(crate) rate_hz: f64,
    /// What restarts it.
    pub(crate) trigger: Trigger,
    /// Once per restart.
    pub(crate) one_shot: bool,
    /// Looping only while a note is held; holding the end when none is.
    pub(crate) gate: bool,
    /// Where a one-shot holds, 0 → 1.
    pub(crate) end: f64,
    /// The curve moved along, 0 → 1.
    pub(crate) phase: f64,
    /// The smoothing's per-sample coefficient (0: none).
    pub(crate) smoothing: f64,
    /// How far the curve moves its control, 0 → 1.
    pub(crate) depth: f64,
    /// Dry/wet, 0 → 1, before the master mix.
    pub(crate) mix: f64,
    /// Three bands rather than one.
    pub(crate) split: bool,
    /// The splits' slope, 0 → 2.
    pub(crate) slope: usize,
    /// The splits, Hz.
    pub(crate) crossovers: [f64; 2],
    /// Each band's dry/wet.
    pub(crate) band_mix: [f64; BANDS],
    /// The band heard alone.
    pub(crate) solo: Option<usize>,
    /// The follower's amount, −2 → 2.
    pub(crate) follow: f64,
    /// Multiplied rather than added.
    pub(crate) follow_multiply: bool,
    /// The follower's attack, seconds.
    pub(crate) follow_attack: f64,
    /// The follower's release, seconds.
    pub(crate) follow_release: f64,
}

impl KindSettings {
    /// ⛔ **Kind `kind`'s block of controls**, at `rate`.
    pub(crate) fn read(params: &Params, kind: usize, rate: f64) -> Self {
        let at = |o: usize| super::controls::at(kind, o);
        let smoothing_ms = params.get(at(offset::SMOOTHING));
        Self {
            on: params.on(at(offset::ON)),
            sync: params.index_at(at(offset::SYNC)),
            rate_hz: params.get(at(offset::RATE)),
            trigger: Trigger::from_index(params.index_at(at(offset::TRIGGER))),
            one_shot: params.index_at(at(offset::LOOP)) == 1,
            gate: params.index_at(at(offset::LOOP)) == 2,
            end: params.get(at(offset::END)) / 100.0,
            phase: params.get(at(offset::PHASE)) / 100.0,
            smoothing: if smoothing_ms > 0.0 {
                (-1.0 / (smoothing_ms / 1_000.0 * rate)).exp()
            } else {
                0.0
            },
            depth: params.get(at(offset::DEPTH)) / 100.0,
            mix: params.get(at(offset::MIX)) / 100.0,
            split: params.index_at(at(offset::BANDS)) == 1,
            slope: params.index_at(at(offset::BAND_SLOPE)).min(2),
            crossovers: [
                params.get(at(offset::CROSSOVER_1)),
                params.get(at(offset::CROSSOVER_2)),
            ],
            band_mix: [
                params.get(at(offset::LOW_MIX)) / 100.0,
                params.get(at(offset::MID_MIX)) / 100.0,
                params.get(at(offset::HIGH_MIX)) / 100.0,
            ],
            solo: match params.index_at(at(offset::BAND_SOLO)) {
                0 => None,
                band => Some((band - 1).min(BANDS - 1)),
            },
            follow: params.get(at(offset::FOLLOW)) / 100.0,
            follow_multiply: params.index_at(at(offset::FOLLOW_MODE)) == 1,
            follow_attack: params.get(at(offset::FOLLOW_ATTACK)) / 1_000.0,
            follow_release: params.get(at(offset::FOLLOW_RELEASE)) / 1_000.0,
        }
    }
}

/// ⛔⛔ **One shaper's running state** — the same for every kind.
#[derive(Clone, Debug)]
pub(crate) struct KindCommon {
    /// Which kind.
    pub(crate) kind: usize,
    /// Its controls for this block.
    pub(crate) settings: KindSettings,
    /// Its place in time.
    pub(crate) runner: Runner,
    /// Its timing for this block.
    pub(crate) timing: Timing,
    /// The last note struck, and its velocity.
    pub(crate) pitch: u8,
    /// 0 → 1.
    pub(crate) velocity: f64,
    /// The next event of the piece to take.
    cursor: usize,
    /// A restart waiting out the time shaper's fade, in frames.
    pub(crate) pending_restart: Option<u32>,
    /// How long a deferred restart waits (0: at once).
    pub(crate) restart_delay: u32,
    /// The bank slot each lane's band plays instead of its drawn curve.
    pub(crate) overrides: [[Option<u8>; BANDS]; LANES],
    /// Each lane's band, smoothed.
    smooth: [[f64; BANDS]; LANES],
    /// ⛔ Whether each lane's band has a value to glide from: not until its first frame, so a
    /// shaper turned on starts where its curve is rather than gliding in from a stale value.
    primed: [[bool; BANDS]; LANES],
    /// Each band's follower.
    followers: [Follower; BANDS],
    /// Each channel's split.
    pub(crate) splitters: [Splitter; CHANNELS],
    /// The shaper's dry/wet (with the master's), smoothed.
    pub(crate) mix: Smoothed,
    /// Each band's dry/wet, smoothed.
    pub(crate) band_mix: [Smoothed; BANDS],
    /// The cycle the last frame was in.
    pub(crate) cycle: u64,
    /// The last frame's position, 0 → 1.
    pub(crate) x: f64,
    /// The last value of each lane of the first band, for the face.
    pub(crate) last: [f64; LANES],
    /// How much of lane A's movement the accent leaves this frame, 0 → 1.
    accent_scale: f64,
    /// How many notes are held (the note gate).
    held: u8,
    /// MIDI or audio triggers heard since the last reset, for the divider.
    triggers: u32,
    /// Each band's follower peak held, and the frames it is held for yet.
    peaks: [(f64, u32); BANDS],
    /// Band one's last reading with its offset — what pushes a free cycle's rate.
    last_env: f64,
    /// ⛔ Which lanes' bands hold a one-shot bank slot, and the cycle it landed in (`None` until
    /// the frame after it lands).
    once: [[bool; BANDS]; LANES],
    /// The cycle a one-shot slot landed in.
    once_cycle: Option<u64>,
}

impl KindCommon {
    /// ⛔ Kind `kind`'s state at `rate`. Allocates (its splitters).
    pub(crate) fn new(kind: usize, settings: KindSettings, rate: f64) -> Self {
        let [low, high] = settings.crossovers;
        let mut common = Self {
            kind,
            settings,
            runner: Runner::default(),
            timing: Timing {
                cycle: Cycle::Quarters(1.0),
                trigger: Trigger::Song,
                one_shot: false,
                end: 1.0,
                phase: 0.0,
                steps: 1,
            },
            pitch: 60,
            velocity: 0.5,
            cursor: 0,
            pending_restart: None,
            restart_delay: 0,
            overrides: [[None; BANDS]; LANES],
            smooth: [[1.0; BANDS]; LANES],
            primed: [[false; BANDS]; LANES],
            followers: [Follower::new(Detection::Peak, 0.005, 0.15, rate); BANDS],
            splitters: [
                Splitter::new(low, high, rate),
                Splitter::new(low, high, rate),
            ],
            mix: Smoothed::glide(1.0),
            band_mix: [Smoothed::glide(1.0); BANDS],
            cycle: 0,
            x: 0.0,
            last: [1.0; LANES],
            accent_scale: 1.0,
            held: 0,
            triggers: 0,
            peaks: [(0.0, 0); BANDS],
            last_env: 0.0,
            once: [[false; BANDS]; LANES],
            once_cycle: None,
        };
        common.mix.prepare(rate);
        for band in &mut common.band_mix {
            band.prepare(rate);
        }
        common
    }

    /// ⛔ **Back to a fresh device's**, its controls kept.
    pub(crate) fn reset(&mut self) {
        self.runner.reset();
        self.pitch = 60;
        self.velocity = 0.5;
        self.cursor = 0;
        self.pending_restart = None;
        self.overrides = [[None; BANDS]; LANES];
        self.smooth = [[1.0; BANDS]; LANES];
        self.primed = [[false; BANDS]; LANES];
        for follower in &mut self.followers {
            follower.reset();
        }
        for splitter in &mut self.splitters {
            splitter.reset();
        }
        self.cycle = 0;
        self.x = 0.0;
        self.last = [1.0; LANES];
        self.accent_scale = 1.0;
        self.held = 0;
        self.triggers = 0;
        self.peaks = [(0.0, 0); BANDS];
        self.last_env = 0.0;
        self.once = [[false; BANDS]; LANES];
        self.once_cycle = None;
    }

    /// ⛔ **Its controls for the next piece**: the timing, the splits, the follower's times and
    /// the mixes' targets (`master` scaling the shaper's own).
    pub(crate) fn begin(&mut self, settings: KindSettings, ctx: &Ctx<'_>, master: f64, rate: f64) {
        if settings.follow_attack != self.settings.follow_attack
            || settings.follow_release != self.settings.follow_release
        {
            for follower in &mut self.followers {
                follower.set_times(settings.follow_attack, settings.follow_release, rate);
            }
        }
        self.settings = settings;
        if !settings.on {
            self.primed = [[false; BANDS]; LANES];
        }
        self.timing = Timing {
            cycle: timing::cycle_of(
                settings.sync,
                settings.rate_hz,
                timing::note_hz(self.pitch, ctx.note_transpose),
                ctx.bar_quarters,
            ),
            trigger: settings.trigger,
            one_shot: settings.one_shot,
            end: settings.end,
            phase: settings.phase,
            steps: ctx.trigger_steps,
        };
        for splitter in &mut self.splitters {
            splitter.set(
                settings.slope,
                settings.crossovers[0],
                settings.crossovers[1],
            );
        }
        self.mix.set(settings.mix * master);
        for (smoothed, target) in self.band_mix.iter_mut().zip(settings.band_mix) {
            smoothed.set(target);
        }
        self.cursor = 0;
    }

    /// ⛔ Every smoothed control where its control is, now.
    pub(crate) fn settle(&mut self, settings: KindSettings, master: f64, rate: f64) {
        for follower in &mut self.followers {
            follower.set_times(settings.follow_attack, settings.follow_release, rate);
        }
        self.settings = settings;
        self.mix.jump(settings.mix * master);
        for (smoothed, target) in self.band_mix.iter_mut().zip(settings.band_mix) {
            smoothed.jump(target);
        }
        for splitter in &mut self.splitters {
            splitter.set(
                settings.slope,
                settings.crossovers[0],
                settings.crossovers[1],
            );
        }
    }

    /// ⛔ The events at or before frame `i`, taken.
    fn take_events(&mut self, ctx: &Ctx<'_>, i: usize) {
        while let Some(event) = ctx.events.get(self.cursor) {
            if event.frame > i {
                break;
            }
            self.cursor += 1;
            match event.kind {
                EventKind::Restart(trigger) => {
                    if trigger != self.settings.trigger {
                        continue;
                    }
                    // ⛔ The divider: the first trigger moves, then every `divide`-th after it.
                    let heard = self.triggers;
                    self.triggers = self.triggers.wrapping_add(1);
                    if !heard.is_multiple_of(ctx.trigger_divide.max(1)) {
                        continue;
                    }
                    if self.restart_delay == 0 {
                        self.move_on(ctx, ctx.beats[i]);
                    } else if self.pending_restart.is_none() {
                        self.pending_restart = Some(self.restart_delay);
                    }
                }
                EventKind::NoteOff => self.held = self.held.saturating_sub(1),
                EventKind::AllNotesOff => self.held = 0,
                EventKind::Note { pitch, velocity } => {
                    self.held = self.held.saturating_add(1);
                    self.pitch = pitch;
                    self.velocity = velocity;
                    if matches!(self.timing.cycle, Cycle::Hertz(_))
                        && self.settings.sync >= super::controls::SYNCS.len() - 1
                    {
                        self.timing.cycle =
                            Cycle::Hertz(timing::note_hz(pitch, ctx.note_transpose));
                    }
                }
                EventKind::BankSet(slot) | EventKind::BankOnce(slot) => {
                    let once = matches!(event.kind, EventKind::BankOnce(_));
                    if let Some(Some(target)) = ctx.bank.get(usize::from(slot)) {
                        if target.kind == self.kind && target.lane < LANES {
                            let bands = match target.band {
                                Some(band) if band < BANDS => band..band + 1,
                                _ => 0..BANDS,
                            };
                            for band in bands {
                                self.overrides[target.lane][band] = Some(slot);
                                self.once[target.lane][band] = once;
                            }
                            if once {
                                self.once_cycle = None;
                            }
                            if ctx.bank_restart {
                                self.runner.anchor(ctx.beats[i]);
                            }
                        }
                    }
                }
                EventKind::BankRelease(slot) => {
                    for (held, once) in self
                        .overrides
                        .iter_mut()
                        .flatten()
                        .zip(self.once.iter_mut().flatten())
                    {
                        if *held == Some(slot) {
                            *held = None;
                            *once = false;
                        }
                    }
                }
                EventKind::BankClear => {
                    let held = self.overrides.iter().flatten().any(Option::is_some);
                    self.overrides = [[None; BANDS]; LANES];
                    self.once = [[false; BANDS]; LANES];
                    if held && ctx.bank_restart {
                        self.runner.anchor(ctx.beats[i]);
                    }
                }
            }
        }
    }

    /// ⛔ **A trigger's move**: the curve restarted, or — with the triggers stepping — moved on by
    /// one step and held there.
    fn move_on(&mut self, ctx: &Ctx<'_>, beats: f64) {
        if ctx.trigger_steps >= 2 {
            self.runner.step_on();
        } else {
            self.runner.restart(beats);
        }
    }

    /// ⛔ A one-shot bank slot let go once the cycle it landed in is over.
    fn release_once(&mut self, cycle: u64) {
        if !self.once.iter().flatten().any(|once| *once) {
            return;
        }
        match self.once_cycle {
            None => self.once_cycle = Some(cycle),
            Some(landed) if landed != cycle => {
                for (held, once) in self
                    .overrides
                    .iter_mut()
                    .flatten()
                    .zip(self.once.iter_mut().flatten())
                {
                    if *once {
                        *held = None;
                        *once = false;
                    }
                }
                self.once_cycle = None;
            }
            Some(_) => {}
        }
    }

    /// ⛔ **How fast a free or note cycle runs now**: its rate pushed by band one's follower,
    /// `2^(octaves × reading)`; a synced cycle stays on the song's grid.
    #[must_use]
    pub(crate) fn speed(&self, ctx: &Ctx<'_>) -> f64 {
        if ctx.follow.rate_octaves == 0.0 || !matches!(self.timing.cycle, Cycle::Hertz(_)) {
            return 1.0;
        }
        (ctx.follow.rate_octaves * self.last_env.clamp(-1.0, 2.0)).exp2()
    }

    /// ⛔⛔ **Frame `i`: its events taken, and where in the cycle the curve reads** — the raw
    /// position through the pulse width (moved by the last note's velocity) and the swing.
    pub(crate) fn step(&mut self, ctx: &Ctx<'_>, i: usize) -> f64 {
        self.take_events(ctx, i);
        if let Some(left) = self.pending_restart {
            if left == 0 {
                self.pending_restart = None;
                self.move_on(ctx, ctx.beats[i]);
            } else {
                self.pending_restart = Some(left - 1);
            }
        }
        // ⛔ The note gate: with no note held, the curve holds its end.
        let (raw, cycle) = if self.settings.gate && self.held == 0 {
            (self.timing.end, self.cycle)
        } else {
            self.runner.position(&self.timing, ctx.beats[i])
        };
        self.runner
            .advance(&self.timing, ctx.rate / self.speed(ctx));
        self.release_once(cycle);
        let x = timing::warp(raw, self.width(ctx), ctx.swing);
        self.cycle = cycle;
        self.x = x;
        self.accent_scale = accent_scale(ctx, ctx.beats[i]);
        x
    }

    /// The pulse width now, moved by the last velocity.
    pub(crate) fn width(&self, ctx: &Ctx<'_>) -> f64 {
        ctx.velocity_width
            .mul_add(self.velocity - 0.5, ctx.pulse_width)
            .clamp(0.01, 0.99)
    }

    /// ⛔ **Lane `lane` of band `band` at `x`** as drawn — or the bank slot it holds, or (the
    /// volume's lane A) the duck shape in its place.
    #[inline]
    pub(crate) fn read(&self, ctx: &Ctx<'_>, lane: usize, band: usize, x: f64) -> f64 {
        if let Some(slot) = self.overrides[lane][band] {
            return ctx.curves.bank(usize::from(slot)).read(x);
        }
        if lane == 0 && self.kind == kind::VOLUME {
            if let Some((shape, length)) = ctx.duck {
                let at = if length > 0.0 {
                    (x / length).min(1.0)
                } else {
                    1.0
                };
                return ctx.ducks.get(shape).map_or(1.0, |table| table.read(at));
            }
        }
        ctx.curves.drawn(self.kind, lane, band).read(x)
    }

    /// ⛔ **The follower's reading of band `band`**, from `level`: through the device's
    /// [`FollowShape`] (at its defaults −60 dB → 0, 0 dB → 1), its peak held, its offset added.
    /// ⚠ Not run at all while neither the follower's amount nor its push on the rate is set.
    /// ⛔ With the followers on the side-chain, `level` (the band's own) is set aside for the
    /// side-chain's at frame `i` — for every kind alike.
    #[inline]
    pub(crate) fn follow(&mut self, ctx: &Ctx<'_>, i: usize, band: usize, level: f64) -> f64 {
        if self.settings.follow == 0.0 && ctx.follow.rate_octaves == 0.0 {
            return 0.0;
        }
        let level = ctx.key_level(i).unwrap_or(level);
        let value = self.followers[band].process(level);
        let mut reading = ctx.follow.reading(value);
        let (peak, left) = &mut self.peaks[band];
        if reading >= *peak {
            *peak = reading;
            *left = ctx.follow.hold;
        } else if *left > 0 {
            *left -= 1;
            reading = *peak;
        } else {
            *peak = reading;
        }
        let env = reading + ctx.follow.offset;
        if band == 0 {
            self.last_env = env;
        }
        env
    }

    /// ⛔⛔ **Lane `lane` of band `band` at `x`**, with the follower's `env` added to it or
    /// multiplied with it, and smoothed — the value the kind maps to what it moves.
    #[inline]
    pub(crate) fn value(
        &mut self,
        ctx: &Ctx<'_>,
        lane: usize,
        band: usize,
        x: f64,
        env: f64,
    ) -> f64 {
        let mut y = self.read(ctx, lane, band, x);
        let amount = self.settings.follow * ctx.follow.range;
        if amount != 0.0 {
            y = if self.settings.follow_multiply {
                let scale = if amount >= 0.0 {
                    amount.mul_add(env - 1.0, 1.0)
                } else {
                    amount.mul_add(env, 1.0)
                };
                y * scale.max(0.0)
            } else {
                amount.mul_add(env, y)
            }
            .clamp(0.0, 1.0);
        }
        // ⛔ The accent pulls lane A towards where it does nothing, on the beats it leaves alone.
        // ⚠ Not the time shaper's: its guard reads ahead from the curve alone, and a jump it did
        // not see coming would click.
        if lane == 0 && self.accent_scale < 1.0 && self.kind != kind::TIME {
            let neutral = super::controls::NEUTRAL[self.kind];
            y = self.accent_scale.mul_add(y - neutral, neutral);
        }
        let held = &mut self.smooth[lane][band];
        let primed = &mut self.primed[lane][band];
        let coefficient = self.settings.smoothing;
        *held = if coefficient > 0.0 && *primed {
            crate::filter::flush_denormal(coefficient.mul_add(*held - y, y))
        } else {
            y
        };
        *primed = true;
        let y = *held;
        if band == 0 {
            self.last[lane] = y;
        }
        y
    }
}

/// ⛔ **How much of a curve's movement the accent leaves at beat `beats`**: stressed (accent
/// above zero), the bar's first beat keeps all of it and every other beat loses the accent's
/// share; dropped (below zero), the first beat loses it.
fn accent_scale(ctx: &Ctx<'_>, beats: f64) -> f64 {
    if ctx.accent == 0.0 {
        return 1.0;
    }
    let first = beats.rem_euclid(ctx.bar_quarters.max(1e-6)) < ctx.beat_quarters;
    match (ctx.accent > 0.0, first) {
        (true, false) => 1.0 - ctx.accent,
        (false, true) => 1.0 + ctx.accent,
        _ => 1.0,
    }
    .clamp(0.0, 1.0)
}

/// ⛔ **`line` read `delay` frames into its past** — the Lagrange head, ⚠ except within two
/// frames of now, where its kernel would reach past the newest sample into the ring's oldest:
/// there a straight line between the two whole frames either side (exact on a whole frame).
#[inline]
pub(crate) fn read_past(line: &crate::delay::DelayLine, delay: f64) -> f64 {
    let delay = delay.max(0.0);
    if delay >= 2.0 {
        return line.read(delay);
    }
    let whole = delay.floor();
    let fraction = delay - whole;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = whole as usize;
    let near = line.read_integer(at);
    if fraction == 0.0 {
        return near;
    }
    let far = line.read_integer(at + 1);
    (far - near).mul_add(fraction, near)
}

/// ⛔ What a per-sample kind is handed for one band of one frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    /// Which band (0 when the shaper runs as one band).
    pub(crate) band: usize,
    /// The band's left sample.
    pub(crate) left: f64,
    /// Its right.
    pub(crate) right: f64,
    /// Lane A's value, 0 → 1.
    pub(crate) a: f64,
    /// Lane B's (0 for a kind without one).
    pub(crate) b: f64,
    /// The cycle it is in.
    pub(crate) cycle: u64,
}

/// ⛔⛔ **THE LOOP EVERY PER-SAMPLE KIND RUNS THROUGH** — events, position, the three bands (or
/// one), each band's follower and lanes, the kind's own `process`, each band's mix, the solo and
/// the shaper's mix. ⚠ In three bands the dry is the bands summed, so a mix under 100 % blends two
/// signals with the same phase rather than combing against the input.
pub(crate) fn run_stereo(
    common: &mut KindCommon,
    ctx: &Ctx<'_>,
    left: &mut [f64],
    right: &mut [f64],
    mut process: impl FnMut(Frame) -> (f64, f64),
) {
    let frames = left.len().min(right.len()).min(ctx.beats.len());
    let uses_b = HAS_LANE_B[common.kind];
    for i in 0..frames {
        let x = common.step(ctx, i);
        let (l, r) = (left[i], right[i]);
        let mix = common.mix.advance();
        if !common.settings.split {
            let env = common.follow(ctx, i, 0, l.abs().max(r.abs()));
            let a = common.value(ctx, 0, 0, x, env);
            let b = if uses_b {
                common.value(ctx, 1, 0, x, env)
            } else {
                0.0
            };
            let (pl, pr) = process(Frame {
                band: 0,
                left: l,
                right: r,
                a,
                b,
                cycle: common.cycle,
            });
            (left[i], right[i]) = blend(mix, (l, r), (pl, pr));
            continue;
        }
        let split_l = common.splitters[0].split(l);
        let split_r = common.splitters[1].split(r);
        let (mut dry_l, mut dry_r, mut wet_l, mut wet_r) = (0.0, 0.0, 0.0, 0.0);
        for band in 0..BANDS {
            let band_mix = common.band_mix[band].advance();
            if common.settings.solo.is_some_and(|solo| solo != band) {
                continue;
            }
            let (bl, br) = (split_l[band], split_r[band]);
            let env = common.follow(ctx, i, band, bl.abs().max(br.abs()));
            let a = common.value(ctx, 0, band, x, env);
            let b = if uses_b {
                common.value(ctx, 1, band, x, env)
            } else {
                0.0
            };
            let (pl, pr) = process(Frame {
                band,
                left: bl,
                right: br,
                a,
                b,
                cycle: common.cycle,
            });
            dry_l += bl;
            dry_r += br;
            wet_l += band_mix.mul_add(pl - bl, bl);
            wet_r += band_mix.mul_add(pr - br, br);
        }
        (left[i], right[i]) = blend(mix, (dry_l, dry_r), (wet_l, wet_r));
    }
}

/// ⛔ **`dry` and `wet` mixed at `mix`** — ⚠ the wet itself, to the bit, at full mix (a blend's
/// arithmetic would round a crusher's steps or a gate's silence a part in 10¹⁶ off).
#[inline]
pub(crate) fn blend(mix: f64, dry: (f64, f64), wet: (f64, f64)) -> (f64, f64) {
    if mix == 1.0 {
        wet
    } else {
        (
            mix.mul_add(wet.0 - dry.0, dry.0),
            mix.mul_add(wet.1 - dry.1, dry.1),
        )
    }
}
